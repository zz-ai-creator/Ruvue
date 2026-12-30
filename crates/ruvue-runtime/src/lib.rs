//! Owned scalar ABI. Each engine instance belongs to its creating thread.
pub mod events;
pub use ruvue_web::range;
#[doc(hidden)]
pub use scoped_tls::scoped_thread_local;
// Generated adapters and the facade must use the runtime's serialization types.
#[doc(hidden)]
pub use {serde, serde_json};
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
}
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Script(String),
    Type(String),
    Unsupported(&'static str),
    Busy,
    Closed,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
pub type HostFunction = Box<dyn Fn(&[Value]) -> Result<Value>>;
pub mod app;
mod host;
pub use host::{HostSession, UiHost};
pub use ruvue_view as view;
pub mod graphics;
pub mod native_view;
pub mod tasks;
#[doc(hidden)]
pub mod teardown;
mod worker;
pub use worker::{
    Behavior, Inputs, InstanceId, Interrupt, ListenerDispatch, ListenerPort, MAX_BYTES, MAX_EVENTS,
    Policy, ScriptCancellation, Worker, WorkerProfile,
};
pub trait ScriptEngine {
    /// Share an engine's execution budget across all calls in one synchronous
    /// component action, including continuations after parent callbacks.
    fn set_action_start(&mut self, _start: Option<std::time::Instant>) {}
    /// A recoverable development transaction. Cancellation of a worker is permanent.
    fn revision_budget(&mut self, active: bool) -> Result<()> {
        self.set_action_start(active.then(std::time::Instant::now));
        Ok(())
    }
    fn interrupt(&self) -> Option<Interrupt> {
        None
    }
    fn eval(&mut self, source: &str) -> Result<Value>;
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value>;
    fn get(&mut self, name: &str) -> Result<Value>;
    fn set(&mut self, name: &str, value: Value) -> Result<()>;
    fn register(&mut self, name: &str, f: HostFunction) -> Result<()>;
    /// Worker-local binary channel. Never expose VM storage to the UI queue.
    #[doc(hidden)]
    fn register_canvas(&mut self, port: app::CanvasPort) -> Result<()>;
    fn jobs(&mut self) -> Result<()> {
        Ok(())
    }
}
pub trait Scalar: Sized {
    fn encode(&self) -> Value;
    fn decode(v: Value) -> Result<Self>;
}
impl Scalar for bool {
    fn encode(&self) -> Value {
        Value::Bool(*self)
    }
    fn decode(v: Value) -> Result<Self> {
        if let Value::Bool(x) = v {
            Ok(x)
        } else {
            Err(Error::Type("Expected boolean".into()))
        }
    }
}
impl Scalar for String {
    fn encode(&self) -> Value {
        Value::String(self.clone())
    }
    fn decode(v: Value) -> Result<Self> {
        if let Value::String(x) = v {
            Ok(x)
        } else {
            Err(Error::Type("Expected string".into()))
        }
    }
}
impl Scalar for i32 {
    fn encode(&self) -> Value {
        Value::Number(*self as f64)
    }
    fn decode(v: Value) -> Result<Self> {
        if let Value::Number(x) = v
            && x == (x as i32) as f64
        {
            Ok(x as i32)
        } else {
            Err(Error::Type("Expected exact int32".into()))
        }
    }
}
impl Scalar for f32 {
    fn encode(&self) -> Value {
        Value::Number(*self as f64)
    }
    fn decode(v: Value) -> Result<Self> {
        if let Value::Number(x) = v
            && (x as f32).is_finite()
        {
            Ok(x as f32)
        } else {
            Err(Error::Type("Expected finite float".into()))
        }
    }
}

pub mod images;
mod native;
pub mod surface;
pub use native::{Handle, NativeContext, NativeHub, NativePort, block_on};
mod session;
pub use session::{Kind, Mode, Patch, Session};
