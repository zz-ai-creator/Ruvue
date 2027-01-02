//! Native desktop objects. Handles never extend the native client's lifetime.
use super::windows::{Directory, Lifecycle};
use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct WindowId {
    run: u64,
    slot: u64,
}
impl WindowId {
    pub(super) fn root() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            run: NEXT
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                .expect("desktop identity exhausted"),
            slot: 0,
        }
    }
    pub(super) fn child(self, slot: u64) -> Self {
        Self {
            run: self.run,
            slot,
        }
    }
}
impl std::fmt::Display for WindowId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "w{}", self.slot)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum WindowMessage {
    Text(String),
    Bytes(Vec<u8>),
    Integer(i64),
    Flag(bool),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowError {
    NotReady,
    Destroyed,
    InvalidArgument,
    Unsupported,
    Unavailable,
    Capacity,
    Rejected,
    StaleRequest,
    Busy,
    Forbidden,
}
impl std::fmt::Display for WindowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "desktop: {self:?}")
    }
}
impl std::error::Error for WindowError {}
#[derive(Clone, Debug)]
pub struct BrowserWindowOptions {
    pub title: String,
    /// Logical client dimensions in DIP, not the decorated outer frame.
    pub width: u32,
    pub height: u32,
    pub parent: Option<WindowId>,
    pub modal: bool,
    /// Show on creation. Hidden non-modal windows still render a first frame.
    pub show: bool,
    pub data: String,
}
impl Default for BrowserWindowOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            width: 800,
            height: 600,
            parent: None,
            modal: false,
            show: true,
            data: String::new(),
        }
    }
}
/// Application lifecycle events. WillQuit is observational in this Lite profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppLifecycle {
    Ready,
    BeforeQuit,
    WindowAllClosed,
    WillQuit,
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowLifecycle {
    ReadyToShow,
    Close,
    Closed,
}
/// Opaque identity for removing a listener from its originating emitter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListenerId(pub(crate) u64);
/// Only synchronous BeforeQuit and Close notifications may be cancelled.
pub struct LifecycleEvent {
    pub(crate) cancelable: bool,
    pub(crate) prevented: bool,
}
impl LifecycleEvent {
    pub fn prevent_default(&mut self) {
        self.prevented |= self.cancelable;
    }
    pub fn default_prevented(&self) -> bool {
        self.prevented
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppEvent {
    Ready,
    Closed(WindowId),
    WindowAllClosed,
    QuitCancelled,
    Quit,
}
#[derive(Clone)]
pub struct App {
    pub(super) book: Weak<Mutex<Directory>>,
    pub(super) state: Arc<Mutex<Lifecycle>>,
}
#[derive(Clone)]
pub struct BrowserWindow {
    pub(super) book: Weak<Mutex<Directory>>,
    pub(super) id: WindowId,
}
