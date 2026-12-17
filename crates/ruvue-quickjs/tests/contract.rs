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
fn interruption() {
    shared::interruption(|| Ok(Box::new(QuickJs::new()?)));
}

#[test]
fn profiling() {
    shared::profiling(|| Ok(Box::new(QuickJs::new()?)));
}
