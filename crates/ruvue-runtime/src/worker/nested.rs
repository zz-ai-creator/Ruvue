//! A suspended worker accepts only nested DOM listener frames. Publication,
//! shutdown and ordinary actions remain on the normal queue.
use super::*;

type Resume<B> =
    Box<dyn FnOnce(&mut B, std::result::Result<bool, crate::app::WebError>) -> Result<()>>;
#[doc(hidden)]
pub struct ListenerDispatch<B> {
    target: u64,
    operation: WebOp,
    resume: Resume<B>,
}
impl<B> ListenerDispatch<B> {
    pub fn custom(
        node: &crate::app::WebElement,
        name: &str,
        detail: String,
        init: crate::events::EventInit,
        resume: impl FnOnce(&mut B, std::result::Result<bool, crate::app::WebError>) -> Result<()>
        + 'static,
    ) -> Result<Self> {
        Self::new(
            node,
            WebOp::Dispatch(
                name.into(),
                detail,
                init.bubbles,
                init.cancelable,
                init.composed,
            ),
            Box::new(resume),
        )
    }

    pub(crate) fn click(node: &crate::app::WebElement) -> Result<Self> {
        Self::after_click(node, |_, _| Ok(()))
    }

    pub(crate) fn after_click(
        node: &crate::app::WebElement,
        resume: impl FnOnce(&mut B, std::result::Result<bool, crate::app::WebError>) -> Result<()>
        + 'static,
    ) -> Result<Self> {
        Self::new(node, WebOp::Click, Box::new(resume))
    }

    fn new(node: &crate::app::WebElement, operation: WebOp, resume: Resume<B>) -> Result<Self> {
        let (host, target) = node.listener_target();
        let identity = crate::events::dom::Event::current()?.identity();
        if !REPLY.with(|slot| {
            slot.borrow()
                .as_ref()
                .is_some_and(|p| p.2 == identity && p.0.same_document(host))
        }) {
            return Err(Error::Closed);
        }
        Ok(Self {
            target,
            operation,
            resume,
        })
    }
}

pub(super) enum Turn {
    Listener(Message),
    Return(WebValue),
}
type Route = (Arc<AtomicBool>, SyncSender<Turn>);
thread_local! {static ROUTES:RefCell<Vec<Route>>=const{RefCell::new(Vec::new())};}

pub(super) fn send(port: &ListenerPort, request: Message) -> Result<()> {
    let channel = ROUTES.with(|routes| {
        routes
            .borrow()
            .iter()
            .rev()
            .find(|(key, _)| Arc::ptr_eq(key, &port.listening))
            .map(|(_, tx)| tx.clone())
    });
    if let Some(tx) = channel {
        tx.send(Turn::Listener(request)).map_err(|_| Error::Closed)
    } else {
        port.tx.send(request).map_err(|_| Error::Closed)
    }
}

pub(super) fn route(
    port: &ListenerPort,
    target: u64,
    op: WebOp,
    tx: SyncSender<Turn>,
) -> Result<()> {
    struct Active<'a>(&'a AtomicBool);
    impl Drop for Active<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
            ROUTES.with(|routes| routes.borrow_mut().pop());
        }
    }
    ROUTES.with(|routes| {
        routes
            .borrow_mut()
            .push((port.listening.clone(), tx.clone()))
    });
    let active = Active(&port.listening);
    port.listening.store(false, Ordering::Release);
    let value = port
        .query
        .as_ref()
        .map_or(WebValue::Missing, |(_, handler)| handler(target, op));
    drop(active);
    tx.send(Turn::Return(value)).map_err(|_| Error::Closed)
}

