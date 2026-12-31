use ruvue_compiler::{ValueType, compile};
use std::path::Path;

#[test]
fn array_models_and_typed_tuple_events_preserve_item_types() {
    let component = compile(
        include_str!("fixtures/array-model/Picker.rv"),
        Path::new("."),
    )
    .unwrap();
    let picker = component.public_api();
    let strings = ValueType::List(Box::new(ValueType::String));
    assert_eq!(picker.models["choices"].ty, strings);
    for event in ["update:choices", "changed"] {
        assert_eq!(picker.emits[event], std::slice::from_ref(&strings));
    }
    let src = r#"<script lang="rust">
#[derive(Default)] struct State {}
enum Emit { Toggle(String, Vec<String>, bool), Close }
</script><template><div/></template>"#;
    let component = compile(src, Path::new(".")).unwrap();
    assert_eq!(
        component.public_api().emits["toggle"],
        [ValueType::String, strings, ValueType::Bool]
    );
    assert!(component.public_api().emits["close"].is_empty());
}

#[test]
fn reject_invalid_array_defaults_and_non_scalar_items() {
    for call in [
        "struct Models { field: Vec<bool> }",
        "struct Models { field: Vec<Vec<String>> }",
        "enum Emit { Toggle(Vec<Item>) }",
        "enum Emit { Toggle(Vec<Vec<String>>) }",
    ] {
        let src = format!(
            r#"<script lang="rust">#[derive(Default)] struct State {{}} {call}</script><template><div/></template>"#
        );
        assert!(compile(&src, Path::new(".")).is_err(), "{call}");
    }
}
