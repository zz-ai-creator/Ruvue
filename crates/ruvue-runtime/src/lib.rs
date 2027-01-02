//! Owned scalar ABI. Shared by native components and the UI worker.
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
pub mod app;
/// Window-local document references. Only explicitly reviewed Lite members are supported.
pub mod web {
    pub use crate::app::references::{
        CanvasRenderingContext2D, CssStyleDeclaration, Document, DomMatrix, DomPoint, DomRect,
        DomTokenList, Element, FontFace, FontFaceSet, ImageData, Path2D, ScrollAlignment,
        ScrollBehavior, ScrollIntoViewOptions, ScrollOptions, SelectionDirection, TextMetrics,
        UnsupportedSelector, WebError, Window,
    };
    pub use crate::events::{AbortController, AbortSignal, DomException};
    pub use ruvue_web::{TypeError, Url, UrlSearchParams};
}
/// Desktop presentation and necessary interaction.
pub mod electron {
    pub use crate::app::browser::*;
    pub use crate::app::{
        Display, Menu, MenuItem, Monitor, NativeTheme, Point, Rectangle, Screen, Tray, WindowEvent,
        WindowInfo, WindowSnapshot,
    };
}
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
    Policy, Worker, WorkerProfile,
};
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
pub mod resources;
pub mod surface;
pub use native::{Handle, NativeContext, NativeHub, NativePort, block_on};
mod session;
pub use session::{Kind, Mode, Patch};
