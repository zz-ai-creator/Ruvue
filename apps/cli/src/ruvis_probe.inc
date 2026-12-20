// Opt-in automation for the fixed desktop workload. All actions use the window's
// event loop and normal asynchronous bridge; no preview settlement or readback.
#[cfg(feature = "script")]
mod desktop_probe {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    #[derive(Clone, Copy, PartialEq)]
    enum Phase {
        Start,
        Idle,
        Scroll,
        Edit,
        Drain,
        Batch,
        Bottom,
        Wait,
        Blocked,
        Resume,
        Recovery,
        Done,
    }

    struct Probe {
        origin: Instant,
        since: Instant,
        phase: Phase,
        n: usize,
        pending: bool,
        submissions: usize,
        list: Option<Handle>,
        editor: Option<Handle>,
        first: Option<Handle>,
        last: Option<Handle>,
        handler: Option<Instant>,
        gpu: Option<String>,
    }

    fn ms(d: Duration) -> f64 {
        d.as_secs_f64() * 1000.
    }

    fn find(scene: &Scene, view: &WindowState, label: &str) -> Handle {
        view.live
            .mounted
            .values()
            .map(|m| m.handle)
            .find(|&h| scene.semantics(h).is_some_and(|(name, _)| name == label))
            .unwrap_or_else(|| panic!("Missing desktop control: {label}"))
    }

    fn mark(name: &str) {
        println!("{}", json!({"type":"phase","phase":name}));
    }

    impl Probe {
        fn schedule(&mut self, wake: &desktop::Wake) {
            self.since = Instant::now();
            self.submissions = 0;
            self.pending = true;
            assert!(wake.update(Vec::new));
        }

        fn click(&mut self, wake: &desktop::Wake, h: Handle) {
            self.since = Instant::now();
            self.submissions = 0;
            assert!(wake.input(ui::Input::Click(h)));
        }

        fn before(&mut self, s: &mut Scene, view: &mut WindowState) {
            use Phase::*;
            if !std::mem::take(&mut self.pending) {
                return;
            }
            match self.phase {
                Scroll => {
                    let step = match self.n {
                        82 => 8.,
                        83 => -8.,
                        0..=81 => 32.,
                        _ => -32.,
                    };
                    assert!(s.wheel_xy(400, 300, 0., step));
                }
                Edit | Recovery => {
                    let editor = self.editor.unwrap();
                    if s.focused() != Some(editor) {
                        s.dispatch(ui::Input::Focus(editor));
                    }
                    assert_eq!(s.focused(), Some(editor));
                    let c = if self.phase == Edit { "a" } else { "x" };
                    assert!(s.edit(ui::Edit::Commit(c.into())));
                }
                Bottom => {
                    assert!(s.wheel_xy(400, 300, 0., 2632.));
                    view.bridge.session.worker.set_profiling(true);
                }
                Wait if view.bridge.session.worker.is_executing() => {
                    self.phase = Blocked;
                    self.since = Instant::now();
                    self.submissions = 0;
                    assert!(s.wheel_xy(400, 300, 0., -8.));
                }
                _ => {}
            }
        }

        fn sample(&self, name: &str, stats: &ui::Stats, end: Instant) {
            let pixels: u64 = stats
                .regions
                .iter()
                .map(|r| {
                    let [x, y, right, bottom] = r.edges();
                    (right - x) as u64 * (bottom - y) as u64
                })
                .sum();
            assert!(pixels > 0, "Missing {name} damage");
            println!(
                "{}",
                json!({"type":"sample","phase":name,"ms":ms(end-self.since),
                "atMs":ms(end-self.origin),"presentMs":ms(stats.present_time.unwrap()),
                "pixels":pixels,"submissions":self.submissions,"workerStalled":self.phase==Phase::Blocked})
            );
        }

