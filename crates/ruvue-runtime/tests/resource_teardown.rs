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
