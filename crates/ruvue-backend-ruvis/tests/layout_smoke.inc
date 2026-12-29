#[cfg(test)]
fn setup() -> (Scene, Live, Bridge) {
    let mut bridge = Bridge::start(SCRIPT, || {}).unwrap();
    bridge.settle().unwrap();
    let mut scene = Scene::new(SIZE.0, SIZE.1, 1.).unwrap();
    let mut live = Live::new();
    live.sync(&mut scene, &bridge.model).unwrap();
    (scene, live, bridge)
}
#[test]
fn responsive_geometry() {
    let (mut scene, live, bridge) = setup();
    let nodes: Vec<_> = live.order.iter().map(|k| live.mounted[k].handle).collect();
    for w in [640, 840, 640] {
        for scale in [1, 2] {
            scene
                .resize((w * scale) as u32, (460 * scale) as u32, scale as f32)
                .unwrap();
            let frame = scene.render().unwrap();
            for rect in &frame.regions {
                let [l, t, r, b] = rect.edges();
                assert!(l >= 0 && t >= 0 && r <= w * scale && b <= 460 * scale);
            }
            let mut fresh =
                Scene::new((w * scale) as u32, (460 * scale) as u32, scale as f32).unwrap();
            Live::new().sync(&mut fresh, &bridge.model).unwrap();
            fresh.render().unwrap();
            assert!(
                scene.pixels() == fresh.pixels(),
                "Stale pixels at {w} and scale {scale}"
            );
            let bounds = |id: usize| scene.bounds(nodes[id]).unwrap().unwrap().edges();
            assert_eq!(bounds(2), [20, 20, 180, 440].map(|x| x * scale));
            assert_eq!(bounds(8), [196, 20, w - 20, 440].map(|x| x * scale));
            let [left, top, right, bottom] = bounds(11);
            assert_eq!(left, 220 * scale);
            assert_eq!(bottom - top, 6 * scale);
            assert!(((right - left) as f32 - ((w - 264) * scale) as f32 * 0.6).abs() <= 1.);
        }
    }
}

#[test]
fn independent_switches() {
    use ui::{Input, Role};
    let (mut scene, mut live, mut model) = setup();
    let nodes: Vec<_> = live.order.iter().map(|k| live.mounted[k].handle).collect();

    scene.render().unwrap();
    let original = scene.pixels().to_vec();
    scene.save("light.png").unwrap();
    for (index, expected) in [(4, 1), (6, 3), (4, 2), (6, 0)] {
        let control = nodes[index];
        let h = if index == 4 {
            let [l, t, r, b] = scene.bounds(control).unwrap().unwrap().edges();
            let (x, y) = ((l + r) / 2, (t + b) / 2);
            scene.dispatch(Input::Down(x, y));
            scene.dispatch(Input::Up(x, y)).unwrap()
        } else {
            scene.dispatch(Input::Tab(false));
            scene.dispatch(Input::Activate).unwrap()
        };
        assert_eq!(control, h);
        assert!(model.input(&live, h).unwrap());
        model.settle().unwrap();
        live.sync(&mut scene, &model.model).unwrap();
        let state = model.model.switches;
        assert_eq!(state, expected);
        assert!(scene.render().unwrap().painted > 0);
        let dark = state & 1 != 0;
        let compact = state & 2 != 0;
        assert_eq!(scene.semantics(nodes[4]).unwrap().1, &Role::Switch(dark));
        assert_eq!(scene.semantics(nodes[6]).unwrap().1, &Role::Switch(compact));
        assert_eq!(
            scene.pixels()[0] & 0xffffff,
            if dark { 0x101427 } else { 0xeef0f7 }
        );
        let [left, _, right, _] = scene.bounds(nodes[11]).unwrap().unwrap().edges();
        assert_eq!(left, if compact { 210 } else { 220 });
        assert!((right - left - if compact { 188 } else { 286 }).abs() <= 1);
        if state == 3 {
            scene.save("dark-compact.png").unwrap();
        }
    }
    scene.dispatch(Input::Blur);
    scene.render().unwrap();
    assert!(original == scene.pixels());
}

