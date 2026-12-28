//! Derive event metadata from the dispatch and template contracts.
use serde_json::{Value, json};

pub(crate) fn nested_custom_event() -> Value {
    json!({
      "entry":"element.dispatch_event(CustomEvent)",
      "requires":["liveEvent","mutableState","recognizedElement"],
      "detail":"String","init":["bubbles","cancelable","composed"],
      "trusted":false,"return":"Result<bool, WebError>",
      "canceled":"Ok(false)","disconnected":"Err(WebError::Disconnected)",
      "unrecognizedCalls":"noIntrinsic","queuedAlternative":"tasks.dispatch_event"
    })
}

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
            entry["candidateBinding"] =
                json!(ruvue_compiler::event_binding::candidate_binding(spec));
            match name {
                "drag" => entry["cancelDefaultRequires"] = json!("drag-move-preview=1"),
                "compositionstart" => entry["cancelDefaultRequires"] = json!("composition-start=1"),
                _ => {}
            }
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
            entry["projectedFields"] = if matches!(name, "input" | "change" | "search") {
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
            let kind = ruvue_compiler::events::Kind::parse(name).expect("registered event");
            entry["requires"] = json!(ruvue_compiler::event_binding::required_host(kind));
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
        "standardListener": {
            "fields":ruvue_compiler::event_binding::COMMON.iter().map(|(name,_)|name).collect::<Vec<_>>(),
            "isTrusted":false,
            "dispatch":"synchronous",
            "rust":{"interfaces":ruvue_compiler::events::DOM_EVENT_TYPES,"parameter":"Event","methodReference":true,"explicitArgument":"$event","cancellation":true,"dispatch":"synchronous",
              "nestedCustomEvent":nested_custom_event(),
              "nestedClick":{"receiver":"&mut self","requires":["liveEvent"],"elementLookup":["get_element_by_id","query_selector","query_selector_all","closest","active_element","target().as_element","current_target","related_target","submitter","source","composed_path","parent_element","first_element_child","last_element_child","previous_element_sibling","next_element_sibling","owner_document","children().item","children().named_item","children().iter"],"elementTransforms":["Option.and_then(method)","sharedBorrow","integerLiteralIndex"],"controlFlow":["if","match","for","while","loop","break","continue"],"returns":["()","Emit","Vec<Emit>"],"parametersAtEntry":["Props","Models","Inject","Refs"],"unrecognizedCalls":"queued","afterActivation":"tasks.click"}},
            "componentForwarding":{"synchronous":true,"originalEvent":true,"bubbles":false,"rustAbiField":"eventObjects"},
            "listenerData":{
                "formData":{"entries":"ordered-strings","write":["append","set","delete"]},
                "clipboardData":{"formats":["text/plain"],"read":["paste"],"write":["copy","cut"],"writeRequiresPreventDefault":true},
                "dataTransfer":{"read":["dragstart","drop"],"write":["dragstart"],"filePaths":false}
            },
            "synchronousTemplateControls":["preventDefault","stopPropagation","stopImmediatePropagation"]
        },
        "version": 1, "status": "partial",
        "localPropagation":ruvue_compiler::events::local_steps(),
        "defaultPassiveTypes":ruvue_compiler::events::DEFAULT_PASSIVE_TYPES,
        "documentOnlyEvent":ruvue_compiler::events::DOCUMENT_ONLY_EVENT,
        "candidateRequires":ruvue_build::STANDARD_INPUT.iter().map(|&key|(key,1)).collect::<std::collections::BTreeMap<_,_>>(),
        "engines": {"rust":"partial","quickjs":"partial","v8":"partial"},
        "nativeRouting": false, "templateReady": false, "events": events
    })
}
