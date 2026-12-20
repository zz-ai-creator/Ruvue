use super::*;
use std::{hint::black_box, time::Instant};
struct Rows;
impl Tree for Rows {
    type Key = usize;
    fn parent(&self, k: &usize) -> Option<&usize> {
        (*k != 0).then_some(&0)
    }
    fn tag(&self, _: &usize) -> &str {
        "div"
    }
    fn id(&self, k: &usize) -> Option<&str> {
        (*k == 0).then_some("root")
    }
    fn has_class(&self, k: &usize, name: &str) -> bool {
        *k != 0 && name == "row"
    }
}
#[test]
fn borrowed_queries_and_identity() {
    for bad in ["", "[", "a,", "div + span", "div >", "::before"] {
        assert!(Selector::parse(bad).is_err(), "{bad}")
    }
    let query = Selector::parse("#root > div.row, .row").unwrap();
    assert_eq!(
        (0..10001).filter(|k| query.matches(&Rows, k)).count(),
        10000
    );
    let host = Host::default();
    assert!(host.document().get_element_by_id("root").is_none());
    host.present(Viewport::default(), |_, _| panic!("unexpected mount scan"));
    let old = host.node(1);
    let fresh = host.node(2);
    let (send, recv) = std::sync::mpsc::channel();
    host.wake_ui(move || send.send(()).unwrap());
    std::thread::scope(|scope| {
        scope.spawn(move || {
            assert!(!old.is_connected());
            assert!(fresh.is_connected());
            assert!(fresh.focus());
        });
        for _ in 0..3 {
            recv.recv_timeout(std::time::Duration::from_secs(2))
                .unwrap();
            assert!(host.service_web(|id, op| {
                assert!(matches!(op, WebOp::Connected | WebOp::Focus));
                WebValue::Bool(id == 2)
            }));
        }
    });
}
#[test]
fn bounded_event_delivery() {
    use crate::events::{Kind, Phase};
    let host = Host::default();
    let guard = host.registration(7);
    for n in 0..300 {
        host.notify_event(7, n, Kind::Click, Phase::Target, None)
    }
    assert!(host.take_events(&[8]).is_empty());
    let notices = host.take_events(&[7]);
    assert_eq!(notices.len(), 256);
    assert_eq!(notices[0].current_target, "44");
    drop(guard);
    assert!(host.0.lock().unwrap().active_subscriptions.is_empty());
}
#[test]
#[ignore = "release timing"]
fn frame_cost() {
    let host = Host::default();
    println!("handle={} bytes", std::mem::size_of::<WebElement>());
    for n in [10, 1000, 10000] {
        let mut publish = vec![];
        let mut query = vec![];
        for i in 0..220 {
            let t = Instant::now();
            host.present(black_box(Viewport::default()), |_, _| panic!());
            let elapsed = t.elapsed().as_nanos();
            let t = Instant::now();
            let selector = Selector::parse(black_box(".row")).unwrap();
            let ids: Vec<_> = (1..=n).filter(|k| selector.matches(&Rows, k)).collect();
            assert_eq!(black_box(ids.len()), n);
            let cost = t.elapsed().as_nanos();
            if i >= 20 {
                publish.push(elapsed);
                query.push(cost);
            }
        }
        publish.sort();
        query.sort();
        println!(
            "rows={n} publish={}/{} query={}/{}",
            publish[100], publish[190], query[100], query[190]
        );
    }
}
