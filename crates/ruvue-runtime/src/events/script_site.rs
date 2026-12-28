//! Synchronous template claims for events whose identity stays in the worker.
//! Weak links keep the native listener authoritative across removal and reentry.
use super::*;
use std::rc::Weak;

#[doc(hidden)]
#[derive(Debug, Default, serde::Deserialize)]
pub struct ScriptGuards {
    key: Option<String>,
    button: Option<i16>,
    modifiers: [bool; 4],
}

#[doc(hidden)]
pub struct ScriptSite {
    nodes: Weak<RefCell<HashMap<Element, Node>>>,
    listener: Weak<Listener>,
    at: Element,
    binding: Binding,
    method: String,
    row: String,
    action: String,
    pub(crate) generation: Option<String>,
}
/// Weak view of the same live properties used for platform activation.
/// The worker may dispatch recursively between begin and finish.
#[doc(hidden)]
pub struct ScriptChoice {
    nodes: Weak<RefCell<HashMap<Element, Node>>>,
    at: Element,
    selected: Weak<RefCell<Selection>>,
    pending: RefCell<Vec<ChoiceUndo>>,
    model: String,
    generation: Option<String>,
    row: String,
}
impl Router {
    /// Snapshot a global phase without creating targets during a read.
    #[doc(hidden)]
    pub fn script_environment_phase(&self, name: &str, capture: bool, window: bool) -> Vec<String> {
        let Some(targets) = self.environment.get() else {
            return Vec::new();
        };
        ScriptListeners(Rc::downgrade(&self.nodes)).phase(
            targets[usize::from(window)],
            name,
            capture,
        )
    }

    #[doc(hidden)]
    pub fn script_choice(&self, at: Element, model: &str, row: &str) -> ScriptChoice {
        ScriptChoice {
            nodes: Rc::downgrade(&self.nodes),
            at,
            selected: Rc::downgrade(&self.selected),
            pending: Default::default(),
            model: model.into(),
            generation: None,
            row: row.into(),
        }
    }
}
impl ScriptChoice {
    #[doc(hidden)]
    pub fn with_generation(mut self, generation: Option<String>) -> Self {
        self.generation = generation;
        self
    }

    pub(crate) fn state(&self) -> Option<CheckboxState> {
        let nodes = self.nodes.upgrade()?;
        let nodes = nodes.borrow();
        let node = nodes.get(&self.at)?;
        if let Some(group) = &node.radio {
            let checked = self.selected.upgrade()?.borrow().get(group) == Some(&self.at);
            Some(CheckboxState {
                checked,
                indeterminate: false,
            })
        } else {
            node.checkbox
        }
    }
    pub(crate) fn begin(&self) -> Option<Vec<String>> {
        let nodes = self.nodes.upgrade()?;
        let selected = self.selected.upgrade()?;
        let old = ChoiceUndo::snapshot(self.at, &nodes, &selected)?;
        old.apply(self.at, &nodes, &selected);
        self.pending.borrow_mut().push(old);
        let mut args = vec![self.model.clone(), self.row.clone()];
        args.extend(self.generation.clone());
        Some(args)
    }
    pub(crate) fn finish(&self, cancel: bool) -> Option<bool> {
        let old = self.pending.borrow_mut().pop()?;
        let nodes = self.nodes.upgrade()?;
        if cancel {
            old.restore(self.at, &nodes, self.selected.upgrade()?.as_ref());
        }
        nodes.borrow().contains_key(&self.at).then_some(!cancel)
    }
}
impl Site {
    #[doc(hidden)]
    pub fn script_site(
        &self,
        router: &Router,
        binding: Binding,
        method: &str,
        row: &str,
        action: &str,
    ) -> Option<ScriptSite> {
        let (at, id) = self.0?;
        let nodes = router.nodes.borrow();
        let listener = nodes.get(&at)?.listeners.iter().find(|l| l.id == id)?;
        Some(ScriptSite {
            nodes: Rc::downgrade(&router.nodes),
            listener: Rc::downgrade(listener),
            at,
            binding,
            method: method.into(),
            row: row.into(),
            action: action.into(),
            generation: None,
        })
    }
}
impl ScriptSite {
    /// Keep the same mount guard for script and platform template calls.
    #[doc(hidden)]
    pub fn with_generation(mut self, generation: Option<String>) -> Self {
        self.generation = generation;
        self
    }

