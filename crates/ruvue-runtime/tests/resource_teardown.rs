use ruvue_runtime::{
    Behavior, Error, Patch, Policy, Result, Value, Worker,
    graphics::{CanvasSource, DrawingSource, Path},
    tasks::{TaskPort, Tasks},
};
use std::{sync::mpsc, time::Duration};

const WAIT: Duration = Duration::from_secs(5);

struct Shutdown {
    id: ruvue_runtime::InstanceId,
    closed: mpsc::Sender<bool>,
    release: mpsc::Receiver<()>,
}
impl Behavior for Shutdown {
    fn action(&mut self, _: &str, _: &[Value]) -> Result<()> {
        unreachable!()
    }
    fn settle(&mut self) -> Result<Patch> {
        Ok(Patch::default())
    }
    fn unmount(&mut self) {
        self.closed.send(self.id.is_closed()).unwrap();
        self.release.recv_timeout(WAIT).unwrap();
    }
}

#[test]
fn shutdown_waits_for_cleanup_without_invalidating_the_script_session_early() {
    for stall in [false, true] {
        let (closed, status) = mpsc::channel();
        let (resume, release) = mpsc::channel();
        let mut worker = Worker::mount(
            move |inputs| {
                Ok((
                    Shutdown {
                        id: inputs.instance().clone(),
                        closed,
                        release,
                    },
                    Patch::default(),
                ))
            },
            &[],
            vec![],
            || {},
        )
        .unwrap();
        worker.checkpoint(WAIT).unwrap();
        let id = worker.instance();
        if stall {
            assert!(worker.shutdown(Duration::from_millis(100)).is_err());
            assert!(id.is_closed());
        }
        resume.send(()).unwrap();
        worker.shutdown(WAIT).unwrap();
        assert!(!status.try_recv().unwrap());
        assert!(id.is_closed());
        worker.shutdown(WAIT).unwrap();
        assert!(matches!(
            status.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
    }
}

struct Resources {
    _tasks: Tasks<()>,
    _canvas: CanvasSource,
    _drawing: DrawingSource,
    // Last field. Disconnection signals that resources have been dropped.
    _alive: mpsc::Sender<()>,
}
impl Behavior for Resources {
    fn action(&mut self, name: &str, _: &[Value]) -> Result<()> {
        if name == "panic" {
            panic!("intentional worker panic");
        }
        Err(Error::Type("intentional error".into()))
    }
    fn settle(&mut self) -> Result<Patch> {
        Ok(Patch::default())
    }
}

#[test]
fn late_result_cannot_reach_replacement_after_root_termination() {
    for exit in ["cancel", "drop", "error", "panic"] {
        let port = TaskPort::new(|| {});
        let worker_port = port.clone();
        let (alive, gone) = mpsc::channel::<()>();
        let (publish, keys) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (notify, cancelled) = mpsc::channel();
        let owner = ("timeline".to_owned(), "first".to_owned());
        let key = owner.clone();
        let mut worker = Worker::mount(
            move |_| {
                let mut tasks = Tasks::attach(&worker_port, &key);
                tasks.after("timer", 50, |_| panic!("stale timer")).unwrap();
                tasks
                    .latest(
                        "job",
                        Some(100),
                        move |token| {
                            gate.recv_timeout(WAIT).unwrap();
                            notify.send(token.is_cancelled()).unwrap();
                        },
                        |_, _| panic!("stale result"),
                    )
                    .unwrap();
                let path = Path::rect([0., 0., 8., 8.], 0xabcdef).unwrap();
                let canvas = CanvasSource::new([path.clone()]);
                let mut drawing = DrawingSource::default();
                drawing.set(1, path);
                publish
                    .send([
                        canvas.publish(tasks.graphics()),
                        drawing.publish(tasks.graphics()),
                    ])
                    .unwrap();
                Ok((
                    Resources {
                        _tasks: tasks,
                        _canvas: canvas,
                        _drawing: drawing,
                        _alive: alive,
                    },
                    Patch::default(),
                ))
            },
            &[],
            vec![],
            || {},
        )
        .unwrap();
        worker.checkpoint(WAIT).unwrap();
        let keys = keys.recv_timeout(WAIT).unwrap();
        let mut clocks = ruvue_runtime::tasks::Routes::default();
        port.update_routes(&mut clocks);
        assert_eq!(clocks.deadlines.len(), 2);
        assert!(keys.iter().all(|k| port.graphics().resolve(k).is_some()));
        let identity = worker.instance();
        match exit {
            "cancel" => worker.cancel(),
            "drop" => drop(worker),
            _ => {
                worker.push(exit, vec![], Policy::Ordered).unwrap();
                worker.submit().unwrap();
                match worker.checkpoint(WAIT) {
                    Err(Error::Type(_)) if exit == "error" => {}
                    Err(Error::Script(msg)) if exit == "panic" && msg.contains("panicked") => {}
                    _ => panic!("unexpected worker termination"),
                }
            }
        }
        assert_eq!(
            gone.recv_timeout(WAIT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        assert!(identity.is_closed());
        port.update_routes(&mut clocks);
        assert!(clocks.deadlines.is_empty());
        assert!(keys.iter().all(|k| port.graphics().resolve(k).is_none()));
        let mut next = Tasks::attach(&port, &owner);
        next.after("timer", 50, |done| *done = true).unwrap();
        let (start, wait) = mpsc::channel();
        next.latest(
            "job",
            None,
            move |_| {
                wait.recv_timeout(WAIT).unwrap();
                42
            },
            |done, value| *done = value.unwrap() == 42,
        )
        .unwrap();
        release.send(()).unwrap();
        assert!(cancelled.recv_timeout(WAIT).unwrap());
        assert_eq!(port.next(None).unwrap(), None);
        port.update_routes(&mut clocks);
        assert_eq!(clocks.deadlines.len(), 1);
        let mut done = false;
        assert!(next.deliver(&mut done, *clocks.deadlines.keys().next().unwrap(), true));
        assert!(done);
        done = false;
        start.send(()).unwrap();
        let fresh = port
            .next(Some(std::time::Instant::now() + WAIT))
            .unwrap()
            .unwrap();
        assert!(next.deliver(&mut done, fresh, false));
        assert!(done);
        assert_eq!(port.next(None).unwrap(), None);
    }
}

#[test]
fn offline_fence_waits_for_detached_jobs_and_rejects_stale_ports() {
    use ruvue_runtime::teardown::scoped;
    let (release, wait) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let result = scoped(Duration::from_millis(30), || {
        let port = TaskPort::default();
        let mut tasks = Tasks::<()>::attach(&port, &("page".into(), String::new()));
        tasks
            .latest(
                "hold",
                None,
                move |cancel| {
                    wait.recv_timeout(WAIT).unwrap();
                    finished.send(cancel.is_cancelled()).unwrap();
                },
                |_, _| panic!("late completion"),
            )
            .unwrap();
        Ok(())
    });
    assert!(result.unwrap_err().contains("draining"));
    release.send(()).unwrap();
    assert!(done.recv_timeout(WAIT).unwrap());

    let mut retained = None;
    let result = scoped(Duration::from_millis(30), || {
        retained = Some(TaskPort::default().host().clone());
        Ok(())
    });
    assert!(result.unwrap_err().contains("draining"));
    drop(retained);
    let mut graphics = None;
    let result = scoped(Duration::from_millis(30), || {
        graphics = Some(TaskPort::default().graphics().clone());
        Ok(())
    });
    assert!(result.unwrap_err().contains("draining"));
    drop(graphics);
    let (_, stats) = scoped(WAIT, || {
        drop(TaskPort::default());
        Ok(())
    })
    .unwrap();
    assert_eq!(stats.jobs, 0);
}

struct RejectCleanup;
impl Behavior for RejectCleanup {
    fn action(&mut self, _: &str, _: &[Value]) -> Result<()> {
        Ok(())
    }
    fn settle(&mut self) -> Result<Patch> {
        Ok(Patch::default())
    }
    fn close_component(&mut self) -> Result<()> {
        Err(Error::Script("failed unmount".into()))
    }
    fn reproject(&mut self, _: &ruvue_runtime::view::Plan) -> Result<Patch> {
        self.settle()
    }
    fn finish_reproject(&mut self, commit: bool) -> Result<()> {
        Err(Error::Script(
            if commit {
                "failed commit"
            } else {
                "failed restore"
            }
            .into(),
        ))
    }
}

#[test]
fn failed_cleanup_is_terminal_including_commit_and_restore() {
    for mode in ["commit", "restore", "unmount"] {
        let mut worker = Worker::mount(
            |_| Ok((RejectCleanup, Patch::default())),
            &[],
            vec![],
            || {},
        )
        .unwrap();
        worker.checkpoint(WAIT).unwrap();
        let error = if mode == "unmount" {
            worker.shutdown(WAIT).unwrap_err()
        } else {
            worker
                .try_reproject(&Default::default(), &[], |_| {
                    if mode == "commit" {
                        Ok(())
                    } else {
                        Err(Error::Busy)
                    }
                })
                .unwrap_err()
        };
        assert!(
            error.to_string().contains(&format!("failed {mode}")),
            "{error}"
        );
        assert!(worker.instance().is_closed());
        assert_eq!(
            worker.push("late", vec![], Policy::Ordered),
            Err(Error::Closed)
        );
    }
}

#[test]
fn receipt_includes_destruction_of_the_last_wake_callback() {
    struct Wake(mpsc::Sender<()>, std::sync::Mutex<mpsc::Receiver<()>>);
    impl Drop for Wake {
        fn drop(&mut self) {
            self.0.send(()).unwrap();
            self.1.get_mut().unwrap().recv_timeout(WAIT).unwrap();
        }
    }
    let (entered, ready) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    std::thread::scope(|scope| {
        let result = ruvue_runtime::teardown::scoped(Duration::from_millis(30), || {
            let wake = Wake(entered, std::sync::Mutex::new(gate));
            let port = TaskPort::new(move || {
                std::hint::black_box(&wake);
            });
            scope.spawn(move || drop(port));
            ready.recv_timeout(WAIT).unwrap();
            Ok(())
        });
        release.send(()).unwrap();
        assert!(result.unwrap_err().contains("draining"));
    });
}

#[test]
fn document_wheel_defaults_to_passive_until_explicitly_overridden() {
    let port = TaskPort::default();
    let host = port.host();
    let mut tasks = Tasks::<()>::attach(&port, &("field".into(), "row".into()))
        .with_listener_actions(&[("observe", "Event")]);
    for capture in [false, true] {
        tasks
            .listen_document("key", "wheel", capture, "observe")
            .unwrap();
        let first = host.document_listeners();
        assert_eq!(first.len(), 1);
        let (id, kind, phase, passive) = first[0];
        assert_eq!(kind.spec().name, "wheel");
        assert_eq!(phase, capture);
        assert!(passive);
        tasks
            .listen_document_with_passive("key", "wheel", capture, false, "observe")
            .unwrap();
        let second = host.document_listeners();
        assert_eq!(second.len(), 1);
        assert_ne!(second[0].0, id);
        assert!(!second[0].3);
        assert!(
            tasks
                .listen_document("key", "Wheel", capture, "observe")
                .is_err()
        );
        assert_eq!(host.document_listeners(), second);
        tasks
            .listen_document("key", "click", capture, "observe")
            .unwrap();
        assert!(!host.document_listeners()[0].3);
    }
    drop(tasks);
    assert!(host.document_listeners().is_empty());
}

#[test]
fn document_listeners_follow_the_component_task_scope() {
    let port = TaskPort::default();
    let host = port.host();
    let attach = |row: &str| {
        Tasks::<()>::attach(&port, &("field".into(), row.into()))
            .with_listener_actions(&[("press", "MouseEvent"), ("activate", "PointerEvent")])
    };
    let mut first = attach("a");
    let mut second = attach("b");
    first
        .listen_document("base", "click", true, "press")
        .unwrap();
    assert!(
        first
            .listen_document("base", "mousedown", true, "activate")
            .is_err()
    );
    first.cancel("base");
    first
        .listen_document("key", "click", true, "activate")
        .unwrap();
    second
        .listen_document("key", "click", true, "activate")
        .unwrap();
    let pair = host.document_listeners();
    assert_eq!(pair.len(), 2);
    assert!(host.take_document_listener_change());
    assert!(!host.take_document_listener_change());
    assert!(
        first
            .listen_document("key", "keydown", true, "press")
            .is_err()
    );
    assert_eq!(host.document_listeners(), pair);
    first
        .listen_document("key", "mousedown", false, "press")
        .unwrap();
    let replaced = host.document_listeners();
    assert_eq!(replaced.len(), 2);
    assert_eq!(replaced[0], pair[1]);
    assert!(!replaced[1].2);
    first.cancel("key");
    assert_eq!(host.document_listeners(), [pair[1]]);
    drop(second);
    assert!(host.document_listeners().is_empty());
}

#[test]
fn repeated_native_mounts_release_timers_and_graphics_before_owner_reuse() {
    use ruvue_runtime::surface::SurfaceSource;
    use std::sync::Arc;
    let port = TaskPort::new(|| {});
    let owner = ("preview".to_owned(), "same-key".to_owned());
    let mut routes = ruvue_runtime::tasks::Routes::default();
    let mut retired = None;
    for generation in 0..1000 {
        let mut tasks = Tasks::<()>::attach(&port, &owner);
        tasks
            .after("refresh", 60000, |_| panic!("retired timer"))
            .unwrap();
        let token = Arc::new(());
        let weak = Arc::downgrade(&token);
        let source = SurfaceSource::window(move |_| {
            let _ = &token;
        });
        let key = source.publish(tasks.graphics());
        port.update_routes(&mut routes);
        assert_eq!(routes.deadlines.len(), 1);
        assert!(port.graphics().resolve(&key).is_some());
        if let Some(previous) = retired.as_deref() {
            assert!(
                port.graphics().resolve(previous).is_none(),
                "generation {generation}"
            );
        }
        drop(source);
        drop(tasks);
        port.update_routes(&mut routes);
        assert!(routes.deadlines.is_empty());
        assert!(port.graphics().resolve(&key).is_none());
        assert!(weak.upgrade().is_none());
        retired = Some(key);
    }
}