        fn presented(
            &mut self,
            s: &Scene,
            stats: &ui::Stats,
            w: &desktop::Wake,
            view: &WindowState,
        ) {
            use Phase::*;
            let end = Instant::now();
            self.submissions += 1;
            let worker = &view.bridge.session.worker;
            let settled = !worker.busy() && worker.queued() == 0;
            #[cfg(feature = "gles")]
            let gpu = stats.gpu_renderer.clone();
            #[cfg(not(feature = "gles"))]
            let gpu: Option<String> = None;
            if self.phase != Start {
                assert_eq!(self.gpu, gpu, "Renderer changed");
            }
            assert_eq!(s.logical_size(), [800., 600.]);
            let label = |h| s.semantics(h).unwrap().0;
            let offset = || s.scroll_range(self.list.unwrap()).unwrap().0;
            let value = || s.editor(self.editor.unwrap()).unwrap().text();
            if self.phase != Idle && self.phase != Start {
                assert!(
                    self.since.elapsed() < Duration::from_secs(5),
                    "Desktop action timed out"
                );
            }
            match self.phase {
                Start => {
                    let size = s.physical_size();
                    assert_eq!(size, [800, 600], "Probe requires 1x scale");
                    self.editor = Some(find(s, view, "Search"));
                    self.first = Some(find(s, view, "Row 001"));
                    self.last = Some(find(s, view, "Row 100"));
                    self.list = Some(
                        view.live
                            .mounted
                            .values()
                            .map(|m| m.handle)
                            .find(|&h| s.scroll_range(h) == Some((0., 2632.)))
                            .unwrap_or_else(|| panic!("Expected 100 rows, observed scroll ranges {:?}", view.live.mounted.values().filter_map(|m|s.scroll_range(m.handle)).collect::<Vec<_>>())),
                    );
                    self.gpu = gpu;
                    println!(
                        "{}",
                        json!({"type":"ready","debug":cfg!(debug_assertions),
                        "readyMs":ms(end-self.origin),"width":size[0],"height":size[1],"scale":1,
                        "engine":if cfg!(feature="v8") {"v8"} else {"quickjs"},
                        "renderer":if cfg!(feature="gles") {"gles"} else {"software"},"gpu":self.gpu})
                    );
                    self.phase = Idle;
                    mark("idle");
                    self.since = Instant::now();
                    let wake = w.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(1));
                        wake.update(Vec::new);
                    });
                }
                Idle if self.since.elapsed() >= Duration::from_secs(1) => {
                    self.phase = Scroll;
                    mark("scroll");
                    self.schedule(w);
                }
                Scroll => {
                    let distance = if self.n < 83 {
                        ((self.n + 1) * 32).min(2632)
                    } else {
                        (165 - self.n) * 32
                    };
                    assert_eq!(offset(), distance as f64);
                    self.sample("scroll", stats, end);
                    self.n += 1;
                    if self.n == 166 {
                        self.n = 0;
                        self.phase = Edit;
                        mark("edit");
                    }
                    self.schedule(w);
                }
                Edit => {
                    assert_eq!(value(), "a".repeat(self.n + 1));
                    self.sample("edit", stats, end);
                    self.n += 1;
                    if self.n == 100 {
                        self.phase = Drain;
                    }
                    self.schedule(w);
                }
                Drain if settled => {
                    self.phase = Batch;
                    self.n = 0;
                    mark("batch");
                    self.click(w, self.first.unwrap());
                }
                Batch => {
                    let expected = if self.n % 2 == 0 {
                        "Item 001"
                    } else {
                        "Row 001"
                    };
                    if label(self.first.unwrap()) != expected {
                        return;
                    }
                    assert!(settled);
                    self.sample("batch", stats, end);
                    self.n += 1;
                    if self.n == 100 {
                        assert_eq!(label(self.last.unwrap()), "Row 100");
                        self.phase = Bottom;
                        self.schedule(w);
                    } else {
                        self.click(w, self.first.unwrap());
                    }
                }
                Bottom => {
                    assert_eq!(offset(), 2632.);
                    assert_eq!(
                        s.bounds(self.last.unwrap()).unwrap().unwrap().edges()[1],
                        568
                    );
                    mark("blocked");
                    self.phase = Wait;
                    self.handler = Some(Instant::now());
                    let wake=w.clone();
                    worker.on_profile_start(move || { wake.update(Vec::new); });
                    self.click(w, self.last.unwrap());
                    self.pending = true;
                }
                Wait => {
                    self.pending = true;
                    assert!(worker.busy() || worker.queued()!=0 || worker.is_executing(), "Missed blocked handler");
                }
                Blocked => {
                    assert!(
                        worker.is_executing(),
                        "Handler did not overlap the submitted wheel frame"
                    );
                    assert_eq!(offset(), 2624.);
                    assert_eq!(
                        s.bounds(self.last.unwrap()).unwrap().unwrap().edges()[1],
                        576
                    );
                    self.sample("blocked", stats, end);
                    self.phase = Resume;
                }
                Resume if settled => {
                    assert_eq!(label(self.last.unwrap()), "Item 100");
                    assert!(self.handler.unwrap().elapsed() >= Duration::from_millis(95));
                    mark("recovery");
                    self.phase = Recovery;
                    self.schedule(w);
                }
                Recovery => {
                    assert_eq!(value(), format!("{}x", "a".repeat(100)));
                    self.sample("recovery", stats, end);
                    self.phase = Done;
                    self.schedule(w);
                }
                Done if settled => {
                    assert_eq!(value(), format!("{}x", "a".repeat(100)));
                    println!(
                        "{}",
                        json!({"type":"done","ok":true,"rows":100,"edits":101})
                    );
                    w.close();
                }
                _ => {}
            }
        }
    }
    pub fn run(origin: Instant) {
        let probe = Rc::new(RefCell::new(Probe {
            origin,
            since: origin,
            phase: Phase::Start,
            n: 0,
            pending: false,
            submissions: 0,
            list: None,
            editor: None,
            first: None,
            last: None,
            handler: None,
            gpu: None,
        }));
        let before = probe.clone();
        run_desktop_with(
            (800, 600),
            Some(1.),
            move |s, v| before.borrow_mut().before(s, v),
            |s, stats, w, v| probe.borrow_mut().presented(s, stats, w, v),
        );
        assert!(
            matches!(probe.borrow().phase, Phase::Done),
            "Window closed early"
        );
    }
}