    pub(crate) fn alive(&self) -> bool {
        self.listener.upgrade().is_some_and(|l| !l.removed.get())
    }
    pub(crate) fn claim(
        &self,
        id: u64,
        target: Element,
        [bubbles, cancelable, composed, canceled]: [bool; 4],
        guards: &ScriptGuards,
    ) -> Option<(String, String, [bool; 5])> {
        let l = self.listener.upgrade()?;
        if l.id.0 != id || l.removed.get() {
            return None;
        }
        if l.options.once && !Router::remove_from(self.nodes.upgrade()?.as_ref(), self.at, l.id) {
            return None;
        }
        // Only identity equality is used by .self. The full path and detail
        // never leave the VM. Only copy the fields needed by template guards.
        let mut event = Event::custom(
            l.custom_name.as_deref().unwrap_or(l.kind.spec().name),
            (),
            EventInit {
                bubbles,
                cancelable,
                composed,
            },
        );
        let [ctrl_key, shift_key, alt_key, meta_key] = guards.modifiers;
        let modifiers = Modifiers {
            ctrl_key,
            shift_key,
            alt_key,
            meta_key,
        };
        if let Some(key) = &guards.key {
            event.data = Data::Keyboard(Key {
                key: key.clone(),
                code: String::new(),
                location: 0,
                repeat: false,
                is_composing: false,
                modifiers,
            });
        } else if let Some(button) = guards.button {
            event.data = Data::Mouse(Pointer {
                button,
                modifiers,
                ..Default::default()
            });
        }
        event.prevented.set(canceled);
        event.target.set(Some(target));
        let same = target == self.at;
        let path = [target, self.at];
        let ctx = Context {
            event: &event,
            current_target: self.at,
            path: &path,
            current_index: usize::from(!same),
            script_path: None,
            reaches_document: true,
            first_listener: None,
            transfer_output: None,
            drag_access: None,
            phase: if same {
                Phase::Target
            } else if l.options.capture {
                Phase::Capture
            } else {
                Phase::Bubble
            },
        };
        event
            .current
            .set(Some((self.at, ctx.phase, l.options.passive)));
        let invoke = passes(&ctx, &self.binding) && !ctx.apply_controls(&self.action);
        let click = invoke
            && event_binding::template_click(&self.action, event.default_prevented()) == Some(true)
            && !self
                .nodes
                .upgrade()?
                .borrow()
                .get(&self.at)?
                .disabled_control;
        Some((
            if invoke {
                self.method.clone()
            } else {
                String::new()
            },
            self.row.clone(),
            [
                event.stopped.get(),
                event.immediate.get(),
                event.default_prevented(),
                l.options.passive,
                click,
            ],
        ))
    }
}

