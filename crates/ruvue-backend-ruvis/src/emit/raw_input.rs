use super::events::*;
use super::ui::{self, Handle, PointerDevice, PointerPhase as Edge, RawInput, RawReply};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Clone, Copy)]
struct PrimaryPress {
    at: Element,
    position: [f64; 2],
    time: std::time::Instant,
    count: i32,
    native: bool,
}
#[derive(Default)]
struct Activations {
    pending: std::cell::Cell<Option<PrimaryPress>>,
    completed: std::cell::Cell<Option<PrimaryPress>>,
    fallback: std::cell::Cell<Option<bool>>,
    actionable: std::cell::Cell<bool>,
}
impl Activations {
    fn begin(&self, scene: &ui::Scene, at: Element, position: [f64; 2]) -> i32 {
        self.fallback.set(None);
        self.actionable.set(false);
        let time = scene.clock_time().unwrap_or_else(std::time::Instant::now);
        let mut count = 1;
        if let Some(prev) = self.completed.take().filter(|p| p.at == at) {
            let settings = scene.double_click_settings();
            if time
                .checked_duration_since(prev.time)
                .is_some_and(|d| d <= settings.interval)
                && (0..2).all(|i| {
                    (prev.position[i] - position[i]).abs() <= f64::from(settings.radius[i])
                })
            {
                count = prev.count.saturating_add(1);
            }
        }
        self.pending.set(Some(PrimaryPress {
            at,
            position,
            time,
            count,
            native: false,
        }));
        count
    }
}
/// One binding per window. Keep the map independent from the native scene borrow.
#[derive(Default)]
struct TextChanges {
    baseline: String,
    edited: Option<Rc<str>>,
    // A consumed once listener (or a stopped event) did not submit a value
    // to the model. The native editor owns that edit until a new write.
    unhandled: bool,
}
type RawObserver = Rc<dyn Fn(&ui::Scene, &RawInput, &mut RawReply)>;
#[derive(Default)]
pub struct InputTree {
    raw_observer: RefCell<Option<RawObserver>>,
    pub router: Router,
    search_tasks: RefCell<Vec<Element>>,
    changes: RefCell<HashMap<Element, TextChanges>>,
    selections: RefCell<Selections>,
    selection_observed: std::cell::Cell<bool>,
    activations: Activations,
    drag_source: RefCell<Option<(ui::DragOffer, Rc<DragSession>)>>,
    drag_scale: std::cell::Cell<f64>,
    drag_modifiers: std::cell::Cell<ui::ActivationModifiers>,
    drag_defaults: RefCell<HashMap<Handle, (bool, String)>>,
    last_release: std::cell::Cell<Option<Pointer>>,
    mouse_hit: std::cell::Cell<Option<(Element, Pointer)>>,
    focus: std::cell::Cell<Option<Element>>,
    // A pseudo-element has its own motion lifecycle but shares its owner's input target.
    elements: RefCell<HashMap<Handle, (Element, Element)>>,
    reverse: RefCell<HashMap<Element, Handle>>,
}
// The listener port services queries on the UI thread before this borrow ends.
super::events::scoped_thread_local!(static INPUT_SCENE: ui::Scene);
pub fn editor_empty(h: Handle) -> Option<bool> {
    if !INPUT_SCENE.is_set() {return None}
    INPUT_SCENE.with(|scene| scene.editor(h).map(|editor|editor.text().is_empty()))
}
impl InputTree {
    pub fn scroll_width(&self, el: Element) -> Option<f64> {
        let h = *self.reverse.borrow().get(&el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::css_scroll_width(scene,h))
    }
    pub fn client_rect(&self, el: Element) -> Option<[f32;4]> {
        let h = *self.reverse.borrow().get(&el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::client_bounds(scene, h))
    }
    pub fn drag_defaults_remove(&self, h: Handle) {
        self.drag_defaults.borrow_mut().remove(&h);
    }
    pub fn mount(&self, h: Handle, parent: Option<Element>) -> Result<Element, Error> {
        if let Some(prev) = self.element(h) {
            return Ok(prev);
        }
        let el = self.router.mount(parent)?;
        self.elements.borrow_mut().insert(h, (el, el));
        self.reverse.borrow_mut().insert(el, h);
        Ok(el)
    }
    pub fn element(&self, h: Handle) -> Option<Element> {
        self.elements.borrow().get(&h).map(|v| v.0)
    }
    pub fn input_target(&self, h: Handle) -> Option<Element> {
        self.elements.borrow().get(&h).map(|v| v.1)
    }
    pub fn retarget_input(&self, h: Handle, owner: Element) {
        if let Some(row) = self.elements.borrow_mut().get_mut(&h) {
            row.1 = owner;
        }
    }
    pub fn remove(&self, h: Handle) {
        let Some((at, _)) = self.elements.borrow_mut().remove(&h) else {
            return;
        };
        self.reverse.borrow_mut().remove(&at);
        self.router.unmount(at);

        self.changes
            .borrow_mut()
            .retain(|e, _| self.router.mounted(*e));
        let mut selections = self.selections.borrow_mut();
        selections.offsets.retain(|el, _| self.router.mounted(*el));
        selections
            .pending
            .retain(|(el, _, _)| self.router.mounted(*el));
        selections.prune(&self.router);
        self.elements
            .borrow_mut()
            .retain(|_, (e, _)| self.router.mounted(*e));
        self.reverse
            .borrow_mut()
            .retain(|e, _| self.router.mounted(*e));
    }
    pub fn unhandled_edit(&self, h: Handle) -> bool {
        self.element(h)
            .is_some_and(|el| self.changes.borrow().get(&el).is_some_and(|s| s.unhandled))
    }
    pub fn handled_edit(&self, el: Element) {
        if let Some(state) = self.changes.borrow_mut().get_mut(&el) {
            state.unhandled = false;
        }
    }
    pub fn reset_editor(&self, h: Handle) {
        if let Some(el) = self.element(h)
            && let Some(state) = self.changes.borrow_mut().get_mut(&el)
        {
            *state = TextChanges::default();
        }
    }
    pub fn watch_change(&self, el: Element) {
        self.changes.borrow_mut().entry(el).or_default();
    }
    fn commit_text(&self, scene: &ui::Scene, el: Element, enter: bool) {
        if self.changes.borrow().is_empty() {
            return;
        }
        let Some(h) = self.reverse.borrow().get(&el).copied() else {
            return;
        };
        let Some(editor) = scene.editor(h) else {
            return;
        };
        if enter && (editor.is_multiline() || editor.composing()) {
            return;
        }
        let text = {
            let mut changes = self.changes.borrow_mut();
            let Some(state) = changes.get_mut(&el) else {
                return;
            };
            let baseline = std::mem::take(&mut state.baseline);
            let edited = state.edited.take();
            let Some(text) = edited else {
                return;
            };
            // Reconciled or scripted writes do not commit the rejected edit.
            if editor.is_password() || text.as_ref() != editor.text() || text.as_ref() == baseline {
                return;
            }
            text
        };
        self.fire(el, Kind::Change, Data::TextCommit(text.to_string()), false);
    }
    pub fn flush_search(&self, scene: &ui::Scene) {
        let queued = std::mem::take(&mut *self.search_tasks.borrow_mut());
        for el in queued {
            let Some(h) = self.reverse.borrow().get(&el).copied() else { continue };
            let Some(editor) = scene.editor(h) else { continue };
            self.fire(el, Kind::Search, Data::TextCommit(editor.text().to_owned()), false);
        }
    }
    pub fn active_element(&self) -> Option<Element> {
        self.focus.get().filter(|el| self.router.mounted(*el))
    }
    fn focus_steps(
        &self,
        scene: &ui::Scene,
    ) -> impl DoubleEndedIterator<Item = (Element, Option<Element>, Kind)> {
        let next = scene.focused().and_then(|h| self.element(h));
        let prior = self.active_element();
        if prior != next {
            // During departure the incoming element isn't active yet.
            self.focus.set(None);
            if let Some(el) = prior {
                self.commit_text(scene, el, false);
            }
        }
        [
            (prior, next, Kind::Blur),
            (prior, next, Kind::Focusout),
            (next, prior, Kind::Focus),
            (next, prior, Kind::Focusin),
        ]
        .into_iter()
        .filter_map(move |(at, other, kind)| {
            at.filter(|_| prior != next).map(|el| (el, other, kind))
        })
    }

