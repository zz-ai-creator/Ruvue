//! Desktop routing. A lease belongs to one native client and never travels to a script.
use super::*;
use std::sync::Weak;

const LIMIT: usize = 128;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenWindow {
    pub title: String,
    pub size: [u32; 2],
    #[serde(default)]
    pub owned: bool,
    #[serde(default)]
    pub modal: bool,
    #[serde(default)]
    pub data: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub id: String,
    pub opener: Option<String>,
    pub owned: bool,
    pub modal: bool,
    pub data: String,
    pub desktop_events: bool,
    pub pending_close: Option<String>,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Monitor {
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
    pub dark: Option<bool>,
    pub position: Option<[i32; 2]>,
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
    Snapshot,
    CloseRequested { request: String },
    ChildReady { id: String },
    ChildClosed { id: String },
    OpenFailed { id: String },
    Message { from: String, body: String },
}
#[doc(hidden)]
pub enum DesktopCommand {
    Open(OpenWindow, WindowLease),
    Query,
    RequestClose,
    Resolve(u64, bool),
    Notify,
}
type SendWindow = Arc<dyn Fn(DesktopCommand) -> bool + Send + Sync>;
struct Entry {
    guard: bool,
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
    fn new(id: String, opener: Option<String>, opts: &OpenWindow, events: bool) -> Self {
        Self {
            guard: false,
            info: WindowInfo {
                id,
                opener,
                owned: opts.owned,
                modal: opts.modal,
                data: opts.data.clone(),
                desktop_events: events,
                pending_close: None,
            },
            sender: None,
            snapshot: None,
            events: VecDeque::new(),
            queries: VecDeque::new(),
            query_serial: 0,
        }
    }
    fn notify(&mut self, event: WindowEvent) -> Option<SendWindow> {
        if event == WindowEvent::Changed && self.events.back() == Some(&event) {
            return None;
        }
        if self.events.len() == LIMIT {
            // Never evict an accepted message for a state notification.
            let at = self
                .events
                .iter()
                .position(|e| !matches!(e, WindowEvent::Message { .. }))?;
            self.events.remove(at);
        }
        self.events.push_back(event);
        self.sender.clone()
    }
}
#[derive(Default)]
struct Directory {
    serial: u64,
    entries: BTreeMap<String, Entry>,
}
#[derive(Clone)]
pub(super) struct DesktopPort {
    id: String,
    book: Weak<Mutex<Directory>>,
}
/// UI-owned registration. Dropping it invalidates every clone of the window port.
#[doc(hidden)]
pub struct WindowLease {
    id: String,
    book: Arc<Mutex<Directory>>,
}
fn wake(sender: Option<SendWindow>) {
    if let Some(send) = sender {
        send(DesktopCommand::Notify);
    }
}
impl WindowLease {
    pub fn root(events: bool) -> Self {
        let this = Self {
            id: "w0".into(),
            book: Default::default(),
        };
        let opts = OpenWindow {
            title: String::new(),
            size: [1, 1],
            owned: false,
            modal: false,
            data: String::new(),
        };
        this.book.lock().unwrap().entries.insert(
            this.id.clone(),
            Entry::new(this.id.clone(), None, &opts, events),
        );
        this
    }
    pub fn bind(&self, host: &Host) {
        host.0.lock().unwrap().desktop = Some(DesktopPort {
            id: self.id.clone(),
            book: Arc::downgrade(&self.book),
        });
    }
    pub fn ready(&self, send: impl Fn(DesktopCommand) -> bool + Send + Sync + 'static) {
        let mut book = self.book.lock().unwrap();
        let entry = book.entries.get_mut(&self.id).unwrap();
        entry.sender = Some(Arc::new(send));
        entry.notify(WindowEvent::Ready);
        let opener = entry.info.opener.clone();
        let target = opener.and_then(|i| book.entries.get_mut(&i)).and_then(|e| {
            e.notify(WindowEvent::ChildReady {
                id: self.id.clone(),
            })
        });
        drop(book);
        wake(target);
    }
}
impl Drop for WindowLease {
    fn drop(&mut self) {
        let mut book = self.book.lock().unwrap();
        let Some(old) = book.entries.remove(&self.id) else {
            return;
        };
        let Some(parent) = old.info.opener.and_then(|i| book.entries.get_mut(&i)) else {
            return;
        };
        let id = self.id.clone();
        let target = parent.notify(if old.sender.is_some() {
            WindowEvent::ChildClosed { id }
        } else {
            WindowEvent::OpenFailed { id }
        });
        drop(book);
        wake(target);
    }
}
impl Host {
    fn desktop_call<T>(&self, f: impl FnOnce(&mut Entry) -> T) -> Option<T> {
        let port = self.0.lock().unwrap().desktop.clone()?;
        let book = port.book.upgrade()?;
        let mut book = book.lock().unwrap();
        Some(f(book.entries.get_mut(&port.id)?))
    }
    pub fn window_info(&self) -> Option<WindowInfo> {
        self.desktop_call(|e| e.info.clone())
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
    pub fn window_state(&self) -> Option<WindowSnapshot> {
        self.desktop_call(|e| e.snapshot.clone()).flatten()
    }
    pub fn take_window_events(&self) -> Vec<WindowEvent> {
        self.desktop_call(|e| e.events.drain(..).collect())
            .unwrap_or_default()
    }
    /// Reserve a run-local identifier. ChildReady confirms first presentation.
    pub fn open_window(&self, options: OpenWindow) -> Option<String> {
        if options.modal && !options.owned
            || options.size.contains(&0)
            || options.size.iter().any(|n| *n > 16384)
            || options.title.contains('\0')
            || options.title.len() > 16384
            || options.data.len() > 65536
        {
            return None;
        }
        let port = self.0.lock().unwrap().desktop.clone()?;
        let book = port.book.upgrade()?;
        let (send, id) = {
            let mut b = book.lock().unwrap();
            if b.entries.len() >= 64 {
                return None;
            }
            let parent = b.entries.get(&port.id)?;
            let send = parent.sender.clone()?;
            let events = parent.info.desktop_events;
            b.serial = b.serial.checked_add(1)?;
            let id = format!("w{}", b.serial);
            b.entries.insert(
                id.clone(),
                Entry::new(id.clone(), Some(port.id), &options, events),
            );
            (send, id)
        };
        send(DesktopCommand::Open(
            options,
            WindowLease {
                id: id.clone(),
                book,
            },
        ))
        .then_some(id)
    }
    pub fn post_window(&self, id: &str, body: &str) -> bool {
        if body.len() > 65536 {
            return false;
        }
        let Some(port) = self.0.lock().unwrap().desktop.clone() else {
            return false;
        };
        let Some(book) = port.book.upgrade() else {
            return false;
        };
        let mut b = book.lock().unwrap();
        let Some(sender) = b.entries.get(&port.id) else {
            return false;
        };
        let is_parent = sender.info.opener.as_deref() == Some(id);
        let Some(dest) = b.entries.get_mut(id) else {
            return false;
        };
        if !(is_parent || dest.info.opener.as_ref() == Some(&port.id))
            || dest.events.len() >= LIMIT - 1
            || dest.sender.is_none()
        {
            return false;
        }
        let notify = dest.notify(WindowEvent::Message {
            from: port.id,
            body: body.into(),
        });
        drop(b);
        wake(notify);
        true
    }
    fn native_request(&self, op: DesktopCommand) -> bool {
        self.desktop_call(|e| {
            if e.info.desktop_events {
                e.sender.clone()
            } else {
                None
            }
        })
        .flatten()
        .is_some_and(|send| send(op))
    }
    pub fn query_window(&self) -> bool {
        self.query_snapshot(None)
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
    pub fn request_close(&self) -> bool {
        self.native_request(DesktopCommand::RequestClose)
    }
    pub fn guard_close(&self, guard: bool) -> bool {
        self.desktop_call(|e| {
            if !e.info.desktop_events || e.info.pending_close.is_some() {
                return false;
            }
            e.guard = guard;
            true
        })
        .unwrap_or(false)
    }
    pub fn resolve_close(&self, request: &str, allow: bool) -> bool {
        let Ok(serial) = request.parse() else {
            return false;
        };
        let Some(Some(send)) = self.desktop_call(|e| {
            if e.info.pending_close.as_deref() != Some(request) {
                return None;
            }
            let send = e.sender.clone()?;
            e.info.pending_close = None;
            Some(send)
        }) else {
            return false;
        };
        if send(DesktopCommand::Resolve(serial, allow)) {
            return true;
        }
        self.desktop_call(|e| {
            e.info
                .pending_close
                .get_or_insert_with(|| request.to_owned());
        });
        false
    }
    #[doc(hidden)]
    pub fn close_requested(&self, serial: u64) -> bool {
        self.desktop_call(|e| {
            if !e.guard || e.sender.is_none() {
                return false;
            }
            let request = serial.to_string();
            e.info.pending_close = Some(request.clone());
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
            dark: None,
            position: None,
            size: [640, 480],
            scale: 1.,
            current_monitor: None,
            monitors: vec![],
        };
        h.observe_window(s.clone(), WindowEvent::Opened);
        h.take_window_events();
        s.size = [800, 600];
        h.observe_window(s.clone(), WindowEvent::Changed);
        assert!(h.query_window());
        assert!(h.browser_window().set_full_screen(true));
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert_eq!(
            h.take_window_events(),
            [WindowEvent::Changed, WindowEvent::Snapshot]
        );
        assert!(h.take_fullscreen_events().is_empty());
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert_eq!(h.take_fullscreen_events(), [Fullscreenerror]);
        assert!(h.take_window_events().is_empty());
        assert!(h.document().fullscreen_element().is_none());
        assert!(h.browser_window().set_full_screen(true));
        s.fullscreen = true;
        h.observe_window(s.clone(), WindowEvent::Changed);
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert!(h.browser_window().set_full_screen(true));
        h.observe_window(s.clone(), WindowEvent::Snapshot);
        assert_eq!(h.fullscreen_instance(), Some(42));
        assert!(h.document().fullscreen_element().is_some());
        assert_eq!(h.take_fullscreen_events(), [Fullscreenchange]);
        s.fullscreen = false;
        h.observe_window(s, WindowEvent::Changed);
        assert!(h.document().fullscreen_element().is_none());
        assert_eq!(h.take_fullscreen_events(), [Fullscreenchange]);
        let offline = Host::default();
        assert!(!offline.browser_window().set_full_screen(true));
        assert!(!offline.browser_window().set_full_screen(false));
        assert_eq!(offline.take_fullscreen_events(), [Fullscreenerror]);
        assert!(offline.take_fullscreen_events().is_empty());
    }

    fn options() -> OpenWindow {
        OpenWindow {
            title: "test".into(),
            size: [200, 100],
            owned: true,
            modal: false,
            data: "你好".into(),
        }
    }
    fn family(n: usize) -> (Host, WindowLease, Vec<(Host, WindowLease)>) {
        let parent = Host::default();
        let root = WindowLease::root(true);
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
            let id = parent.open_window(options()).unwrap();
            assert_eq!(id, format!("w{i}"));
            assert!(!parent.post_window(&id, "early"));
            let lease = rx.recv().unwrap();
            let host = Host::default();
            lease.bind(&host);
            lease.ready(|_| true);
            host.take_window_events();
            children.push((host, lease));
        }
        parent.take_window_events();
        (parent, root, children)
    }
    #[test]
    fn ownership_bounds_and_teardown() {
        let (p, _root, mut c) = family(64);
        assert!(p.open_window(options()).is_none());
        let (child, lease) = c.pop().unwrap();
        assert_eq!(child.window_info().unwrap().data, "你好");
        assert!(!child.post_window("w1", "sibling"));
        assert!(!child.post_window("w0", &"a".repeat(65537)));
        for _ in 0..127 {
            assert!(child.post_window("w0", "ok"))
        }
        assert!(!child.post_window("w0", "full"));
        drop(lease);
        assert!(child.window_info().is_none());
        assert!(!p.post_window("w63", "late"));
        let events = p.take_window_events();
        assert_eq!(events.len(), 128);
        assert_eq!(
            events.last(),
            Some(&WindowEvent::ChildClosed { id: "w63".into() })
        );
    }
    #[test]
    fn guard_and_stale_requests() {
        let (p, _root, c) = family(2);
        assert!(p.guard_close(true));
        assert!(p.close_requested(u64::MAX));
        let req = u64::MAX.to_string();
        assert!(!p.guard_close(false));
        assert!(!c[0].0.resolve_close(&req, true));
        assert!(!p.resolve_close("0", true));
        assert!(p.resolve_close(&req, false));
        assert!(!p.resolve_close(&req, true));
        assert!(p.guard_close(false));
        assert!(!p.close_requested(2));
    }
    #[test]
    fn unsupported_and_failed_delivery() {
        let p = Host::default();
        assert!(p.window_info().is_none());
        let root = WindowLease::root(false);
        root.bind(&p);
        root.ready(|_| false);
        assert!(!p.query_window() && !p.guard_close(true) && !p.request_close());
        assert!(
            p.open_window(OpenWindow {
                owned: false,
                modal: true,
                ..options()
            })
            .is_none()
        );
        assert!(p.open_window(options()).is_none());
        assert_eq!(
            p.take_window_events(),
            [
                WindowEvent::Ready,
                WindowEvent::OpenFailed { id: "w1".into() }
            ]
        );
        let next = WindowLease::root(true);
        next.bind(&p);
        next.ready(|_| false);
        assert!(p.guard_close(true) && p.close_requested(33));
        assert!(!p.resolve_close("33", true));
        assert_eq!(
            p.window_info().unwrap().pending_close.as_deref(),
            Some("33")
        );
    }
    #[test]
    #[ignore = "release routing measurement"]
    fn routing_cost() {
        for n in [2, 16, 64] {
            let (p, _root, c) = family(n);
            let id = format!("w{}", n - 1);
            for len in [1, 65536] {
                let body = "a".repeat(len);
                let mut samples = Vec::new();
                for i in 0..1030 {
                    let now = std::time::Instant::now();
                    assert!(p.post_window(&id, &body));
                    assert_eq!(
                        std::hint::black_box(c[n - 2].0.take_window_events()).len(),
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