/// The VM owns callbacks, never the order of element listeners. No active
/// borrow or strong reference survives this per-phase snapshot.
#[derive(Default)]
pub(crate) struct ScriptListeners(Weak<RefCell<HashMap<Element, Node>>>);
impl ScriptListeners {
    pub(crate) fn attach(&mut self, router: &Router) {
        if self.0.as_ptr() != Rc::as_ptr(&router.nodes) {
            self.0 = Rc::downgrade(&router.nodes);
        }
    }
    pub(crate) fn phase(&self, at: Element, name: &str, capture: bool) -> Vec<String> {
        let Some(nodes) = self.0.upgrade() else {
            return Vec::new();
        };
        let nodes = nodes.borrow();
        let Some(node) = nodes.get(&at) else {
            return Vec::new();
        };
        let kind = Kind::parse(name).unwrap_or(Kind::Custom);
        node.listeners
            .iter()
            .filter(|l| !l.removed.get() && l.matches(kind, name, capture))
            .map(|l| l.id.0.to_string())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    fn phase_token(site: &ScriptSite, name: &str, capture: bool) -> Option<String> {
        let listeners = ScriptListeners(site.nodes.clone());
        let mut tokens = listeners.phase(site.at, name, capture);
        assert!(tokens.len() <= 1);
        tokens.pop()
    }

    use super::*;

    #[test]
    fn global_script_phase_keeps_router_order_and_scope() {
        let router = Router::default();
        let read = |capture, window| router.script_environment_phase("click", capture, window);
        assert!(read(false, false).is_empty());
        assert!(router.environment.get().is_none());
        let listen = |window, capture| {
            router
                .listen(
                    router.environment_target(window),
                    Kind::Click,
                    Options {
                        capture,
                        ..Default::default()
                    },
                    |_, _| {},
                )
                .unwrap()
        };
        let a = listen(false, false);
        let b = listen(true, false);
        let c = listen(false, true);
        let d = listen(false, false);
        let token = |t: Token| t.sequence().to_string();
        let snapshot = read(false, false);
        router.remove(router.environment_target(false), a);
        assert_eq!(snapshot, [token(a), token(d)]);
        assert_eq!(read(false, false), [token(d)]);
        assert_eq!(read(true, false), [token(c)]);
        assert_eq!(read(false, true), [token(b)]);
        assert!(
            router
                .script_environment_phase("Click", false, false)
                .is_empty()
        );
    }

    #[test]
    fn nested_checkbox_claims_restore_mixed_state_and_expire_with_node() {
        let router = Router::default();
        let el = router.mount(None).unwrap();
        let initial = CheckboxState {
            checked: false,
            indeterminate: true,
        };
        router.set_checkbox(el, initial).unwrap();
        let link = router.script_choice(el, "model", "row");
        assert_eq!(link.begin().unwrap(), ["model", "row"]);
        assert_eq!(router.checkbox(el), Some(initial.activated()));
        link.begin().unwrap();
        assert_eq!(router.checkbox(el), Some(initial.activated().activated()));
        assert_eq!(link.finish(true), Some(false));
        assert_eq!(link.state(), Some(initial.activated()));
        assert_eq!(link.finish(true), Some(false));
        assert_eq!(link.state(), Some(initial));
        assert_eq!(link.finish(false), None);
        link.begin().unwrap();
        router.unmount(el);
        assert_eq!(link.finish(false), None);
        assert_eq!(link.begin(), None);
        assert_eq!(link.state(), None);
    }
    #[test]
    fn click_claim_checks_cancellation_and_disabled_control_at_dispatch() {
        let router = Router::default();
        let at = router.mount(None).unwrap();
        let mut site = Site::default();
        let plan = event_binding::lower("@keyup.space", Handler::Any, 0).unwrap();
        let binding = plan.binding.clone();
        site.install(&router, at, plan, |_, _| unreachable!())
            .unwrap();
        let link = site
            .script_site(&router, binding, "", "", "@clickUnlessCanceled")
            .unwrap();
        let id = phase_token(&link, "keyup", false).unwrap().parse().unwrap();
        let requested = |canceled| {
            link.claim(
                id,
                at,
                [true, true, true, canceled],
                &ScriptGuards {
                    key: Some(" ".into()),
                    ..Default::default()
                },
            )
            .unwrap()
            .2[4]
        };
        assert!(!requested(true));
        assert!(requested(false));
        router.set_disabled_control(at, true).unwrap();
        assert!(!requested(false));
        router.set_disabled_control(at, false).unwrap();
        assert!(requested(false));
    }
    #[test]
    fn custom_template_claims_match_the_registered_type_and_phase() {
        let router = Router::default();
        let node = router.mount(None).unwrap();
        let mut site = Site::default();
        let plan =
            event_binding::lower("@$custom:notice.capture.once.prevent", Handler::Any, 0).unwrap();
        let binding = plan.binding.clone();
        site.install(&router, node, plan, |_, _| panic!("VM owns invocation"))
            .unwrap();
        let listener = site
            .script_site(&router, binding, "method", "row", "handler")
            .unwrap();
        for other in ["", "Notice", "click", "probe"] {
            assert_eq!(phase_token(&listener, other, true), None);
        }
        assert_eq!(phase_token(&listener, "notice", false), None);
        let token = phase_token(&listener, "notice", true)
            .unwrap()
            .parse()
            .unwrap();
        let (_, _, flags) = listener
            .claim(token, node, [true, true, false, false], &Default::default())
            .unwrap();
        assert!(flags[2]);
        assert_eq!(phase_token(&listener, "notice", true), None);
    }
    #[test]
    fn removed_and_reentrant_template_claims_share_the_router_token() {
        let router = Router::default();
        let parent = router.mount(None).unwrap();
        let child = router.mount(Some(parent)).unwrap();
        let mut site = Site::default();
        let mut bind = |name: &str| {
            let plan = event_binding::lower(name, Handler::Any, 0).unwrap();
            let binding = plan.binding.clone();
            site.install(&router, parent, plan, |_, _| panic!("removed listener ran"))
                .unwrap();
            site.script_site(&router, binding, "method", "row", "handler")
                .unwrap()
        };
        let old = bind("@click");
        let id = phase_token(&old, "click", false).unwrap().parse().unwrap();
        let active = bind("@click.capture.stop.self.once");
        let flags = [true, true, false, false];
        assert!(old.claim(id, child, flags, &Default::default()).is_none());
        assert!(phase_token(&active, "click", false).is_none());
        assert!(phase_token(&active, "Click", true).is_none());
        let token = phase_token(&active, "click", true)
            .unwrap()
            .parse()
            .unwrap();
        let (name, _, effects) = active
            .claim(token, child, flags, &Default::default())
            .unwrap();
        assert!(name.is_empty());
        assert_eq!(effects, [true, false, false, false, false]);
        assert!(
            active
                .claim(token, parent, flags, &Default::default())
                .is_none()
        );
        router
            .dispatch(parent, &Event::custom("click", (), EventInit::default()))
            .unwrap();
        let active = bind("@click");
        router.unmount(parent);
        assert!(!active.alive());
    }
}
