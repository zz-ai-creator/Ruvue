//! Offline counterpart of tools/web-contract.py. No VM or rendering backend.
use ruvue_runtime::app::{DomRect, Element, Host, MountedElement, Viewport};
use ruvue_runtime::events::{Data, Event, EventListener, Kind, Options, Pointer, Router};
use serde_json::json;
use std::{cell::RefCell, rc::Rc};
fn main() {
    let host = Host::default();
    let doc = host.mounted_document();
    let node = |instance, tag: &str, id: &str, class: &str, parents| MountedElement {
        id: id.into(),
        tag: tag.into(),
        is_alias: false,
        style: None,
        classes: class.split_ascii_whitespace().map(String::from).collect(),
        node: Element {
            instance,
            ..Default::default()
        },
        parents,
    };
    host.publish_frame(
        Viewport::default(),
        Default::default(),
        vec![
            node(1, "div", "root", "panel", vec![]),
            node(2, "button", "x", "choice hot", vec![1]),
            node(3, "span", "", "hot", vec![2, 1]),
            node(4, "button", "x", "choice", vec![1]),
        ],
    );
    let queries: Vec<_> = std::env::args()
        .skip(1)
        .map(|q| {
            doc.query_selector_all(&q)
                .unwrap()
                .iter()
                .map(|n| n.instance())
                .collect::<Vec<_>>()
        })
        .collect();
    let first = doc.get_element_by_id("x").unwrap();
    let rect = DomRect::new(7.5, 4., -3., -2.);
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let child = router.mount(Some(root)).unwrap();
    let trace = Rc::new(RefCell::new(String::new()));
    let handler = |label| {
        let log = trace.clone();
        EventListener::new(move |_, ctx| {
            log.borrow_mut().push(label);
            if label == 'T' {
                ctx.prevent_default()
            }
        })
    };
    let capture = handler('C');
    for _ in 0..2 {
        router
            .add_event_listener(
                root,
                Kind::Click,
                &capture,
                Options {
                    capture: true,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    router
        .add_event_listener(
            child,
            Kind::Click,
            &handler('T'),
            Options {
                once: true,
                ..Default::default()
            },
        )
        .unwrap();
    router
        .add_event_listener(root, Kind::Click, &handler('B'), Options::default())
        .unwrap();
    let dispatch = || {
        router
            .dispatch_event(
                child,
                &Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap(),
            )
            .unwrap()
    };
    let a = dispatch();
    router.remove_event_listener(root, Kind::Click, &capture, true);
    let b = dispatch();
    println!(
        "{}",
        json!({"queries":queries,"first":first.instance(),"closest":first.closest(".panel").unwrap().unwrap().instance(),
        "edges":[rect.left,rect.top,rect.right,rect.bottom],"trace":*trace.borrow(),"accepted":[a,b]})
    );
}
