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
    let query = Selector::parse("#root > div.row, .row").unwrap();
    assert_eq!(
        (0..10001).filter(|k| query.matches(&Rows, k)).count(),
        10000
    );
    let host = Host::default();
    assert!(host.document().get_element_by_id("root").is_none());
    host.present(Viewport::default());
    let old = host.node(1);
    let fresh = host.node(2);
    let foreign = Host::default().node(2);
    assert!(!fresh.is_same_node(&foreign));
    assert!(!fresh.contains(&foreign));
    assert!(fresh.contains(&fresh));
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
fn text_request_owns_its_result() {
    let h = Host::default();
    h.connect(|_| true);
    let first = h.read_text().unwrap();
    h.service_clipboard(|_| {
        h.cancel_text_request(first);
        Ok(Some("discarded".into()))
    });
    assert_eq!(h.take_text_result(first), None);
    let second = h.write_text("kept".into()).unwrap();
    h.cancel_text_request(first);
    h.service_clipboard(|cmd| {
        assert!(matches!(cmd,Clipboard::Write(s) if s=="kept"));
        Ok(None)
    });
    assert_eq!(h.take_text_result(first), None);
    assert_eq!(h.take_text_result(second), Some(Ok(None)));
}
#[test]
fn keyboard_notice_keeps_the_location_and_phase() {
    use crate::events::{Data, Event, Key, Kind, Modifiers, Phase};
    let host = Host::default();
    for (kind, name) in [(Kind::Keydown, "keydown"), (Kind::Keyup, "keyup")] {
        let _guard = host.registration(7, 1, kind, true, false);
        let key = Key {
            key: "Control".into(),
            code: "ControlRight".into(),
            location: Key::physical_location("ControlRight"),
            repeat: false,
            is_composing: false,
            modifiers: Modifiers::default(),
        };
        let event = Event::new(kind, Data::Keyboard(key), true, true).unwrap();
        host.notify_event(7, 12, &event, Phase::Capture, None, false);
        let notices = host.take_events(&[7]).0;
        assert_eq!(notices.len(), 1);
        let wire = serde_json::to_value(&notices[0]).unwrap();
        assert_eq!(wire["type"], name);
        assert_eq!(wire["code"], "ControlRight");
        assert_eq!(wire["location"], 2);
        assert_eq!(wire["eventPhase"], 1);
        assert_eq!(wire["currentTarget"], "12");
    }
}

#[test]
fn bounded_event_delivery() {
    use crate::events::{Kind, Phase};
    let host = Host::default();
    let guard = host.registration(7, 1, Kind::Click, false, false);
    for n in 0..300 {
        host.notify_event(
            7,
            n,
            &crate::events::Event::new(
                Kind::Click,
                crate::events::Data::Pointer(Default::default()),
                true,
                true,
            )
            .unwrap(),
            Phase::Target,
            None,
            false,
        )
    }
    assert!(host.take_events(&[8]).0.is_empty());
    let notices = host.take_events(&[7]).0;
    assert_eq!(notices.len(), 256);
    let wire = serde_json::to_value(&notices[0]).unwrap();
    for key in [
        "pointerId",
        "clientX",
        "buttons",
        "ctrlKey",
        "timeStamp",
        "isTrusted",
    ] {
        assert!(wire.get(key).is_some(), "{key}");
    }
    assert_eq!(wire["bubbles"], true);
    assert_eq!(notices[0].current_target, "44");
    drop(guard);
    assert!(host.0.lock().unwrap().active_subscriptions.is_empty());
}
#[test]
#[ignore = "release timing"]
fn frame_cost() {
    let host = Host::default();
    println!("handle={} bytes", std::mem::size_of::<Element>());
    for n in [10, 1000, 10000] {
        let mut publish = vec![];
        let mut query = vec![];
        for i in 0..220 {
            let t = Instant::now();
            host.present(black_box(Viewport::default()));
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

#[test]
fn once_retirement_and_delivery_are_atomic() {
    use crate::events::{Kind, Phase};
    let host = Host::default();
    for id in 1..=100 {
        let reg = host.registration(id, 1, Kind::Click, false, true);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                host.notify_event(
                    id,
                    1,
                    &crate::events::Event::new(
                        Kind::Click,
                        crate::events::Data::Pointer(Default::default()),
                        true,
                        true,
                    )
                    .unwrap(),
                    Phase::Target,
                    None,
                    true,
                )
            });
            loop {
                let (notices, retired) = host.take_events(&[id]);
                if !retired.is_empty() {
                    assert_eq!(notices.len(), 1);
                    break;
                }
                assert!(notices.is_empty());
                std::thread::yield_now();
            }
        });
        assert!(!reg.active());
    }
}
#[test]
fn listener_follows_logical_mount_and_stops_on_removal() {
    use crate::events::{Data, Event, Kind, Pointer, Router};
    let host = Host::default();
    let router = Router::default();
    let mut reg = host.registration(1, 7, Kind::Click, false, false);
    let fire = |el| {
        router
            .dispatch_event(
                el,
                &Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap(),
            )
            .unwrap()
    };
    for _ in 0..100 {
        let el = router.mount(None).unwrap();
        assert!(reg.bind(&router, Some(el)));
        assert!(reg.bind(&router, Some(el)));
        fire(el);
        let (batch, retired) = host.take_events(&[1]);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].current_target, "7");
        assert!(retired.is_empty());
        router.unmount(el);
    }
    let el = router.mount(None).unwrap();
    assert!(reg.bind(&router, Some(el)));
    assert!(host.unsubscribe(1));
    fire(el);
    assert!(host.take_events(&[1]).0.is_empty());
    assert!(!reg.bind(&router, None));
    assert!(!router.listens_on_path(el, &[Kind::Click]));
}

