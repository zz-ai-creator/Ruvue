// Opt-in desktop workload for examples/rust-workbench/timeline.
// Only accept the presentation carrying the expected clip after each move.
#[cfg(feature = "native-view")]
mod desktop_probe {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    fn clip(s: &Scene, view: &WindowState) -> u32 {
        view.live
            .mounted
            .values()
            .find_map(|m| {
                let Visual::Text(text, ..) = s.properties(m.handle).ok()?.0 else {
                    return None;
                };
                text.strip_prefix("Clip ")?
                    .strip_suffix(" / gain 0")?
                    .parse()
                    .ok()
            })
            .expect("Timeline clip label missing")
    }

    pub fn run(origin: Instant) {
        let count: usize = std::env::var("RUVUE_TIMELINE_MOVES")
            .map(|v| v.parse().expect("Invalid move count"))
            .unwrap_or(1000);
        let idle = std::env::var("RUVUE_TIMELINE_IDLE").as_deref() == Ok("1");
        assert!((1..=100_000).contains(&count));
        let request = Rc::new(RefCell::new(None::<usize>));
        let input = request.clone();
        let dispatch = Rc::new(RefCell::new(origin));
        let timestamp = dispatch.clone();
        let mut started = false;
        let mut submissions = 0;
        let mut n = 0;
        let mut since = origin;
        let dx = |i: usize| 5 * (1 + i % 100) as i32;
        run_desktop_with(
            (720, 420),
            Some(1.),
            move |s, view| {
                let Some(i) = input.borrow_mut().take() else {
                    return;
                };
                let worker = &mut view.bridge.session.worker;
                if i == 0 {
                    worker.set_profiling(true);
                    worker.take_profile();
                } else {
                    let p = worker.take_profile();
                    println!(
                        "{}",
                        json!({"type":"worker","index":i-1,
                        "queueNs":p.queue.as_nanos(),"executionNs":p.execution.as_nanos(),
                        "transferNs":p.transfer.as_nanos(),"deliveryNs":p.delivery.as_nanos(),
                        "entries":p.patch_entries,"bytes":p.patch_bytes,"native":p.native,
                        "evaluated":p.evaluated,"reused":p.reused})
                    );
                }
                if i == count {
                    s.dispatch_at(ui::Input::Up(70 + dx(i - 1), 130), Instant::now());
                    return;
                }
                if i == 0 {
                    s.dispatch_at(ui::Input::Down(70, 130), Instant::now());
                }
                *timestamp.borrow_mut() = Instant::now();
                s.pointer_move(70 + dx(i), 130);
            },
            |s, stats, wake, view| {
                let end = Instant::now();
                assert_eq!(s.physical_size(), [720, 420]);
                #[cfg(feature = "gpu")]
                let gpu = (
                    &stats.gpu_renderer,
                    stats.gpu_paths,
                    stats.gpu_readback_bytes,
                );
                #[cfg(not(feature = "gpu"))]
                let gpu = (None::<String>, 0, 0);
                if n == count {
                    if request.borrow().is_none()
                        && s.captured().is_none()
                        && !view.bridge.session.worker.busy()
                        && view.bridge.session.worker.queued() == 0
                    {
                        assert_eq!(clip(s, view), (dx(n - 1) as u32 * 200).min(99_999));
                        println!("{}", json!({"type":"released","moves":n}));
                        wake.close();
                    } else {
                        assert!((end - since).as_secs() < 5);
                        assert!(wake.update(Vec::new));
                    }
                    return;
                }
                if idle && started {
                    return;
                }
                if !started {
                    assert_eq!(clip(s, view), 0);
                    println!(
                        "{}",
                        json!({"type":"start","ns":(end-origin).as_nanos(),"gpu":gpu})
                    );
                    started = true;
                    if idle {
                        // Keep the UI loop live without synthesizing drag input.
                        let close = wake.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_secs(1));
                            close.close();
                        });
                        return;
                    }
                } else {
                    submissions += 1;
                    assert!((end - since).as_secs() < 5, "Timeline worker timeout");
                    let actual = clip(s, view);
                    let expected = (dx(n) as u32 * 200).min(99_999);
                    if request.borrow().is_some() || actual != expected {
                        assert_eq!(
                            actual,
                            if n == 0 {
                                0
                            } else {
                                (dx(n - 1) as u32 * 200).min(99_999)
                            }
                        );
                        return;
                    }
                    assert!(s.captured().is_some());
                    assert!(!stats.regions.is_empty());
                    println!(
                        "{}",
                        json!({"type":"move","index":n,"clip":actual,
                        "ns":(end-*dispatch.borrow()).as_nanos(),"wakeNs":(*dispatch.borrow()-since).as_nanos(),"presentNs":stats.present_time.unwrap().as_nanos(),
                        "submissions":submissions,"gpu":gpu})
                    );
                    n += 1;
                }
                submissions = 0;
                since = Instant::now();
                *request.borrow_mut() = Some(n);
                assert!(wake.update(Vec::new));
            },
        );
        assert_eq!(n, if idle { 0 } else { count }, "Window closed before all moves were presented");
    }
}
