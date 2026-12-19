use ruvue_backend_ruvis::compile_program;
use ruvue_view::binary::{self, View};
use serde_json::Value;
use std::path::Path;

fn example() -> Vec<u8> {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rust-tasks/App.rv");
    let program = compile_program(&entry).unwrap();
    program
        .binary_view("native", "software", "desktop")
        .unwrap()
}

#[test]
fn typed_tables_and_plan_round_trip_without_json() {
    let bytes = example();
    assert!(bytes.starts_with(b"RVUI"));
    let mut marks = Vec::new();
    let view: View<Value> = binary::decode_measured(&bytes, |phase| marks.push(phase)).unwrap();
    assert_eq!(marks, ["plan_begin", "plan_end"]);
    view.validate_tables().unwrap();
    let plan = view.bridge.as_ref().unwrap().plan.as_ref().unwrap();
    assert!(!plan.events.is_empty());
    assert!(plan.sites.len() > 1);
    assert_eq!(binary::encode(view).unwrap(), bytes);
    assert_eq!(example(), bytes);
}

#[test]
fn reject_corruption_and_invalid_table_references() {
    let bytes = example();
    for end in [0, 4, 19, 20, bytes.len() - 1] {
        assert!(binary::decode::<Value>(&bytes[..end]).is_err());
    }
    for index in [0, 4, 6, 8, 12, 16, 20, bytes.len() - 1] {
        let mut broken = bytes.clone();
        broken[index] ^= 1;
        assert!(binary::decode::<Value>(&broken).is_err());
    }
    let mut view: View<Value> = binary::decode(&bytes).unwrap();
    view.nodes[1].parent = Some(1);
    assert!(view.validate_tables().is_err());
    view.nodes[1].parent = Some(0);
    view.nodes[0].styles[0] = view.styles.len();
    assert!(view.validate_tables().is_err());
}

#[test]
fn compact_and_debug_tables_agree() {
    for (path, engine) in [
        ("examples/rust-counter/Counter.rv", "native"),
        ("examples/rust-tasks/App.rv", "native"),
        (
            "apps/cli/tests/fixtures/rust/mixed/reverse/App.rv",
            "quickjs",
        ),
    ] {
        let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path);
        let p = compile_program(&entry).unwrap();
        let json = p.development_ir(engine, "software", "desktop").unwrap();
        let bytes = p.binary_view(engine, "software", "desktop").unwrap();
        assert!(bytes.len() < serde_json::to_vec(&json).unwrap().len());
        let decoded: View<Value> = binary::decode(&bytes).unwrap();
        let expected: View<Value> = serde_json::from_value(json).unwrap();
        assert_eq!(
            serde_json::to_value(decoded).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
        let source = p.release_host(engine, "software", "desktop", "");
        assert!(source.contains("rvui::decode_measured"));
        assert!(!source.contains("serde_json::from_slice(&bytes)"));
        assert!(!source.contains("type Wire = serde_json::Value"));
    }
}
