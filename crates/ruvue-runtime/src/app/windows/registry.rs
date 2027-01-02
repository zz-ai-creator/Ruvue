use super::*;
#[derive(Default)]
pub(in crate::app) struct Lifecycle {
    pub(super) ready: bool,
    pub(super) closed: bool,
    events: VecDeque<AppEvent>,
}
impl Lifecycle {
    pub(super) fn notify(&mut self, event: AppEvent) {
        if self.events.len() == LIMIT {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}
impl App {
    /// Publish a service once per application. Initialisation and drop occur outside registry locks.
    pub fn provide<T: Send + Sync + 'static>(&self, value: Arc<T>) -> Outcome<()> {
        let book = self.book.upgrade().ok_or(WindowError::Destroyed)?;
        let mut b = book.lock().unwrap();
        if b.entries.is_empty() {
            return Err(WindowError::Destroyed);
        }
        let key = std::any::TypeId::of::<T>();
        if b.services.contains_key(&key) {
            return Err(WindowError::Busy);
        }
        b.services.insert(key, value);
        Ok(())
    }
    pub fn shared<T: Send + Sync + 'static>(&self) -> Outcome<Arc<T>> {
        let book = self.book.upgrade().ok_or(WindowError::Destroyed)?;
        let b = book.lock().unwrap();
        if b.entries.is_empty() {
            return Err(WindowError::Destroyed);
        }
        b.services
            .get(&std::any::TypeId::of::<T>())
            .cloned()
            .and_then(|v| v.downcast().ok())
            .ok_or(WindowError::Unavailable)
    }
    /// Run once at first presentation, or inline when already ready.
    /// The callback must not block the UI thread.
    pub fn when_ready(&self, callback: impl FnOnce() + Send + 'static) -> Outcome<()> {
        let book = self.book.upgrade().ok_or(WindowError::Destroyed)?;
        let mut b = book.lock().unwrap();
        if !self.is_ready() {
            if b.entries.is_empty() {
                return Err(WindowError::Destroyed);
            }
            if b.waiting.len() >= LIMIT {
                return Err(WindowError::Capacity);
            }
            b.waiting.push(Box::new(callback));
            return Ok(());
        }
        drop(b);
        callback();
        Ok(())
    }

