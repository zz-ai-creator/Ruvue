use ruvue_backend_ruvis::compile_program;
use ruvue_compiler::{ValueType, compile};
use std::path::Path;

#[test]
fn array_models_and_typed_tuple_events_preserve_item_types() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/array-model/App.ruvue");
    let program = compile_program(&path).unwrap();
    let picker = program
        .contracts
        .iter()
        .find(|(file, _)| file.ends_with("Picker.ruvue"))
        .unwrap()
        .1;
    let strings = ValueType::List(Box::new(ValueType::String));
    assert_eq!(picker.models["modelValue"].ty, strings);
    for event in ["update:modelValue", "changed"] {
        assert_eq!(picker.emits[event], std::slice::from_ref(&strings));
    }
    let src = r#"<script setup lang="ts">
const emit = defineEmits<{ toggle: [key: string, state: string[], expanded: boolean], close: [] }>()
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
        "defineModel<string[]>({ default: [false] })",
        "defineModel<boolean[]>({ default: [true, 1] })",
        "defineModel<string[][]>()",
        "defineEmits<{ toggle: [values: Item[]] }>()",
    ] {
        let src = format!(
            r#"<script setup lang="ts">const field = {call}</script><template><div/></template>"#
        );
        assert!(compile(&src, Path::new(".")).is_err(), "{call}");
    }
}