#[test]
fn keyed_people_and_counter() {
    let (mut s, mut live, mut m) = setup();
    s.render().unwrap();
    live.sync(&mut s, &m.model).unwrap();
    assert_eq!(s.render().unwrap().painted, 0);
    let node = |id| Key::new(id, String::new(), 0);
    let row = |key: &str| Key::new(22, key.into(), 0);
    let click = |live: &mut Live, s: &mut Scene, m: &mut Bridge, key: Key| {
        let h = live.mounted[&key].handle;
        let event = s.dispatch(ui::Input::Click(h)).unwrap();
        m.input(live, event).unwrap();
        m.settle().unwrap();
        live.sync(s, &m.model).unwrap();
        s.render().unwrap();
    };
    let original = live.mounted[&row("0")].instance;
    let old = live.mounted[&row("0")].handle;
    click(&mut live, &mut s, &mut m, node(13));
    assert_eq!(
        live.mounted[&node(10)].text.as_deref(),
        Some("Count 1     /     People 2 of 4")
    );
    assert_eq!(old, live.mounted[&row("0")].handle);
    let detail = live.mounted[&node(21)].handle;
    click(&mut live, &mut s, &mut m, node(19));
    assert!(s.properties(detail).is_err());
    assert_eq!(old, live.mounted[&row("0")].handle);
    click(&mut live, &mut s, &mut m, node(15));
    click(&mut live, &mut s, &mut m, node(17));
    assert_eq!(original, live.mounted[&row("0")].instance);
    assert!(!m.input(&live, old).unwrap());
    let y = |key: &str| {
        s.bounds(live.mounted[&row(key)].handle)
            .unwrap()
            .unwrap()
            .edges()[1]
    };
    assert!(y("2") < y("1") && y("1") < y("0"));
    let current = live.mounted[&row("1")].handle;
    m.model.lists.get_mut("people").unwrap()[1].insert("name".into(), "Updated".into());
    live.sync(&mut s, &m.model).unwrap();
    assert_eq!(
        live.mounted[&Key::new(23, "1".into(), 0)].text.as_deref(),
        Some("Updated")
    );
    let rows = m.model.lists.get_mut("people").unwrap();
    rows.push(rows[0].clone());
    assert!(
        live.sync(&mut s, &m.model)
            .unwrap_err()
            .contains("Duplicate key")
    );
    m.model.lists.get_mut("people").unwrap().pop();
    assert_eq!(live.mounted[&row("1")].handle, current);
    click(&mut live, &mut s, &mut m, row("1"));
    assert!(!m.input(&live, current).unwrap());
    assert!(s.properties(current).is_err());
    assert!(!live.mounted.contains_key(&Key::new(23, "1".into(), 0)));
    click(&mut live, &mut s, &mut m, node(19));
    assert_ne!(detail, live.mounted[&node(21)].handle);
    for id in ["2", "0"] {
        click(&mut live, &mut s, &mut m, row(id));
    }
    assert!(m.model.lists["people"].is_empty());
    assert_eq!(live.listeners.len(), 6);
    for _ in 0..4 {
        click(&mut live, &mut s, &mut m, node(15));
    }
    s.save("people.png").unwrap();
}

#[test]
fn rapid_events_share_one_worker_reply() {
    let (_s, live, mut b) = setup();
    let h = live.mounted[&Key::new(13, String::new(), 0)].handle;
    for _ in 0..100 {
        b.input(&live, h).unwrap();
    }
    assert_eq!(b.session.worker.queued(), 100);
    assert!(!b.frame().unwrap());
    assert_eq!(b.session.worker.queued(), 0);
    let patch = b.session.worker.checkpoint(Duration::from_secs(5)).unwrap();
    assert_eq!(patch.len(), 2);
    b.publish(patch).unwrap();
    assert_eq!(b.model.fields["count"], "100");
    assert!(b.model.fields["summary"].starts_with("Count 100 "));
}

