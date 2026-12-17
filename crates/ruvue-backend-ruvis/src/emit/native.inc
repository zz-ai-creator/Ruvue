fn native_desktop(size: (u32, u32), smoke: bool) {
    let mut scene = Scene::new(size.0, size.1, 1.).unwrap();
    #[cfg(feature = "gles")]
    scene.prefer_angle(true);
    let mut live = Live::new();
    let wake=std::sync::Arc::new(std::sync::OnceLock::<ruvis::desktop::Wake>::new());
    let endpoint=wake.clone();
    live.images.wake(move || if let Some(w)=endpoint.get(){w.update(Vec::new);});
    let model = Model::default();
    live.sync(&mut scene, &model).unwrap();
    let host = std::rc::Rc::new(std::cell::RefCell::new((live, model)));
    let frame = host.clone();
    let presented = host.clone();
    ruvis::desktop::run_with_frame(
        TITLE,
        scene,
        move |s, h| {
            let (live, model) = &mut *host.borrow_mut();
            if live.dispatch(model, h, |_, _, _| {}) {
                live.sync(s, model).unwrap();
            }
        },
        move |s| {
            let (live, model) = &mut *frame.borrow_mut();
            if live.needs_refresh(s, model) {
                live.sync(s, model).unwrap();
            }
            live.images.pump(s,false).unwrap();
        },
        move |_, _stats, w| {
            let pending = presented.borrow().0.images.pending();
            if wake.get().is_none() && wake.set(w.clone()).is_ok() && pending {w.update(Vec::new);}
            #[cfg(feature = "gles")]
            require_hardware(_stats);
            if smoke && !pending {
                w.close();
            }
        },
    )
    .unwrap();
}
