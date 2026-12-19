use rquickjs::{
    CatchResultExt, Context, Ctx, Function, IntoJs, Runtime, Value as Js,
    function::{Args, Rest},
};
use ruvue_runtime::{Error, HostFunction, Result, ScriptEngine, Value};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub struct QuickJs {
    context: Context,
    cancelled: Arc<AtomicBool>,
    deadline: Rc<Cell<Instant>>,
    action_start: Option<Instant>,
}
fn error(e: impl std::fmt::Display) -> Error {
    Error::Script(e.to_string())
}
fn read(v: Js<'_>) -> Result<Value> {
    if v.is_undefined() {
        Ok(Value::Undefined)
    } else if v.is_null() {
        Ok(Value::Null)
    } else if let Some(b) = v.as_bool() {
        Ok(Value::Bool(b))
    } else if let Some(n) = v.as_number() {
        Ok(Value::Number(n))
    } else if let Some(s) = v.as_string() {
        Ok(Value::String(s.to_string().map_err(error)?))
    } else {
        Err(Error::Unsupported(
            "Only scalar JS values can cross the bridge",
        ))
    }
}
fn write<'a>(c: &Ctx<'a>, v: &Value) -> rquickjs::Result<Js<'a>> {
    match v {
        Value::Undefined => Ok(Js::new_undefined(c.clone())),
        Value::Null => Ok(Js::new_null(c.clone())),
        Value::Bool(b) => b.into_js(c),
        Value::Number(n) => n.into_js(c),
        Value::String(s) => s.as_str().into_js(c),
    }
}
impl QuickJs {
    pub fn new() -> Result<Self> {
        let rt = Runtime::new().map_err(error)?;
        rt.set_memory_limit(32 * 1024 * 1024);
        let deadline = Rc::new(Cell::new(Instant::now() + Duration::from_secs(1)));
        let end = deadline.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = cancelled.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            flag.load(Ordering::Relaxed) || Instant::now() >= end.get()
        })));
        Ok(Self {
            context: Context::full(&rt).map_err(error)?,
            deadline,
            cancelled,
            action_start: None,
        })
    }
    fn with<T>(&self, f: impl for<'a> FnOnce(Ctx<'a>) -> Result<T>) -> Result<T> {
        let now = Instant::now();
        let end = self.action_start.unwrap_or(now) + Duration::from_millis(200);
        if now >= end {
            return Err(Error::Script("interrupted: action budget exhausted".into()));
        }
        self.deadline.set(end);
        self.context.with(f)
    }
}
fn install<'a>(c: Ctx<'a>, name: &str, f: HostFunction) -> Result<()> {
    let fun = Function::new(c.clone(), move |ctx: Ctx<'a>, args: Rest<Js<'a>>| {
        let vals = args.0.into_iter().map(read).collect::<Result<Vec<_>>>();
        let val = vals
            .and_then(|v| f(&v))
            .map_err(|e| rquickjs::Exception::throw_message(&ctx, &e.to_string()))?;
        write(&ctx, &val)
    })
    .map_err(error)?;
    c.globals().set(name, fun).catch(&c).map_err(error)
}
impl ScriptEngine for QuickJs {
    fn set_action_start(&mut self, start: Option<Instant>) {
        self.action_start = start;
    }
    fn interrupt(&self) -> Option<ruvue_runtime::Interrupt> {
        let flag = self.cancelled.clone();
        Some(Arc::new(move || flag.store(true, Ordering::Release)))
    }
    fn eval(&mut self, source: &str) -> Result<Value> {
        self.with(|c| read(c.eval(source).catch(&c).map_err(error)?))
    }
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value> {
        self.with(|c| {
            let f: Function = c.globals().get(name).catch(&c).map_err(error)?;
            let mut a = Args::new(c.clone(), args.len());
            for v in args {
                a.push_arg(write(&c, v).map_err(error)?).map_err(error)?;
            }
            read(f.call_arg(a).catch(&c).map_err(error)?)
        })
    }
    fn get(&mut self, name: &str) -> Result<Value> {
        self.with(|c| read(c.globals().get(name).catch(&c).map_err(error)?))
    }
    fn set(&mut self, name: &str, v: Value) -> Result<()> {
        self.with(|c| {
            c.globals()
                .set(name, write(&c, &v).map_err(error)?)
                .catch(&c)
                .map_err(error)
        })
    }
    fn register(&mut self, name: &str, f: HostFunction) -> Result<()> {
        self.with(|c| install(c, name, f))
    }
    fn jobs(&mut self) -> Result<()> {
        self.with(|c| c.drain_jobs().map_err(error))
    }
}

/// Parse the generated closure without running application code.
pub fn check(source: &str) -> Result<()> {
    QuickJs::new()?.with(|c| {
        rquickjs::Module::declare(c.clone(), "Logic.js", source)
            .catch(&c)
            .map(|_| ())
            .map_err(error)
    })
}
