use crate::{Error, Result, ScriptEngine, Value};
use std::{cell::RefCell, rc::Rc};

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Int,
    Float,
    Bool,
    String,
}
impl Kind {
    pub(crate) fn validate(self, value: &Value) -> Result<()> {
        match (self, value) {
            (Self::Int, Value::Number(x)) if *x == (*x as i32) as f64 => Ok(()),
            (Self::Float, Value::Number(x)) if (*x as f32).is_finite() => Ok(()),
            (Self::Bool, Value::Bool(_)) | (Self::String, Value::String(_)) => Ok(()),
            _ => Err(Error::Type(format!(
                "Expected {}",
                match self {
                    Self::Int => "exact int32",
                    Self::Float => "finite float",
                    Self::String => "string",
                    Self::Bool => "boolean",
                }
            ))),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    #[default]
    Idle,
    Incremental,
    Batch,
}
#[derive(Debug, Default, PartialEq)]
pub struct Patch {
    pub mode: Mode,
    pub entries: Vec<(usize, Value)>,
    pub packets: usize,
}

fn index(value: &Value) -> Result<usize> {
    if let Value::Number(n) = value
        && *n == (*n as u32) as f64
    {
        Ok(*n as usize)
    } else {
        Err(Error::Type("Invalid model index".into()))
    }
}
impl Patch {
    fn receive(&mut self, types: &[Kind], args: &[Value]) -> Result<Value> {
        let Some((header, body)) = args.split_first() else {
            return Err(Error::Type("Empty packet".into()));
        };
        let invalid = || Error::Type("Malformed model packet".into());
        if body.is_empty() || body.len() > 128 {
            return Err(invalid());
        }
        let mut push = |i: usize, v: &Value| -> Result<()> {
            types.get(i).ok_or_else(invalid)?.validate(v)?;
            self.entries.push((i, v.clone()));
            Ok(())
        };
        if *header == Value::Number(-1.0) {
            let (pairs, tail) = body.as_chunks::<2>();
            if !tail.is_empty() {
                return Err(invalid());
            }
            self.mode = Mode::Incremental;
            for pair in pairs {
                push(index(&pair[0])?, &pair[1])?
            }
        } else {
            self.mode = Mode::Batch;
            let start = index(header)?;
            if start > types.len() || body.len() > types.len() - start {
                return Err(invalid());
            }
            for (j, v) in body.iter().enumerate() {
                if !matches!(v, Value::Undefined) {
                    push(start + j, v)?
                }
            }
        }
        self.packets += 1;
        Ok(Value::Undefined)
    }
}

/// The host owns state between turns. A failed turn closes the session before
/// any staged write becomes visible, including failures in later packets.
pub struct Session {
    engine: Option<Box<dyn ScriptEngine>>,
    _vm: crate::teardown::Vm,
    pending: Rc<RefCell<Patch>>,
    types: std::rc::Rc<[Kind]>,
    read: Rc<dyn Fn(usize) -> Result<Value>>,
    frame: Option<String>,
    hot: Option<String>,
    page: Vec<Value>,
}
pub(crate) fn install_listener_controls(engine: &mut dyn ScriptEngine) -> Result<()> {
    engine.register(
        "__rvFormControl",
        Box::new(|args| {
            let e = crate::events::dom::FormDataEvent::current()?;
            let form = e.form_data();
            match args {
                [Value::String(op), Value::String(key), Value::String(value)] if op == "append" => {
                    form.append(key, value)
                }
                [Value::String(op), Value::String(key), Value::String(value)] if op == "set" => {
                    form.set(key, value)
                }
                [Value::String(op), Value::String(key)] if op == "delete" => form.delete(key),
                _ => return Err(Error::Type("Unknown form operation".into())),
            }
            Ok(Value::String(form.event_json()))
        }),
    )?;
    engine.register(
        "__rvClipboardControl",
        Box::new(|args| {
            let e = crate::events::dom::ClipboardEvent::current()?;
            Ok(match args {
                [] => Value::Bool(e.get_data("text/plain").is_some()),
                [Value::String(name)] => Value::String(e.get_data(name).unwrap_or_default().into()),
                [Value::String(name), Value::String(value)]
                    if name.eq_ignore_ascii_case("text/plain")
                        || name.eq_ignore_ascii_case("text") =>
                {
                    Value::Bool(e.set_text(value))
                }
                _ => return Err(Error::Type("Expected plain text clipboard data".into())),
            })
        }),
    )?;
    engine.register(
        "__rvDragControl",
        Box::new(|args| {
            let e = crate::events::dom::DragEvent::current()?;
            let [Value::String(method), rest @ ..] = args else {
                return Err(Error::Type("Expected drag method".into()));
            };
            Ok(match (method.as_str(), rest) {
                ("types", []) => Value::String(serde_json::to_string(&e.types()).expect("strings")),
                ("getData", [Value::String(name)]) => Value::String(e.get_data(name)),
                ("setData", [Value::String(name), Value::String(data)]) => {
                    Value::Bool(e.set_data(name, data))
                }
                ("clearData", []) => Value::Bool(e.clear_data(None)),
                ("clearData", [Value::String(name)]) => Value::Bool(e.clear_data(Some(name))),
                ("dropEffect", []) => Value::String(e.drop_effect().into()),
                ("dropEffect", [Value::String(name)]) => Value::Bool(e.set_drop_effect(name)),
                ("effectAllowed", []) => Value::String(e.effect_allowed().into()),
                ("effectAllowed", [Value::String(name)]) => Value::Bool(e.set_effect_allowed(name)),
                _ => return Err(Error::Type("Unknown drag operation".into())),
            })
        }),
    )?;
    engine.register(
        "__rvEventControl",
        Box::new(|args| {
            let event = crate::events::dom::Event::current()?;
            let [Value::String(method)] = args else {
                return Err(Error::Type("Expected DOM control".into()));
            };
            match method.as_str() {
                "identity" => return Ok(Value::String(event.identity().to_string())),
                "preventDefault" => event.prevent_default(),
                "stopPropagation" => event.stop_propagation(),
                "stopImmediatePropagation" => event.stop_immediate_propagation(),
                _ => return Err(Error::Type("Unknown DOM control".into())),
            }
            Ok(Value::Bool(event.default_prevented()))
        }),
    )?;
    Ok(())
}
impl Session {
    pub fn mount(
        mut engine: Box<dyn ScriptEngine>,
        source: &str,
        types: &[Kind],
        read: impl Fn(usize) -> Result<Value> + 'static,
    ) -> Result<(Self, Patch)> {
        let pending = Rc::new(RefCell::new(Patch::default()));
        let out = pending.clone();
        let read = Rc::new(read);
        let lazy = read.clone();
        let types: Rc<[Kind]> = types.into();
        let load = types.clone();
        let send = types.clone();
        engine.register(
            "__rvLoad",
            Box::new(move |args| {
                let [key] = args else {
                    return Err(Error::Type("Expected model index".into()));
                };
                let i = index(key)?;
                let ty = load.get(i).ok_or(Error::Closed)?;
                let v = lazy(i)?;
                ty.validate(&v)?;
                Ok(v)
            }),
        )?;
        engine.register(
            "__rvSend",
            Box::new(move |args| {
                out.try_borrow_mut()
                    .map_err(|_| Error::Busy)?
                    .receive(&send, args)
            }),
        )?;
        install_listener_controls(engine.as_mut())?;
        engine.eval(include_str!("reactive.js"))?;
        engine.call("__rvInit", &[Value::Number(types.len() as f64)])?;
        engine.eval(source)?;
        let mut session = Self {
            engine: Some(engine),
            _vm: crate::teardown::Vm::new(),
            pending,
            types,
            read,
            frame: None,
            hot: None,
            page: Vec::new(),
        };
        session.engine.as_mut().unwrap().jobs()?;
        let initial = session.finish("")?;
        Ok((session, initial))
    }
    pub(crate) fn begin_profile(&mut self) -> Result<()> {
        self.engine
            .as_mut()
            .ok_or(Error::Closed)?
            .call("__rvBeginProfile", &[])?;
        Ok(())
    }
    pub(crate) fn end_profile(&mut self) -> Result<(usize, usize)> {
        let Value::String(counts) = self
            .engine
            .as_mut()
            .ok_or(Error::Closed)?
            .call("__rvEndProfile", &[])?
        else {
            return Err(Error::Type("Invalid binding counters".into()));
        };
        let (a, b) = counts
            .split_once(',')
            .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            .ok_or_else(|| Error::Type("Invalid binding counters".into()))?;
        Ok((a, b))
    }
    fn finish(&mut self, name: &str) -> Result<Patch> {
        let engine = self.engine.as_mut().ok_or(Error::Closed)?;
        let reads = index(&engine.call("__rvFlush", &[])?)?;
        // Only predict the next invocation of the same handler. Explicit reads
        // (not writes or repeated getters) decide whether to keep priming.
        if !name.is_empty() && reads >= 16 && reads * 2 >= self.types.len() {
            if self.hot.as_deref() != Some(name) {
                self.hot = Some(name.to_owned());
            }
        } else {
            self.hot = None;
        }
        Ok(self.pending.take())
    }
    pub fn dispatch(&mut self, name: &str, args: &[Value]) -> Result<Patch> {
        self.enqueue(name, args)?;
        self.flush_frame()
    }

    /// Run the handler and its jobs now. Defer model publication to flush_frame.
    pub fn enqueue(&mut self, name: &str, args: &[Value]) -> Result<()> {
        let result = self.turn(name, args);
        if result.is_err() {
            self.close()
        }
        result
    }

    pub fn flush_frame(&mut self) -> Result<Patch> {
        if self.engine.is_none() {
            return Err(Error::Closed);
        }
        let Some(name) = self.frame.take() else {
            return Ok(Patch::default());
        };
        let result = self.finish(&name);
        if result.is_err() {
            self.close()
        }
        result
    }

    fn turn(&mut self, name: &str, args: &[Value]) -> Result<()> {
        let engine = self.engine.as_mut().ok_or(Error::Closed)?;
        if self.frame.is_some() {
            engine.call("__rvNext", &[])?;
        } else {
            self.frame = Some(name.to_owned());
        }
        if self.hot.take().as_deref() == Some(name) {
            for (page, types) in self.types.chunks(128).enumerate() {
                self.page.clear();
                self.page.push(Value::Number(page as f64));
                for (j, ty) in types.iter().enumerate() {
                    // Never speculatively copy variable-size data.
                    if matches!(ty, Kind::String) {
                        self.page.push(Value::Undefined);
                    } else {
                        let v = (self.read)(page * 128 + j)?;
                        ty.validate(&v)?;
                        self.page.push(v);
                    }
                }
                engine.call("__rvPrime", &self.page)?;
            }
        }
        if name == "__rvClockTick" {
            for id in args {
                engine.call(name, std::slice::from_ref(id))?;
                engine.jobs()?;
            }
            return Ok(());
        }
        engine.call(name, args)?;
        engine.jobs()
    }
    fn dispose(&mut self) -> Result<()> {
        self.frame = None;
        let result = self
            .engine
            .take()
            .map(|mut engine| engine.call("__rvDisposeSession", &[]))
            .transpose();
        self.pending.take();
        result.map(|_| ())
    }
    pub fn close(&mut self) {
        if let Err(error) = self.dispose() {
            crate::teardown::failure(format!("Session cleanup: {error}"));
        }
    }
}

// The legacy entry point is the script adapter to the shared scheduler.
impl crate::Worker {
    pub fn spawn(
        factory: impl FnOnce() -> Result<Box<dyn ScriptEngine>> + Send + 'static,
        source: impl Into<std::sync::Arc<str>>,
        types: &[Kind],
        initial: Vec<Value>,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        Self::spawn_with_arrays(factory, source, types, initial, wake, vec![])
    }
    /// Generated hosts opt in only for JSON array slots they own.
    #[doc(hidden)]
    pub fn spawn_with_arrays(
        factory: impl FnOnce() -> Result<Box<dyn ScriptEngine>> + Send + 'static,
        source: impl Into<std::sync::Arc<str>>,
        types: &[Kind],
        initial: Vec<Value>,
        wake: impl Fn() + Send + 'static,
        arrays: Vec<usize>,
    ) -> Result<Self> {
        let source = source.into();
        let kinds = types.to_vec();
        Self::mount_arrays(
            move |inputs| {
                let engine = factory()?;
                if let Some(f) = engine.interrupt() {
                    inputs.on_interrupt(f);
                }
                if inputs.instance().is_closed() {
                    return Err(Error::Closed);
                }
                Session::mount(engine, &source, &kinds, move |i| inputs.get(i))
            },
            types,
            initial,
            wake,
            arrays,
        )
    }
}
impl crate::Behavior for Session {
    fn action(&mut self, name: &str, args: &[Value]) -> Result<()> {
        if name == "__rvEdited" {
            return Ok(());
        }
        self.enqueue(name, args)
    }
    fn settle(&mut self) -> Result<Patch> {
        self.flush_frame()
    }
    fn close_component(&mut self) -> Result<()> {
        self.dispose()
    }
    fn begin_profile(&mut self) -> Result<()> {
        Session::begin_profile(self)
    }
    fn end_profile(&mut self) -> Result<(usize, usize)> {
        Session::end_profile(self)
    }
}