#[test]
fn slow_script_does_not_block_native_frames_or_overwrite_newer_edits() {
    let script=Box::leak(format!("{SCRIPT}\nglobalThis.testSlow=()=>{{testGate();__slots.get({}).value=true;__rvEvent_increment()}};void 0",FLAGS[0]).into_boxed_str());
    let (tx, rx) = std::sync::mpsc::channel();
    let (release, wait) = std::sync::mpsc::channel();
    let (entered, ready) = std::sync::mpsc::channel();
    let mut b = Bridge::with_engine(
        move || {
            let mut js = engine()?;
            js.register(
                "testGate",
                Box::new(move |_| {
                    entered.send(()).unwrap();
                    wait.recv_timeout(Duration::from_secs(3)).unwrap();
                    Ok(Value::Undefined)
                }),
            )?;
            Ok(js)
        },
        script,
        move || {
            let _ = tx.send(());
        },
    )
    .unwrap();
    b.settle().unwrap();
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let mut s = Scene::new(SIZE.0, SIZE.1, 1.).unwrap();
    let mut live = Live::new();
    live.sync(&mut s, &b.model).unwrap();
    s.render().unwrap();
    b.session
        .worker
        .push("testSlow", vec![], Policy::Ordered)
        .unwrap();
    b.frame().unwrap();
    ready.recv_timeout(Duration::from_secs(2)).unwrap();
    let h = live.mounted[&Key::new(4, String::new(), 0)].handle;
    for expected in [1, 0] {
        assert!(b.input(&live, h).unwrap());
        live.sync(&mut s, &b.model).unwrap();
        assert_eq!(b.model.switches, expected);
        assert!(s.render().unwrap().painted > 0);
    }
    assert!(
        rx.try_recv().is_err(),
        "expected two native frames before the script reply"
    );
    release.send(()).unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let reply = b.session.worker.poll().unwrap().unwrap();
    assert!(!reply.iter().any(|p| p.0 == FLAGS[0]));
    b.publish(reply).unwrap();
    assert_eq!(b.model.fields["count"], "1");
    b.settle().unwrap();
    assert_eq!(b.model.switches, 0);
}

#[test]
fn script_error_and_cancellation() {
    let script=Box::leak(format!("{SCRIPT}\nglobalThis.failTest=()=>{{__rvEvent_increment();throw Error('failed transaction')}};globalThis.spinTest=()=>{{while(true){{}}}};void 0").into_boxed_str());
    let mut b = Bridge::start(script, || {}).unwrap();
    b.settle().unwrap();
    b.session
        .worker
        .push("failTest", vec![], Policy::Ordered)
        .unwrap();
    assert!(b.settle().is_err());
    assert_eq!(b.model.fields["count"], "0");
    let (tx, rx) = std::sync::mpsc::channel();
    let mut b = Bridge::start(script, move || {
        let _ = tx.send(());
    })
    .unwrap();
    b.settle().unwrap();
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    b.session
        .worker
        .push("spinTest", vec![], Policy::Ordered)
        .unwrap();
    b.frame().unwrap();
    std::thread::sleep(Duration::from_millis(30));
    b.session.worker.cancel();
    // A final interruption reply may precede channel teardown.
    assert_eq!(b.session.worker.submit(), Err(ScriptError::Closed));
    drop(b);
    while rx.recv_timeout(Duration::from_secs(3)).is_ok() {}
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(3)),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
    ));
}

#[test]
fn expired_frame_cancels_session() {
    let (release, wait) = std::sync::mpsc::channel();
    let mut bridge = Bridge::with_engine(
        move || {
            wait.recv_timeout(Duration::from_secs(2)).unwrap();
            engine()
        },
        SCRIPT,
        || {},
    )
    .unwrap();
    bridge.deadline = std::time::Instant::now();
    assert!(matches!(bridge.frame(), Err(ScriptError::Script(_))));
    release.send(()).unwrap();
    assert_eq!(bridge.session.worker.submit(), Err(ScriptError::Closed));
}
