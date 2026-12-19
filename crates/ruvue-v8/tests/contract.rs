use ruvue_runtime::{Error, ScriptEngine, Value};
use ruvue_v8::V8;
#[path = "../../ruvue-runtime/contract.rs"]
mod shared;
use shared::contract;
#[test]
fn adapter() {
    contract(Box::new(V8::new().unwrap()))
}
#[test]
fn isolation_and_jobs() {
    shared::reactive(Box::new(V8::new().unwrap()));
    shared::lazy_batch(Box::new(V8::new().unwrap()));
    shared::scalars(Box::new(V8::new().unwrap()));
    assert_eq!(V8::new().unwrap().get("turns").unwrap(), Value::Undefined);
}

#[test]
fn syntax_and_lifetime() {
    assert!(ruvue_v8::check("throw Error('not executed')").is_ok());
    assert!(ruvue_v8::check("function (").is_err());
    let first = V8::new().unwrap();
    assert!(matches!(V8::new(), Err(Error::Busy)));
    drop(first);
    assert!(V8::new().is_ok());
}

#[test]
fn predictive_reads() {
    shared::predictive_reads(Box::new(V8::new().unwrap()));
}

#[test]
fn frame() {
    shared::frame(Box::new(V8::new().unwrap()));
}

#[test]
fn async_transport() {
    shared::async_transport(|| Ok(Box::new(V8::new()?)));
}

#[test]
fn overload() {
    shared::overload(|| Ok(Box::new(V8::new()?)));
}

#[test]
fn mixed_failure_recovery() {
    shared::mixed_cancel::rollback(|| Ok(Box::new(V8::new()?)));
}
#[test]
fn mixed_session_release() {
    shared::mixed_cancel::release(|| Ok(Box::new(V8::new()?)));
}
#[test]
fn mixed_repeated_writes() {
    shared::mixed_cancel::repeated_writes(|| Ok(Box::new(V8::new()?)));
}
#[test]
fn mixed_cleanup_hooks() {
    shared::mixed_cancel::cleanup_hooks(|| Ok(Box::new(V8::new()?)));
}
#[test]
fn mixed_cancellation() {
    shared::mixed_cancel::run(|| Ok(Box::new(V8::new()?)));
}
#[test]
fn interruption() {
    shared::interruption(|| Ok(Box::new(V8::new()?)));
}

#[test]
fn profiling() {
    shared::profiling(|| Ok(Box::new(V8::new()?)));
}
