//! Desktop routing. A lease belongs to one native client and never travels to a script.
use super::*;
use std::sync::Weak;

const LIMIT: usize = 128;
use super::browser::{
    App, AppEvent, BrowserWindow, BrowserWindowOptions, WindowError, WindowId, WindowMessage,
};
type Outcome<T> = Result<T, WindowError>;
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub id: WindowId,
    pub opener: Option<WindowId>,
    pub owned: bool,
    pub modal: bool,
    pub data: String,
    pub desktop_events: bool,
    pub pending_close: Option<u64>,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Monitor {
    pub id: u64,
    pub work_area_supported: bool,
    pub work_area: Option<[i32; 4]>,
    pub name: Option<String>,
    pub position: [i32; 2],
    pub size: [u32; 2],
    pub scale: f64,
    pub primary: bool,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowSnapshot {
    pub index: usize,
    pub owner: Option<usize>,
    pub modal: bool,
    pub blocked: bool,
    pub focused: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub visible: Option<bool>,
    pub minimized: Option<bool>,
    pub title: Option<String>,
    pub resizable: Option<bool>,
    pub topmost: Option<bool>,
    pub dark: Option<bool>,
    pub position: Option<[i32; 2]>,
    pub outer_size: [u32; 2],
    pub client_position: Option<[i32; 2]>,
    pub cursor: Option<[i32; 2]>,
    pub size: [u32; 2],
    pub scale: f64,
    pub current_monitor: Option<usize>,
    pub monitors: Vec<Monitor>,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WindowEvent {
    Ready,
    Opened,
    Changed,
    Show,
    Hide,
    Focus,
    Blur,
    Minimize,
    Restore,
    Maximize,
    Unmaximize,
    EnterFullScreen,
    LeaveFullScreen,
    Resize,
    Move,
    NativeThemeUpdated {
        dark: bool,
    },
    MenuClosed {
        tray: Option<u32>,
        selection: Option<u32>,
    },
    MenuFailed {
        tray: Option<u32>,
    },
    TrayClick {
        id: u32,
    },
    TrayReady {
        id: u32,
    },
    TrayFailed {
        id: u32,
    },
    TrayRemoved {
        id: u32,
    },
    DisplayAdded {
        id: u64,
    },
    DisplayRemoved {
        id: u64,
    },
    DisplayMetricsChanged {
        id: u64,
    },
    Snapshot,
    CloseRequested {
        request: u64,
    },
    ChildReady {
        id: WindowId,
    },
    ChildClosed {
        id: WindowId,
    },
    OpenFailed {
        id: WindowId,
    },
    Message {
        from: WindowId,
        body: WindowMessage,
    },
}
#[doc(hidden)]
pub enum DesktopCommand {
    Open(BrowserWindowOptions, WindowLease),
    Query,
    RequestClose,
    Resolve(u64, bool),
    Notify,
    Shell(ShellCommand),
}
type SendWindow = Arc<dyn Fn(DesktopCommand) -> bool + Send + Sync>;
#[doc(hidden)]
#[derive(Clone, Copy, Default)]
pub struct DesktopCapabilities {
    pub popup: bool,
    pub tray: bool,
    pub frame: bool,
    pub cursor: bool,
    pub hidden_frame: bool,
    pub properties: bool,
    pub icon: bool,
    pub taskbar: bool,
    pub topmost: bool,
}
#[cfg(test)]
fn test_driver() -> Option<DesktopCapabilities> {
    Some(DesktopCapabilities {
        popup: true,
        tray: true,
        frame: true,
        cursor: true,
        hidden_frame: true,
        properties: true,
        icon: true,
        taskbar: true,
        topmost: true,
    })
}
struct Entry {
    listeners: Listeners<WindowLifecycle>,
    dispatching_close: bool,
    frame_limits: [Option<[u32; 2]>; 2],
    sending_limits: bool,
    driver: Option<DesktopCapabilities>,
    host: Weak<Mutex<State>>,
    resolving: bool,
    guard: bool,
    tray: Option<(u32, bool)>,
    popup: bool,
    info: WindowInfo,
    sender: Option<SendWindow>,
    snapshot: Option<WindowSnapshot>,
    events: VecDeque<WindowEvent>,
    // Native Snapshot replies arrive in query order. Internal confirmations
    // must never consume a snapshot requested by application code.
    queries: VecDeque<(u64, Option<bool>)>,
    query_serial: u64,
}
impl Entry {
    fn duplicate_close(&mut self, serial: u64) -> bool {
        // Ruvis issues a new serial only after retiring the last request.
        // Delivery may re-enter before resolve_close returns from the send.
        if let Some(old) = self.info.pending_close {
            if serial <= old {
                return true;
            }
            self.events
                .retain(|ev| !matches!(ev,WindowEvent::CloseRequested{request} if *request==old));
            self.resolving = false;
            self.info.pending_close = None;
        }
        false
    }
    fn new(
        id: WindowId,
        opener: Option<WindowId>,
        opts: &BrowserWindowOptions,
        driver: Option<DesktopCapabilities>,
    ) -> Self {
        Self {
            driver,
            frame_limits: [None; 2],
            sending_limits: false,
            listeners: Default::default(),
            dispatching_close: false,
            host: Weak::new(),
            resolving: false,
            guard: false,
            tray: None,
            popup: false,
            info: WindowInfo {
                id,
                opener,
                owned: opts.parent.is_some(),
                modal: opts.modal,
                data: opts.data.clone(),
                desktop_events: driver.is_some(),
                pending_close: None,
            },
            sender: None,
            snapshot: None,
            events: VecDeque::new(),
            queries: VecDeque::new(),
            query_serial: 0,
        }
    }
    // A queued popup needs one reply. An icon needs a removal slot for its
    // lifetime, plus a creation response until Explorer confirms registration.
    fn reserved(&self) -> usize {
        usize::from(self.popup)
            + match self.tray {
                None => 0,
                Some((_, false)) => 2,
                Some((_, true)) => 1,
            }
    }
    fn accepts(&self, slots: usize) -> bool {
        self.events.len() + self.reserved() + slots < LIMIT
    }
    fn notify(&mut self, event: WindowEvent) -> Option<SendWindow> {
        if event == WindowEvent::Changed && self.events.back() == Some(&event) {
            return None;
        }
        let protected = |e: &WindowEvent| {
            matches!(
                e,
                WindowEvent::Message { .. }
                    | WindowEvent::CloseRequested { .. }
                    | WindowEvent::MenuClosed { tray: None, .. }
                    | WindowEvent::MenuFailed { tray: None }
                    | WindowEvent::TrayReady { .. }
                    | WindowEvent::TrayFailed { .. }
                    | WindowEvent::TrayRemoved { .. }
            )
        };
        let close_slot = usize::from(
            protected(&event)
                && !matches!(event, WindowEvent::CloseRequested { .. })
                && !self
                    .events
                    .iter()
                    .any(|ev| matches!(ev, WindowEvent::CloseRequested { .. })),
        );
        while self.events.len() + self.reserved() + close_slot >= LIMIT {
            let at = self.events.iter().position(|e| !protected(e))?;
            self.events.remove(at);
        }
        self.events.push_back(event);
        self.sender.clone()
    }
}
#[derive(Default)]
pub(super) struct Directory {
    listeners: Listeners<AppLifecycle>,
    before_quit: bool,
    services: std::collections::HashMap<std::any::TypeId, Arc<dyn std::any::Any + Send + Sync>>,
    waiting: Vec<Box<dyn FnOnce() + Send>>,
    lifecycle: Arc<Mutex<Lifecycle>>,
    quitting: Option<WindowId>,
    quit_epoch: u64,
    serial: u64,
    entries: BTreeMap<WindowId, Entry>,
}
#[derive(Clone)]
pub(super) struct DesktopPort {
    id: WindowId,
    book: Weak<Mutex<Directory>>,
}
/// UI-owned registration. Dropping it invalidates every clone of the window port.
#[doc(hidden)]
pub struct WindowLease {
    id: WindowId,
    book: Arc<Mutex<Directory>>,
}
fn wake(sender: Option<SendWindow>) {
    if let Some(send) = sender {
        send(DesktopCommand::Notify);
    }
}
impl WindowLease {
    pub fn root(events: Option<DesktopCapabilities>) -> Self {
        let this = Self {
            id: WindowId::root(),
            book: Default::default(),
        };
        let opts = BrowserWindowOptions::default();
        this.book
            .lock()
            .unwrap()
            .entries
            .insert(this.id, Entry::new(this.id, None, &opts, events));
        this
    }
    pub fn bind(&self, host: &Host) {
        self.book
            .lock()
            .unwrap()
            .entries
            .get_mut(&self.id)
            .unwrap()
            .host = Arc::downgrade(&host.0);
        host.0.lock().unwrap().desktop = Some(DesktopPort {
            id: self.id,
            book: Arc::downgrade(&self.book),
        });
    }
    pub fn ready(&self, send: impl Fn(DesktopCommand) -> bool + Send + Sync + 'static) {
        let mut book = self.book.lock().unwrap();
        let entry = book.entries.get_mut(&self.id).unwrap();
        if entry.sender.is_some() {
            return;
        }
        entry.sender = Some(Arc::new(send));
        entry.notify(WindowEvent::Ready);
        let opener = entry.info.opener;
        let target = opener
            .and_then(|i| book.entries.get_mut(&i))
            .and_then(|e| e.notify(WindowEvent::ChildReady { id: self.id }));
        let mut state = book.lifecycle.lock().unwrap();
        let first = !state.ready;
        if first {
            state.ready = true;
            state.notify(AppEvent::Ready)
        }
        drop(state);
        let app_ready = first.then(|| book.listeners.take(AppLifecycle::Ready));
        let waiting = std::mem::take(&mut book.waiting);
        drop(book);
        if let Some(batch) = app_ready {
            batch.emit(false);
        }
        for callback in waiting {
            callback()
        }
        let window_ready = self
            .book
            .lock()
            .unwrap()
            .entries
            .get_mut(&self.id)
            .map(|entry| entry.listeners.take(WindowLifecycle::ReadyToShow));
        if let Some(batch) = window_ready {
            batch.emit(false);
        }
        wake(target);
    }
}
impl Drop for WindowLease {
    fn drop(&mut self) {
        let mut book = self.book.lock().unwrap();
        let Some(mut old) = book.entries.remove(&self.id) else {
            return;
        };
        let id = self.id;
        let presented = old.sender.is_some();
        let target = old
            .info
            .opener
            .and_then(|i| book.entries.get_mut(&i))
            .and_then(|parent| {
                parent.notify(if presented {
                    WindowEvent::ChildClosed { id }
                } else {
                    WindowEvent::OpenFailed { id }
                })
            });
        let advance = book.quitting == Some(id);
        let closed = presented.then(|| old.listeners.take(WindowLifecycle::Closed));
        let terminal = book.entries.is_empty();
        let all = terminal && book.quitting.is_none();
        let mut state = book.lifecycle.lock().unwrap();
        if presented {
            state.notify(AppEvent::Closed(id))
        }
        if book.entries.is_empty() {
            state.closed = true;
            if book.quitting.is_none() {
                state.notify(AppEvent::WindowAllClosed)
            }
            state.notify(AppEvent::Quit);
        }
        drop(state);
        // Last-window cleanup must not run application destructors under either lock.
        let retired = book.entries.is_empty().then(|| {
            (
                std::mem::take(&mut book.services),
                std::mem::take(&mut book.waiting),
            )
        });
        drop(book);
        if let Some(batch) = closed {
            batch.emit(false);
        }
        if terminal {
            let emit = |event| {
                let batch = self.book.lock().unwrap().listeners.take(event);
                batch.emit(false);
            };
            if all {
                emit(AppLifecycle::WindowAllClosed);
            }
            emit(AppLifecycle::WillQuit);
            emit(AppLifecycle::Quit);
            let listeners = std::mem::take(&mut self.book.lock().unwrap().listeners);
            drop(listeners);
        }
        drop(retired);
        wake(target);
        if advance {
            let _ = next_close(&self.book, Some(id));
        }
    }
}
impl Host {
    fn desktop_call<T>(&self, f: impl FnOnce(&mut Entry) -> T) -> Option<T> {
        let port = self.0.lock().unwrap().desktop.clone()?;
        let book = port.book.upgrade()?;
        let mut book = book.lock().unwrap();
        Some(f(book.entries.get_mut(&port.id)?))
    }
    pub fn browser_window(&self) -> Outcome<BrowserWindow> {
        let p = self
            .0
            .lock()
            .unwrap()
            .desktop
            .clone()
            .ok_or(WindowError::NotReady)?;
        Ok(BrowserWindow {
            id: p.id,
            book: p.book,
        })
    }
    pub(super) fn web_environment(&self) -> Option<WebEnvironment> {
        self.desktop_call(|e| {
            let w = e.snapshot.as_ref()?;
            let hidden = match (w.visible, w.minimized) {
                (Some(false), _) | (_, Some(true)) => Some(true),
                (Some(true), Some(false)) => Some(false),
                _ => None,
            };
            Some(WebEnvironment {
                focused: w.focused,
                hidden,
                scale: w.scale,
            })
        })
        .flatten()
    }
    fn query_snapshot(&self, fullscreen: Option<bool>) -> bool {
        let Some(Some((send, serial))) = self.desktop_call(|e| {
            if !e.info.desktop_events || e.queries.len() >= LIMIT {
                return None;
            }
            let send = e.sender.clone()?;
            e.query_serial = e.query_serial.checked_add(1)?;
            e.queries.push_back((e.query_serial, fullscreen));
            Some((send, e.query_serial))
        }) else {
            return false;
        };
        // The sender may deliver a synchronous snapshot. Never hold the
        // window book while invoking the application transport.
        if send(DesktopCommand::Query) {
            return true;
        }
        self.desktop_call(|e| e.queries.retain(|(id, _)| *id != serial));
        false
    }
    pub(super) fn confirm_fullscreen(&self, sent: bool, on: bool) {
        if !sent {
            if on {
                self.signal_window(Some(crate::events::Kind::Fullscreenerror));
            }
            return;
        }
        // A command receipt alone cannot establish a change. Changed also
        // covers system-initiated exits. Query detects a refused entry.
        self.query_snapshot(Some(on));
    }
    #[doc(hidden)]
    pub fn bind_fullscreen_root(&self, instance: u64) {
        self.0.lock().unwrap().fullscreen_root = Some(instance);
    }
    pub(super) fn fullscreen_instance(&self) -> Option<u64> {
        if self.desktop_call(|e| e.snapshot.as_ref().is_some_and(|s| s.fullscreen))? {
            self.0.lock().unwrap().fullscreen_root
        } else {
            None
        }
    }
    #[doc(hidden)]
    pub fn take_fullscreen_events(&self) -> Vec<crate::events::Kind> {
        self.0.lock().unwrap().fullscreen_events.drain(..).collect()
    }
    #[doc(hidden)]
    pub fn close_requested(&self, serial: u64) -> bool {
        self.desktop_call(|e| {
            if !e.guard || e.sender.is_none() {
                return false;
            }
            if e.duplicate_close(serial) {
                return true;
            }
            let request = serial;
            e.info.pending_close = Some(request);
            e.notify(WindowEvent::CloseRequested { request });
            true
        })
        .unwrap_or(false)
    }
    #[doc(hidden)]
    pub fn observe_window(&self, snapshot: WindowSnapshot, event: WindowEvent) {
        let before = self.web_environment();
        let Some((changed, refused)) = self.desktop_call(|e| {
            let confirmation = if event == WindowEvent::Snapshot {
                e.queries.pop_front().and_then(|(_, requested)| requested)
            } else {
                None
            };
            let changed = e
                .snapshot
                .as_ref()
                .is_some_and(|s| s.fullscreen != snapshot.fullscreen);
            let refused = confirmation == Some(true) && !snapshot.fullscreen;
            // An initial or missing observation is not a transition.
            if let Some(old) = e.snapshot.take() {
                use WindowEvent::*;
                if let (Some(previous), Some(dark)) = (old.dark, snapshot.dark)
                    && previous != dark
                {
                    e.notify(NativeThemeUpdated { dark });
                }
                for (from, to, on, off) in [
                    (old.visible, snapshot.visible, Show, Hide),
                    (Some(old.focused), Some(snapshot.focused), Focus, Blur),
                    (old.minimized, snapshot.minimized, Minimize, Restore),
                    (
                        Some(old.maximized),
                        Some(snapshot.maximized),
                        Maximize,
                        Unmaximize,
                    ),
                    (
                        Some(old.fullscreen),
                        Some(snapshot.fullscreen),
                        EnterFullScreen,
                        LeaveFullScreen,
                    ),
                ] {
                    if let (Some(a), Some(b)) = (from, to)
                        && a != b
                    {
                        e.notify(if b { on } else { off });
                    }
                }
                screen::transitions(&old.monitors, &snapshot.monitors, |ev| {
                    e.notify(ev);
                });
                if old.size != snapshot.size
                    || old.outer_size != snapshot.outer_size
                    || old.scale != snapshot.scale
                {
                    e.notify(Resize);
                }
                if matches!((old.position,snapshot.position),(Some(a),Some(b)) if a != b) {
                    e.notify(Move);
                }
            }
            e.snapshot = Some(snapshot);
            if confirmation.is_none() {
                e.notify(event);
            } else if changed {
                e.notify(WindowEvent::Changed);
            }
            (changed, refused)
        }) else {
            return;
        };
        if changed {
            self.signal_window(Some(crate::events::Kind::Fullscreenchange));
        } else if before != self.web_environment() {
            self.signal_window(None);
        }
        if refused {
            self.signal_window(Some(crate::events::Kind::Fullscreenerror));
        }
    }
    fn signal_window(&self, event: Option<crate::events::Kind>) {
        let mut state = self.0.lock().unwrap();
        if let Some(kind) = event {
            if state.fullscreen_events.len() == LIMIT {
                state.fullscreen_events.pop_front();
            }
            state.fullscreen_events.push_back(kind);
        }
        let wake_needed = state.web_ready == 0;
        state.web_ready |= super::WebChanges::WINDOW;
        if wake_needed {
            let wake = state.wake.clone();
            drop(state);
            if let Some(wake) = wake {
                wake()
            }
        }
    }
}

mod lifecycle;
use super::browser::{AppLifecycle, WindowLifecycle};
use lifecycle::Listeners;
mod registry;
mod shell;
pub use shell::{Menu, MenuItem, NativeTheme, ShellCommand, Tray};
mod screen;
pub(super) use registry::Lifecycle;
use registry::next_close;
pub use screen::{Display, Point, Rectangle, Screen};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_follows_observations_and_keeps_user_queries_separate() {
        use crate::events::Kind::{Fullscreenchange, Fullscreenerror};
        let (h, _lease, _) = family(0);
        h.bind_fullscreen_root(42);
        h.connect(|_| true);
        let mut s = WindowSnapshot {
            index: 0,
            owner: None,
            modal: false,
            blocked: false,
            focused: true,
            maximized: false,
            fullscreen: false,
            visible: Some(true),
            minimized: None,
            title: None,
            resizable: None,
            topmost: None,
            dark: None,
            position: None,
            outer_size: [660, 520],
            client_position: None,
            cursor: None,
            size: [640, 480],
            scale: 1.,
            current_monitor: None,
            monitors: vec![],
        };
        h.observe_window(s.clone(), WindowEvent::Opened);
        h.browser_window().unwrap().take_events().unwrap();
        s.size = [800, 600];
        s.scale = 1.25;
        h.observe_window(s.clone(), WindowEvent::Changed);
        assert_eq!(
            h.browser_window().unwrap().get_content_size().unwrap(),
            [640., 480.]
        );
        assert!(h.browser_window().unwrap().query_snapshot().is_ok());
        assert!(h.browser_window().unwrap().set_full_screen(true).is_ok());
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert_eq!(
            h.browser_window().unwrap().take_events().unwrap(),
            [
                WindowEvent::Resize,
                WindowEvent::Changed,
                WindowEvent::Snapshot
            ]
        );
        assert!(h.take_fullscreen_events().is_empty());
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert_eq!(h.take_fullscreen_events(), [Fullscreenerror]);
        assert!(
            h.browser_window()
                .unwrap()
                .take_events()
                .unwrap()
                .is_empty()
        );
        assert!(h.document().fullscreen_element().is_none());
        assert!(h.browser_window().unwrap().set_full_screen(true).is_ok());
        s.fullscreen = true;
        h.observe_window(s.clone(), WindowEvent::Changed);
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert!(h.browser_window().unwrap().set_full_screen(true).is_ok());
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert_eq!(h.fullscreen_instance(), Some(42));
        assert!(h.document().fullscreen_element().is_some());
        assert_eq!(h.take_fullscreen_events(), [Fullscreenchange]);
        s.fullscreen = false;
        h.observe_window(s, WindowEvent::Changed);
        assert!(h.document().fullscreen_element().is_none());
        assert_eq!(h.take_fullscreen_events(), [Fullscreenchange]);
        let win = h.browser_window().unwrap();
        let events = win.take_events().unwrap();
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, WindowEvent::EnterFullScreen))
                .count(),
            1
        );
        assert!(events.contains(&WindowEvent::LeaveFullScreen));
        assert_eq!(win.is_full_screen(), Ok(false));
        assert_eq!(win.is_minimized(), Err(WindowError::Unavailable));
        let mut observed = win.snapshot().unwrap();
        observed.visible = Some(false);
        observed.focused = false;
        observed.maximized = true;
        observed.minimized = Some(false);
        h.observe_window(observed.clone(), WindowEvent::Changed);
        h.observe_window(observed.clone(), WindowEvent::Changed);
        assert_eq!(
            win.take_events().unwrap(),
            [
                WindowEvent::Hide,
                WindowEvent::Blur,
                WindowEvent::Maximize,
                WindowEvent::Changed
            ]
        );
        assert_eq!(win.is_visible(), Ok(false));
        assert_eq!(win.is_focused(), Ok(false));
        assert_eq!(win.is_maximized(), Ok(true));
        observed.minimized = Some(true);
        h.observe_window(observed, WindowEvent::Changed);
        assert_eq!(win.is_minimized(), Ok(true));
        assert_eq!(
            win.take_events().unwrap(),
            [WindowEvent::Minimize, WindowEvent::Changed]
        );
        let mut observed = win.snapshot().unwrap();
        observed.visible = Some(true);
        observed.focused = true;
        observed.minimized = Some(false);
        observed.maximized = false;
        observed.position = Some([-80, 20]);
        h.observe_window(observed.clone(), WindowEvent::Changed);
        assert_eq!(
            win.take_events().unwrap(),
            [
                WindowEvent::Show,
                WindowEvent::Focus,
                WindowEvent::Restore,
                WindowEvent::Unmaximize,
                WindowEvent::Changed
            ]
        );
        observed.position = Some([-120, 20]);
        h.observe_window(observed, WindowEvent::Changed);
        assert_eq!(
            win.take_events().unwrap(),
            [WindowEvent::Move, WindowEvent::Changed]
        );
        let offline = Host::default();
        assert!(!offline.submit_window(WindowCommand::Fullscreen(true)));
        assert!(!offline.submit_window(WindowCommand::Fullscreen(false)));
        assert_eq!(offline.take_fullscreen_events(), [Fullscreenerror]);
        assert!(offline.take_fullscreen_events().is_empty());
    }

    fn options() -> BrowserWindowOptions {
        BrowserWindowOptions {
            show: true,
            title: "test".into(),
            width: 200,
            height: 100,
            parent: None,
            modal: false,
            data: "你好".into(),
        }
    }
    fn family(n: usize) -> (Host, WindowLease, Vec<(Host, WindowLease)>) {
        let parent = Host::default();
        let root = WindowLease::root(test_driver());
        root.bind(&parent);
        let (tx, rx) = std::sync::mpsc::channel();
        root.ready(move |cmd| {
            if let DesktopCommand::Open(_, lease) = cmd {
                tx.send(lease).unwrap();
            }
            true
        });
        let mut children = vec![];
        for i in 1..n {
            let win = parent.browser_window().unwrap();
            let pending = BrowserWindow::new(
                &win,
                BrowserWindowOptions {
                    parent: Some(win.id()),
                    ..options()
                },
            )
            .unwrap();
            let id = pending.id();
            assert!(!pending.is_ready());
            assert_eq!(id.to_string(), format!("w{i}"));
            assert!(
                win.post_message(id, WindowMessage::Text("early".into()))
                    .is_err()
            );
            let lease = rx.recv().unwrap();
            let host = Host::default();
            lease.bind(&host);
            lease.ready(|_| true);
            assert!(pending.is_ready());
            host.browser_window().unwrap().take_events().unwrap();
            children.push((host, lease));
        }
        parent.browser_window().unwrap().take_events().unwrap();
        (parent, root, children)
    }
    #[test]
    fn lifecycle_order_and_removal() {
        let root = WindowLease::root(test_driver());
        let h = Host::default();
        root.bind(&h);
        let w = h.browser_window().unwrap();
        let app = w.app().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let t = tx.clone();
        app.once(AppLifecycle::Ready, move |_| t.send("ready").unwrap())
            .unwrap();
        let t = tx.clone();
        w.once(WindowLifecycle::ReadyToShow, move |_| {
            t.send("first").unwrap()
        })
        .unwrap();
        let cancel = w
            .once(WindowLifecycle::ReadyToShow, |_| panic!("removed"))
            .unwrap();
        let window = w.clone();
        let t = tx.clone();
        app.when_ready(move || {
            assert!(window.off(WindowLifecycle::ReadyToShow, cancel).unwrap());
            window
                .on(WindowLifecycle::ReadyToShow, move |_| {
                    t.send("late").unwrap()
                })
                .unwrap();
        })
        .unwrap();
        let skip = app.on(AppLifecycle::Quit, |_| panic!("removed")).unwrap();
        assert!(app.off(AppLifecycle::Quit, skip).unwrap());
        assert!(!app.off(AppLifecycle::Quit, skip).unwrap());
        for (kind, msg) in [
            (AppLifecycle::WindowAllClosed, "all"),
            (AppLifecycle::WillQuit, "will"),
            (AppLifecycle::Quit, "quit"),
        ] {
            let t = tx.clone();
            app.on(kind, move |_| t.send(msg).unwrap()).unwrap();
        }
        let stale = w.clone();
        w.on(WindowLifecycle::Closed, move |_| {
            tx.send(if stale.is_destroyed() {
                "closed"
            } else {
                "live"
            })
            .unwrap()
        })
        .unwrap();
        root.ready(|_| true);
        root.ready(|_| true);
        drop(root);
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            ["ready", "first", "late", "closed", "all", "will", "quit"]
        );
    }
    #[test]
    fn lifecycle_veto_and_retry() {
        let (h, root, mut children) = family(2);
        let (child, lease) = children.pop().unwrap();
        let w = child.browser_window().unwrap();
        let app = w.app().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let check = app.clone();
        let t = tx.clone();
        app.once(AppLifecycle::BeforeQuit, move |e| {
            e.prevent_default();
            t.send((e.default_prevented(), check.quit())).unwrap();
        })
        .unwrap();
        app.quit().unwrap();
        assert_eq!(rx.try_recv().unwrap(), (true, Err(WindowError::Busy)));
        let id = w
            .on(WindowLifecycle::Close, |e| e.prevent_default())
            .unwrap();
        assert!(w.off(WindowLifecycle::Close, id).unwrap());
        assert!(!w.off(WindowLifecycle::Close, id).unwrap());
        let c = w.clone();
        w.once(WindowLifecycle::Close, move |e| {
            e.prevent_default();
            tx.send((e.default_prevented(), c.close())).unwrap();
        })
        .unwrap();
        app.quit().unwrap();
        assert!(child.prevent_window_close(1));
        assert_eq!(rx.try_recv().unwrap(), (true, Err(WindowError::Busy)));
        app.quit().unwrap();
        assert!(!child.prevent_window_close(2));
        drop(lease);
        assert!(!h.prevent_window_close(3));
        drop(root);
        let events = app.take_events();
        assert_eq!(
            events
                .iter()
                .filter(|x| **x == AppEvent::QuitCancelled)
                .count(),
            2
        );
        assert!(!events.contains(&AppEvent::WindowAllClosed));
        assert_eq!(events.last(), Some(&AppEvent::Quit));
    }
    #[test]
    fn commands_do_not_predict_observations_or_clear_maximization_on_restore() {
        let (h, lease, _) = family(1);
        let w = h.browser_window().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        h.connect(move |op| tx.send(op).is_ok());
        w.focus().unwrap();
        w.set_content_size(321, 240).unwrap();
        assert_eq!(
            w.set_content_size(0, 240),
            Err(WindowError::InvalidArgument)
        );
        w.hide().unwrap();
        w.show().unwrap();
        w.maximize().unwrap();
        w.minimize().unwrap();
        w.restore().unwrap();
        w.unmaximize().unwrap();
        w.set_resizable(false).unwrap();
        use WindowCommand::*;
        assert!(matches!(
            rx.try_iter().collect::<Vec<_>>().as_slice(),
            [
                Focus,
                Resize([321, 240]),
                Visible(false),
                Visible(true),
                Focus,
                Visible(true),
                Maximize(true),
                Minimize(true),
                Minimize(false),
                Maximize(false),
                Resizable(false)
            ]
        ));
        for flag in [
            w.is_visible(),
            w.is_minimized(),
            w.is_focused(),
            w.is_maximized(),
            w.is_full_screen(),
        ] {
            assert_eq!(flag, Err(WindowError::Unavailable));
        }
        h.connect(|op| !matches!(op, Focus));
        assert_eq!(w.show(), Err(WindowError::Rejected));
        drop(lease);
        assert_eq!(w.is_visible(), Err(WindowError::Destroyed));
        assert_eq!(w.restore(), Err(WindowError::Destroyed));
        assert!(matches!(w.get_parent_window(), Err(WindowError::Destroyed)));
        assert!(matches!(w.get_child_windows(), Err(WindowError::Destroyed)));
    }

    #[test]
    fn independent_openers_are_not_window_parents() {
        let (h, _lease, children) = family(3);
        let parent = h.browser_window().unwrap();
        let windows = parent.get_child_windows().unwrap();
        assert_eq!(windows.len(), 2);
        assert_eq!(
            windows[0].get_parent_window().unwrap().unwrap().id(),
            parent.id()
        );
        assert!(parent.get_parent_window().unwrap().is_none());
        drop(children);
        assert!(parent.get_child_windows().unwrap().is_empty());
        let root = WindowLease::root(test_driver());
        let host = Host::default();
        root.bind(&host);
        let (tx, rx) = std::sync::mpsc::channel();
        root.ready(move |cmd| {
            if let DesktopCommand::Open(_, lease) = cmd {
                tx.send(lease).unwrap();
            }
            true
        });
        let opener = host.browser_window().unwrap();
        let child = BrowserWindow::new(&opener, options()).unwrap();
        let _lease = rx.recv().unwrap();
        assert!(child.get_parent_window().unwrap().is_none());
        assert!(opener.get_child_windows().unwrap().is_empty());
    }

    #[test]
    fn ownership_bounds_and_teardown() {
        let (p, _root, mut c) = family(64);
        let p = p.browser_window().unwrap();
        assert!(matches!(
            BrowserWindow::new(&p, options()),
            Err(WindowError::Capacity)
        ));
        let (child, lease) = c.pop().unwrap();
        let w = child.browser_window().unwrap();
        assert_eq!(w.info().unwrap().data, "你好");
        assert_eq!(
            w.post_message(p.id().child(1), WindowMessage::Text("sibling".into())),
            Err(WindowError::Forbidden)
        );
        assert_eq!(
            w.post_message(p.id(), WindowMessage::Text("a".repeat(65537))),
            Err(WindowError::InvalidArgument)
        );
        for _ in 0..127 {
            w.post_message(p.id(), WindowMessage::Text("ok".into()))
                .unwrap();
        }
        assert_eq!(
            w.post_message(p.id(), WindowMessage::Text("full".into())),
            Err(WindowError::Capacity)
        );
        drop(lease);
        assert!(w.is_destroyed());
        assert_eq!(
            p.post_message(w.id(), WindowMessage::Text("late".into())),
            Err(WindowError::Destroyed)
        );
        let events = p.take_events().unwrap();
        assert_eq!(events.len(), 128);
        assert_eq!(
            events.last(),
            Some(&WindowEvent::ChildClosed { id: w.id() })
        );
    }
    #[test]
    fn native_theme_uses_known_transitions_only() {
        let (h, lease, _) = family(1);
        let win = h.browser_window().unwrap();
        let theme = win.native_theme();
        assert_eq!(
            theme.should_use_dark_colors(),
            Err(WindowError::Unavailable)
        );
        let mut s = WindowSnapshot {
            index: 0,
            owner: None,
            modal: false,
            blocked: false,
            focused: true,
            maximized: false,
            fullscreen: false,
            visible: None,
            minimized: None,
            title: None,
            resizable: None,
            topmost: None,
            dark: Some(false),
            position: None,
            outer_size: [100, 100],
            client_position: None,
            cursor: None,
            size: [90, 90],
            scale: 1.,
            current_monitor: None,
            monitors: vec![],
        };
        h.observe_window(s.clone(), WindowEvent::Opened);
        assert_eq!(theme.should_use_dark_colors(), Ok(false));
        s.dark = Some(true);
        h.observe_window(s.clone(), WindowEvent::Changed);
        h.observe_window(s, WindowEvent::Changed);
        assert_eq!(theme.should_use_dark_colors(), Ok(true));
        assert_eq!(
            win.take_events().unwrap(),
            [
                WindowEvent::Opened,
                WindowEvent::NativeThemeUpdated { dark: true },
                WindowEvent::Changed
            ]
        );
        drop(lease);
        assert_eq!(theme.should_use_dark_colors(), Err(WindowError::Destroyed));
    }
    #[test]
    fn menu_template_is_closed_by_default() {
        let item = |id| MenuItem {
            id,
            label: "Label".into(),
            enabled: true,
        };
        assert!(Menu::build_from_template(vec![]).is_err());
        assert!(Menu::build_from_template(vec![item(0)]).is_err());
        assert!(Menu::build_from_template(vec![item(7), item(7)]).is_err());
        assert!(
            Menu::build_from_template(vec![MenuItem {
                label: "bad\0".into(),
                ..item(1)
            }])
            .is_err()
        );
        assert!(Menu::build_from_template((1..=129).map(item).collect()).is_err());
    }
    #[test]
    fn shell_receipts_survive_message_pressure_and_stale_callbacks() {
        let (h, _lease, children) = family(2);
        let w = h.browser_window().unwrap();
        let child = children[0].0.browser_window().unwrap();
        let send = || child.post_message(w.id(), WindowMessage::Integer(1));
        let menu = Menu::build_from_template(vec![MenuItem {
            id: 7,
            label: "Inspect".into(),
            enabled: true,
        }])
        .unwrap();
        assert!(Tray::new(&w, vec![]).is_err());
        let mut tray = Tray::new(&w, vec![255; 4096]).unwrap();
        assert!(matches!(
            Tray::new(&w, vec![0; 4096]),
            Err(WindowError::Busy)
        ));
        assert!(tray.set_tool_tip("😀".repeat(64)).is_err());
        tray.set_context_menu(Some(&menu)).unwrap();
        tray.set_context_menu(None).unwrap();
        menu.popup(&w).unwrap();
        assert_eq!(menu.popup(&w), Err(WindowError::Busy));
        for _ in 0..124 {
            send().unwrap();
        }
        assert_eq!(send(), Err(WindowError::Capacity));
        let id = w.entry(|e| Ok(e.tray.unwrap().0)).unwrap();
        h.observe_shell(WindowEvent::TrayReady { id });
        h.observe_shell(WindowEvent::MenuClosed {
            tray: None,
            selection: Some(7),
        });
        assert_eq!(menu.popup(&w), Err(WindowError::Capacity));
        tray.destroy().unwrap();
        assert!(tray.is_destroyed());
        h.observe_shell(WindowEvent::TrayRemoved { id });
        h.observe_shell(WindowEvent::TrayClick { id });
        w.guard_close(true).unwrap();
        assert!(h.close_requested(1));
        h.desktop_call(|e| e.notify(WindowEvent::Changed));
        let events = w.take_events().unwrap();
        assert_eq!(events.len(), 128);
        assert_eq!(
            events[124..],
            [
                WindowEvent::TrayReady { id },
                WindowEvent::MenuClosed {
                    tray: None,
                    selection: Some(7)
                },
                WindowEvent::TrayRemoved { id },
                WindowEvent::CloseRequested { request: 1 }
            ]
        );
        let next = Tray::new(&w, vec![255; 4096]).unwrap();
        h.observe_shell(WindowEvent::TrayRemoved { id });
        assert!(!next.is_destroyed());
        let id = w.entry(|e| Ok(e.tray.unwrap().0)).unwrap();
        h.observe_shell(WindowEvent::TrayReady { id });
        w.take_events().unwrap();
        for _ in 0..126 {
            send().unwrap();
        }
        h.observe_shell(WindowEvent::TrayReady { id });
        w.resolve_close(1, false).unwrap();
        assert!(h.close_requested(2));
        assert_eq!(
            w.take_events().unwrap().last(),
            Some(&WindowEvent::CloseRequested { request: 2 })
        );
    }

    #[test]
    fn pressure_retains_current_close_and_cancellation_stops_app_quit() {
        let (p, _root, mut children) = family(2);
        let (h, lease) = children.pop().unwrap();
        let parent = p.browser_window().unwrap();
        let child = h.browser_window().unwrap();
        let app = parent.app().unwrap();
        for _ in 0..127 {
            child
                .post_message(parent.id(), WindowMessage::Text("x".into()))
                .unwrap();
        }
        parent.guard_close(true).unwrap();
        app.quit().unwrap();
        for serial in 1..=2 {
            assert!(p.close_requested(serial));
            if serial == 1 {
                parent.resolve_close(serial, false).unwrap();
            }
        }
        let events = parent.take_events().unwrap();
        assert_eq!(events.len(), 128);
        assert_eq!(
            events.last(),
            Some(&WindowEvent::CloseRequested { request: 2 })
        );
        assert_eq!(
            app.take_events(),
            [AppEvent::Ready, AppEvent::QuitCancelled]
        );
        drop(lease);
        assert!(matches!(child.app(), Err(WindowError::Destroyed)));
        assert!(app.is_ready());
        parent.resolve_close(2, false).unwrap();
        app.quit().unwrap();
    }
    #[test]
    fn reentrant_veto_cannot_cancel_a_new_quit_epoch() {
        let h = Host::default();
        let root = WindowLease::root(test_driver());
        root.bind(&h);
        let reentrant = h.clone();
        root.ready(move |cmd| {
            if matches!(cmd, DesktopCommand::Resolve(1, false)) {
                let w = reentrant.browser_window().unwrap();
                assert!(!reentrant.prevent_window_close(2));
                assert!(reentrant.close_requested(2));
                w.resolve_close(2, false).unwrap();
                w.app().unwrap().quit().unwrap();
            }
            true
        });
        let w = h.browser_window().unwrap();
        let app = w.app().unwrap();
        w.guard_close(true).unwrap();
        app.quit().unwrap();
        assert!(h.close_requested(1));
        w.resolve_close(1, false).unwrap();
        assert_eq!(
            app.take_events(),
            [AppEvent::Ready, AppEvent::QuitCancelled]
        );
        assert_eq!(app.quit(), Err(WindowError::Busy));
    }

    #[test]
    fn reentrant_close_keeps_the_new_serial() {
        let h = Host::default();
        let root = WindowLease::root(test_driver());
        root.bind(&h);
        let reentrant = h.clone();
        root.ready(move |cmd| {
            if matches!(cmd, DesktopCommand::Resolve(1, false)) {
                assert!(!reentrant.prevent_window_close(2));
                assert!(reentrant.close_requested(2));
            }
            true
        });
        let w = h.browser_window().unwrap();
        w.guard_close(true).unwrap();
        assert!(h.close_requested(1));
        w.resolve_close(1, false).unwrap();
        assert_eq!(w.info().unwrap().pending_close, Some(2));
        assert_eq!(
            w.take_events().unwrap(),
            [
                WindowEvent::Ready,
                WindowEvent::CloseRequested { request: 2 }
            ]
        );
        w.resolve_close(2, true).unwrap();
    }
    #[test]
    fn guard_and_stale_requests() {
        let (p, _root, c) = family(2);
        let w = p.browser_window().unwrap();
        w.guard_close(true).unwrap();
        assert!(p.close_requested(u64::MAX));
        assert_eq!(w.guard_close(false), Err(WindowError::Busy));
        assert!(
            c[0].0
                .browser_window()
                .unwrap()
                .resolve_close(u64::MAX, true)
                .is_err()
        );
        assert!(w.resolve_close(0, true).is_err());
        w.resolve_close(u64::MAX, false).unwrap();
        assert!(w.resolve_close(u64::MAX, true).is_err());
        w.guard_close(false).unwrap();
        assert!(!p.close_requested(2));
    }
    #[test]
    fn unsupported_and_failed_delivery() {
        let p = Host::default();
        assert!(p.browser_window().is_err());
        let root = WindowLease::root(None);
        root.bind(&p);
        let w = p.browser_window().unwrap();
        let app = w.app().unwrap();
        assert!(!app.is_ready());
        assert_eq!(w.set_title("x".into()), Err(WindowError::NotReady));
        let check = app.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        app.when_ready(move || tx.send(check.is_ready()).unwrap())
            .unwrap();
        root.ready(|_| false);
        assert!(rx.try_recv().unwrap());
        assert!(app.is_ready());
        assert!(w.query_snapshot().is_err() && w.guard_close(true).is_err() && w.close().is_err());
        assert!(matches!(
            BrowserWindow::new(
                &w,
                BrowserWindowOptions {
                    modal: true,
                    ..options()
                }
            ),
            Err(WindowError::InvalidArgument)
        ));
        assert!(matches!(
            BrowserWindow::new(&w, options()),
            Err(WindowError::Rejected)
        ));
        assert_eq!(
            w.take_events().unwrap(),
            [
                WindowEvent::Ready,
                WindowEvent::OpenFailed {
                    id: w.id().child(1)
                }
            ]
        );
        drop(root);
        assert!(!app.is_ready());
        assert_eq!(
            app.take_events(),
            [
                AppEvent::Ready,
                AppEvent::Closed(w.id()),
                AppEvent::WindowAllClosed,
                AppEvent::Quit
            ]
        );
        let next = WindowLease::root(test_driver());
        next.bind(&p);
        next.ready(|_| false);
        let other = p.browser_window().unwrap();
        assert_ne!(w.id(), other.id());
        assert!(other.app().unwrap().from_id(w.id()).is_none());
        assert_eq!(w.destroy(), Err(WindowError::Destroyed));
        other.guard_close(true).unwrap();
        assert!(p.close_requested(33));
        assert!(other.resolve_close(33, true).is_err());
        assert_eq!(other.info().unwrap().pending_close, Some(33));
    }
    #[test]
    fn owner_veto_stops_quit_but_stale_veto_does_not_cancel_retry() {
        let (p, _root, children) = family(2);
        let w = p.browser_window().unwrap();
        let app = w.app().unwrap();
        w.guard_close(true).unwrap();
        app.quit().unwrap();
        assert!(p.close_requested(7));
        w.resolve_close(7, false).unwrap();
        assert_eq!(
            app.take_events(),
            [AppEvent::Ready, AppEvent::QuitCancelled]
        );
        app.quit().unwrap();
        assert_eq!(w.resolve_close(7, false), Err(WindowError::StaleRequest));
        drop(children);
        assert_eq!(app.quit(), Err(WindowError::Busy));
    }

    #[test]
    fn repeated_runs_retire_services_and_reject_stale_ids() {
        let mut previous = None;
        for _ in 0..1000 {
            let (h, lease, _) = family(1);
            let w = h.browser_window().unwrap();
            let app = w.app().unwrap();
            if let Some(id) = previous {
                assert!(app.from_id(id).is_none());
                assert_eq!(
                    w.post_message(id, WindowMessage::Integer(1)),
                    Err(WindowError::Destroyed)
                );
            }
            previous = Some(w.id());
            let value = Arc::new(42);
            let weak = Arc::downgrade(&value);
            app.provide(value).unwrap();
            drop(lease);
            assert!(w.is_destroyed() && !app.is_ready());
            assert!(weak.upgrade().is_none());
            assert_eq!(
                app.take_events(),
                [
                    AppEvent::Ready,
                    AppEvent::Closed(w.id()),
                    AppEvent::WindowAllClosed,
                    AppEvent::Quit
                ]
            );
            assert!(app.take_events().is_empty());
        }
    }

    #[test]
    fn app_quit_cancels_then_retries_child_first() {
        let (p, root, mut children) = family(2);
        let (h, lease) = children.pop().unwrap();
        let child = h.browser_window().unwrap();
        let w = p.browser_window().unwrap();
        let app = w.app().unwrap();
        assert_eq!(app.get_all_windows().len(), 2);
        child.guard_close(true).unwrap();
        app.quit().unwrap();
        assert_eq!(app.quit(), Err(WindowError::Busy));
        assert!(h.close_requested(1));
        child.resolve_close(1, false).unwrap();
        assert_eq!(
            app.take_events(),
            [AppEvent::Ready, AppEvent::QuitCancelled]
        );
        app.quit().unwrap();
        assert!(h.close_requested(2));
        child.resolve_close(2, true).unwrap();
        drop(lease);
        drop(root);
        assert_eq!(
            app.take_events(),
            [
                AppEvent::Closed(child.id()),
                AppEvent::Closed(w.id()),
                AppEvent::Quit
            ]
        );
    }
    #[test]
    fn services_and_messages_are_run_scoped() {
        let (p, root, c) = family(2);
        let w = p.browser_window().unwrap();
        let child = c[0].0.browser_window().unwrap();
        let app = w.app().unwrap();
        let shared = Arc::new(42_u64);
        app.provide(shared.clone()).unwrap();
        assert_eq!(app.provide(shared.clone()), Err(WindowError::Busy));
        assert!(Arc::ptr_eq(
            &shared,
            &child.app().unwrap().shared::<u64>().unwrap()
        ));
        let (other, _lease, _) = family(1);
        assert!(
            other
                .browser_window()
                .unwrap()
                .app()
                .unwrap()
                .shared::<u64>()
                .is_err()
        );
        w.post_message(child.id(), WindowMessage::Integer(42))
            .unwrap();
        let events = child.take_events().unwrap();
        let WindowEvent::Message { from, body } = &events[0] else {
            panic!()
        };
        assert_eq!(*from, w.id());
        assert_eq!(body, &WindowMessage::Integer(42));
        assert_eq!(
            w.post_message(child.id(), WindowMessage::Bytes(vec![0; 65537])),
            Err(WindowError::InvalidArgument)
        );
        drop(c);
        drop(root);
        assert!(app.shared::<u64>().is_err());
    }
    #[test]
    #[ignore = "release routing measurement"]
    fn routing_cost() {
        for n in [2, 16, 64] {
            let (p, _root, c) = family(n);
            let p = p.browser_window().unwrap();
            let id = p.id().child((n - 1) as u64);
            for len in [1, 65536] {
                let body = "a".repeat(len);
                let mut samples = Vec::new();
                for i in 0..1030 {
                    let now = std::time::Instant::now();
                    p.post_message(id, WindowMessage::Text(body.clone()))
                        .unwrap();
                    assert_eq!(
                        std::hint::black_box(
                            c[n - 2].0.browser_window().unwrap().take_events().unwrap()
                        )
                        .len(),
                        1
                    );
                    if i >= 30 {
                        samples.push(now.elapsed().as_nanos())
                    }
                }
                samples.sort_unstable();
                println!(
                    "{n} clients {len} bytes p50/p95 {} / {} ns",
                    samples[499], samples[949]
                );
            }
        }
    }
}
