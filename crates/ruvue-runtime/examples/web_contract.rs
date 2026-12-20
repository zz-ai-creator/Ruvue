//! Offline counterpart of tools/web-contract.py. No VM or rendering backend.
use ruvue_runtime::app::{DomRect, Selector, Tree};
use ruvue_runtime::events::{Data, Event, EventListener, Kind, Options, Pointer, Router};
use serde_json::json;
use std::{cell::RefCell, rc::Rc};
fn main() {
    struct Fixture;
    const NODES: [(&str, &str, &str, Option<usize>); 4] = [
        ("div", "root", "panel", None),
        ("button", "x", "choice hot", Some(0)),
        ("span", "", "hot", Some(1)),
        ("button", "x", "choice", Some(0)),
    ];
    impl Tree for Fixture {
        type Key = usize;
        fn tag(&self, k: &usize) -> &str {
            NODES[*k].0
        }
        fn id(&self, k: &usize) -> Option<&str> {
            Some(NODES[*k].1).filter(|s| !s.is_empty())
        }
        fn has_class(&self, k: &usize, c: &str) -> bool {
            NODES[*k].2.split_ascii_whitespace().any(|s| s == c)
        }
        fn parent(&self, k: &usize) -> Option<&usize> {
            NODES[*k].3.as_ref()
        }
    }
    let queries: Vec<_> = std::env::args()
        .skip(1)
        .map(|q| {
            let selector = Selector::parse(&q).unwrap();
            (0..4)
                .filter(|k| selector.matches(&Fixture, k))
                .map(|k| k + 1)
                .collect::<Vec<_>>()
        })
        .collect();
    let first = (0..4).find(|k| Fixture.id(k) == Some("x")).unwrap();
    let panel = Selector::parse(".panel").unwrap();
    let closest = std::iter::successors(Some(first), |k| Fixture.parent(k).copied())
        .find(|k| panel.matches(&Fixture, k))
        .unwrap();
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
    let view = ruvue_runtime::app::Host::default()
        .document()
        .default_view();
    view.mark("first");
    view.mark("last");
    let measure = view
        .measure("elapsed", Some("first"), Some("last"))
        .unwrap();
    println!(
        "{}",
        json!({"queries":queries,"first":first+1,"closest":closest+1,
        "timing":[view.get_entries_by_type("mark").len(),measure.entry_type,measure.duration>=0.],
        "media":(["(min-width: 1px)","(max-height: 0px)","(min-height: 1px)"].map(|q|ruvue_runtime::app::evaluate_media(q,[800.,600.],false,false))),
        "edges":[rect.left,rect.top,rect.right,rect.bottom],"trace":*trace.borrow(),"accepted":[a,b]})
    );
}
