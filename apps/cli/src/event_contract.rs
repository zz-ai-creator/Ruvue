//! Derive event metadata from the dispatch and template contracts.
use serde_json::{Value, json};

pub(crate) fn contract() -> Value {
    let events = ruvue_compiler::events::ALL
        .iter()
        .map(|spec| {
            let mut entry = json!(spec);
            entry["fields"] = json!(spec.fields());
            let name = spec.name;
            let overrides = spec
                .fields()
                .into_iter()
                .filter_map(|field| spec.field_override(field).map(|contract| (field, contract)))
                .collect::<std::collections::BTreeMap<_, _>>();
            if !overrides.is_empty() {
                entry["fieldOverrides"] = json!(overrides);
            }
            let projection = ruvue_compiler::event_binding::native_fields(name);
            entry["candidateBinding"] = json!(spec.candidate_binding());
            if matches!(name, "input" | "click" | "change") {
                entry["choiceFields"] = json!(
                    ruvue_compiler::event_binding::CHOICE_FIELDS
                        .iter()
                        .map(|(name, _)| name)
                        .collect::<Vec<_>>()
                );
            }
            if name == "input" {
                entry["editorModelFields"] = json!(
                    ruvue_compiler::event_binding::EDITOR_INPUT
                        .iter()
                        .map(|(name, _)| name)
                        .collect::<Vec<_>>()
                );
            }
            entry["projectedFields"] = if matches!(name, "input" | "change") {
                json!(["target.value"])
            } else {
                json!(
                    projection
                        .unwrap_or_default()
                        .iter()
                        .map(|(k, _)| *k)
                        .chain(
                            projection
                                .filter(|fields| fields
                                    .first()
                                    .is_some_and(|(k, _)| *k == "clientX"))
                                .into_iter()
                                .flat_map(|_| ["x", "y"])
                        )
                        .collect::<Vec<_>>()
                )
            };
            entry["requires"] = json!(match spec.stage {
                "E1" => "native-input",
                "E2" => "editing-form",
                "E3" => "activation",
                "E4" => "render-resource",
                _ => unreachable!(),
            });
            entry["coordinates"] = json!("CSS px where applicable");
            entry["corePayloads"] = json!(spec.core_payloads());
            entry
        })
        .collect::<Vec<_>>();
    let mut field_contracts = std::collections::BTreeMap::new();
    for spec in ruvue_compiler::events::ALL {
        for name in spec.fields() {
            field_contracts.entry(name).or_insert_with(|| {
                ruvue_compiler::events::field_contract(name).expect("registered event field")
            });
        }
    }
    json!({
        "fieldContracts":field_contracts,
        "standardListenerSnapshot": {
            "fields":ruvue_compiler::event_binding::COMMON.iter().map(|(name,_)|name).collect::<Vec<_>>(),
            "isTrusted":false,
            "dispatch":"queued",
            "rust":{"parameter":"EventSnapshot","methodReference":true,"explicitArgument":"$event","cancellation":false},
            "synchronousTemplateControls":["preventDefault","stopPropagation","stopImmediatePropagation"]
        },
        "version": 1, "status": "partial",
        "candidateRequires":ruvue_build::STANDARD_INPUT.iter().map(|&key|(key,1)).collect::<std::collections::BTreeMap<_,_>>(),
        "engines": {"rust":"partial","quickjs":"partial","v8":"partial"},
        "nativeRouting": false, "templateReady": false, "events": events
    })
}
