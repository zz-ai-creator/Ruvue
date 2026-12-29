thread_local! {
    static WALL_ARRIVAL: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    static WALL_APPLY: std::cell::Cell<u128> = const { std::cell::Cell::new(0) };
    static WALL_CHANGES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn wall_probe() {
    use std::hash::{Hash, Hasher};
    use std::time::Instant;
    use ui::Input;
    fn number(key: &str) -> usize {
        std::env::var(key).expect(key).parse().unwrap()
    }
    // A prebuilt executable must agree with a freshly compiled seed document.
    if let Some(seed) = std::env::var_os("WALL_VERIFY") {
        let expected = include_bytes!(concat!(env!("OUT_DIR"), "/app.rvui"));
        let actual = std::fs::read(seed).expect("seed document");
        assert!(actual == expected.as_slice(), "host seed mismatch");
        return;
    }
    let (width, height) = (number("WALL_WIDTH"), number("WALL_HEIGHT"));
    let (cells, repeats) = (number("WALL_CELLS"), number("WALL_REPEATS"));
    assert!(repeats >= 2 && repeats.is_multiple_of(2));
    let audit = std::env::var_os("WALL_AUDIT").map(std::path::PathBuf::from);
    let screenshot = std::env::var_os("WALL_SNAPSHOTS").map(std::path::PathBuf::from);
    let mut steps = vec![("mount", 0, 0, false)];
    for (action, x) in [("one", 65), ("batch", 185), ("tone", 305)] {
        for index in 1..=repeats {
            steps.push((action, index, x, false));
            steps.push((action, index, x, true));
        }
    }
    let start = Instant::now();
    install().unwrap();
    let install_us = start.elapsed().as_micros();
    let (mut scene, state, mut activate, mut prepare, _present) = desktop_parts(
        (width as u32, height as u32),
        None,
        |_, _| {},
        |_, _, _, _| {},
    );
    scene.resize(width as u32, height as u32, 1.0).unwrap();
    let tracing = state.borrow().frame_trace.is_some();
    if tracing {
        state.borrow_mut().live.profile = Some(Default::default());
    }
    // Owned render() and borrowed XRGB are distinct per-process modes.
    #[cfg(feature = "wall-skia")]
    let mut full_surface = {
        scene.set_paint_only_updates(std::env::var_os("WALL_NO_LAYOUT_OPT").is_none());
        if tracing || std::env::var_os("WALL_RENDER_TIMING").is_some() {
            scene.set_render_timing(true);
        }
        std::env::var_os("WALL_FULL_PAINT").map(|_| vec![0u32; width * height])
    };
    let frame_dir = std::env::var_os("WALL_FRAMES").map(std::path::PathBuf::from);
    let mut frame_log = String::new();
    let mut initial = None;
    for (action, index, x, up) in steps {
        let phase = if x == 0 {
            "mount"
        } else if up {
            "up"
        } else {
            "down"
        };
        WALL_ARRIVAL.set(None);
        WALL_APPLY.set(0);
        WALL_CHANGES.set(0);
        let t = if x == 0 { start } else { Instant::now() };
        if x != 0 {
            let event = if up {
                Input::Up(x, 36)
            } else {
                Input::Down(x, 36)
            };
            if let Some(h) = scene.dispatch(event) {
                activate(&mut scene, h);
            }
        }
        let dispatch = if x == 0 { 0 } else { t.elapsed().as_micros() };
        let mut painted = 0;
        let mut layout = 0;
        let mut paint = 0;
        let mut text_layout = 0;
        let mut text_paint = 0;
        let mut passes = 0;
        for frame in 1..=100 {
            let before = WALL_CHANGES.get();
            prepare(&mut scene);
            let ready = frame_dir.as_ref().map(|_| t.elapsed().as_micros());
            #[cfg(feature = "wall-skia")]
            let stats = if let Some(target) = &mut full_surface {
                scene.render_into_xrgb(target, false).unwrap()
            } else {
                scene.render().unwrap()
            };
            #[cfg(not(feature = "wall-skia"))]
            let stats = scene.render().unwrap();
            let total = t.elapsed().as_micros();
            layout += stats.layout_time.as_micros();
            paint += stats.paint_time.as_micros();
            text_layout += stats.text_layout_time.as_micros();
            text_paint += stats.text_paint_time.as_micros();
            passes += stats.layout_passes;
            painted += stats.painted;
            let mut window = state.borrow_mut();
            assert!(window.failure.is_none(), "{:?}", window.failure);
            window
                .bridge
                .capture_host(&window.live, &scene, &stats, None);
            let worker = &window.bridge.session.worker;
            #[cfg(feature = "wall-skia")]
            assert!(!stats.skia_fallback, "unexpected renderer fallback");
            #[cfg(feature = "wall-skia")]
            let pixels = full_surface.as_deref().unwrap_or_else(|| scene.pixels());
            #[cfg(not(feature = "wall-skia"))]
            let pixels = scene.pixels();
            if let Some(dir) = &frame_dir {
                use std::fmt::Write as _;
                let changed = WALL_CHANGES.get();
                #[cfg(feature = "wall-skia")]
                let (regions, panels, labels) = (
                    stats.regions.len(),
                    stats.skia_draws[0],
                    stats.skia_draws[1],
                );
                #[cfg(not(feature = "wall-skia"))]
                let (regions, panels, labels) = (0, 0, 0);
                writeln!(frame_log,
                    "{action} {index} {phase} {frame} {dispatch} {} {total} {before} {changed} {} {} {} {} {} {} {} {regions} {panels} {labels} {}",
                    ready.unwrap(), worker.busy() as u8, worker.queued(), worker.pending_commit() as u8,
                    stats.layout_passes, stats.layout_time.as_micros(),stats.paint_time.as_micros(),stats.painted,
                    WALL_ARRIVAL.get().map_or(0, |a| a.duration_since(t).as_micros())).unwrap();
                if audit.is_some() {
                    let bytes: Vec<u8> = pixels.iter().flat_map(|px| px.to_le_bytes()).collect();
                    std::fs::write(
                        dir.join(format!("{action}-{index}-{phase}-{frame}.pixels")),
                        bytes,
                    )
                    .unwrap();
                }
            }
            if !window.bridge.mounted || worker.busy() || worker.queued() != 0 {
                assert!(frame < 100, "worker did not settle");
                drop(window);
                std::thread::park_timeout(std::time::Duration::from_millis(100));
                continue;
            }
            let p = window
                .live
                .profile
                .as_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            let (sync, syncs) = window
                .frame_trace
                .as_mut()
                .map(|trace| {
                    (
                        std::mem::take(&mut trace.sync_ns) / 1000,
                        std::mem::take(&mut trace.syncs),
                    )
                })
                .unwrap_or_default();
            let fallback = if p.fallback.is_empty() {
                "-".to_owned()
            } else {
                p.fallback
                    .iter()
                    .map(|(reason, n)| format!("{reason}={n}"))
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let w = window.bridge.session.worker.take_profile();
            let arrival = WALL_ARRIVAL.get().map(|a| a.duration_since(t).as_micros());
            assert!(!up || arrival.is_some(), "update bypassed scene.apply");
            let arrival = arrival.unwrap_or_default();
            let mounted = window.live.mounted.len();
            let mut labels = [0usize; 2];
            for node in window.live.mounted.values() {
                match node.text.as_deref() {
                    Some("A") => labels[0] += 1,
                    Some("B") => labels[1] += 1,
                    _ => {}
                }
            }
            let completed = if up { index } else { index.saturating_sub(1) };
            let on = completed % 2 == 1;
            let expected = if !on || action == "tone" {
                0
            } else if action == "one" {
                1
            } else {
                cells
            };
            assert_eq!(
                labels,
                [cells - expected, expected],
                "{action} {index} {phase}"
            );
            assert_eq!(pixels.len(), width * height);
            if let Some(dir) = &audit {
                // Correctness runs only. Include controls and focus/press feedback.
                let mut bytes = Vec::with_capacity(pixels.len() * 4);
                for px in pixels {
                    bytes.extend_from_slice(&px.to_le_bytes());
                }
                std::fs::write(dir.join(format!("{action}-{index}-{phase}.pixels")), bytes)
                    .unwrap();
            }
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            pixels[width * 72..].hash(&mut hash);
            let digest = hash.finish();
            let base = *initial.get_or_insert(digest);
            assert_eq!(
                digest != base,
                on,
                "stale or unrestored frame {action} {index} {phase}"
            );
            if let Some(dir) = &screenshot
                && (x == 0 || (up && index == 1))
            {
                let mut rgb = Vec::with_capacity(pixels.len() * 3);
                for &px in pixels {
                    rgb.extend_from_slice(&px.to_be_bytes()[1..]);
                }
                std::fs::write(dir.join(format!("{action}.rgb")), rgb).unwrap();
            }
            println!(
                "{action} {index} {phase} {mounted} {total} {layout} {paint} {passes} {frame} {sync} {} {} {} {} {} {} {digest:016x} {install_us} {dispatch} {arrival} {painted} {} {} {} {text_layout} {text_paint} {} {} {syncs} {} {fallback}",
                WALL_APPLY.get() / 1000,
                WALL_CHANGES.get(),
                p.planned,
                p.planning.as_micros(),
                p.styled,
                p.style.as_micros(),
                w.execution.as_micros(),
                w.transfer.as_micros(),
                w.evaluated,
                w.queue.as_micros(),
                w.delivery.as_micros(),
                p.partial
            );
            break;
        }
    }
    if let Some(dir) = frame_dir {
        std::fs::write(dir.join("frames.txt"), frame_log).unwrap();
    }
    assert!(shutdown_window(&state));
}
