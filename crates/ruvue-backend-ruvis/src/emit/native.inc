fn native_desktop(size: (u32, u32), smoke: bool) {
    let mut scene = Scene::new(size.0, size.1, 1.).unwrap();
    let mut live = Live::new();
    let model = Model::default();
    live.sync(&mut scene, &model).unwrap();
    let host = std::rc::Rc::new(std::cell::RefCell::new((live, model)));
    let frame = host.clone();
    ruvis::desktop::run_with_frame(
        TITLE,
        scene,
        move |s, h| {
            let (live, model) = &mut *host.borrow_mut();
            if !live.popup_action(s, model, h).unwrap() && live.dispatch(model, h, |_, _, _| {}) {
                live.sync(s, model).unwrap();
            }
        },
        move |s| {
            let (live, model) = &mut *frame.borrow_mut();
            if live.needs_refresh(s, model) {
                live.sync(s, model).unwrap();
            }
        },
        move |_, _, wake| {
            if smoke {
                wake.close();
            }
        },
    )
    .unwrap();
}