    fn fire_focus(&self, at: Element, related_target: Option<Element>, kind: Kind) {
        if kind == Kind::Focus {
            self.focus.set(Some(at));
        }
        let bubbles = matches!(kind, Kind::Focusout | Kind::Focusin);
        let ev = Event::new(kind, Data::Focus { related_target }, bubbles, false).unwrap();
        let _ = self.router.dispatch(at, &ev);
    }

    pub fn sync_focus(&self, scene: &ui::Scene) {
        for (at, other, kind) in self.focus_steps(scene) {
            self.fire_focus(at, other, kind);
        }
    }

    pub fn apply_focus_requests(
        &self,
        scene: &mut ui::Scene,
        pending: &RefCell<Vec<(u64, Element)>>,
        resolve: impl Fn(u64) -> Option<Handle>,
    ) {
        enum Step {
            Request(u64, Element),
            Notify(usize, Element, Option<Element>, Kind),
        }
        if pending.borrow().is_empty() {
            return;
        }
        let mut stack = Vec::new();
        let mut generation = 0;
        // Limit only requests generated by callbacks during this transfer.
        // Cyclic redirects must not starve the UI thread.
        let mut remaining = pending.borrow().len().saturating_add(1024);
        let mut reported = false;
        loop {
            // A listener can redirect focus. Finish its requests in order before
            // continuing the interrupted transfer, without reborrowing the worker.
            {
                let mut requests = pending.borrow_mut();
                if requests.len() > remaining {
                    if !reported {
                        eprintln!("Focus redirect limit exceeded during event dispatch");
                        reported = true;
                    }
                    requests.truncate(remaining);
                }
                remaining -= requests.len();
                stack.extend(
                    requests
                        .drain(..)
                        .rev()
                        .map(|(id, el)| Step::Request(id, el)),
                );
            }
            let Some(step) = stack.pop() else { break };
            match step {
                Step::Request(id, el) => {
                    let Some(h) = resolve(id) else { continue };
                    if self.element(h) != Some(el) || scene.focus_preserving_modality(h).is_err() {
                        continue;
                    }
                    let mut steps = self.focus_steps(scene).rev().peekable();
                    if steps.peek().is_some() {
                        generation += 1;
                        stack
                            .extend(steps.map(|(at, other, kind)| {
                                Step::Notify(generation, at, other, kind)
                            }));
                    }
                }
                Step::Notify(seq, at, other, kind) => {
                    if seq == generation {
                        self.fire_focus(at, other, kind);
                    } else if matches!(kind, Kind::Blur | Kind::Focusout) {
                        self.fire_focus(at, None, kind);
                    }
                }
            }
        }
    }
    pub fn observe_scroll(
        self: &Rc<Self>,
        scene: &mut ui::Scene,
        h: Handle,
    ) -> Result<[ui::ListenerId; 2], ui::Error> {
        let at = self.element(h).ok_or(ui::Error::Invalid)?;
        self.router.set_scroll_offset(
            at,
            [
                scene.horizontal_range(h).map_or(0., |v| v.0),
                scene.scroll_range(h).map_or(0., |v| v.0),
            ],
        );
        let observe = |kind| {
            let tree = self.clone();
            move |change: ui::ScrollChange| {
                tree.router.set_scroll_offset(at, change.offset);
                let ev = Event::new(kind, Data::Base, false, false).unwrap();
                let _ = tree.router.dispatch(at, &ev);
            }
        };
        let first = scene.listen_scroll(h, observe(Kind::Scroll))?;
        match scene.listen_scroll_end(h, observe(Kind::Scrollend)) {
            Ok(last) => Ok([first, last]),
            Err(e) => {
                scene.unlisten(first);
                Err(e)
            }
        }
    }
    fn primary_click(&self, target: Element, mut p: Pointer) -> bool {
        if let Some(press) = self.activations.pending.take() {
            p.detail = if press.at == target { press.count } else { 1 };
            self.activations.completed.set(Some(PrimaryPress {
                at: target,
                count: p.detail,
                ..press
            }));
        }
        p.button = 0;
        p.client_x = p.client_x.floor();
        p.client_y = p.client_y.floor();
        let veto = self.fire(target, Kind::Click, Data::Pointer(p), true);
        if p.detail == 2 && self.router.mounted(target) {
            self.fire(target, Kind::Dblclick, Data::Mouse(p), true);
        }
        veto
    }
    pub fn logical_activation(&self) -> bool {
        self.activations.actionable.get()
    }
    /// One host-owned default-action observer. Replacing it never replaces
    /// Ruvis routing. It can veto a default, not clear a veto or steal capture.
    pub fn observe_raw(&self, callback: impl Fn(&ui::Scene, &RawInput, &mut RawReply) + 'static) {
        self.raw_observer.replace(Some(Rc::new(callback)));
    }
    pub fn clear_raw_observer(&self) {
        self.raw_observer.take();
    }
    // A layout change may move the target under a stationary mouse. Share
    // its last boundary with raw dispatch so a later move cannot enter twice.
    pub fn reconcile_mouse(&self, scene: &ui::Scene, hit: Option<Handle>) {
        let Some((old, mut p)) = self.mouse_hit.get() else { return };
        if p.buttons != 0 || self.router.pending_capture(p.pointer_id).is_some() {
            return;
        }
        let tree = self;
        let h = hit;
        let next = (|| {
            // @node_parent
            h.and_then(|v| tree.input_target(v))
        })();
        let Some(el) = next else { return };
        if old == el { return }
        p.button = -1;
        p.detail = 0;
        self.mouse_hit.set(Some((el, p)));
        INPUT_SCENE.set(scene, || self.router.pointer_boundary(Some(old), Some(el), p));
    }
    pub fn install(self: &Rc<Self>, scene: &mut ui::Scene) {
        let tree = self.clone();
        let mut contacts = HashMap::new();
        let mut serial = 1i32;
        let mut hovered = HashMap::new();
        let mut positions = HashMap::new();
        let mut suppress = std::collections::HashSet::new();
        let mut auxiliary = HashMap::new();
        let activation = self.clone();
        scene.on_activation_preview(move |s, h, edge, mods| INPUT_SCENE.set(s, || {
            activation.sync_focus(s);
            let Some(at) = activation.element(h) else {
                return false;
            };
            let mut p = match edge {
                ui::Input::Up(x, y) => activation
                    .last_release
                    .take()
                    .unwrap_or_else(|| point([x.into(), y.into()], s.scale_factor().into(), mods)),
                _ => Pointer {
                    pointer_id: -1,
                    ..point([0.; 2], 1., mods)
                },
            };
            if matches!(edge, ui::Input::Up(..)) {
                if let Some(veto) = activation.activations.fallback.take() {
                    return veto;
                }
                return activation.primary_click(at, p);
            }
            p.button = 0;
            p.client_x = p.client_x.floor();
            p.client_y = p.client_y.floor();
            activation.fire(at, Kind::Click, Data::Pointer(p), true)
        }));
        let observer = self.clone();
        let mut route = move |scene: &ui::Scene, raw: &RawInput| {
            tree.sync_focus(scene);
            let scale = f64::from(scene.scale_factor());
            tree.drag_scale.set(scale);
            let mut reply = RawReply::default();
            let lookup = |h: Option<Handle>| {
                // @node_parent
                h.and_then(|v| tree.input_target(v))
                    .or_else(|| tree.element(scene.root()))
            };
            match raw {
                RawInput::Capture { .. } => {}
                RawInput::Key {
                    target,
                    event,
                    code,
                } => {
                    let Some(el) = lookup(Some(*target)) else {
                        return reply;
                    };
                    tree.drag_modifiers.set(ui::ActivationModifiers {
                        shift: event.shift,
                        ctrl: event.ctrl,
                        alt: event.alt,
                        meta: event.meta,
                    });
                    let data = Data::Keyboard(Key {
                        key: if event.key == "Space" {
                            " ".into()
                        } else {
                            event.key.clone()
                        },
                        code: code.clone().unwrap_or_default(),
                        repeat: event.repeat,
                        is_composing: false,
                        modifiers: Modifiers {
                            ctrl_key: event.ctrl,
                            alt_key: event.alt,
                            meta_key: event.meta,
                            shift_key: event.shift,
                        },
                    });
                    let ev = Event::new(
                        if event.pressed {
                            Kind::Keydown
                        } else {
                            Kind::Keyup
                        },
                        data,
                        true,
                        true,
                    )
                    .unwrap();
                    reply.prevent_default = tree
                        .router
                        .dispatch(el, &ev)
                        .is_ok_and(|o| o.default_prevented);
                    if !reply.prevent_default && event.pressed && event.key == "Enter" {
                        // @search_enter
                        if !reply.prevent_default {
                            tree.commit_text(scene, el, true);
                        }
                    }
                    // The menu key invokes its default on release. Shift+F10 invokes it on press.
                    if !reply.prevent_default
                        && ((event.pressed && event.shift && event.key == "F10")
                            || (!event.pressed && event.key == "ContextMenu"))
                        && let Ok(Some(bounds)) = scene.bounds(*target)
                    {
                        let [l, t, r, b] = bounds.edges();
                        let p = Pointer {
                            button: -1,
                            pointer_id: -1,
                            client_x: ((f64::from(l) + f64::from(r)) / (2. * scale)).floor(),
                            client_y: ((f64::from(t) + f64::from(b)) / (2. * scale)).floor(),
                            ..Default::default()
                        };
                        reply.prevent_default =
                            tree.fire(el, Kind::Contextmenu, Data::Pointer(p), true);
                    }
                }
                RawInput::Wheel {
                    target,
                    position,
                    delta,
                    lines,
                    modifiers,
                } => {
                    let Some(el) = lookup(*target) else {
                        return reply;
                    };
                    let unit = if *lines { 1. } else { scale };
                    let ev = Event::new(
                        Kind::Wheel,
                        Data::Wheel {
                            mouse: point(*position, scale, *modifiers),
                            delta: [delta[0] / unit, delta[1] / unit, 0.],
                            mode: if *lines {
                                DeltaMode::Line
                            } else {
                                DeltaMode::Pixel
                            },
                        },
                        true,
                        true,
                    )
                    .unwrap();
                    reply.prevent_default = tree
                        .router
                        .dispatch(el, &ev)
                        .is_ok_and(|o| o.default_prevented);
                }
                RawInput::Pointer {
                    hit,
                    contact,
                    button,
                    buttons,
                    is_primary,
                    modifiers,
                    ..
                } => {
                    let Some(el) = lookup(*hit) else { return reply };
                    tree.drag_modifiers.set(*modifiers);
                    let mouse = contact.device == PointerDevice::Mouse;
                    let id = if mouse {
                        1
                    } else {
                        *contacts.entry(contact.id).or_insert_with(|| {
                            serial = serial.checked_add(1).expect("pointer IDs exhausted");
                            serial
                        })
                    };
                    let kind = match contact.phase {
                        Edge::Start if buttons.count_ones() == 1 => Kind::Pointerdown,
                        Edge::End if *buttons == 0 => Kind::Pointerup,
                        Edge::Cancel => Kind::Pointercancel,
                        _ => Kind::Pointermove,
                    };
                    let mut p = Pointer {
                        pointer_id: id,
                        pointer_type: match contact.device {
                            PointerDevice::Mouse => "mouse",
                            PointerDevice::Touch => "touch",
                            PointerDevice::Pen => "pen",
                        },
                        is_primary: *is_primary,
                        buttons: *buttons,
                        button: *button,
                        pressure: contact
                            .pressure
                            .unwrap_or(if *buttons == 0 { 0. } else { 0.5 }),
                        width: 1.,
                        height: 1.,
                        ..point(contact.position, scale, *modifiers)
                    };
                    // Difference of integer CSS positions, not a rounded per-edge delta.
                    let xy = [p.client_x.floor(), p.client_y.floor()];
                    let previous = positions.insert(id, xy);
                    if kind == Kind::Pointermove
                        && let Some([x, y]) = previous
                    {
                        p.movement_x = xy[0] - x;
                        p.movement_y = xy[1] - y;
                    }
                    if matches!(contact.phase, Edge::Start | Edge::Cancel) {
                        tree.last_release.set(None)
                    }
                    if kind == Kind::Pointerup {
                        tree.last_release.set(Some(p))
                    }
                    let dest = tree.router.pending_capture(id).unwrap_or(el);
                    let previous = if mouse {
                        tree.mouse_hit.replace(Some((dest, p))).map(|(at, _)| at)
                    } else {
                        hovered.insert(id, dest)
                    };
                    tree.router.pointer_boundary(previous, Some(dest), p);
                    reply.prevent_default = tree
                        .router
                        .pointer_edge(el, kind, p)
                        .is_ok_and(|o| o.default_prevented);
                    if mouse {
                        let mut compat = p;
                        if *button == 0 && matches!(contact.phase, Edge::Start) {
                            compat.detail = tree.activations.begin(scene, dest, contact.position);
                        } else if *button == 0 && matches!(contact.phase, Edge::End) {
                            compat.detail = tree.activations.pending.get().map_or(1, |a| a.count);
                        }
                        if kind == Kind::Pointerdown && reply.prevent_default {
                            suppress.insert(id);
                        }
                        if !suppress.contains(&id) && kind != Kind::Pointercancel {
                            let mk = match contact.phase {
                                Edge::Start => Kind::Mousedown,
                                Edge::End => Kind::Mouseup,
                                _ => Kind::Mousemove,
                            };
                            reply.prevent_default |= tree.fire(dest, mk, Data::Mouse(compat), true);
                        }
                        let candidates = &tree.activations;
                        match contact.phase {
                            Edge::Start if *button == 0 => {
                                let [x, y] = contact.position;
                                if hit.is_some_and(|h| {
                                    scene.control_state(h).is_ok_and(|c| c.disabled)
                                }) {
                                    candidates.pending.set(None);
                                } else if let Some(mut press) = candidates.pending.get() {
                                    press.native = !reply.prevent_default
                                        && scene.hit_test(x as i32, y as i32).is_some();
                                    candidates.pending.set(Some(press));
                                }
                            }
                            Edge::Cancel => {
                                candidates.pending.set(None);
                                candidates.completed.set(None);
                                candidates.fallback.set(None);
                            }
                            Edge::End if *button == 0 => {
                                if scene.drag_offer().is_some() {
                                    candidates.pending.set(None);
                                } else if let Some(press) = candidates.pending.get()
                                    && (!press.native || reply.prevent_default)
                                    && let Some(at) = tree.router.common_target(press.at, dest)
                                {
                                    candidates.actionable.set(
                                        tree.router
                                            .listens_on_path(at, &[Kind::Click, Kind::Dblclick]),
                                    );
                                    let veto = tree.primary_click(at, p);
                                    candidates.fallback.set(Some(veto));
                                    reply.prevent_default |= veto;
                                }
                            }
                            _ => {}
                        }
                    }
                    if mouse {
                        match contact.phase {
                            Edge::Start if *button > 0 => {
                                auxiliary.insert(*button, dest);
                                if !cfg!(windows) && *button == 2 {
                                    let mut menu = p;
                                    menu.client_x = menu.client_x.floor();
                                    menu.client_y = menu.client_y.floor();
                                    reply.prevent_default |= tree.fire(
                                        dest,
                                        Kind::Contextmenu,
                                        Data::Pointer(menu),
                                        true,
                                    );
                                }
                            }
                            Edge::End if *button > 0 => {
                                if let Some(down) = auxiliary.remove(button)
                                    && let Some(at) = tree.router.common_target(down, dest)
                                {
                                    let click = Pointer {
                                        client_x: p.client_x.floor(),
                                        client_y: p.client_y.floor(),
                                        ..p
                                    };
                                    reply.prevent_default |=
                                        tree.fire(at, Kind::Auxclick, Data::Pointer(click), true);
                                }
                            }
                            Edge::Cancel => auxiliary.clear(),
                            _ => {}
                        }
                        if cfg!(windows) && *button == 2 && matches!(contact.phase, Edge::End) {
                            let mut menu = p;
                            menu.client_x = menu.client_x.floor();
                            menu.client_y = menu.client_y.floor();
                            reply.prevent_default |=
                                tree.fire(dest, Kind::Contextmenu, Data::Pointer(menu), true);
                        }
                    }
                    if mouse && tree.selection_observed.get() {
                        let mut q = tree.selections.borrow_mut();
                        match contact.phase {
                            Edge::Start if *button == 0 => {
                                q.drag = (!reply.prevent_default && q.offsets.contains_key(&dest))
                                    .then_some((dest, false));
                            }
                            Edge::End if *button == 0 => {
                                if let Some((target, true)) = q.drag.take() {
                                    q.released.push(target);
                                }
                            }
                            Edge::Cancel => q.drag = None,
                            _ => {}
                        }
                    }
                    if matches!(kind, Kind::Pointerup | Kind::Pointercancel) {
                        suppress.remove(&id);
                        if !mouse || kind == Kind::Pointercancel {
                            positions.remove(&id);
                            let old = if mouse {
                                tree.mouse_hit.take().map(|(at, _)| at)
                            } else {
                                hovered.remove(&id)
                            };
                            tree.router.pointer_boundary(old, None, p);
                        } else {
                            let old = tree.mouse_hit.replace(Some((el, p))).map(|(at, _)| at);
                            tree.router.pointer_boundary(old, Some(el), p);
                        }
                        contacts.remove(&contact.id);
                    } else if *buttons != 0 {
                        let dest = tree
                            .router
                            .pending_capture(id)
                            .and_then(|v| tree.reverse.borrow().get(&v).copied());
                        if scene.pointer_capture(contact.id) != dest {
                            reply.capture = Some(dest);
                        }
                    }
                }
            }
            reply
        };
        scene.on_raw_input(move |scene, raw| {
            let mut reply = INPUT_SCENE.set(scene, || route(scene, raw));
            let callback = observer.raw_observer.borrow().clone();
            if let Some(callback) = callback {
                let mut observed = RawReply {
                    prevent_default: reply.prevent_default,
                    capture: reply.capture,
                };
                callback(scene, raw, &mut observed);
                reply.prevent_default |= observed.prevent_default;
                // A native default (e.g. range dragging) may request capture
                // only when dispatch did not already request or release it.
                reply.capture = reply.capture.or(observed.capture);
            }
            reply
        });
    }
}
fn point([x, y]: [f64; 2], scale: f64, m: ui::ActivationModifiers) -> Pointer {
    Pointer {
        client_x: x / scale,
        client_y: y / scale,
        modifiers: Modifiers {
            shift_key: m.shift,
            ctrl_key: m.ctrl,
            alt_key: m.alt,
            meta_key: m.meta,
        },
        ..Default::default()
    }
}
impl InputTree {
    /// DOM selection offsets count UTF-16 code units. Preserve direction independently.
    pub fn selection(scene: &ui::Scene, h: Handle) -> Option<(usize, usize, bool)> {
        let editor = scene.editor(h)?;
        let [a, b] = editor.selection_offsets();
        let units = |n| editor.text().get(..n).map(|s| s.encode_utf16().count());
        Some((units(a.min(b))?, units(a.max(b))?, a > b))
    }
    fn fire(&self, el: Element, kind: Kind, data: Data, cancelable: bool) -> bool {
        let event = Event::new(kind, data, true, cancelable).expect("input event contract");
        let result = if kind == Kind::Click {
            self.router.click(el, &event)
        } else if kind == Kind::Dblclick {
            self.router.double_click(el, &event)
        } else {
            self.router.dispatch(el, &event)
        };
        result.is_ok_and(|o| o.default_prevented || !o.target_alive)
    }
    pub fn install_editor(self: &Rc<Self>, scene: &mut ui::Scene) {
        use ui::Edit::*;
        let tree = self.clone();
        let pending = Rc::new(RefCell::new(None));
        let before = pending.clone();
        // @composition_start_hook
        scene.on_edit_preview(move |s, h, cmd| {
            *before.borrow_mut() = None;
            let (Some(el), Some(editor)) = (tree.element(h), s.editor(h)) else {
                return false;
            };
            let composing = editor.composing();
            let redacted = editor.is_password();
            let safe = |v: &String| if redacted { String::new() } else { v.clone() };
            let selection = editor.selection_offsets();
            *before.borrow_mut() = Some((el, selection, composing, None));
            if editor.is_read_only() {
                return false;
            }
            let (input_type, data) = match cmd {
                Preedit(text, _) => {
                    if !composing && text.is_empty() {
                        return false;
                    }
                    if !composing && !(/* @can_cancel_composition */false) {
                        tree.fire(
                            el,
                            Kind::Compositionstart,
                            Data::Composition(String::new()),
                            true,
                        );
                    }
                    tree.fire(
                        el,
                        Kind::Compositionupdate,
                        Data::Composition(safe(text)),
                        false,
                    );
                    return false;
                }
                // @search_preview
                Cancel => return false,
                Type(s) if s == "\n" && editor.is_multiline() => ("insertLineBreak", None),
                Type(s) => ("insertText", Some(safe(s))),
                Commit(s) if composing => ("insertCompositionText", Some(safe(s))),
                Commit(s) => ("insertText", Some(safe(s))),
                Paste(s) => ("insertFromPaste", Some(safe(s))),
                Cut => ("deleteByCut", None),
                Backspace => ("deleteContentBackward", None),
                Delete => ("deleteContentForward", None),
                Undo => ("historyUndo", None),
                Redo => ("historyRedo", None),
                _ => return false,
            };
            let mut payload = Data::Input {
                target_value: None,
                data: if redacted { None } else { data },
                input_type: input_type.to_owned(),
                is_composing: composing,
            };
            // Delegation can be the only listener. Resolve it once per actual
            // edit instead of scanning all mounted editors on every update.
            if !redacted
                && !tree.changes.borrow().contains_key(&el)
                && tree
                    .router
                    .listens_on_path(el, &[Kind::Input, Kind::Change])
            {
                tree.watch_change(el);
            }
            if !redacted
                && let Some(state) = tree.changes.borrow_mut().get_mut(&el)
                && state.edited.as_deref() != Some(editor.text())
            {
                state.baseline = editor.text().to_owned();
                state.edited = None;
            }
            *before.borrow_mut() = Some((el, selection, composing, Some(payload.clone())));
            if !tree.router.listens_on_path(el, &[Kind::Beforeinput]) {
                return false;
            }
            if !redacted && let Data::Input { target_value, .. } = &mut payload {
                *target_value = Some(Rc::from(editor.text()));
            }
            tree.fire(el, Kind::Beforeinput, payload, !composing)
        });
        let tree = self.clone();
        scene.on_edit_result(move |s, h, cmd, outcome| {
            let Some((el, prior, composing, data)) = pending.borrow_mut().take() else {
                return;
            };
            if tree.element(h) != Some(el) {
                return;
            }
            let Some(editor) = s.editor(h) else { return };
            // @search_result
            if matches!(outcome, ui::EditOutcome::Changed)
                && let Some(mut data) = data
            {
                if !editor.is_password()
                    && let Some(state) = tree.changes.borrow_mut().get_mut(&el)
                    && let Data::Input { target_value, .. } = &mut data
                {
                    let text: Rc<str> = editor.text().into();
                    *target_value = Some(text.clone());
                    state.edited = Some(text);
                    state.unhandled = true;
                }
                tree.fire(el, Kind::Input, data, false);
            }
            if composing && !editor.composing() {
                let text = match cmd {
                    Commit(v)
                        if !editor.is_password()
                            && !matches!(outcome, ui::EditOutcome::Prevented) =>
                    {
                        v.clone()
                    }
                    _ => String::new(),
                };
                tree.fire(el, Kind::Compositionend, Data::Composition(text), false);
            }
            let next = editor.selection_offsets();
            if !tree.selection_observed.get() && prior != next {
                if next[0] != next[1] {
                    tree.fire(el, Kind::Select, Data::Base, false);
                }
                tree.fire(el, Kind::Selectionchange, Data::Base, false);
            }
        });
    }
}
/// Queue during the native clock callback. A first sample can precede play_motion returning its ID.
#[derive(Default)]
pub struct MotionQueue {
    samples: Rc<RefCell<Vec<ui::MotionEvent>>>,
    tracks: std::collections::BTreeMap<ui::ClockId, CssTrack>,
}
struct CssTrack {
    element: Element,
    target: Element,
    pseudo: &'static str,
    name: String,
    transition: bool,
    last: Option<ui::MotionEvent>,
}
impl MotionQueue {
    pub fn install(&self, scene: &mut ui::Scene) {
        let samples = self.samples.clone();
        scene.on_motion_event(move |event| samples.borrow_mut().push(event));
    }
    pub fn track(&mut self, id: ui::ClockId, element: Element, name: String, transition: bool) {
        self.track_origin(id, element, name, transition, None)
    }
    pub fn track_origin(
        &mut self,
        id: ui::ClockId,
        element: Element,
        name: String,
        transition: bool,
        origin: Option<(Element, &'static str)>,
    ) {
        let (target, pseudo) = origin.unwrap_or((element, ""));
        self.tracks.entry(id).or_insert(CssTrack {
            element,
            target,
            pseudo,
            name,
            transition,
            last: None,
        });
    }
    pub fn flush_removed(&mut self, tree: &InputTree, scene: &ui::Scene) {
        if !self
            .samples
            .borrow()
            .iter()
            .any(|e| e.kind == ui::MotionEventKind::Removed)
        {
            return;
        }
        // Detaching a subtree preserves its internal capture and bubble paths.
        // Other clocks may not have been associated with their CSS names yet.
        let removed: std::collections::HashSet<_> = tree
            .elements
            .borrow()
            .iter()
            .filter_map(|(&h, &(el, _))| scene.properties(h).is_err().then_some(el))
            .collect();
        let mut terminal = vec![];
        self.samples.borrow_mut().retain(|e| {
            if let Some(el) = tree.element(e.owner)
                && removed.contains(&el)
            {
                tree.router.detach_branch(el, &removed);
                terminal.push(*e);
                false
            } else {
                true
            }
        });
        self.dispatch_samples(tree, terminal);
    }
    pub fn flush(&mut self, tree: &InputTree) {
        let samples = std::mem::take(&mut *self.samples.borrow_mut());
        self.dispatch_samples(tree, samples);
    }
    fn dispatch_samples(&mut self, tree: &InputTree, samples: Vec<ui::MotionEvent>) {
        use ui::{MotionEventKind as Cause, MotionPhase as Phase};
        for e in samples {
            let Some(t) = self.tracks.get_mut(&e.id) else {
                continue;
            };
            if tree.element(e.owner) != Some(t.element) {
                self.tracks.remove(&e.id);
                continue;
            }
            let send = |animation, transition, ns: u128| {
                let elapsed_time = ns as f64 / 1e9;
                let (kind, data) = if t.transition {
                    (
                        transition,
                        Data::Transition {
                            property_name: t.name.clone(),
                            elapsed_time,
                            pseudo_element: t.pseudo.into(),
                        },
                    )
                } else {
                    (
                        animation,
                        Data::Animation {
                            animation_name: t.name.clone(),
                            elapsed_time,
                            pseudo_element: t.pseudo.into(),
                        },
                    )
                };
                tree.fire(t.target, kind, data, false);
            };
            let start = (e.timing.delay_ns.saturating_neg().max(0) as u128).min(e.active_ns);
            if t.last.is_none() && t.transition {
                send(Kind::Animationstart, Kind::Transitionrun, start);
            }
            let previous = t.last.map(|sample| sample.phase);
            if !matches!(e.kind, Cause::Sample) {
                if previous != Some(Phase::After) {
                    send(Kind::Animationcancel, Kind::Transitioncancel, e.active_ns);
                }
                self.tracks.remove(&e.id);
                continue;
            }
            // CSS Animations 2, event dispatch: compare sampled phases. A long
            // frame must not replay unsampled iterations or produce an unbounded loop.
            match (previous, e.phase) {
                (None | Some(Phase::Before), Phase::Active | Phase::After) => {
                    send(Kind::Animationstart, Kind::Transitionstart, start);
                    if e.phase == Phase::After {
                        send(Kind::Animationend, Kind::Transitionend, e.active_ns);
                    }
                }
                (Some(Phase::Active), Phase::After) => {
                    send(Kind::Animationend, Kind::Transitionend, e.active_ns)
                }
                (Some(Phase::Active), Phase::Active) if !t.transition => {
                    let prev = t.last.unwrap();
                    let old = prev.active_ns.checked_div(prev.timing.duration.as_nanos());
                    let period = e.timing.duration.as_nanos();
                    if let (Some(old), Some(new)) = (old, e.active_ns.checked_div(period))
                        && old != new
                    {
                        let boundary = new + u128::from(old > new);
                        send(
                            Kind::Animationiteration,
                            Kind::Transitionend,
                            boundary.saturating_mul(period),
                        );
                    }
                }
                (Some(Phase::Active), Phase::Before) => {
                    send(Kind::Animationend, Kind::Transitionend, start)
                }
                (Some(Phase::After), Phase::Active | Phase::Before) => {
                    send(
                        Kind::Animationstart,
                        Kind::Transitionstart,
                        t.last.unwrap().active_ns,
                    );
                    if e.phase == Phase::Before {
                        send(Kind::Animationend, Kind::Transitionend, start);
                    }
                }
                _ => {}
            }
            // A finished clock remains in the CSS player list until removed.
            // Retain its phase to suppress duplicate ends and spurious cancellation.
            t.last = Some(e);
        }
    }
}

/// Remember direction and identity, never selected text. One pending task per
/// logical target until the host has delivered the input and composition events.
#[derive(Default)]
struct Selections {
    offsets: HashMap<Element, [usize; 2]>,
    pending: Vec<(Element, bool, bool)>,
    drag: Option<(Element, bool)>,
    released: Vec<Element>,
}
impl Selections {
    fn prune(&mut self, router: &Router) {
        self.drag = self.drag.filter(|(at, _)| router.mounted(*at));
        self.released.retain(|at| router.mounted(*at));
    }
    fn queue(&mut self, el: Element, editor: bool, mut selected: bool) {
        if let Some((owner, nonempty)) = &mut self.drag
            && *owner == el
        {
            *nonempty = selected;
            selected = false;
        }
        if let Some(previous) = self.pending.iter_mut().find(|(at, _, _)| *at == el) {
            previous.2 |= selected;
        } else {
            self.pending.push((el, editor, selected));
        }
    }
}
impl InputTree {
    pub fn flush_selection(&self) {
        let (batch, released) = {
            let mut q = self.selections.borrow_mut();
            (
                std::mem::take(&mut q.pending),
                std::mem::take(&mut q.released),
            )
        };
        for (target, editor, selected) in batch {
            if !self.router.mounted(target) {
                continue;
            }
            if selected {
                self.fire(target, Kind::Select, Data::Base, false);
            }
            let event = Event::new(Kind::Selectionchange, Data::Base, editor, false).unwrap();
            let _ = self.router.dispatch(target, &event);
        }
        for target in released {
            if self.router.mounted(target) {
                self.fire(target, Kind::Select, Data::Base, false);
            }
        }
    }
}
