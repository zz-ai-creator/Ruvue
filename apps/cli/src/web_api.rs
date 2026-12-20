//! Project-independent lookup for code generation and editor diagnostics.
use super::*;

pub(super) fn lookup(name: Option<&str>, api: &Value) -> Result<Value> {
    let Some(name) = name else {
        return Ok(api.clone());
    };
    let (level, rust, script, contract) = match name {
        "getElementById" | "querySelector" | "querySelectorAll" | "activeElement" => (
            "partial",
            "tasks.host().mounted_document()",
            "mountedDocument",
            "queries",
        ),
        "matches" | "closest" | "parentElement" => {
            ("partial", "ElementRef", "ElementRef", "elementQueries")
        }
        "layoutRect" | "observeLayout" => ("native", "ElementRef", "ElementRef", "geometry"),
        "classListSnapshot" | "styleSnapshot" => ("native", "ElementRef", "ElementRef", "style"),
        "watchLayout" => ("native", "Tasks", "ElementRef", "watchLayout"),
        "addEventListener" | "removeEventListener" | "dispatchEvent" => (
            "partial",
            "events::Router",
            "ElementRef.syntheticEvents",
            "events",
        ),
        "queueFocus" | "queueScrollTo" | "queueScrollBy" | "queueSelection" | "queueAnimation"
        | "queueMotion" => ("native", "ElementRef", "ElementRef", "commands"),
        "setTimeout" | "setInterval" | "clearTimeout" | "clearInterval" => {
            let rust = match name {
                "setTimeout" => "Tasks::after",
                "setInterval" => "Tasks::every",
                _ => "Tasks::cancel",
            };
            return Ok(
                json!({"name":name,"level":"partial","rust":rust,"module":"ruvue/timers",
                "jsTs":name,"delayMs":[1,2147483647],"reference":"docs/script-api.zh-CN.md"}),
            );
        }
        "document"
        | "classList"
        | "animate"
        | "scrollIntoView"
        | "getBoundingClientRect"
        | "focus"
        | "blur"
        | "setSelectionRange"
        | "scrollTo"
        | "scrollBy"
        | "getComputedStyle"
        | "ResizeObserver"
        | "IntersectionObserver"
        | "requestAnimationFrame" => {
            return Ok(
                json!({"name":name,"level":"unsupported","reference":"docs/script-api.zh-CN.md",
                "reason":"No matching browser timing or layout contract. Inspect ruvue api for explicit host extensions."}),
            );
        }
        _ => return Err(format!("Unknown mounted API {name}. Run ruvue api --json.").into()),
    };
    let snake = match name {
        "queueFocus" => "focus".to_string(),
        "queueScrollBy" => "scroll_by".into(),
        "queueScrollTo" => "scroll_to".into(),
        "queueAnimation" => "animate".into(),
        "queueMotion" => "request(Action::Motion(...))".into(),
        "classListSnapshot" => "class_list".into(),
        _ => name.chars().fold(String::new(), |mut out, c| {
            if c.is_ascii_uppercase() {
                out.push('_')
            }
            out.push(c.to_ascii_lowercase());
            out
        }),
    };
    let mut entry = json!({"name":name,"level":level,"module":"ruvue/host","rust":format!("{rust}.{snake}"),
        "jsTs":format!("{script}.{name}"),"contract":api[contract],"reference":"docs/script-api.zh-CN.md"});
    if matches!(contract, "queries" | "elementQueries") {
        entry["source"] = api["source"].clone();
        if matches!(
            name,
            "querySelector" | "querySelectorAll" | "matches" | "closest"
        ) {
            entry["selectors"] = api["selectors"].clone();
            entry["selectorError"] = api["selectorError"].clone();
        }
    }
    if contract == "commands" {
        entry["returns"] = api["returns"].clone();
    }
    Ok(entry)
}
