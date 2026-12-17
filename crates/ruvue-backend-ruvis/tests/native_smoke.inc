#[test]
fn native_interactions() {
    use std::time::Instant;
    use ui::{Edit, Input};
    let mut s = Scene::new(SIZE.0, SIZE.1, 1.).unwrap();
    let mut bridge = Bridge::start(SCRIPT, || {}).unwrap();
    bridge.settle().unwrap();
    let mut live = Live::new();
    live.sync(&mut s, &bridge.model).unwrap();
    s.render().unwrap();
    let find = |s: &Scene, label: &str| {
        s.snapshot()
            .unwrap()
            .views
            .into_iter()
            .find(|v| v.control.as_ref().is_some_and(|(n, _)| n == label))
            .unwrap()
            .draw
            .node
    };
    if SLOTS.contains(&"username") {
        let user = find(&s, "Display name");
        let email = find(&s, "Email address");
        assert_eq!(s.semantics(user).unwrap().1, &Role::TextInput);
        s.dispatch(Input::Tab(false));
        assert_eq!(s.focused(), Some(user));
        s.edit(Edit::All);
        s.edit(Edit::Preedit("pinyin".into(), Some((0, 6))));
        assert!(s.editor(user).unwrap().composing());
        assert!(!bridge.edits(&live, &s).unwrap());
        assert_eq!(bridge.model.fields["username"], "Alex");
        s.edit(Edit::Cancel);
        assert!(!s.editor(user).unwrap().composing());
        s.edit(Edit::All);
        s.edit(Edit::Commit("中文".into()));
        assert!(bridge.edits(&live, &s).unwrap());
        bridge.settle().unwrap();
        live.sync(&mut s, &bridge.model).unwrap();
        s.render().unwrap();
        assert!(bridge.model.fields["status"].starts_with("中文"));
        assert_eq!(s.editor(user).unwrap().text(), "中文");
        assert!(s.caret_area().is_some());
        s.edit(Edit::Undo);
        assert_eq!(s.editor(user).unwrap().text(), "Alex");
        s.edit(Edit::Redo);
        assert_eq!(s.editor(user).unwrap().text(), "中文");
        s.dispatch(Input::Tab(false));
        assert_eq!(s.focused(), Some(email));
        s.render().unwrap();
        let reset = find(&s, "Reset profile");
        bridge.input(&live, reset).unwrap();
        bridge.settle().unwrap();
        live.sync(&mut s, &bridge.model).unwrap();
        assert_eq!(s.editor(user).unwrap().text(), "Alex");
        s.render().unwrap();
        let h = find(&s, "Autosave");
        assert!(bridge.input(&live, h).unwrap());
        bridge.settle().unwrap();
        live.sync(&mut s, &bridge.model).unwrap();
        assert_eq!(s.semantics(h).unwrap().1, &Role::Switch(true));
        assert!(s.deadline().is_some());
        s.tick(Instant::now() + Duration::from_secs(1));
        assert!(matches!(
            s.properties(h).unwrap().0,
            Visual::Panel(ui::Ink::Rgb(0x087862), _)
        ));
        s.render().unwrap();
        s.save("settings.png").unwrap();
    } else {
        s.save("recorder.png").unwrap();
        let show = find(&s, "Session details");
        let open = s.dispatch(Input::Click(show)).unwrap();
        bridge.input(&live, open).unwrap();
        bridge.settle().unwrap();
        live.sync(&mut s, &bridge.model).unwrap();
        s.render().unwrap();
        let overlay = s.active_popup().unwrap();
        assert_eq!(s.snapshot().unwrap().popup, Some(overlay));
        s.dispatch(Input::Tab(false));
        let close = find(&s, "Close details");
        assert_eq!(s.focused(), Some(close));
        s.save("popup.png").unwrap();
        bridge.input(&live, close).unwrap();
        bridge.settle().unwrap();
        live.sync(&mut s, &bridge.model).unwrap();
        assert_eq!(s.focused(), Some(show));
        assert!(s.properties(close).is_err());
        assert!(!live.listeners.contains_key(&close));
        s.render().unwrap();
        let toggle = find(&s, "Start or pause");
        bridge.input(&live, toggle).unwrap();
        bridge.settle().unwrap();
        live.sync(&mut s, &bridge.model).unwrap();
        let state = Rc::new(RefCell::new(WindowState {
            bridge,
            live,
            armed: false,
            clocks: BTreeMap::new(),
            failure: None,
        }));
        prepare(&state, &mut s);
        assert_eq!(state.borrow().clocks.len(), 1);
        s.tick(Instant::now() + Duration::from_millis(1100));
        {
            let mut view = state.borrow_mut();
            view.bridge.settle().unwrap();
            assert_eq!(view.bridge.model.fields["ticks"], "1");
            let WindowState { bridge, live, .. } = &mut *view;
            bridge.input(live, toggle).unwrap();
            bridge.settle().unwrap();
            view.sync(&mut s);
        }
        prepare(&state, &mut s);
        assert!(state.borrow().clocks.is_empty());
        s.tick(Instant::now() + Duration::from_secs(3));
        assert_eq!(state.borrow().bridge.session.worker.queued(), 0);
    }
}
