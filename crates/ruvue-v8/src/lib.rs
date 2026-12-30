//! Optional in-process V8 backend for trusted application scripts.
use ruvue_runtime::{Error, HostFunction, Result, ScriptEngine, Value};
use std::{cell::RefCell, rc::Rc, sync::Once};

type Hosts = RefCell<Vec<HostFunction>>;
thread_local! { static ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        ACTIVE.set(false)
    }
}

pub struct V8 {
    context: v8::Global<v8::Context>,
    isolate: v8::OwnedIsolate,
    revision: Option<(std::sync::mpsc::Sender<()>, std::thread::JoinHandle<bool>)>,
    _guard: Guard,
}

fn from_js(scope: &mut v8::PinScope, v: v8::Local<v8::Value>) -> Result<Value> {
    if v.is_undefined() {
        Ok(Value::Undefined)
    } else if v.is_null() {
        Ok(Value::Null)
    } else if v.is_boolean() {
        Ok(Value::Bool(v.is_true()))
    } else if v.is_number() {
        Ok(Value::Number(v.number_value(scope).unwrap()))
    } else if v.is_string() {
        Ok(Value::String(v.to_rust_string_lossy(scope)))
    } else {
        Err(Error::Unsupported(
            "Only scalar JS values can cross the bridge",
        ))
    }
}
fn to_js<'s>(s: &mut v8::PinScope<'s, '_>, v: &Value) -> Option<v8::Local<'s, v8::Value>> {
    Some(match v {
        Value::Undefined => v8::undefined(s).into(),
        Value::Null => v8::null(s).into(),
        Value::Bool(b) => v8::Boolean::new(s, *b).into(),
        Value::Number(n) => v8::Number::new(s, *n).into(),
        Value::String(t) => v8::String::new(s, t)?.into(),
    })
}
fn host(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut ret: v8::ReturnValue) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let index = args.data().uint32_value(scope).ok_or(Error::Closed)?;
        let hosts = scope
            .get_current_context()
            .get_slot::<Hosts>()
            .ok_or(Error::Closed)?;
        let params = (0..args.length())
            .map(|i| from_js(scope, args.get(i)))
            .collect::<Result<Vec<_>>>()?;
        let list = hosts.borrow();
        list.get(index as usize).ok_or(Error::Closed)?(&params)
    }))
    .unwrap_or_else(|_| Err(Error::Script("Host callback panicked".into())));
    let msg = match result {
        Ok(v) => {
            if let Some(out) = to_js(scope, &v) {
                ret.set(out);
                return;
            } else {
                "Invalid host result".into()
            }
        }
        Err(e) => e.to_string(),
    };
    if let Some(text) = v8::String::new(scope, &msg) {
        let e = v8::Exception::error(scope, text);
        scope.throw_exception(e);
    }
}
// The only upload copy is an owned snapshot. Never keep an isolate handle,
// a borrowed JS slice or a mutable backing store across Host::invoke.
fn paint(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut ret: v8::ReturnValue) {
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if args.length() < 3 || !args.get(0).is_string() {
            return false;
        }
        let token = args.get(0).to_rust_string_lossy(scope);
        let Some(port) = scope
            .get_current_context()
            .get_slot::<ruvue_runtime::app::CanvasPort>()
        else {
            return false;
        };
        port.paint(&token, args.length() as usize - 1, |i| {
            let v = args.get(i as i32 + 1);
            if !v.is_number() {
                return None;
            }
            v.number_value(scope)
        })
    }))
    .unwrap_or(false);
    ret.set_bool(ok);
}
fn pixels(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut ret: v8::ReturnValue) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !matches!(args.length(), 5 | 6) || !args.get(0).is_string() {
            return None;
        }
        let token = args.get(0).to_rust_string_lossy(scope);
        let port = scope
            .get_current_context()
            .get_slot::<ruvue_runtime::app::CanvasPort>()?;
        let mut coords = [0.; 4];
        for (i, slot) in coords.iter_mut().enumerate() {
            let value = args.get(i as i32 + 1);
            if !value.is_number() {
                return None;
            }
            *slot = value.number_value(scope)?;
        }
        port.transfer(&token, coords, args.length() == 6, |len| {
            let value = args.get(5);
            if !value.is_uint32_array() && !value.is_uint8_array() {
                return None;
            }
            let view = v8::Local::<v8::ArrayBufferView>::try_from(value).ok()?;
            if view.byte_length() != len {
                return None;
            }
            let mut bytes = vec![0; len];
            (view.copy_contents(&mut bytes) == len).then_some(bytes)
        })
    }));
    match result {
        Ok(Some(bytes)) if args.length() == 5 => {
            let store = v8::ArrayBuffer::new_backing_store_from_vec(bytes).make_shared();
            ret.set(v8::ArrayBuffer::with_backing_store(scope, &store).into());
        }
        Ok(Some(_)) => ret.set_bool(true),
        Ok(None) => ret.set_null(),
        Err(_) => {
            if let Some(msg) = v8::String::new(scope, "Pixel callback panicked") {
                let error = v8::Exception::error(scope, msg);
                scope.throw_exception(error);
            }
        }
    }
}
impl V8 {
    pub fn new() -> Result<Self> {
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            v8::V8::initialize_platform(v8::new_default_platform(0, false).make_shared());
            v8::V8::initialize();
        });
        // OwnedIsolate enters on construction and exits on drop. Never interleave them.
        if ACTIVE.replace(true) {
            return Err(Error::Busy);
        }
        let guard = Guard;
        let mut isolate = v8::Isolate::new(Default::default());
        isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        let context = {
            v8::scope!(let scope,&mut isolate);
            let context = v8::Context::new(scope, Default::default());
            context.set_slot(Rc::new(Hosts::default()));
            v8::Global::new(scope, context)
        };
        Ok(Self {
            context,
            isolate,
            revision: None,
            _guard: guard,
        })
    }
    fn run<T>(&mut self, f: impl FnOnce(&mut v8::PinScope) -> Option<Result<T>>) -> Result<T> {
        v8::scope!(let handles,&mut self.isolate);
        let ctx = v8::Local::new(handles, &self.context);
        let scope = &mut v8::ContextScope::new(handles, ctx);
        v8::tc_scope!(let tc,scope);
        let result = f(tc);
        if tc.has_terminated() {
            return Err(Error::Script("V8 execution terminated".into()));
        }
        if let Some(exc) = tc.exception() {
            return Err(Error::Script(exc.to_rust_string_lossy(tc)));
        }
        result.unwrap_or_else(|| Err(Error::Script("V8 operation failed".into())))
    }
}
pub fn check(src: &str) -> Result<()> {
    V8::new()?.run(|s| {
        let source = v8::String::new(s, src)?;
        v8::Script::compile(s, source, None)?;
        Some(Ok(()))
    })
}
impl ScriptEngine for V8 {
    fn revision_budget(&mut self, active: bool) -> Result<()> {
        if active {
            if self.revision.is_some() {
                return Err(Error::Busy);
            }
            let handle = self.isolate.thread_safe_handle();
            let (stop, rx) = std::sync::mpsc::channel();
            let timer = std::thread::Builder::new()
                .name("ruvue-v8-revision".into())
                .spawn(move || {
                    if matches!(
                        rx.recv_timeout(std::time::Duration::from_millis(200)),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                    ) {
                        handle.terminate_execution();
                        return true;
                    }
                    false
                })
                .map_err(|e| Error::Script(e.to_string()))?;
            self.revision = Some((stop, timer));
        } else if let Some((stop, timer)) = self.revision.take() {
            // Join before clearing termination so a late timer cannot hit the next action.
            drop(stop);
            if timer.join().map_err(|_| Error::Closed)? {
                self.isolate
                    .thread_safe_handle()
                    .cancel_terminate_execution();
                return Err(Error::Script("V8 revision budget exhausted".into()));
            }
        }
        Ok(())
    }
    fn interrupt(&self) -> Option<ruvue_runtime::Interrupt> {
        let handle = self.isolate.thread_safe_handle();
        Some(std::sync::Arc::new(move || {
            handle.terminate_execution();
        }))
    }
    fn eval(&mut self, src: &str) -> Result<Value> {
        self.run(|s| {
            let code = v8::String::new(s, src)?;
            let value = v8::Script::compile(s, code, None)?.run(s)?;
            Some(from_js(s, value))
        })
    }
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value> {
        self.run(|s| {
            let global = s.get_current_context().global(s);
            let k = v8::String::new(s, name)?;
            let Ok(fun) = v8::Local::<v8::Function>::try_from(global.get(s, k.into())?) else {
                return Some(Err(Error::Type(format!("Expected function {name}"))));
            };
            let values = args
                .iter()
                .map(|v| to_js(s, v))
                .collect::<Option<Vec<_>>>()?;
            let recv = v8::undefined(s);
            let result = fun.call(s, recv.into(), &values)?;
            Some(from_js(s, result))
        })
    }
    fn get(&mut self, name: &str) -> Result<Value> {
        self.run(|s| {
            let k = v8::String::new(s, name)?;
            let value = s.get_current_context().global(s).get(s, k.into())?;
            Some(from_js(s, value))
        })
    }
    fn set(&mut self, name: &str, v: Value) -> Result<()> {
        self.run(|s| {
            let key = v8::String::new(s, name)?;
            let value = to_js(s, &v)?;
            s.get_current_context()
                .global(s)
                .set(s, key.into(), value)?
                .then_some(Ok(()))
        })
    }
    fn register_canvas(&mut self, port: ruvue_runtime::app::CanvasPort) -> Result<()> {
        self.run(|s| {
            let ctx = s.get_current_context();
            ctx.set_slot(Rc::new(port));
            let draw = v8::Function::new(s, paint)?;
            let name = v8::String::new(s, "__rvPaint")?;
            if !ctx.global(s).set(s, name.into(), draw.into())? {
                return None;
            }
            let fun = v8::Function::new(s, pixels)?;
            let key = v8::String::new(s, "__rvPixels")?;
            ctx.global(s)
                .set(s, key.into(), fun.into())?
                .then_some(Ok(()))
        })
    }
    fn register(&mut self, name: &str, f: HostFunction) -> Result<()> {
        self.run(|s| {
            let ctx = s.get_current_context();
            let hosts = ctx.get_slot::<Hosts>()?;
            let id = v8::Integer::new_from_unsigned(s, hosts.borrow().len() as u32);
            let fun = v8::Function::builder(host).data(id.into()).build(s)?;
            let key = v8::String::new(s, name)?;
            hosts.borrow_mut().push(f);
            ctx.global(s)
                .set(s, key.into(), fun.into())?
                .then_some(Ok(()))
        })
    }
    fn jobs(&mut self) -> Result<()> {
        self.run(|s| {
            s.perform_microtask_checkpoint();
            Some(Ok(()))
        })
    }
}
