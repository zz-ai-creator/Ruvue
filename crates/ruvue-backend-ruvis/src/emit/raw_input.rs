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
    eager_model: bool,
    baseline: String,
    dirty: bool,
    // A consumed once listener (or a stopped event) did not submit a value
    // to the model. The native editor owns that edit until a new write.
    unhandled: bool,
}
impl TextChanges {
    // Capture the old value before the editor mutates. A veto or a no-op
    // never arms change, so the next edit can sample a new baseline.
    fn preview(&mut self, value: &str) {
        if !self.dirty {
            value.clone_into(&mut self.baseline);
        }
    }
    fn edited(&mut self, text: &str, revised: bool) {
        // A user edit back to the starting value ends the pending change.
        // A script assignment alone must not discard that edit history.
        self.dirty = (revised || self.dirty) && text != self.baseline;
        self.unhandled |= revised;
    }
}
type RawObserver = Rc<dyn Fn(&ui::Scene, &RawInput, &mut RawReply)>;
#[derive(Default)]
pub struct InputTree {
    // Prefix already delivered by the DOM while the native scene is read-only.
    published_focus: RefCell<Vec<(u64, Element, bool)>>,
    publishing_focus: std::cell::Cell<bool>,
    // Project disabled changes before publishing the default down focus.
    pub pending_down_focus: std::cell::Cell<bool>,
    raw_observer: RefCell<Option<RawObserver>>,
    pub router: Router,
    search_tasks: RefCell<Vec<Element>>,
    changes: RefCell<HashMap<Element, TextChanges>>,
    writes: RefCell<Vec<(u64, Element, Handle, String)>>,
    key_assignments: RefCell<Vec<(u64, Element, Handle)>>,
    // A plain v-model may have no DOM listener and no router Element.
    // Handle identity also survives physical reparenting.
    assigned_values: RefCell<HashMap<Handle, String>>,
    selections: RefCell<Selections>,
    selectable_text: RefCell<std::collections::HashSet<Handle>>,
    selection_observed: std::cell::Cell<bool>,
    activations: Activations,
    drag_source: RefCell<Option<(ui::DragOffer, Rc<DragSession>)>>,
    drag_scale: std::cell::Cell<f64>,
    drag_modifiers: std::cell::Cell<ui::ActivationModifiers>,
    drag_defaults: RefCell<HashMap<Handle, (bool, String)>>,
    last_release: std::cell::Cell<Option<Pointer>>,
    mouse_hit: std::cell::Cell<Option<(Element, Pointer)>>,
    focus: std::cell::Cell<Option<Element>>,
    elements: RefCell<HashMap<Handle, Element>>,
    // Only pseudo-elements and other retargeted nodes have a distinct input owner.
    // Keying by Element preserves that owner across physical handle changes.
    owners: RefCell<HashMap<Element, Element>>,
    // Native hit testing walks handle -> element. Build the inverse only when
    // an editor, capture or DOM operation needs it, then keep it in sync.
    reverse: std::cell::OnceCell<RefCell<HashMap<Element, Handle>>>,
}
// The listener port services queries on the UI thread before this borrow ends.
super::events::scoped_thread_local!(static INPUT_SCENE: ui::Scene);
// During compositionupdate and beforeinput the old preedit is the range
// about to be replaced. Other events see the IME cursor in the displayed text.
super::events::scoped_thread_local!(static REPLACING: Element);
super::events::scoped_thread_local!(static PROVISIONAL: Event);
pub fn provisional(event:&Event)->bool {
    PROVISIONAL.is_set() && PROVISIONAL.with(|active|std::ptr::eq(active,event))
}
pub fn preedit_range(editor:&ui::Editor, replacing:bool)->Option<[usize;2]> {
    let state:Option<([usize;2],Option<[usize;2]>)>=/* @preedit_offsets */None;
    let (range,selection)=state?;
    Some(if replacing {range} else {selection.unwrap_or([range[1];2])})
}
pub fn editor_empty(h: Handle) -> Option<bool> {
    if !INPUT_SCENE.is_set() {return None}
    INPUT_SCENE.with(|scene| scene.editor(h).map(|editor|editor.text().is_empty()))
}
impl InputTree {
    fn pending_value(&self, el: Element) -> Option<String> {
        self.writes.borrow().iter().rev().find(|v|v.1==el).map(|v|v.3.clone())
    }
    pub fn request_value(&self, id: u64, el: Element, value: String) -> bool {
        if !INPUT_SCENE.is_set() || !self.router.mounted(el) {return false}
        // A pending native edit must not apply to the old value and then
        // disappear behind this write. Only post-edit callbacks can replace it.
        if REPLACING.is_set() && REPLACING.with(|at| *at == el) {return false}
        let Some(h)=self.current_handle(el) else{return false};
        INPUT_SCENE.with(|scene| {
            let Some(editor)=scene.editor(h).filter(|e|!e.is_password()) else{return false};
            // Project the same normalized string that will be committed
            // once the immutable native preview borrow ends.
            let mut value=value;
            if editor.is_multiline() {
                value=value.replace("\r\n","\n").replace(['\r','\u{2028}','\u{2029}'],"\n");
                value.retain(|c|c=='\n' || !c.is_control());
            } else {
                value.retain(|c|!c.is_control() && !matches!(c,'\u{2028}'|'\u{2029}'));
            }
            let mut writes = self.writes.borrow_mut();
            let echo = writes.iter().rev().find(|v| v.1 == el && v.2 == h)
                .map_or_else(|| editor.display_text() == value, |v| v.3 == value);
            if echo { return true }
            if writes.len() >= 256 || writes.iter().map(|v|v.3.len()).sum::<usize>() + value.len() > 1_048_576 {
                return false
            }
            // Normalization can drop most of a large string. Keep only the
            // bytes counted by the queue limit, not the input allocation.
            writes.push((id, el, h, value.into_boxed_str().into_string()));
            true
        })
    }
    // Drain only the current key target before native keyboard defaults. Other
    // assignments still require the normal mutable-scene checkpoint.
    fn key_writes(&self, h: Handle) -> Vec<String> {
        let mut writes = self.writes.borrow_mut();
        let mut batch = Vec::new();
        if writes.is_empty() {return batch}
        let Some(el) = self.element(h) else {return batch};
        // Keep the intermediate assignments. A -> B -> A still collapses
        // the selection and ends an active composition.
        writes.retain_mut(|(id, at, handle, text)| {
            if *at != el || *handle != h {return true}
            if batch.is_empty() { self.key_assignments.borrow_mut().push((*id, el, h)); }
            batch.push(std::mem::take(text));
            false
        });
        if let Some(value) = batch.last() {
            self.record_assignment(h, value.clone());
        }
        batch
    }
    pub fn take_key_assignments(&self) -> Vec<(u64, Element, Handle)> {
        std::mem::take(&mut *self.key_assignments.borrow_mut())
    }
    pub fn take_writes(&self) -> Vec<(u64, Element, Handle, String)> {
        std::mem::take(&mut *self.writes.borrow_mut())
    }
    pub fn record_assignment(&self, h: Handle, value: String) {
        // A script can replace the draft without ending a user edit.
        if let Some(el) = self.element(h) {
            self.handled_edit(el);
        }
        self.assigned_values.borrow_mut().insert(h, value);
    }
    pub fn assigned(&self, h: Handle, text: Option<&str>) -> bool {
        let mut assigned = self.assigned_values.borrow_mut();
        let Some(value) = assigned.get(&h) else {return false};
        if Some(value.as_str()) == text {return true}
        assigned.remove(&h);
        false
    }
    pub fn editor_value(&self, el: Element) -> Option<String> {
        if let Some(value)=self.pending_value(el) {return Some(value)}
        let h = self.current_handle(el)?;
        if !INPUT_SCENE.is_set() { return None }
        INPUT_SCENE.with(|scene| scene.editor(h).filter(|e| !e.is_password()).map(|e| e.display_text()))
    }
    pub fn editor_selection(&self, el: Element, text: bool) -> super::ListenerWebValue {
        use super::ListenerWebValue as V;
        if let Some(value)=self.pending_value(el) {
            return if text {V::Text(String::new())} else {V::Selection([value.encode_utf16().count();2])}
        }
        let Some(h) = self.current_handle(el) else { return V::Missing };
        if !INPUT_SCENE.is_set() { return V::Missing }
        INPUT_SCENE.with(|scene| {
            let Some(editor) = scene.editor(h).filter(|e| !e.is_password()) else { return V::Missing };
            let replacing=REPLACING.is_set() && REPLACING.with(|target| *target==el);
            if let Some(mut range)=preedit_range(editor,replacing) {
                let display=editor.display_text();
                range.sort();
                if text {return V::Text(display[range[0]..range[1]].to_owned())}
                return V::Selection(range.map(|i|display[..i].encode_utf16().count()))
            }
            if text { return V::Text(editor.selected().into()) }
            let mut offsets = editor.selection_offsets().map(|i| editor.text()[..i].encode_utf16().count());
            offsets.sort();
            V::Selection(offsets)
        })
    }
    pub fn box_size(&self, el: Element, client:bool) -> Option<[f32;2]> {
        let h = self.current_handle(el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::css_box_size(scene,h,client))
    }
    pub fn scroll_width(&self, el: Element) -> Option<f64> {
        let h = self.current_handle(el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::css_scroll_width(scene,h))
    }
    pub fn scroll_height(&self, el: Element) -> Option<f64> {
        let h = self.current_handle(el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::css_scroll_height(scene,h))
    }
    pub fn overlay_geometry(&self, el: Element) -> Option<ruvue_runtime::app::OverlayGeometry> {
        let h = self.current_handle(el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::placed_overlay(scene,h))
    }
    pub fn selected_overlay_candidate(&self, el: Element) -> Option<super::ListenerOverlaySelection> {
        let h = self.current_handle(el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::chosen_overlay(scene, h))
    }
    pub fn client_rect(&self, el: Element) -> Option<[f32;4]> {
        let h = self.current_handle(el)?;
        if !INPUT_SCENE.is_set() {return None}
        INPUT_SCENE.with(|scene| super::client_bounds(scene, h))
    }
    pub fn drag_defaults_remove(&self, h: Handle) {
        self.drag_defaults.borrow_mut().remove(&h);
    }
    pub fn reserve_elements(&self, count: usize) {
        let mut elements = self.elements.borrow_mut();
        let extra = count.saturating_sub(elements.len());
        elements.reserve(extra);
        if let Some(reverse) = self.reverse.get() {
            let mut reverse = reverse.borrow_mut();
            let extra = count.saturating_sub(reverse.len());
            reverse.reserve(extra);
        }
    }
    pub fn mount(&self, h: Handle, parent: Option<Element>) -> Result<Element, Error> {
        if let Some(prev) = self.element(h) {
            return Ok(prev);
        }
        let el = self.router.mount(parent)?;
        self.elements.borrow_mut().insert(h, el);
        if let Some(reverse) = self.reverse.get() {
            reverse.borrow_mut().insert(el, h);
        }
        Ok(el)
    }
    pub fn element(&self, h: Handle) -> Option<Element> {
        self.elements.borrow().get(&h).copied()
    }
    pub fn input_target(&self, h: Handle) -> Option<Element> {
        let el = self.element(h)?;
        Some(self.owners.borrow().get(&el).copied().unwrap_or(el))
    }
    pub fn retarget_input(&self, h: Handle, owner: Element) {
        if let Some(el) = self.element(h) {
            if el == owner {
                self.owners.borrow_mut().remove(&el);
            } else {
                self.owners.borrow_mut().insert(el, owner);
            }
        }
    }
    /// Mirror only the selectable text leaves installed by the layout pass.
    pub fn selectable_text(&self, h: Handle, enabled: bool) {
        let mut leaves = self.selectable_text.borrow_mut();
        if enabled {
            leaves.insert(h);
        } else {
            leaves.remove(&h);
        }
    }
    pub fn current_handle(&self, el: Element) -> Option<Handle> {
        self.reverse.get_or_init(|| {
            RefCell::new(self.elements.borrow().iter().map(|(&h, &at)| (at, h)).collect())
        }).borrow().get(&el).copied()
    }
    pub fn rebind_handle(&self, old: Handle, new: Handle) -> Option<Element> {
        let mut elements = self.elements.borrow_mut();
        let el = *elements.get(&old)?;
        let mut reverse = self.reverse.get().map(RefCell::borrow_mut);
        if elements.contains_key(&new)
            || reverse.as_ref().is_some_and(|map| map.get(&el) != Some(&old))
            || !self.router.mounted(el)
        {
            return None;
        }
        // The layout pass recomputes eligibility for the replacement handle.
        self.selectable_text(old, false);
        elements.remove(&old);
        elements.insert(new, el);
        if let Some(map) = &mut reverse {
            map.insert(el, new);
        }
        Some(el)
    }
    pub fn remove(&self, h: Handle) {
        self.selectable_text(h, false);
        let Some(at) = self.elements.borrow_mut().remove(&h) else {
            return;
        };
        self.owners.borrow_mut().remove(&at);
        if let Some(reverse) = self.reverse.get() {
            reverse.borrow_mut().remove(&at);
        }
        self.writes.borrow_mut().retain(|v| v.1 != at);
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
        // The router unmounts an entire branch at once. Retire descendants
        // from all indexes before their physical handles can be reused.
        let mut owners = self.owners.borrow_mut();
        let mut reverse = self.reverse.get().map(RefCell::borrow_mut);
        self.elements.borrow_mut().retain(|_, el| {
            if self.router.mounted(*el) {
                return true;
            }
            owners.remove(el);
            if let Some(map) = &mut reverse {
                map.remove(el);
            }
            false
        });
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
    pub fn discard_assignment(&self, h: Handle) {
        self.assigned_values.borrow_mut().remove(&h);
    }
    pub fn reset_editor(&self, h: Handle) {
        self.discard_assignment(h);
        if let Some(el) = self.element(h)
            && let Some(state) = self.changes.borrow_mut().get_mut(&el)
        {
            *state = TextChanges { eager_model: state.eager_model, ..TextChanges::default() };
        }
    }
    pub fn watch_change(&self, el: Element, eager_model: bool) {
        self.changes.borrow_mut().entry(el).or_default().eager_model |= eager_model;
    }
    // A focus transfer commits the existing preedit without inserting it again.
    // Only Vue's eager text model requests an input notification on compositionend.
    fn transfer_composition(&self, scene: &ui::Scene, h: Handle, data: &str, changed: bool, prior: &str) {
        let (Some(el), Some(editor)) = (self.element(h), scene.editor(h)) else { return };
        let text = editor.text();
        let eager_model = self.changes.borrow_mut().get_mut(&el).is_some_and(|state| {
            state.preview(prior);
            state.edited(text, changed);
            state.eager_model
        });
        if changed {
            self.discard_assignment(h);
        }
        self.fire(el, Kind::Compositionend, Data::Composition(data.into()), false);
        if eager_model && self.router.mounted(el) {
            self.fire(el, Kind::Input, Data::Input {
                target_value: Some(self.pending_value(el).as_deref().unwrap_or(text).into()),
                input_type: String::new(),
                is_composing: false,
                data: None,
            }, false);
        }
    }
    fn commit_text(&self, scene: &ui::Scene, el: Element, enter: bool) {
        if self.changes.borrow().is_empty() {
            return;
        }
        let Some(h) = self.current_handle(el) else {
            return;
        };
        let Some(editor) = scene.editor(h) else {
            return;
        };
        if editor.is_password() || (enter && (editor.is_multiline() || editor.composing())) {
            return;
        }
        let baseline = {
            let mut changes = self.changes.borrow_mut();
            let Some(state) = changes.get_mut(&el) else {
                return;
            };
            if !std::mem::take(&mut state.dirty) {
                return;
            }
            std::mem::take(&mut state.baseline)
        };
        // An Enter listener may have written a value that is still queued
        // until the native key preview returns. Match its DOM projection.
        let pending = self.pending_value(el);
        let text = pending.as_deref().unwrap_or_else(|| editor.text());
        if text == baseline {
            return;
        }
        // A blur can commit outside raw input. Keep the editor available to
        // change listeners for the duration of synchronous dispatch.
        INPUT_SCENE.set(scene, || {
            self.fire(el, Kind::Change, Data::TextCommit(text.to_string()), false);
        });
    }
    pub fn flush_search(&self, scene: &ui::Scene) {
        let queued = std::mem::take(&mut *self.search_tasks.borrow_mut());
        for el in queued {
            let Some(h) = self.current_handle(el) else { continue };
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
        self.transfer_steps(scene, next)
    }
    fn transfer_steps(
        &self,
        scene: &ui::Scene,
        next: Option<Element>,
    ) -> impl DoubleEndedIterator<Item = (Element, Option<Element>, Kind)> {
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
        if !self.published_focus.borrow().is_empty() {
            return;
        }
        INPUT_SCENE.set(scene, || {
            for (at, other, kind) in self.focus_steps(scene) {
                self.fire_focus(at, other, kind);
            }
        });
    }

    // The worker has returned its listener borrow. Settle DOM notifications
    // before the outer event advances to its next listener. The native focus
    // mutation still requires a mutable Scene after the raw callback.
    pub fn publish_focus(
        &self,
        pending: &RefCell<Vec<(u64, Element, bool)>>,
        kind: Kind,
    ) {
        if !(/* @publish_focus */ false) || !matches!(kind, Kind::Keydown | Kind::Keyup | Kind::Click)
            || self.pending_down_focus.get()
            || !INPUT_SCENE.is_set()
            || pending.borrow().is_empty()
            || self.publishing_focus.replace(true)
        {
            return;
        }
        struct Reset<'a>(&'a std::cell::Cell<bool>);
        impl Drop for Reset<'_> {
            fn drop(&mut self) { self.0.set(false); }
        }
        let _reset = Reset(&self.publishing_focus);
        INPUT_SCENE.with(|scene| {
            // Finish composition with a mutable Scene before publishing blur.
            if scene.focused().and_then(|h| scene.editor(h)).is_some_and(|e| e.composing()) {
                return;
            }
            self.drain_focus_requests(scene, pending, |scene, id, el, focus| {
                let h = self.current_handle(el)?;
                if !self.router.mounted(el) || (focus && !(/* @listener_eligible */ false)) {
                    return None;
                }
                if !focus && self.active_element() != Some(el) { return None }
                self.published_focus.borrow_mut().push((id,el,focus));
                Some(self.transfer_steps(scene, focus.then_some(el)).collect())
            });
        });
    }

