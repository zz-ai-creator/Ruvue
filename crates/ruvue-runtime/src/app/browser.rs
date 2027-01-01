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
            data: String::new(),
        }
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
