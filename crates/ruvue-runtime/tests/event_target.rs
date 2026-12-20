use ruvue_runtime::events::*;
use std::{cell::Cell, rc::Rc};
fn click() -> Event {
    Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap()
}
#[test]
fn identity_capture_and_options() {
    let router = Router::default();
    let el = router.mount(None).unwrap();
    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    let listener = EventListener::new(move |_, ctx| {
        calls.set(calls.get() + 1);
        ctx.prevent_default()
    });
    let token = router
        .add_event_listener(
            el,
            Kind::Click,
            &listener,
            Options {
                passive: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        token,
        router
            .add_event_listener(
                el,
                Kind::Click,
                &listener.clone(),
                Options {
                    once: true,
                    ..Default::default()
                }
            )
            .unwrap()
    );
    router
        .add_event_listener(
            el,
            Kind::Click,
            &listener,
            Options {
                capture: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(!router.dispatch_event(el, &click()).unwrap());
    assert_eq!(count.get(), 2);
    assert!(router.remove_event_listener(el, Kind::Click, &listener, true));
    assert!(!router.remove_event_listener(el, Kind::Click, &listener, true));
    assert!(router.dispatch_event(el, &click()).unwrap());
    assert_eq!(count.get(), 3);
    router.unmount(el);
    assert!(!router.remove_event_listener(el, Kind::Click, &listener, false));
    assert_eq!(
        router.add_event_listener(el, Kind::Click, &listener, Options::default()),
        Err(Error::Unmounted)
    );
}
#[test]
fn removal_and_nested_dispatch() {
    let router = Router::default();
    let el = router.mount(None).unwrap();
    let late = EventListener::new(|_, _| panic!("removed listener ran"));
    let other = late.clone();
    let early = EventListener::new(move |r, _| {
        assert!(r.remove_event_listener(el, Kind::Click, &other, false));
        assert!(r.dispatch_event(el, &click()).unwrap());
    });
    router
        .add_event_listener(
            el,
            Kind::Click,
            &early,
            Options {
                once: true,
                ..Default::default()
            },
        )
        .unwrap();
    router
        .add_event_listener(el, Kind::Click, &late, Options::default())
        .unwrap();
    router.dispatch_event(el, &click()).unwrap();
}
