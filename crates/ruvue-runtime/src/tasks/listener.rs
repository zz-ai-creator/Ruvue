//! The compiler uses a Rust future as a local continuation, never as a task.
//! Only the existing DOM dispatch loop polls it. While a nested event runs,
//! the mounted instance owns both values and the continuation owns neither.
use super::Tasks;
use crate::{
    Error, ListenerDispatch, Result,
    app::{WebElement, WebError},
    events::dom::CustomEvent,
    native_view::{Emissions, NativeView},
};
use std::{
    cell::Cell,
    future::{Future, poll_fn},
    ops::{Deref, DerefMut},
    pin::Pin,
    rc::Rc,
    task::{Context, Poll, Waker},
};

pub struct Slot<S>(Option<S>);
impl<S> Slot<S> {
    pub fn new(state: S) -> Self {
        Self(Some(state))
    }
}
impl<S> Deref for Slot<S> {
    type Target = S;
    fn deref(&self) -> &S {
        self.0.as_ref().expect("state outside listener poll")
    }
}
impl<S> DerefMut for Slot<S> {
    fn deref_mut(&mut self) -> &mut S {
        self.0.as_mut().expect("state outside listener poll")
    }
}

type Outcome = std::result::Result<bool, WebError>;

enum Request {
    Click(WebElement),
    Custom(WebElement, CustomEvent),
}

struct Exchange<S> {
    values: Cell<Option<(S, Tasks<S>)>>,
    request: Cell<Option<Request>>,
    result: Cell<Option<Outcome>>,
}
pub struct Frame<S> {
    exchange: Rc<Exchange<S>>,
    values: Option<(S, Tasks<S>)>,
}
impl<S> Frame<S> {
    pub fn parts(&mut self) -> (&mut S, &mut Tasks<S>) {
        let (s, t) = self
            .values
            .get_or_insert_with(|| self.exchange.values.take().expect("listener poll"));
        (s, t)
    }
    pub async fn click(&mut self, target: WebElement) {
        let _ = self.suspend(Request::Click(target)).await;
    }

    /// Resume the current listener only after the router has applied all
    /// nested listeners. A disconnected handle is distinct from cancellation.
    pub async fn dispatch_event(&mut self, target: WebElement, event: CustomEvent) -> Outcome {
        self.suspend(Request::Custom(target, event)).await
    }

