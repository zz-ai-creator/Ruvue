#[derive(Clone, Copy, PartialEq)]
struct RangeInput {
    limits: ruvue_runtime::range::Range,
    now: f64,
    vertical: bool,
    rtl: bool,
    disabled: bool,
    controlled: bool,
    plain: bool,
}
#[derive(Default)]
struct RangeInputs {
    controls: std::cell::RefCell<std::collections::HashMap<Handle, RangeInput>>,
    dirty: std::cell::RefCell<std::collections::HashSet<Handle>>,
    visuals: std::cell::RefCell<HashMap<Handle, [Handle; 3]>>,
    commits: std::cell::RefCell<Vec<Handle>>,
    drag: std::cell::Cell<Option<(u64, Handle, bool)>>,
}
impl RangeInputs {
    // Commit after model reconciliation. A controlled consumer may have
    // rejected the input proposal; change observes the restored live value.
    fn flush(&self, scene: &Scene, tree: &standard_input::InputTree) -> bool {
        let pending = std::mem::take(&mut *self.commits.borrow_mut());
        let mut sent = false;
        for h in pending {
            if let Some(c) = self.get(h)
                && tree.element(h).is_some()
            {
                let now = if c.controlled {
                    scene.slider(h).map_or(c.now, |s| s.now)
                } else {
                    c.now
                };
                if let Some(active) = self.controls.borrow_mut().get_mut(&h) {
                    active.now = now;
                }
                Self::emit(tree, h, events::Kind::Change, now);
                sent = true;
            }
        }
        sent
    }
    fn prune(&self, tree: &standard_input::InputTree) {
        self.dirty
            .borrow_mut()
            .retain(|h| tree.element(*h).is_some());
        self.visuals
            .borrow_mut()
            .retain(|h, _| tree.element(*h).is_some());
        self.controls
            .borrow_mut()
            .retain(|h, _| tree.element(*h).is_some());
        if let Some((_, h, _)) = self.drag.get()
            && tree.element(h).is_none()
        {
            self.drag.set(None);
        }
    }
    fn register(
        self: &std::rc::Rc<Self>,
        scene: &mut Scene,
        tree: &std::rc::Rc<standard_input::InputTree>,
        h: Handle,
        control: RangeInput,
    ) -> Result<(), String> {
        let old = self.controls.borrow_mut().insert(h, control);
        if self.dirty.borrow_mut().remove(&h) || old != Some(control) {
            self.paint(scene, h, control)
                .map_err(|e| format!("Range paint: {e:?}"))?;
        }
        if old.is_some() {
            return Ok(());
        }
        let weak = std::rc::Rc::downgrade(self);
        let tree = std::rc::Rc::downgrade(tree);
        scene
            .on_slider_request(h, move |request| {
                let (Some(this), Some(tree)) = (weak.upgrade(), tree.upgrade()) else {
                    return;
                };
                let Some(c) = this.get(h) else { return };
                let value = match request {
                    ui::SliderRequest::Increment => c.limits.key(c.now, "ArrowUp", false),
                    ui::SliderRequest::Decrement => c.limits.key(c.now, "ArrowDown", false),
                    ui::SliderRequest::SetValue(v) => Some(c.limits.value(&v.to_string())),
                };
                if let Some(value) = value {
                    this.update(&tree, h, value, true);
                }
            })
            .map_err(|e| format!("Slider request: {e:?}"))
    }
    fn draft(&self, h: Handle) -> Option<f64> {
        self.controls
            .borrow()
            .get(&h)
            .filter(|c| !c.controlled)
            .map(|c| c.now)
    }
    fn paint(&self, scene: &mut Scene, h: Handle, c: RangeInput) -> Result<(), ui::Error> {
        use ui::taffy::prelude::{Position, length, percent};
        let mut visuals = self.visuals.borrow_mut();
        if c.plain {
            if let Some(parts) = visuals.remove(&h) {
                for part in parts {
                    scene.remove(part)?;
                }
            }
            return Ok(());
        }
        let span = c.limits.max - c.limits.min;
        let fraction = if span > 0. {
            ((c.now - c.limits.min) / span) as f32
        } else {
            0.
        };
        let at = if c.rtl { 1. - fraction } else { fraction };
        let accent = if c.disabled { 0x9c9c9c } else { 0x0067c0 };
        let mut nodes = Vec::with_capacity(3);
        let mut changes = Vec::new();
        for (i, color) in [0xc8c8c8, accent, accent].into_iter().enumerate() {
            let mut s = Style {
                position: Position::Absolute,
                ..Default::default()
            };
            let knob = i == 2;
            let cross = if knob { 16.0 } else { 4.0 };
            s.size.width = if knob {
                length(cross)
            } else {
                percent(if i == 0 { 1. } else { fraction })
            };
            s.size.height = length(cross);
            s.inset.left = percent(if knob {
                at
            } else if i == 1 && c.rtl {
                at
            } else {
                0.
            });
            s.inset.top = percent(0.5);
            s.margin.left = length(if knob { -at * cross } else { 0. });
            s.margin.top = length(-0.5 * cross);
            s.direction = ui::taffy::Direction::Ltr;
            if c.vertical {
                std::mem::swap(&mut s.size.width, &mut s.size.height);
                std::mem::swap(&mut s.inset.left, &mut s.inset.top);
                std::mem::swap(&mut s.margin.left, &mut s.margin.top);
            }
            let visual = Visual::Panel(ui::Ink::Rgb(color), cross * 0.5);
            if let Some(parts) = visuals.get(&h) {
                changes.push(Change::Layout(parts[i], Box::new(s)));
                changes.push(Change::Visual(parts[i], visual));
            } else {
                let part = scene.append(h, s, visual)?;
                scene.set_accessibility_hidden(part, true)?;
                scene.set_pointer_events(part, false)?;
                nodes.push(part);
            }
        }
        if !nodes.is_empty() {
            visuals.insert(h, [nodes[0], nodes[1], nodes[2]]);
        }
        if !changes.is_empty() {
            scene.apply(changes)?;
        }
        Ok(())
    }
    fn get(&self, h: Handle) -> Option<RangeInput> {
        self.controls
            .borrow()
            .get(&h)
            .copied()
            .filter(|c| !c.disabled)
    }
    fn emit(tree: &standard_input::InputTree, h: Handle, kind: events::Kind, value: f64) {
        if let Some(el) = tree.element(h) {
            let ev = events::Event::new(
                kind,
                events::Data::SelectValue(value.to_string()),
                true,
                false,
            )
            .expect("range event");
            let _ = tree.router.dispatch(el, &ev);
        }
    }
    fn update(
        &self,
        tree: &standard_input::InputTree,
        h: Handle,
        value: f64,
        commit: bool,
    ) -> bool {
        {
            let mut controls = self.controls.borrow_mut();
            let Some(c) = controls.get_mut(&h) else {
                return false;
            };
            if c.disabled || c.now == value {
                return false;
            }
            c.now = value;
            self.dirty.borrow_mut().insert(h);
        }
        Self::emit(tree, h, events::Kind::Input, value);
        if commit {
            self.commits.borrow_mut().push(h);
        }
        true
    }
    fn raw(
        &self,
        tree: &standard_input::InputTree,
        scene: &Scene,
        raw: &ui::RawInput,
        reply: &mut ui::RawReply,
    ) {
        use ui::{PointerPhase as Phase, RawInput};
        match raw {
            RawInput::Key { target, event, .. }
                if event.pressed
                    && !reply.prevent_default
                    && !event.alt
                    && !event.meta
                    && !event.ctrl =>
            {
                if let Some(c) = self.get(*target)
                    && let Some(value) = c.limits.key(c.now, &event.key, c.rtl && !c.vertical)
                {
                    self.update(tree, *target, value, true);
                    reply.prevent_default = true;
                }
            }
            RawInput::Pointer {
                hit,
                contact,
                button,
                is_primary: true,
                ..
            } => {
                if contact.phase == Phase::Start
                    && *button == 0
                    && !reply.prevent_default
                    && let Some(h) = *hit
                    && self.get(h).is_some()
                {
                    self.drag.set(Some((contact.id, h, false)));
                    reply.capture = Some(Some(h));
                }
                let Some((id, h, mut changed)) = self.drag.get() else {
                    return;
                };
                if id != contact.id {
                    return;
                }
                if contact.phase == Phase::Cancel || self.get(h).is_none() {
                    self.drag.set(None);
                    reply.capture = Some(None);
                    return;
                }
                let Some(c) = self.get(h) else { return };
                // Release commits the drag. Reapplying its position would retry a rejected input.
                if contact.phase != Phase::End && !reply.prevent_default
                    && let Some(p) = scene.padding_point(h, contact.position)
                    && let Ok(Some(b)) = scene.layout_boxes(h)
                {
                    let axis = usize::from(c.vertical);
                    let span = f64::from(b.content_rect[axis + 2]);
                    let thumb = f64::from(b.content_rect[3 - axis]).min(span);
                    if span > thumb {
                        let t = (p[axis] - f64::from(b.content_rect[axis]) - thumb / 2.)
                            / (span - thumb);
                        changed |= self.update(
                            tree,
                            h,
                            c.limits.at_fraction(if c.rtl { 1. - t } else { t }),
                            false,
                        );
                    }
                }
                if contact.phase == Phase::End && *button == 0 {
                    self.drag.set(None);
                    reply.capture = Some(None);
                    if changed {
                        self.commits.borrow_mut().push(h);
                    }
                } else {
                    self.drag.set(Some((id, h, changed)));
                }
            }
            _ => {}
        }
    }
}
