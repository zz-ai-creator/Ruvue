use ruvue_runtime::{Behavior, Error, Inputs, Kind, Patch, Policy, Result, Value, Worker};
use std::{rc::Rc, sync::mpsc, time::Duration};

const WAIT: Duration = Duration::from_secs(5);
struct Counter {
    // A real non-Send, non-Clone component, independent of any VM or scene.
    state: Rc<i32>,
    input: Inputs,
    dropped: mpsc::Sender<()>,
    invalid: bool,
}
impl Counter {
    fn project(&self) -> Patch {
        Patch {
            entries: vec![(0, Value::Number(*self.state as f64))],
            ..Patch::default()
        }
    }
}
impl Behavior for Counter {
    fn action(&mut self, name: &str, _: &[Value]) -> Result<()> {
        match name {
            "inc" => *Rc::make_mut(&mut self.state) += 1,
            "read" => {
                let Value::Number(n) = self.input.get(0)? else {
                    return Err(Error::Closed);
                };
                self.state = Rc::new(n as i32);
            }
            "invalid" => self.invalid = true,
            "fail" => return Err(Error::Type("rejected".into())),
            _ => return Err(Error::Unsupported("action")),
        }
        Ok(())
    }
    fn settle(&mut self) -> Result<Patch> {
        let mut p = self.project();
        if self.invalid {
            p.entries.push((1, Value::Bool(true)));
        }
        Ok(p)
    }
    fn unmount(&mut self) {
        let _ = self.dropped.send(());
    }
}
fn mount() -> (Worker, mpsc::Receiver<()>) {
    let (dropped, rx) = mpsc::channel();
    let mut w = Worker::mount(
        move |input| {
            let counter = Counter {
                state: Rc::new(0),
                input,
                dropped,
                invalid: false,
            };
            let initial = counter.project();
            Ok((counter, initial))
        },
        &[Kind::Int],
        vec![Value::Number(0.)],
        || {},
    )
    .unwrap();
    assert_eq!(w.checkpoint(WAIT).unwrap(), [(0, 0, Value::Number(0.))]);
    (w, rx)
}

#[test]
fn roots_have_independent_state_and_expiring_targets() {
    let (mut a, done) = mount();
    let (mut b, other) = mount();
    let id = a.instance();
    a.push_to(&id, "inc", vec![], Policy::Ordered).unwrap();
    b.edit(0, Value::Number(7.)).unwrap();
    b.push("read", vec![], Policy::Ordered).unwrap();
    b.submit().unwrap();
    a.submit().unwrap();
    assert_eq!(b.checkpoint(WAIT).unwrap(), []);
    assert_eq!(a.checkpoint(WAIT).unwrap(), [(0, 0, Value::Number(1.))]);
    drop(a);
    done.recv_timeout(WAIT).unwrap();
    assert!(id.is_closed());
    assert_eq!(
        b.push_to(&id, "inc", vec![], Policy::Ordered),
        Err(Error::Closed)
    );
    b.push("inc", vec![], Policy::Ordered).unwrap();
    b.submit().unwrap();
    assert_eq!(b.checkpoint(WAIT).unwrap(), [(0, 1, Value::Number(8.))]);
    b.cancel();
    other.recv_timeout(WAIT).unwrap();
    assert_eq!(
        other.recv_timeout(WAIT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}
#[test]
fn failed_batches_never_publish_partial_changes() {
    for failure in ["fail", "invalid"] {
        let (mut w, done) = mount();
        w.push("inc", vec![], Policy::Ordered).unwrap();
        w.push(failure, vec![], Policy::Ordered).unwrap();
        w.submit().unwrap();
        assert!(matches!(w.checkpoint(WAIT), Err(Error::Type(_))));
        done.recv_timeout(WAIT).unwrap();
        assert!(w.instance().is_closed());
        assert_eq!(w.push("inc", vec![], Policy::Ordered), Err(Error::Closed));
    }
}
