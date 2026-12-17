use ruvis::desktop;
struct WindowState {
    bridge: Bridge,
    live: Live,
    armed: bool,
    clocks: BTreeMap<usize, ui::ClockId>,
    failure: Option<String>,
}
impl WindowState {
    fn fail(&mut self, e: impl std::fmt::Display) {
        eprintln!("Script host: {e}");
        self.failure = Some(e.to_string());
        self.bridge.session.worker.cancel();
    }
    fn sync(&mut self, scene: &mut Scene) {
        if let Err(e) = self.live.sync(scene, &self.bridge.model) {
            self.fail(e);
        }
    }
}

fn observe(view: &mut WindowState, scene: &mut Scene) {
    if !view.bridge.mounted || view.failure.is_some() {
        return;
    }
    if let Err(e) = view.bridge.keyboard(&view.live, scene) {
        view.fail(e);
        return;
    }
    match view.bridge.edits(&view.live, scene) {
        Ok(dirty) if dirty => view.sync(scene),
        Err(e) => view.fail(e),
        _ => {}
    }
}

fn prepare(state: &Rc<RefCell<WindowState>>, scene: &mut Scene) {
    let mut view = state.borrow_mut();
    observe(&mut view, scene);
    if !view.bridge.mounted || view.failure.is_some() {
        return;
    }
    if view.live.needs_refresh(scene, &view.bridge.model) {
        view.sync(scene);
    }
    let schedule = view.bridge.timers.clone();
    view.clocks.retain(|i, clock| {
        if schedule.contains_key(i) {
            true
        } else {
            scene.stop(*clock);
            false
        }
    });
    for (i, (ms, repeat)) in schedule {
        if !view.clocks.contains_key(&i) {
            let weak = Rc::downgrade(state);
            let clock = scene
                .timer(
                    scene.root(),
                    Duration::from_millis(ms),
                    repeat,
                    move |s, _| {
                        let Some(state) = weak.upgrade() else { return };
                        let mut view = state.borrow_mut();
                        if view.failure.is_some() || !view.bridge.timers.contains_key(&i) {
                            return;
                        }
                        if let Err(e) = view.bridge.tick(i) {
                            view.fail(e);
                        }
                        drop(view);
                        arm(s, state);
                    },
                )
                .unwrap();
            view.clocks.insert(i, clock);
        }
    }
    if view.bridge.session.worker.queued() > 0 {
        drop(view);
        arm(scene, state.clone());
    }
}

// Batch queued events without waiting for the script worker.
fn arm(scene: &mut Scene, state: Rc<RefCell<WindowState>>) {
    {
        let mut view = state.borrow_mut();
        if view.armed || view.failure.is_some() {
            return;
        }
        view.armed = true;
    }
    scene
        .timer(
            scene.root(),
            Duration::from_millis(16),
            false,
            move |s, _| {
                let mut view = state.borrow_mut();
                view.armed = false;
                if view.failure.is_some() {
                    return;
                }
                observe(&mut view, s);
                match view.bridge.frame() {
                    Ok(true) => view.sync(s),
                    Ok(false) => {}
                    Err(e) => view.fail(e),
                }
                if view.bridge.session.worker.busy() {
                    drop(view);
                    arm(s, state.clone());
                }
            },
        )
        .unwrap();
}

fn run_desktop(
    size: (u32, u32),
    mut present: impl FnMut(&Scene, &ui::Stats, &desktop::Wake, &WindowState),
) {
    let mut scene = Scene::new(size.0, size.1, 1.).unwrap();
    let wake = Arc::new(OnceLock::<desktop::Wake>::new());
    let endpoint = wake.clone();
    let bridge = Bridge::start(SCRIPT, move || {
        if let Some(w) = endpoint.get() {
            w.update(Vec::new);
        }
    })
    .unwrap();
    let state = Rc::new(RefCell::new(WindowState {
        bridge,
        live: Live::new(),
        armed: false,
        clocks: BTreeMap::new(),
        failure: None,
    }));
    arm(&mut scene, state.clone());
    let input = state.clone();
    let presented = state.clone();
    let frame = state.clone();
    desktop::run_with_frame(
        TITLE,
        scene,
        move |s, h| {
            let mut view = input.borrow_mut();
            if view.failure.is_some() {
                return;
            }
            observe(&mut view, s);
            let WindowState { bridge, live, .. } = &mut *view;
            match bridge.input(live, h) {
                Ok(true) => view.sync(s),
                Ok(false) => {}
                Err(e) => view.fail(e),
            }
            drop(view);
            arm(s, input.clone());
        },
        move |s| prepare(&frame, s),
        move |s, stats, w| {
            wake.get_or_init(|| w.clone());
            let view = presented.borrow();
            if view.failure.is_some() {
                w.close();
            } else if view.bridge.mounted {
                present(s, stats, w, &view);
            }
        },
    )
    .unwrap();
    let view = state.borrow();
    view.bridge.session.worker.cancel();
    if view.failure.is_some() {
        std::process::exit(1)
    }
}
