//! Executable evidence for the frozen static subset.
use ruvue_backend_slint::{Registry, compile_mapped};
use std::{collections::BTreeSet, path::Path};
#[test]
fn contract_matrix() {
    let mut reg = Registry::new().unwrap();
    reg.add(
        "Kit",
        Path::new("../../examples/registry/vendor/index.slint"),
    )
    .unwrap();
    reg.add("Test", Path::new("tests/libs/events.slint"))
        .unwrap();
    let data: serde_json::Value = serde_json::from_str(include_str!("static-v1.json")).unwrap();
    let mut ids = BTreeSet::new();
    let mut errors = vec![];
    for case in data.as_array().unwrap() {
        let field = |k: &str| case[k].as_str().unwrap();
        let path = Path::new(field("path"));
        let source = if case["source"].is_string() {
            field("source").to_owned()
        } else {
            std::fs::read_to_string(path).unwrap()
        };
        let negative = source.replacen(field("from"), field("to"), 1);
        assert_ne!(source, negative, "{case}");
        let label = case["ids"].to_string();
        for id in case["ids"].as_array().unwrap() {
            assert!(ids.insert(id.as_u64().unwrap()));
        }
        if label == "[45]" {
            for input in [&source, &negative] {
                let err = compile_mapped(input, &reg, path).err().unwrap();
                assert!(err.message.contains("synchronous return"));
            }
            continue;
        }
        let generated =
            compile_mapped(&source, &reg, path).unwrap_or_else(|e| panic!("{label}: {e:?}"));
        let fragment = match label.as_str() {
            "[15,17]" => Some("username.value = "),
            "[40,43]" => Some("username.value !=="),
            "[41]" => Some("const value = next"),
            "[42,47]" => Some("Math.max"),
            _ => None,
        };
        if let Some(js) = fragment {
            assert!(generated.javascript.as_ref().unwrap().contains(js));
            assert!(!generated.slint.contains(js));
        } else if !generated.slint.contains(field("emit")) {
            errors.push(format!("{label}: missing {}", field("emit")));
        }
        let (failed, msgs) = generated.check();
        if failed {
            errors.push(format!("{label}: {}", msgs.join(" ")));
        }
        if let Some(warning) = case["warning"].as_str() {
            assert!(msgs.join(" ").contains(warning));
        }
        if matches!(label.as_str(), "[15,17]" | "[41]" | "[42,47]") {
            let js = compile_mapped(&negative, &reg, path)
                .unwrap()
                .javascript
                .unwrap();
            assert!(js.contains(field("to")));
            continue;
        }
        let diagnostics = match compile_mapped(&negative, &reg, path) {
            Err(e) => vec![e.structured(path, &negative)],
            Ok(g) => {
                let (failed, d) = g.diagnostics();
                if !failed {
                    errors.push(format!("{label} accepted invalid case"));
                }
                d
            }
        };
        let found = diagnostics.iter().any(|d| {
            d["severity"] == "error"
                && d["line"].as_u64().is_some_and(|l| l > 0)
                && d["column"].as_u64().is_some_and(|c| c > 0)
                && d["message"].as_str().unwrap().contains(if label == "[2]" {
                    "syntax"
                } else {
                    field("error")
                })
        });
        if !found {
            errors.push(format!(
                "{label}: {:?}",
                diagnostics
                    .iter()
                    .map(|d| d["message"].clone())
                    .collect::<Vec<_>>()
            ));
        }
    }
    let excluded = [
        8, 9, 19, 34, 37, 48, 51, 54, 76, 78, 82, 83, 84, 85, 89, 94, 95, 96, 99,
    ];
    assert_eq!(ids, (1..=99).filter(|i| !excluded.contains(i)).collect());
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn no_implicit_runtime() {
    let reg = Registry::new().unwrap();
    for call in [
        "useTimer()",
        "setInterval()",
        "watch()",
        "useWindow()",
        "onMounted()",
        "useTheme()",
    ] {
        let s = format!(
            "<script setup>const x = computed(() => {call})</script><template><Window/></template>"
        );
        assert!(
            compile_mapped(&s, &reg, Path::new("Bad.ruvue")).is_err(),
            "{call}"
        );
    }
    let src = "<script setup>const n = ref(0)</script><template><Window><Text>{{ n }}</Text></Window></template>";
    let g = compile_mapped(src, &reg, Path::new("Counter.vue")).unwrap();
    assert!(g.slint.contains("in-out property <int> rv-n: 0;"));
    assert!(!g.slint.contains("import "));
}
