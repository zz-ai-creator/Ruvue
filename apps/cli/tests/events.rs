//! E0 contracts exercise real template IR without starting an engine or a native event source.
use ruvue_compiler::{
    Role,
    event_binding::{Source, compile},
};
use ruvue_runtime::events::*;
use std::{cell::Cell, path::Path, rc::Rc};

#[test]
fn compiled_template_to_rust_listener() {
    let c = ruvue_compiler::compile(
        r#"<template><button v-on:click.once.prevent="save($event.clientX)" /></template>"#,
        Path::new("."),
    )
    .unwrap();
    let attr = c
        .root
        .descendants()
        .into_iter()
        .flat_map(|n| n.attributes())
        .find(|a| a.role == Role::Event)
        .unwrap();
    let action = compile(attr, &[], Handler::Typed("PointerEvent")).unwrap();
    assert_eq!(action.arguments, ["$event.clientX"]);
    let Source::Native(plan) = action.source else {
        panic!()
    };
    let tree = Router::default();
    let button = tree.mount(None).unwrap();
    let x = Rc::new(Cell::new(None));
    let saved = x.clone();
    let mut site = Site::default();
    site.install(&tree, button, plan, move |_, c| {
        let Data::Pointer(pointer) = c.event.data() else {
            panic!()
        };
        saved.set(Some(pointer.client_x));
    })
    .unwrap();
    for (client_x, canceled) in [(2.5, true), (9.0, false)] {
        let e = Event::new(
            Kind::Click,
            Data::Pointer(Pointer {
                client_x,
                ..Default::default()
            }),
            true,
            true,
        )
        .unwrap();
        assert_eq!(
            tree.dispatch(button, &e).unwrap().default_prevented,
            canceled
        );
        assert_eq!(x.get(), Some(2.5));
    }
}
#[test]
fn contract_matches_cli_and_generated_reference() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args(["capabilities", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let cli: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let reference: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/reference/capabilities.json")).unwrap();
    let contract = &cli["eventContract"];
    assert_eq!(contract, &reference["eventContract"]);
    let live = &contract["standardListener"];
    assert_eq!(live["dispatch"], "synchronous");
    assert_eq!(cli["keyboard"], reference["keyboard"]);
    for name in ["scriptDispatch", "rustTasks"] {
        assert_eq!(cli["scriptHost"][name], reference["scriptHost"][name]);
    }
    let activation = &cli["scriptHost"]["scriptDispatch"]["activation"];
    assert_eq!(activation["event"], "click");
    assert_eq!(
        activation["interfaces"],
        serde_json::json!(["MouseEvent", "PointerEvent"])
    );
    for method in ["click", "listen_document", "dispatch_event"] {
        assert!(
            cli["scriptHost"]["rustTasks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == method)
        );
    }
    assert_eq!(cli["keyboard"]["interface"], "KeyboardEvent");
    assert_eq!(cli["keyboard"]["location"]["fallback"], 0);
    for event in ["keydown", "keyup"] {
        let keys = contract["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["name"] == event)
            .unwrap();
        assert!(
            keys["projectedFields"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "location")
        );
    }
    assert!(cli["keyboard"].get("arguments").is_none());
    let custom = &live["rust"]["nestedCustomEvent"];
    assert_eq!(custom["entry"], "element.dispatch_event(CustomEvent)");
    assert_eq!(
        custom["requires"],
        serde_json::json!(["liveEvent", "mutableState", "recognizedElement"])
    );
    assert_eq!(custom["detail"], "String");
    assert_eq!(
        custom["init"],
        serde_json::json!(["bubbles", "cancelable", "composed"])
    );
    assert_eq!(custom["trusted"], false);
    assert_eq!(custom["return"], "Result<bool, WebError>");
    assert_eq!(custom["canceled"], "Ok(false)");
    assert_eq!(custom["disconnected"], "Err(WebError::Disconnected)");
    assert_eq!(custom["unrecognizedCalls"], "noIntrinsic");
    assert_eq!(custom["queuedAlternative"], "tasks.dispatch_event");
    let nested = &live["rust"]["nestedClick"];
    assert_eq!(nested["requires"], serde_json::json!(["liveEvent"]));
    assert_eq!(
        nested["elementLookup"],
        serde_json::json!([
            "get_element_by_id",
            "query_selector",
            "query_selector_all",
            "closest",
            "active_element",
            "target().as_element",
            "current_target",
            "related_target",
            "submitter",
            "source",
            "composed_path",
            "parent_element",
            "first_element_child",
            "last_element_child",
            "previous_element_sibling",
            "next_element_sibling",
            "owner_document",
            "children().item",
            "children().named_item",
            "children().iter"
        ])
    );
    assert_eq!(
        nested["elementTransforms"],
        serde_json::json!([
            "Option.and_then(method)",
            "sharedBorrow",
            "integerLiteralIndex"
        ])
    );
    assert_eq!(nested["unrecognizedCalls"], "queued");
    assert_eq!(nested["afterActivation"], "tasks.click");
    assert_eq!(
        nested["returns"],
        serde_json::json!(["()", "Emit", "Vec<Emit>"])
    );
    assert_eq!(
        nested["parametersAtEntry"],
        serde_json::json!(["Props", "Models", "Inject", "Refs"])
    );
    assert_eq!(
        nested["controlFlow"],
        serde_json::json!(["if", "match", "for", "while", "loop", "break", "continue"])
    );
    assert_eq!(live["componentForwarding"]["bubbles"], false);
    assert_eq!(live["listenerData"]["dataTransfer"]["filePaths"], false);
    assert_eq!(
        live["listenerData"]["clipboardData"]["writeRequiresPreventDefault"],
        true
    );
    assert_eq!(contract["status"], "partial");
    assert_eq!(contract["candidateRequires"]["activation-preview"], 1);
    assert_eq!(contract["templateReady"], false);
    assert_eq!(contract["nativeRouting"], false);
    for item in contract["events"].as_array().unwrap() {
        let name = item["name"].as_str().unwrap();
        let spec = Kind::parse(name).unwrap().spec();
        assert_eq!(
            item["candidateBinding"],
            ruvue_compiler::event_binding::candidate_binding(spec)
        );
        for field in spec.fields() {
            let details = item["fieldOverrides"]
                .get(field)
                .unwrap_or(&contract["fieldContracts"][field]);
            assert_eq!(
                details,
                &serde_json::json!(spec.field_contract(field).unwrap())
            );
        }
        match name {
            "beforetoggle" => assert_eq!(item["candidateBinding"], "html-popover"),
            "toggle" => assert_eq!(
                item["candidateBinding"],
                "details-anchored-popup-and-html-popover"
            ),
            _ => {}
        }
        assert!(item.get("stage").is_none() && item.get("test").is_none());
        if matches!(
            name,
            "load" | "error" | "abort" | "resize" | "fullscreenchange" | "fullscreenerror"
        ) || matches!(spec.interface, "TransitionEvent" | "AnimationEvent")
        {
            assert_eq!(item["requires"], "render-resource");
            assert_eq!(
                item["candidateBinding"],
                match name {
                    "load" | "error" => "img-request",
                    "abort" => "img-request-cancellation",
                    "resize" => "window-size",
                    "fullscreenchange" | "fullscreenerror" => "window-fullscreen",
                    _ => "css-motion",
                }
            );
        }
        assert!(include_str!("../../../types/events.d.ts").contains(&format!("  {name}: ")));
    }
}

#[test]
fn boundary_handlers_use_the_event_interface_not_hint_visibility() {
    for (kind, interface) in [
        ("focus", "FocusEvent"),
        ("blur", "FocusEvent"),
        ("pointerenter", "PointerEvent"),
        ("pointerleave", "PointerEvent"),
    ] {
        let compile = |ty: &str| {
            let source = format!(
                r#"<script setup lang="ts">
function edge(event: {ty}) {{}}
</script>
<template><window><button @{kind}="edge">One</button></window></template>"#
            );
            let mut component = ruvue_compiler::compile(&source, Path::new("."))?;
            ruvue_compiler::lower_bindings(&mut component, |_, _| None)
        };
        compile(interface).unwrap();
        let error = compile("boolean").expect_err("retired hint boolean");
        assert!(format!("{error:?}").contains(interface), "{error:?}");
    }
}

#[test]
fn form_data_arguments_require_the_typed_event_projection() {
    let source = include_str!("../../../tools/events/FormData.rv");
    let compile = |source: &str| {
        let mut component = ruvue_compiler::compile(source, Path::new("."))?;
        ruvue_compiler::lower_bindings(&mut component, |_, _| None)
    };
    compile(source).unwrap();
    let bad = source.replace("collect($event.formData)", "collect(first)");
    let err = compile(&bad).expect_err("ordinary strings cannot supply FormData");
    assert!(format!("{err:?}").contains("$event.formData"), "{err:?}");
}
