// Only the desktop development host carries a watch field. It is always disabled.
macro_rules! case_constructor {
    ($($fields:tt)*) => {
        fn new_case(bridge: Bridge) -> WindowState {
            WindowState {
                $($fields)*
                bridge,
                live: Live::new(),
                frame_trace: None,
                clipboard: None,
                watchdog: None,
                clocks: Default::default(),
                failure: None,
            }
        }
    }
}

// Shared input sequence for the IR and static test drivers.
mod exercise {
    use super::{Bridge, Scene, WindowState, observe};
    use ruvis::ui::Input;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    fn settle(v: &mut WindowState, scene: &mut Scene, rx: &mpsc::Receiver<()>) {
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            if v.bridge.settle(&mut v.live, scene, rx).unwrap() {
                v.sync(scene);
            }
            assert_eq!(v.failure, None);
            if !v.bridge.session.worker.busy() && v.bridge.session.worker.queued() == 0 {
                scene.render().unwrap();
                return;
            }
            assert!(Instant::now() < until, "worker did not settle");
        }
    }

    fn input(v: &mut WindowState, s: &mut Scene, rx: &mpsc::Receiver<()>, event: Input) {
        let handle = s.dispatch(event);
        observe(v, s);
        if let Some(h) = handle {
            if v.bridge.input(&v.live, h).unwrap() {
                v.sync(s);
            }
            v.bridge.keyboard(&v.live, s).unwrap();
        }
        settle(v, s, rx);
    }

    pub(super) fn render(frames: &mut Vec<u32>) {
        let (tx, rx) = mpsc::channel();
        {
            let mut scene = Scene::new(320, 140, 1.).unwrap();
            let bridge = Bridge::start(move || {
                let _ = tx.send(());
            })
            .unwrap();
            let mut state = super::new_case(bridge);
            settle(&mut state, &mut scene, &rx);
            assert!(scene.focused().is_none());
            frames.clear();
            frames.extend_from_slice(scene.pixels());
            input(&mut state, &mut scene, &rx, Input::Tab(false));
            assert!(scene.focused().is_some());
            for _ in 0..2 {
                input(&mut state, &mut scene, &rx, Input::Activate);
                frames.extend_from_slice(scene.pixels());
            }
            assert_eq!(frames.len(), 3 * 320 * 140);
            // Deliberately drop the previous case with focus and checked state.
            input(&mut state, &mut scene, &rx, Input::Activate);
            assert!(scene.focused().is_some());
            assert_eq!(scene.pixels(), &frames[320 * 140..2 * 320 * 140]);
        }
        // The wake sender belongs to this case. Wait for teardown, not a timer tick.
        let deadline = Instant::now() + Duration::from_secs(5);
        while rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            != Err(mpsc::RecvTimeoutError::Disconnected)
        {
            assert!(Instant::now() < deadline, "worker wake endpoint retained");
        }
    }
}