    pub fn is_ready(&self) -> bool {
        let s = self.state.lock().unwrap();
        s.ready && !s.closed
    }
    pub fn take_events(&self) -> Vec<AppEvent> {
        self.state.lock().unwrap().events.drain(..).collect()
    }
    pub fn get_all_windows(&self) -> Vec<BrowserWindow> {
        let Some(book) = self.book.upgrade() else {
            return vec![];
        };
        book.lock()
            .unwrap()
            .entries
            .keys()
            .map(|&id| BrowserWindow {
                book: self.book.clone(),
                id,
            })
            .collect()
    }
    pub fn from_id(&self, id: WindowId) -> Option<BrowserWindow> {
        self.book
            .upgrade()?
            .lock()
            .unwrap()
            .entries
            .contains_key(&id)
            .then(|| BrowserWindow {
                book: self.book.clone(),
                id,
            })
    }
    pub fn quit(&self) -> Outcome<()> {
        let book = self.book.upgrade().ok_or(WindowError::Destroyed)?;
        let before = {
            let mut b = book.lock().unwrap();
            if b.before_quit || b.quitting.is_some() {
                return Err(WindowError::Busy);
            }
            if b.entries.is_empty() {
                return Err(WindowError::Destroyed);
            }
            if b.entries.values().any(|e| e.sender.is_none()) {
                return Err(WindowError::NotReady);
            }
            if b.entries.values().any(|e| !e.info.desktop_events) {
                return Err(WindowError::Unsupported);
            }
            if b.entries
                .values()
                .any(|e| e.info.pending_close.is_some() || e.dispatching_close)
            {
                return Err(WindowError::Busy);
            }
            b.before_quit = true;
            b.listeners.take(AppLifecycle::BeforeQuit)
        };
        let veto = before.emit(true);
        if veto {
            let mut b = book.lock().unwrap();
            b.before_quit = false;
            b.lifecycle.lock().unwrap().notify(AppEvent::QuitCancelled);
            return Ok(());
        }
        next_close(&book, None)
    }
}
// Newer children must receive their own cancellable close before owners.
pub(super) fn next_close(book: &Arc<Mutex<Directory>>, previous: Option<WindowId>) -> Outcome<()> {
    let (id, send, epoch) = {
        let mut b = book.lock().unwrap();
        if previous.is_none() {
            b.before_quit = false;
        }
        if b.quitting != previous {
            return Err(WindowError::Busy);
        }
        if previous.is_some() && b.entries.values().any(|e| e.info.pending_close.is_some()) {
            b.quitting = None;
            b.lifecycle.lock().unwrap().notify(AppEvent::QuitCancelled);
            return Err(WindowError::Busy);
        }
        if previous.is_none() {
            if b.entries.values().any(|e| e.sender.is_none()) {
                return Err(WindowError::NotReady);
            }
            if b.entries.values().any(|e| !e.info.desktop_events) {
                return Err(WindowError::Unsupported);
            }
            if b.entries.values().any(|e| e.info.pending_close.is_some()) {
                return Err(WindowError::Busy);
            }
        }
        let Some((&id, e)) = b.entries.last_key_value() else {
            return Ok(());
        };
        let send = e.sender.clone().ok_or(WindowError::NotReady)?;
        if previous.is_none() {
            b.quit_epoch = b.quit_epoch.checked_add(1).ok_or(WindowError::Capacity)?;
        }
        b.quitting = Some(id);
        (id, send, b.quit_epoch)
    };
    if send(DesktopCommand::RequestClose) {
        return Ok(());
    }
    cancel_quit(book, id, epoch);
    Err(WindowError::Rejected)
}
fn cancel_quit(book: &Mutex<Directory>, id: WindowId, epoch: u64) {
    let mut b = book.lock().unwrap();
    if b.quit_epoch == epoch && b.quitting == Some(id) {
        b.quitting = None;
        b.lifecycle.lock().unwrap().notify(AppEvent::QuitCancelled);
    }
}
impl BrowserWindow {
    pub const MAX_TITLE_BYTES: usize = 16384;
    fn directory(&self) -> Outcome<Arc<Mutex<Directory>>> {
        self.book.upgrade().ok_or(WindowError::Destroyed)
    }
    pub(super) fn entry<T>(&self, f: impl FnOnce(&mut Entry) -> Outcome<T>) -> Outcome<T> {
        let book = self.directory()?;
        let mut b = book.lock().unwrap();
        f(b.entries.get_mut(&self.id).ok_or(WindowError::Destroyed)?)
    }
    fn host(&self) -> Outcome<Host> {
        let host = self.entry(|e| {
            if e.sender.is_none() {
                return Err(WindowError::NotReady);
            }
            e.host.upgrade().map(Host).ok_or(WindowError::Destroyed)
        })?;
        if host.0.lock().unwrap().desktop.as_ref().map(|p| p.id) != Some(self.id) {
            return Err(WindowError::Destroyed);
        }
        Ok(host)
    }
    pub fn app(&self) -> Outcome<App> {
        let book = self.directory()?;
        let registry = book.lock().unwrap();
        if !registry.entries.contains_key(&self.id) {
            return Err(WindowError::Destroyed);
        }
        let state = registry.lifecycle.clone();
        Ok(App {
            state,
            book: self.book.clone(),
        })
    }
    pub fn id(&self) -> WindowId {
        self.id
    }
    pub fn is_destroyed(&self) -> bool {
        self.entry(|_| Ok(())).is_err()
    }
    pub fn is_ready(&self) -> bool {
        self.entry(|e| Ok(e.sender.is_some())).unwrap_or(false)
    }
    pub fn info(&self) -> Outcome<WindowInfo> {
        self.entry(|e| Ok(e.info.clone()))
    }
    pub fn snapshot(&self) -> Outcome<WindowSnapshot> {
        self.entry(|e| e.snapshot.clone().ok_or(WindowError::Unavailable))
    }
    // Read only scalar fields under the registry lock. A snapshot also owns
    // the monitor list and should not be cloned for a boolean query.
    pub(super) fn observed<T>(
        &self,
        read: impl FnOnce(&WindowSnapshot) -> Option<T>,
    ) -> Outcome<T> {
        self.entry(|e| {
            e.snapshot
                .as_ref()
                .and_then(read)
                .ok_or(WindowError::Unavailable)
        })
    }
    pub fn is_visible(&self) -> Outcome<bool> {
        self.observed(|s| s.visible)
    }
    pub fn is_focused(&self) -> Outcome<bool> {
        self.observed(|s| Some(s.focused))
    }
    pub fn is_minimized(&self) -> Outcome<bool> {
        self.observed(|s| s.minimized)
    }
    pub fn is_maximized(&self) -> Outcome<bool> {
        self.observed(|s| Some(s.maximized))
    }
    pub fn is_full_screen(&self) -> Outcome<bool> {
        self.observed(|s| Some(s.fullscreen))
    }
    pub fn get_parent_window(&self) -> Outcome<Option<Self>> {
        let book = self.directory()?;
        let b = book.lock().unwrap();
        let info = &b.entries.get(&self.id).ok_or(WindowError::Destroyed)?.info;
        Ok(info
            .opener
            .filter(|id| info.owned && b.entries.contains_key(id))
            .map(|id| Self {
                id,
                book: self.book.clone(),
            }))
    }
    pub fn get_child_windows(&self) -> Outcome<Vec<Self>> {
        let book = self.directory()?;
        let b = book.lock().unwrap();
        if !b.entries.contains_key(&self.id) {
            return Err(WindowError::Destroyed);
        }
        Ok(b.entries
            .values()
            .filter(|e| e.info.owned && e.info.opener == Some(self.id))
            .map(|e| Self {
                id: e.info.id,
                book: self.book.clone(),
            })
            .collect())
    }
    pub fn get_content_size(&self) -> Outcome<[f64; 2]> {
        self.entry(|e| {
            let s = e.snapshot.as_ref().ok_or(WindowError::Unavailable)?;
            if !s.scale.is_finite() || s.scale <= 0. {
                return Err(WindowError::Unavailable);
            }
            Ok(s.size.map(|v| f64::from(v) / s.scale))
        })
    }
    pub fn take_events(&self) -> Outcome<Vec<WindowEvent>> {
        self.entry(|e| Ok(e.events.drain(..).collect()))
    }
    /// Reserve a window in the opener's run. Ready confirms first presentation.
    pub fn new(opener: &BrowserWindow, options: BrowserWindowOptions) -> Outcome<Self> {
        if options.modal && options.parent.is_none()
            || options.parent.is_some_and(|id| id != opener.id)
            || !(1..=16384).contains(&options.width)
            || !(1..=16384).contains(&options.height)
            || options.title.contains(char::from(0))
            || options.title.len() > Self::MAX_TITLE_BYTES
            || options.data.len() > 65536
        {
            return Err(WindowError::InvalidArgument);
        }
        let book = opener.directory()?;
        let (send, id) = {
            let mut b = book.lock().unwrap();
            let p = b.entries.get(&opener.id).ok_or(WindowError::Destroyed)?;
            let send = p.sender.clone().ok_or(WindowError::NotReady)?;
            let events = p.driver;
            if !options.show && (options.modal || !events.is_some_and(|d| d.hidden_frame)) {
                return Err(WindowError::Unsupported);
            }
            if b.quitting.is_some() || b.before_quit {
                return Err(WindowError::Busy);
            }
            if b.entries.len() >= 64 {
                return Err(WindowError::Capacity);
            }
            b.serial = b.serial.checked_add(1).ok_or(WindowError::Capacity)?;
            let id = opener.id.child(b.serial);
            b.entries
                .insert(id, Entry::new(id, Some(opener.id), &options, events));
            (send, id)
        };
        if !send(DesktopCommand::Open(options, WindowLease { id, book })) {
            return Err(WindowError::Rejected);
        }
        Ok(Self {
            id,
            book: opener.book.clone(),
        })
    }
    pub fn post_message(&self, id: WindowId, body: WindowMessage) -> Outcome<()> {
        let size = match &body {
            WindowMessage::Text(s) => s.len(),
            WindowMessage::Bytes(b) => b.len(),
            WindowMessage::Flag(_) | WindowMessage::Integer(_) => 0,
        };
        if size > 65536 {
            return Err(WindowError::InvalidArgument);
        }
        let book = self.directory()?;
        let mut b = book.lock().unwrap();
        let parent = b
            .entries
            .get(&self.id)
            .ok_or(WindowError::Destroyed)?
            .info
            .opener
            == Some(id);
        let dest = b.entries.get_mut(&id).ok_or(WindowError::Destroyed)?;
        if !parent && dest.info.opener != Some(self.id) {
            return Err(WindowError::Forbidden);
        }
        if !dest.accepts(1) {
            return Err(WindowError::Capacity);
        }
        if dest.sender.is_none() {
            return Err(WindowError::NotReady);
        }
        let notify = dest.notify(WindowEvent::Message {
            from: self.id,
            body,
        });
        drop(b);
        wake(notify);
        Ok(())
    }
    pub(super) fn command(&self, op: WindowCommand) -> Outcome<()> {
        if !op.valid() {
            return Err(WindowError::InvalidArgument);
        }
        self.host()?
            .submit_window(op)
            .then_some(())
            .ok_or(WindowError::Rejected)
    }
    /// Ordered requests. If focus is rejected the visibility request still stands.
    pub fn show(&self) -> Outcome<()> {
        self.command(WindowCommand::Visible(true))?;
        self.focus()
    }
    pub fn hide(&self) -> Outcome<()> {
        self.command(WindowCommand::Visible(false))
    }
    pub fn focus(&self) -> Outcome<()> {
        self.command(WindowCommand::Focus)
    }
    pub fn minimize(&self) -> Outcome<()> {
        self.command(WindowCommand::Minimize(true))
    }
    pub fn restore(&self) -> Outcome<()> {
        self.command(WindowCommand::Minimize(false))
    }
    pub fn maximize(&self) -> Outcome<()> {
        self.command(WindowCommand::Visible(true))?;
        self.command(WindowCommand::Maximize(true))
    }
    pub fn unmaximize(&self) -> Outcome<()> {
        self.command(WindowCommand::Maximize(false))
    }
    pub fn set_resizable(&self, resizable: bool) -> Outcome<()> {
        self.command(WindowCommand::Resizable(resizable))
    }
    pub fn set_title(&self, title: String) -> Outcome<()> {
        self.command(WindowCommand::Title(title))
    }
    pub fn set_full_screen(&self, flag: bool) -> Outcome<()> {
        self.command(WindowCommand::Fullscreen(flag))
    }
    pub fn set_content_size(&self, width: u32, height: u32) -> Outcome<()> {
        if width > 16384 || height > 16384 {
            return Err(WindowError::InvalidArgument);
        }
        self.command(WindowCommand::Resize([width, height]))
    }
    pub fn destroy(&self) -> Outcome<()> {
        self.command(WindowCommand::Close)
    }
    pub fn request_redraw(&self) -> Outcome<()> {
        self.command(WindowCommand::Redraw)
    }
    pub fn query_snapshot(&self) -> Outcome<()> {
        let h = self.host()?;
        if !self.entry(|e| Ok(e.info.desktop_events))? {
            return Err(WindowError::Unsupported);
        }
        h.query_snapshot(None)
            .then_some(())
            .ok_or(WindowError::Rejected)
    }
    pub fn close(&self) -> Outcome<()> {
        let send = self.entry(|e| {
            if e.dispatching_close {
                return Err(WindowError::Busy);
            }
            if !e.info.desktop_events {
                return Err(WindowError::Unsupported);
            }
            if e.info.pending_close.is_some() {
                return Err(WindowError::Busy);
            }
            e.sender.clone().ok_or(WindowError::NotReady)
        })?;
        send(DesktopCommand::RequestClose)
            .then_some(())
            .ok_or(WindowError::Rejected)
    }
    pub fn guard_close(&self, guard: bool) -> Outcome<()> {
        self.entry(|e| {
            if !e.info.desktop_events {
                return Err(WindowError::Unsupported);
            }
            if e.info.pending_close.is_some() {
                return Err(WindowError::Busy);
            }
            e.guard = guard;
            Ok(())
        })
    }
    pub fn resolve_close(&self, request: u64, allow: bool) -> Outcome<()> {
        let book = self.directory()?;
        let (send, epoch) = {
            let mut b = book.lock().unwrap();
            let e = b.entries.get_mut(&self.id).ok_or(WindowError::Destroyed)?;
            if e.info.pending_close != Some(request) || e.resolving {
                return Err(WindowError::StaleRequest);
            }
            let send = e.sender.clone().ok_or(WindowError::NotReady)?;
            e.resolving = true;
            (send, b.quit_epoch)
        };
        let sent = send(DesktopCommand::Resolve(request, allow));
        let mut b = book.lock().unwrap();
        if let Some(e) = b.entries.get_mut(&self.id)
            && e.info.pending_close == Some(request)
        {
            e.resolving = false;
            if sent {
                e.info.pending_close = None;
                e.events.retain(
                    |event| !matches!(event,WindowEvent::CloseRequested{request:r} if *r==request),
                );
            }
        }
        // Any current veto stops the application-wide exit, including an
        // owner closed separately while a child is processing its request.
        if sent && !allow && b.quit_epoch == epoch && b.quitting.take().is_some() {
            b.lifecycle.lock().unwrap().notify(AppEvent::QuitCancelled)
        }
        sent.then_some(()).ok_or(WindowError::Rejected)
    }
}