#[test]
fn unsubscribe_cancels_a_pending_once_delivery() {
    use crate::events::{Kind, Phase};
    let host = Host::default();
    let _reg = host.registration(9, 1, Kind::Click, false, true);
    host.notify_event(
        9,
        1,
        &crate::events::Event::new(
            Kind::Click,
            crate::events::Data::Pointer(Default::default()),
            true,
            true,
        )
        .unwrap(),
        Phase::Target,
        None,
        true,
    );
    assert!(!host.subscribed(9));
    assert!(host.unsubscribe(9));
    assert!(!host.unsubscribe(9));
    assert!(host.take_events(&[9]).0.is_empty());
}

#[test]
fn canvas_packet_moves_once_and_invalid_suffix_never_wakes_ui() {
    let host = Host::default();
    host.present(Viewport::default());
    let element = host.node(7);
    let (send, recv) = std::sync::mpsc::channel();
    host.wake_ui(move || send.send(()).unwrap());
    let batch = vec![Paint::FillRect([0., 0., 1., 1.]); 128];
    let address = batch.as_ptr();
    assert!(!element.submit_canvas(vec![Paint::Begin, Paint::Rotate(f32::NAN)]));
    assert!(recv.try_recv().is_err());
    std::thread::scope(|scope| {
        scope.spawn(move || assert!(element.submit_canvas(batch)));
        recv.recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        assert!(host.service_web(|id, op| {
            assert_eq!(id, 7);
            let WebOp::ContextBatch(batch) = op else {
                panic!("expected one geometry packet")
            };
            let commands = batch.into_commands();
            assert_eq!(commands.len(), 128);
            assert_eq!(commands.as_ptr(), address);
            WebValue::Bool(true)
        }));
    });
    assert!(recv.try_recv().is_err());
}

#[test]
fn scroll_coordinates_preserve_missing_axes_and_normalize_nonfinite_values() {
    let options = super::ScrollOptions {
        left: Some(f64::NAN),
        top: None,
        ..Default::default()
    }
    .normalized();
    assert_eq!((options.left, options.top), (Some(0.), None));
    let options = super::ScrollOptions {
        left: Some(-1.5),
        top: Some(f64::INFINITY),
        ..Default::default()
    }
    .normalized();
    assert_eq!((options.left, options.top), (Some(-1.5), Some(0.)));
}

#[test]
fn lite_member_routing_preserves_scope_and_utf16_offsets() {
    let host = Host::default();
    host.present(Viewport::default());
    let doc = host.document();
    let (tx, rx) = std::sync::mpsc::channel();
    host.wake_ui(move || tx.send(()).unwrap());
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let el = doc.get_element_by_id("editor").unwrap();
            assert!(
                doc.query_selector("#editor")
                    .unwrap()
                    .unwrap()
                    .is_same_node(&el)
            );
            assert_eq!(el.query_selector_all("span").unwrap().len(), 2);
            assert_eq!(el.get_bounding_client_rect().unwrap().x, -2.5);
            assert!(el.scroll_to(ScrollOptions {
                left: Some(3.),
                ..Default::default()
            }));
            assert!(el.scroll_by(ScrollOptions {
                top: Some(-1.),
                ..Default::default()
            }));
            assert!(el.scroll_into_view(Default::default()));
            assert!(el.set_selection_range(1, 3, SelectionDirection::Forward));
        });
        for _ in 0..8 {
            rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
            assert!(host.service_web(|id, op| match (id, op) {
                (0, WebOp::ById(s)) if s == "editor" => WebValue::Nodes(vec![8]),
                (0, WebOp::First(s)) if s == "#editor" => WebValue::Nodes(vec![8]),
                (8, WebOp::All(s)) if s == "span" => WebValue::Nodes(vec![9, 10]),
                (8, WebOp::Rect) => WebValue::Rect(DomRect::new(-2.5, 1., 3., 4.)),
                (8, WebOp::ScrollTo(o)) if o.left == Some(3.) && o.top.is_none() =>
                    WebValue::Bool(true),
                (8, WebOp::ScrollBy(o)) if o.top == Some(-1.) && o.left.is_none() =>
                    WebValue::Bool(true),
                (8, WebOp::ScrollIntoView(_))
                | (8, WebOp::SetSelectionRange(1, 3, SelectionDirection::Forward)) =>
                    WebValue::Bool(true),
                _ => panic!("wrong operation, argument or target"),
            }));
        }
    });
}