    pub fn apply_focus_requests(
        &self,
        scene: &mut ui::Scene,
        pending: &RefCell<Vec<(u64, Element, bool)>>,
        resolve: impl Fn(u64) -> Option<Handle>,
    ) {
        let apply = |scene: &mut ui::Scene, id, el, focus: bool| {
            let Some(h) = resolve(id) else { return false };
            if self.element(h) != Some(el) { return false }
            if focus {
                scene.focus_preserving_modality(h).is_ok()
            } else {
                /* @apply_element_blur */ false
            }
        };
        let published = std::mem::take(&mut *self.published_focus.borrow_mut());
        if !published.is_empty() {
            for (id,el,focus) in published {
                apply(scene,id,el,focus);
            }
            // A target may have been removed or disabled during a listener.
            self.sync_focus(scene);
        }
        self.drain_focus_requests(scene, pending, |scene, id,el,focus| {
            apply(scene,id,el,focus).then(||self.focus_steps(scene).collect())
        });
    }

    fn drain_focus_requests<S: std::ops::Deref<Target = ui::Scene>>(
        &self,
        mut scene: S,
        pending: &RefCell<Vec<(u64, Element, bool)>>,
        mut transfer: impl FnMut(&mut S, u64, Element, bool) -> Option<Vec<(Element, Option<Element>, Kind)>>,
    ) {
        enum Step {
            Request(u64, Element, bool),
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
                        .map(|(id, el, focus)| Step::Request(id, el, focus)),
                );
            }
            let Some(step) = stack.pop() else { break };
            match step {
                Step::Request(id, el, focus) => {
                    let Some(events) = transfer(&mut scene,id,el,focus) else { continue };
                    let mut steps = events.into_iter().rev().peekable();
                    if steps.peek().is_some() {
                        generation += 1;
                        stack
                            .extend(steps.map(|(at, other, kind)| {
                                Step::Notify(generation, at, other, kind)
                            }));
                    }
                }
                // The listener can read the editor during both preview and
                // deferred focus. Release the borrow before a redirect.
                Step::Notify(seq, at, other, kind) => INPUT_SCENE.set(&scene, || {
                    if seq == generation {
                        self.fire_focus(at, other, kind);
                    } else if matches!(kind, Kind::Blur | Kind::Focusout) {
                        self.fire_focus(at, None, kind);
                    }
                }),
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
    pub fn has_mouse_target(&self) -> bool {
        self.mouse_hit.get().is_some()
    }
    // A layout change may move the target under a stationary mouse. Share
    // its last boundary with raw dispatch so a later move cannot enter twice.
    pub fn reconcile_mouse(&self, scene: &ui::Scene, hit: impl FnOnce() -> Option<Handle>) {
        let Some((old, mut p)) = self.mouse_hit.get() else { return };
        if p.buttons != 0 || self.router.pending_capture(p.pointer_id).is_some() {
            return;
        }
        let tree = self;
        let h = hit();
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
        let mut touches = ActiveTouches::default();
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
                // A canceled click still reached its listener even though the
                // renderer suppresses the native default activation on release.
                let canceled = activation.primary_click(at, p);
                if canceled {
                    activation.activations.actionable.set(true);
                }
                return canceled;
            }
            p.button = 0;
            p.client_x = p.client_x.floor();
            p.client_y = p.client_y.floor();
            activation.fire(at, Kind::Click, Data::Pointer(p), true)
        }));
        let observer = self.clone();
        let mut route = move |scene: &ui::Scene, raw: &RawInput| {
            tree.pending_down_focus.set(false);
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
                    let composing = scene.editor(*target).is_some_and(|editor| editor.composing());
                    let data = Data::Keyboard(Key {
                        key: if event.key == "Space" {
                            " ".into()
                        } else {
                            event.key.clone()
                        },
                        code: code.clone().unwrap_or_default(),
                        location: Key::physical_location(code.as_deref().unwrap_or_default()),
                        repeat: event.repeat,
                        is_composing: composing,
                        modifiers: Modifiers {
                            ctrl_key: event.ctrl,
                            alt_key: event.alt,
                            meta_key: event.meta,
                            shift_key: event.shift,
                        },
                    });
                    let kind = if event.pressed {Kind::Keydown} else {Kind::Keyup};
                    let value = scene.editor(*target)
                        .filter(|e| !e.is_password() && tree.router.listens_on_path(el, &[kind]))
                        .map(|e| e.display_text());
                    let ev = Event::new(kind, data, true, true).unwrap().with_editor_value(value);
                    reply.prevent_default = tree
                        .router
                        .dispatch(el, &ev)
                        .is_ok_and(|o| o.default_prevented);
                    if composing {
                        // The editor owns the key until composition ends.
                        return reply;
                    }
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
                    // Only the activation from this pointer edge may consume its fallback.
                    tree.activations.fallback.set(None);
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
                    if contact.device == PointerDevice::Touch {
                        reply.prevent_default |= touches.dispatch(
                            &tree, contact.phase, el, p, contact.pressure.unwrap_or(0.),
                        );
                    }
                    // A primary contact reaches the same document selection default
                    // as mouse Down. For a mouse, compatibility mousedown runs first.
                    let starts_selection = || {
                        matches!(contact.phase, Edge::Start)
                            && *is_primary
                            && (!mouse || *button == 0)
                            && hit.is_some_and(|h| tree.selectable_text.borrow().contains(&h))
                            && scene.text_selection().is_none_or(|s| s.anchor == s.caret)
                            && tree.fire(el, Kind::Selectstart, Data::Base, true)
                    };
                    if !mouse && !reply.prevent_default {
                        reply.prevent_default = starts_selection();
                    }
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
                        if !reply.prevent_default {
                            reply.prevent_default = starts_selection();
                        }
                        tree.pending_down_focus.set(
                            *button == 0
                                && matches!(contact.phase, Edge::Start)
                                && !reply.prevent_default,
                        );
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
                            }
                            Edge::End if *button == 0 => {
                                if scene.drag_offer().is_some() {
                                    candidates.pending.set(None);
                                } else if let Some(press) = candidates.pending.get()
                                    && (!press.native || reply.prevent_default || (
                                        // Ruvis activates the captured control only on a matching
                                        // release. A cross-control release still has a DOM target.
                                        press.at != dest && hit.is_some()
                                        && scene.captured().is_some_and(|h| {
                                            let [x, y] = contact.position;
                                            scene.hit_test(x as i32, y as i32) != Some(h)
                                                && scene.editor(h).is_none()
                                        })
                                    ))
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
                        let active = scene.pointer_capture(contact.id);
                        let dest = tree.router.pending_capture(id).and_then(|at| {
                            // Implicit touch capture normally uses the current hit.
                            // Recheck identity after dispatch, including rebinds.
                            active.filter(|&h| tree.element(h) == Some(at))
                                .or_else(|| hit.filter(|&h| tree.element(h) == Some(at)))
                                .or_else(|| tree.current_handle(at))
                        });
                        if active != dest {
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
// Touch targets are fixed at contact start, independently of PointerEvent capture.
// Ruvis supplies one changed contact per sample. Keep start order for active lists.
#[derive(Default)]
struct ActiveTouches {
    active: Vec<(Touch, bool)>,
}
impl ActiveTouches {
    fn dispatch(&mut self, tree: &InputTree, phase: Edge, hit: Element, p: Pointer, force: f32) -> bool {
        self.active.retain(|(t, _)| tree.router.mounted(t.target));
        let id = p.pointer_id;
        let pos = self.active.iter().position(|(t, _)| t.identifier == id);
        let (target, vetoed) = match (phase, pos) {
            (Edge::Start, None) if tree.router.mounted(hit) => (hit, false),
            (Edge::Start, _) | (_, None) => return false,
            (_, Some(i)) => (self.active[i].0.target, self.active[i].1),
        };
        let touch = Touch {
            identifier: id,
            target,
            client_x: p.client_x,
            client_y: p.client_y,
            page_x: p.client_x,
            page_y: p.client_y,
            screen_x: p.client_x,
            screen_y: p.client_y,
            force,
        };
        let (kind, index) = match phase {
            Edge::Start => {
                self.active.push((touch, false));
                (Kind::Touchstart, Some(self.active.len() - 1))
            }
            Edge::Move => {
                self.active[pos.unwrap()].0 = touch;
                (Kind::Touchmove, pos)
            }
            Edge::End | Edge::Cancel => {
                self.active.remove(pos.unwrap());
                (if matches!(phase, Edge::End) { Kind::Touchend } else { Kind::Touchcancel }, None)
            }
        };
        let data = TouchData {
            touches: self.active.iter().map(|&(t, _)| t).collect(),
            target_touches: self.active.iter().map(|&(t, _)| t).filter(|t| t.target == target).collect(),
            changed_touches: vec![touch],
            modifiers: p.modifiers,
        };
        let veto = tree.fire(target, kind, Data::Touch(Box::new(data)), kind != Kind::Touchcancel);
        if let Some(i) = index {
            self.active[i].1 |= veto;
        }
        // Keep delivering the DOM stream even when a gesture cannot activate.
        veto || (vetoed && kind != Kind::Touchcancel)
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
    pub fn image_events(&self, events: &[(Handle, Kind)]) {
        for &(h, kind) in events {
            let Some(target) = self.element(h) else { continue };
            let event = Event::new(kind, Data::Base, false, false).expect("resource flags");
            let _ = self.router.dispatch(target, &event);
        }
    }

    fn fire(&self, el: Element, kind: Kind, data: Data, cancelable: bool) -> bool {
        self.fire_result(el, kind, data, cancelable)
            .is_ok_and(|o| o.default_prevented || !o.target_alive)
    }
    fn fire_result(&self, el: Element, kind: Kind, data: Data, cancelable: bool) -> Result<Outcome, Error> {
        let mut event = Event::new(kind, data, true, cancelable).expect("input event contract");
        if matches!(kind,Kind::Compositionstart|Kind::Compositionupdate|Kind::Compositionend) && INPUT_SCENE.is_set() {
            let value=INPUT_SCENE.with(|scene| {
                let h=self.current_handle(el)?;
                Some(scene.editor(h).filter(|e|!e.is_password())?.display_text())
            });
            event=event.with_editor_value(value);
        }
        if kind == Kind::Click {
            self.router.click(el, &event)
        } else if kind == Kind::Dblclick {
            self.router.double_click(el, &event)
        } else if matches!(kind, Kind::Mousedown | Kind::Mouseup) {
            self.router.mouse_button(el, &event)
        } else {
            if matches!(kind,Kind::Compositionstart|Kind::Compositionupdate|Kind::Beforeinput) {
                REPLACING.set(&el,|| self.router.dispatch(el,&event))
            } else { self.router.dispatch(el, &event) }
        }
    }
    pub fn install_editor(self: &Rc<Self>, scene: &mut ui::Scene) {
        use ui::Edit::*;
        let tree = self.clone();
        let pending = Rc::new(RefCell::new(None));
        let before = pending.clone();
        // @key_value_hook
        // @composition_start_hook
        // @composition_transfer_hook
        scene.on_edit_preview(move |s, h, cmd| INPUT_SCENE.set(s, || {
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
                Preedit(text, _) | Commit(text) if composing || matches!(cmd, Preedit(..)) => {
                    if !composing && text.is_empty() {
                        return false;
                    }
                    if !composing && !(/* @can_cancel_composition */ false) {
                        tree.fire(
                            el,
                            Kind::Compositionstart,
                            Data::Composition(if redacted {String::new()} else {editor.selected().to_owned()}),
                            true,
                        );
                    }
                    tree.fire(
                        el,
                        Kind::Compositionupdate,
                        Data::Composition(safe(text)),
                        false,
                    );
                    if matches!(cmd,Preedit(..)) {
                        // Provisional DOM edits must not update the committed change baseline.
                        if !redacted {
                            tree.fire(el,Kind::Beforeinput,Data::Input{
                                target_value:Some(editor.display_text().into()),
                                input_type:"insertCompositionText".into(),
                                is_composing:true,data:Some(text.clone()),
                            },false);
                        }
                        return false;
                    }
                    ("insertCompositionText", Some(safe(text)))
                }
                // @search_preview
                Cancel if composing && !redacted => {
                    // Capture the old committed value before a replacement is
                    // removed. Only a changed result commits an edit below.
                    tree.fire(el,Kind::Compositionupdate,Data::Composition(String::new()),false);
                    ("insertCompositionText", Some(String::new()))
                }
                Cancel => return false,
                Type(s) if s == "\n" && editor.is_multiline() => ("insertLineBreak", None),
                Type(s) => ("insertText", Some(safe(s))),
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
                tree.watch_change(el, false);
            }
            if !redacted
                && let Some(state) = tree.changes.borrow_mut().get_mut(&el)
            {
                state.preview(editor.text());
            }
            *before.borrow_mut() = Some((el, selection, composing, Some(payload.clone())));
            if !tree.router.listens_on_path(el, &[Kind::Beforeinput]) {
                return false;
            }
            if !redacted && let Data::Input { target_value, .. } = &mut payload {
                *target_value = Some(if composing {editor.display_text().into()} else {Rc::from(editor.text())});
            }
            tree.fire(el, Kind::Beforeinput, payload, !composing)
        }));
        let tree = self.clone();
        scene.on_edit_result(move |s, h, cmd, outcome| INPUT_SCENE.set(s, || {
            let Some((el, prior, composing, data)) = pending.borrow_mut().take() else {
                return;
            };
            if tree.element(h) != Some(el) {
                return;
            }
            let Some(editor) = s.editor(h) else { return };
            // A replacement cancelled by the IME can be a real deletion.
            // Dispatch exactly once, allowing the committed path to update v-model.
            let revised = matches!(outcome, ui::EditOutcome::Changed);
            if (matches!(cmd,Preedit(..)) || (matches!(cmd,Cancel) && !revised))
                && !editor.is_password() && !editor.is_read_only()
                && (editor.composing() || composing)
            {
                // A commit also has isComposing=true. Mark only this dispatch,
                // without suppressing nested input or ordinary user listeners.
                let event=Event::new(Kind::Input,Data::Input{
                    target_value:Some(editor.display_text().into()),
                    input_type:"insertCompositionText".into(),
                    is_composing:true,
                    // Cancellation removes provisional text without inserting any data.
                    data:if let Preedit(text, _)=cmd {Some(text.clone())} else {None},
                },true,false).expect("provisional input");
                PROVISIONAL.set(&event,|| tree.router.dispatch(el,&event)).ok();
            }
            // @search_result
            // Replacing selected text can collapse the selection without
            // producing a revision. Normalized-empty insertions leave the
            // selection intact. Only a revision invalidates an assignment
            // or makes the editor dirty for a future change event.
            let replaced = matches!(outcome, ui::EditOutcome::Unchanged)
                // A final IME commit can replace a different preedit with the
                // original selection without changing the committed revision.
                && (matches!(cmd, Commit(_)) || (!composing && matches!(cmd, Type(_) | Paste(_))))
                && !editor.composing() && !editor.is_password() && !editor.is_read_only()
                && prior[0] != prior[1]
                && editor.selection_offsets() == [prior[0].max(prior[1]); 2];
            if (revised || replaced) && let Some(mut data) = data {
                if !editor.is_password() && let Data::Input { target_value, data: inserted, .. } = &mut data {
                    // Keep beforeinput's empty replacement distinct from the deletion result.
                    if matches!(cmd, Cancel) {
                        *inserted = None;
                    }
                    *target_value = Some(editor.text().into());
                    if let Some(state) = tree.changes.borrow_mut().get_mut(&el) {
                        state.edited(editor.text(), revised);
                    }
                }
                if revised {
                    tree.discard_assignment(h);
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
        }));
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
            .filter_map(|(&h, &el)| scene.properties(h).is_err().then_some(el))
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