    async fn suspend(&mut self, request: Request) -> Outcome {
        if let Some(values) = self.values.take() {
            self.exchange.values.set(Some(values));
        }
        self.exchange.request.set(Some(request));
        let result = poll_fn(|_| match self.exchange.result.take() {
            Some(result) => Poll::Ready(result),
            None => Poll::Pending,
        })
        .await;
        self.values = self.exchange.values.take();
        result
    }
}
impl<S> Drop for Frame<S> {
    fn drop(&mut self) {
        if let Some(values) = self.values.take() {
            self.exchange.values.set(Some(values))
        }
    }
}
struct Listener<S> {
    exchange: Rc<Exchange<S>>,
    body: Pin<Box<dyn Future<Output = Result<Emissions>>>>,
}
pub fn run<S: 'static, F: Future<Output = Result<Emissions>> + 'static>(
    state: &mut Slot<S>,
    tasks: &mut Option<Tasks<S>>,
    body: impl FnOnce(Frame<S>) -> F,
) -> Result<Emissions> {
    let exchange = Rc::new(Exchange {
        values: Cell::new(None),
        request: Cell::new(None),
        result: Cell::new(None),
    });
    let frame = Frame {
        exchange: exchange.clone(),
        values: None,
    };
    Listener {
        exchange,
        body: Box::pin(body(frame)),
    }
    .step(state, tasks)
}
impl<S: 'static> Listener<S> {
    fn step(mut self, state: &mut Slot<S>, tasks: &mut Option<Tasks<S>>) -> Result<Emissions> {
        let owner = tasks.as_ref().ok_or(Error::Closed)?.owner.clone();
        let values = (
            state.0.take().ok_or(Error::Closed)?,
            tasks.take().ok_or(Error::Closed)?,
        );
        self.exchange.values.set(Some(values));
        // A panicking listener must return its state before the worker tears
        // down the component. Drop the future first, even if it retained Frame.
        let result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.body
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
        })) {
            Ok(result) => result,
            Err(payload) => {
                drop(self.body);
                if let Some((s, t)) = self.exchange.values.take() {
                    state.0 = Some(s);
                    *tasks = Some(t);
                }
                std::panic::resume_unwind(payload)
            }
        };
        let (s, t) = self.exchange.values.take().ok_or(Error::Closed)?;
        state.0 = Some(s);
        *tasks = Some(t);
        match result {
            Poll::Ready(done) => done,
            Poll::Pending => {
                let request = self.exchange.request.take().ok_or(Error::Closed)?;
                let resume = move |view: &mut NativeView, result: Outcome| {
                    view.resume_listener::<S>(&owner, move |state, tasks| {
                        self.exchange.result.set(Some(result));
                        self.step(state, tasks)
                    })
                };
                let dispatch = match request {
                    Request::Click(target) => ListenerDispatch::after_click(&target, resume),
                    Request::Custom(target, event) => ListenerDispatch::custom(
                        &target,
                        &event.name,
                        event.detail,
                        event.init,
                        resume,
                    ),
                }?;
                crate::events::dom::Event::current()?.enqueue_dispatch(dispatch)?;
                Ok(Vec::new())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{events::EventInit, tasks::TaskPort};

    #[cfg(panic = "unwind")]
    #[test]
    fn resumed_panic_restores_nested_edits_and_owner() {
        let port = TaskPort::default();
        let mut tasks = Some(Tasks::<String>::attach(
            &port,
            &("view".into(), "1:x".into()),
        ));
        let owner = tasks.as_ref().unwrap().owner.clone();
        let node = tasks.as_ref().unwrap().host().node(1);
        let mut state = Slot::new(String::from("S"));
        let exchange = Rc::new(Exchange {
            values: Cell::new(Some((state.0.take().unwrap(), tasks.take().unwrap()))),
            request: Cell::new(None),
            result: Cell::new(None),
        });
        let mut frame = Frame {
            exchange: exchange.clone(),
            values: None,
        };
        let mut body: Pin<Box<dyn Future<Output = Result<Emissions>>>> = Box::pin(async move {
            frame.parts().0.push('A');
            frame.click(node).await;
            frame.parts().0.push('B');
            std::panic::panic_any(4321_u32)
        });
        let mut cx = Context::from_waker(Waker::noop());
        assert!(body.as_mut().poll(&mut cx).is_pending());
        assert!(matches!(exchange.request.take(), Some(Request::Click(_))));
        let (mut updated, t) = exchange.values.take().unwrap();
        updated.push('I');
        state.0 = Some(updated);
        tasks = Some(t);
        exchange.result.set(Some(Ok(true)));
        let listener = Listener { exchange, body };
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            listener.step(&mut state, &mut tasks)
        }))
        .expect_err("listener must propagate its panic");
        assert_eq!(panic.downcast_ref::<u32>(), Some(&4321));
        assert_eq!(state.as_str(), "SAIB");
        assert!(tasks.as_ref().unwrap().owns_listener(&owner));
    }

    #[cfg(panic = "unwind")]
    #[test]
    fn unwind_restores_owner_before_teardown() {
        for borrowed in [false, true] {
            let port = TaskPort::default();
            let mut tasks = Some(Tasks::<String>::attach(
                &port,
                &("view".into(), "1:x".into()),
            ));
            let owner = tasks.as_ref().unwrap().owner.clone();
            let mut state = Slot::new(String::from("S"));
            let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run(&mut state, &mut tasks, move |mut frame| async move {
                    if borrowed {
                        frame.parts().0.push('!');
                    }
                    std::panic::panic_any(1234_u32)
                })
            }))
            .expect_err("listener must propagate its panic");
            assert_eq!(panic.downcast_ref::<u32>(), Some(&1234));
            assert_eq!(state.as_str(), if borrowed { "S!" } else { "S" });
            assert!(tasks.as_ref().unwrap().owns_listener(&owner));
        }
    }

    #[test]
    fn suspended_dispatch_observes_the_resumed_state_and_its_own_result() {
        let port = TaskPort::default();
        let tasks = Tasks::<String>::attach(&port, &("view".into(), "1:x".into()));
        let node = tasks.host().node(1);
        let exchange = Rc::new(Exchange {
            values: Cell::new(Some((String::from("S"), tasks))),
            request: Cell::new(None),
            result: Cell::new(None),
        });
        let mut frame = Frame {
            exchange: exchange.clone(),
            values: None,
        };
        let responses = [Ok(false), Ok(true), Err(WebError::Disconnected)];
        let mut body = std::pin::pin!(async move {
            for (i, expected) in responses.into_iter().enumerate() {
                let detail = frame.parts().0.clone();
                let actual = frame
                    .dispatch_event(
                        node.clone(),
                        CustomEvent::new(
                            "notify",
                            detail,
                            EventInit {
                                bubbles: true,
                                cancelable: true,
                                composed: false,
                            },
                        ),
                    )
                    .await;
                assert_eq!(actual, expected);
                assert_eq!(*frame.parts().0, ["SI", "SIRI", "SIRIR"][i]);
                frame.parts().0.push('R');
            }
        });
        let mut cx = Context::from_waker(Waker::noop());
        for (i, response) in responses.into_iter().enumerate() {
            assert!(body.as_mut().poll(&mut cx).is_pending());
            let Some(Request::Custom(_, CustomEvent { name, detail, init })) =
                exchange.request.take()
            else {
                panic!("missing nested event");
            };
            assert_eq!(name, "notify");
            assert!(init.bubbles && init.cancelable && !init.composed);
            let (mut state, tasks) = exchange.values.take().unwrap();
            assert_eq!(state, detail);
            if i < 2 {
                state.push('I');
            }
            exchange.values.set(Some((state, tasks)));
            exchange.result.set(Some(response));
        }
        assert!(body.as_mut().poll(&mut cx).is_ready());
        assert_eq!(exchange.values.take().unwrap().0, "SIRIRR");
        assert!(exchange.request.take().is_none());
        assert!(exchange.result.take().is_none());
    }
}
