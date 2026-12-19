use ruvue_quickjs::QuickJs;
use ruvue_runtime::{Scalar, ScriptEngine, Value};
#[path = "../../ruvue-runtime/contract.rs"]
mod shared;
use shared::contract;
#[test]
fn adapter() {
    contract(Box::new(QuickJs::new().unwrap()))
}
#[test]
fn isolation_and_jobs() {
    shared::reactive(Box::new(QuickJs::new().unwrap()));
    shared::lazy_batch(Box::new(QuickJs::new().unwrap()));
    shared::scalars(Box::new(QuickJs::new().unwrap()));
    assert_eq!(
        QuickJs::new().unwrap().get("turns").unwrap(),
        Value::Undefined
    );
}
#[test]
fn failures() {
    assert!(ruvue_quickjs::check("throw Error('no execution')").is_ok());
    assert!(ruvue_quickjs::check("function (").is_err());
    assert!(i32::decode(Value::Number(0.1)).is_err());
    assert!(f32::decode(Value::Number(f64::INFINITY)).is_err());
    let mut engine = QuickJs::new().unwrap();
    assert!(engine.eval("for (;;) {}").is_err());
}

#[test]
fn continuations_share_deadline_and_next_action_recovers() {
    use std::time::{Duration, Instant};
    let mut engine = QuickJs::new().unwrap();
    engine
        .eval("globalThis.calls=0; globalThis.step=()=>++calls;void 0")
        .unwrap();
    engine.set_action_start(Some(Instant::now() - Duration::from_millis(201)));
    assert!(
        engine
            .call("step", &[])
            .unwrap_err()
            .to_string()
            .contains("interrupted")
    );
    engine.set_action_start(None);
    assert_eq!(engine.call("step", &[]).unwrap(), Value::Number(1.0));
}

#[test]
fn predictive_reads() {
    shared::predictive_reads(Box::new(QuickJs::new().unwrap()));
}

#[test]
fn frame() {
    shared::frame(Box::new(QuickJs::new().unwrap()));
}

#[test]
fn async_transport() {
    shared::async_transport(|| Ok(Box::new(QuickJs::new()?)));
}

#[test]
fn overload() {
    shared::overload(|| Ok(Box::new(QuickJs::new()?)));
}

#[test]
fn mixed_failure_recovery() {
    shared::mixed_cancel::rollback(|| Ok(Box::new(QuickJs::new()?)));
}
#[test]
fn mixed_deadline_recovery() {
    shared::mixed_cancel::rollback_after(
        || {
            let mut engine = QuickJs::new()?;
            engine.eval("function stall(){const end=Date.now()+1500;while(Date.now()<end){}}")?;
            Ok(Box::new(engine))
        },
        "interrupted",
    );
}
#[test]
fn mixed_session_release() {
    shared::mixed_cancel::release(|| Ok(Box::new(QuickJs::new()?)));
}
#[test]
fn mixed_repeated_writes() {
    shared::mixed_cancel::repeated_writes(|| Ok(Box::new(QuickJs::new()?)));
}
#[test]
fn mixed_cleanup_hooks() {
    shared::mixed_cancel::cleanup_hooks(|| Ok(Box::new(QuickJs::new()?)));
}
#[test]
fn mixed_cancellation() {
    shared::mixed_cancel::run(|| Ok(Box::new(QuickJs::new()?)));
}
#[test]
fn interruption() {
    shared::interruption(|| Ok(Box::new(QuickJs::new()?)));
}

#[test]
fn profiling() {
    shared::profiling(|| Ok(Box::new(QuickJs::new()?)));
}