fn resume<B: Behavior>(
    root: &mut B,
    mirror: &mut Mirror,
    reply: &SyncSender<ListenerReply>,
    origin: u64,
    depth: usize,
) -> Result<()> {
    let mut budget = MAX_EVENTS;
    // Claim the entire batch before any nested listener runs. A Behavior
    // can store requests on itself rather than on its DOM frame.
    let mut pending = std::collections::VecDeque::new();
    loop {
        while let Some(request) = root.take_listener_dispatch() {
            if depth >= 16 || budget == 0 {
                return Err(Error::Busy);
            }
            budget -= 1;
            pending.push_back(request);
        }
        let Some(next) = pending.pop_front() else {
            break;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        reply
            .send(ListenerReply::Yield(
                next.target,
                Box::new(next.operation),
                tx,
            ))
            .map_err(|_| Error::Closed)?;
        loop {
            match rx.recv().map_err(|_| Error::Closed)? {
                Turn::Listener(message) => run(root, mirror, message, depth + 1),
                Turn::Return(value) => {
                    let result = match value {
                        WebValue::Bool(accepted) => Ok(accepted),
                        WebValue::Failure(error) => Err(error),
                        _ => return Err(Error::Closed),
                    };
                    root.set_origin(origin);
                    (next.resume)(root, result)?;
                    break;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn run<B: Behavior>(root: &mut B, mirror: &mut Mirror, message: Message, depth: usize) {
    let Message::Listener(host, origin, mut frame, name, args, reply) = message else {
        unreachable!()
    };
    let _scope = ReplyScope(
        REPLY.with(|r| r.replace(host.map(|host| (host, reply.clone(), frame.identity)))),
    );
    root.set_origin(origin);
    let watch = frame.render_slots.take();
    let editor = frame.editor_slots.take();
    let identity = frame.identity;
    let result = frame
        .run(|| {
            root.action(&name, &args)?;
            resume(root, mirror, &reply, origin, depth)
        })
        .and_then(|mut decision| {
            if let Some((slots, selection)) = watch {
                // Keep pending mirror writes for the normal publication.
                // Only the listener's live target view changes here.
                let patch = root.settle_intermediate()?;
                let refreshed = patch.entries.iter().any(|(i, value)| {
                    (*i == selection || slots.binary_search(i).is_ok())
                        && mirror.values.borrow().get(*i) != Some(value)
                });
                mirror.accept(patch, false)?;
                if refreshed
                    && let Some(Value::String(state)) = mirror.values.borrow().get(selection)
                {
                    decision.selection = state.strip_prefix('~').map(str::to_owned);
                }
            }
            if let Some((target, value, now)) = editor
                && let Some(node) = listener_element(target, identity)
            {
                // Resolve parent acceptance before document listeners and key
                // defaults. Reuse the regular web writes and keep the patch for
                // normal publication. Equal bindings preserve native selection.
                let patch = root.settle_intermediate()?;
                let changed = |slot| {
                    patch.entries.iter().find_map(|(i, next)| {
                        if *i != slot || mirror.values.borrow().get(*i) == Some(next) {
                            return None;
                        }
                        match next {
                            Value::String(s) => Some(s.clone()),
                            Value::Number(n) => Some(n.to_string()),
                            _ => None,
                        }
                    })
                };
                let text = changed(value);
                let attr = now.and_then(changed);
                mirror.accept(patch, false)?;
                if let Some(text) = text {
                    node.set_value(&text);
                }
                if let Some(attr) = attr {
                    node.set_aria_value_now((!attr.is_empty()).then_some(&attr));
                }
            }
            Ok(decision)
        });
    let _ = reply.send(ListenerReply::Done(result));
}
#[test]
fn same_worker_resumes_with_the_real_nested_cancellation() {
    use crate::events::{Event as Kernel, EventInit, Kind as DomKind, Options, Router, dom::Event};
    struct State {
        pending: Option<ListenerDispatch<Self>>,
        log: String,
        done: mpsc::Sender<String>,
        host: crate::app::Host,
    }
    impl Behavior for State {
        fn action(&mut self, name: &str, _: &[Value]) -> Result<()> {
            let e = Event::current()?;
            if name == "inner" {
                assert_eq!(e.event_type(), "click");
                assert!(e.target().as_element().unwrap().is_connected());
                self.log.push('I');
                e.prevent_default();
                return Ok(());
            }
            self.log.push('S');
            self.pending = Some(ListenerDispatch::<Self>::custom(
                &self.host.node(1),
                "click",
                String::new(),
                EventInit {
                    bubbles: true,
                    cancelable: true,
                    composed: false,
                },
                move |state, accepted| {
                    assert_eq!(accepted, Ok(false));
                    assert_eq!(Event::current()?.identity(), e.identity());
                    assert!(!e.default_prevented());
                    assert!(state.host.node(1).is_connected());
                    state.log.push('E');
                    state.done.send(state.log.clone()).unwrap();
                    Ok(())
                },
            )?);
            Ok(())
        }
        fn take_listener_dispatch(&mut self) -> Option<ListenerDispatch<Self>> {
            self.pending.take()
        }
        fn settle(&mut self) -> Result<Patch> {
            Ok(Patch::default())
        }
    }
    let (done, receive) = mpsc::channel();
    let host = crate::app::Host::default();
    let mounted = host.clone();
    let mut worker = Worker::mount(
        move |_| {
            Ok((
                State {
                    pending: None,
                    log: String::new(),
                    done,
                    host: mounted,
                },
                Patch::default(),
            ))
        },
        &[],
        vec![],
        || {},
    )
    .unwrap();
    worker.checkpoint(Duration::from_secs(5)).unwrap();
    let router = Rc::new(Router::default());
    let inner = router.mount(None).unwrap();
    let outer = router.mount(None).unwrap();
    router.set_instance(inner, 1).unwrap();
    let nested = worker
        .listener_port()
        .with_document(host.clone(), |_, op| match op {
            WebOp::Connected => WebValue::Bool(true),
            _ => unreachable!(),
        });
    router
        .listen(inner, DomKind::Click, Options::default(), move |r, c| {
            nested
                .invoke(r.listener_frame(c), "inner", vec![])
                .unwrap()
                .apply(c);
        })
        .unwrap();
    let weak = Rc::downgrade(&router);
    let port = worker
        .listener_port()
        .with_document(host, move |_, op| match op {
            WebOp::Dispatch(name, detail, bubbles, cancelable, composed) => WebValue::Bool(
                weak.upgrade()
                    .unwrap()
                    .dispatch_event(
                        inner,
                        &Kernel::custom(
                            name,
                            detail,
                            EventInit {
                                bubbles,
                                cancelable,
                                composed,
                            },
                        ),
                    )
                    .unwrap(),
            ),
            WebOp::Connected => WebValue::Bool(true),
            _ => unreachable!(),
        });
    router
        .listen(outer, DomKind::Click, Options::default(), move |r, c| {
            port.invoke(r.listener_frame(c), "outer", vec![])
                .unwrap()
                .apply(c);
        })
        .unwrap();
    assert!(
        router
            .dispatch_event(
                outer,
                &Kernel::custom(
                    "click",
                    (),
                    EventInit {
                        cancelable: true,
                        ..Default::default()
                    }
                )
            )
            .unwrap()
    );
    assert_eq!(receive.try_recv().unwrap(), "SIE");
    worker.shutdown(Duration::from_secs(5)).unwrap();
}
