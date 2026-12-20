//! Project-independent lookup for code generation and editor diagnostics.
use super::*;

pub(super) fn lookup(name: Option<&str>, api: &Value) -> Result<Value> {
    let Some(name) = name else {
        return Ok(api.clone());
    };
    let (level, rust, script, contract) = match name {
        "takeWebError" => {
            return Ok(
                json!({"name":name,"level":"native","module":"ruvue/host","rust":"tasks.host().take_web_error()","jsTs":name,"contract":api["transport"]}),
            );
        }
        "document" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"tasks.host().document()","jsTs":"document","module":"ruvue/host"}),
            );
        }
        "getElementById" | "querySelector" | "querySelectorAll" | "activeElement" => {
            ("partial", "tasks.host().document()", "document", "queries")
        }
        "matches" | "closest" | "parentElement" | "isConnected" => {
            ("partial", "WebElement", "WebElement", "elementQueries")
        }
        "scrollTop" | "scrollLeft" | "readOnly" | "selectionStart" | "selectionEnd"
        | "selectedText" => ("partial", "WebElement", "WebElement", "properties"),
        "getBoundingClientRect" | "observeLayout" => {
            ("partial", "WebElement", "WebElement", "geometry")
        }
        "classList" | "getComputedStyle" => ("partial", "WebElement", "WebElement", "style"),
        "watchLayout" => ("native", "Tasks", "WebElement", "watchLayout"),
        "addEventListener" | "removeEventListener" => {
            ("partial", "WebElement", "WebElement", "events")
        }
        "focus" | "scrollTo" | "scrollBy" | "scrollIntoView" | "select" | "setSelectionRange"
        | "insertText" | "undo" => ("partial", "WebElement", "WebElement", "commands"),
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
        "dispatchEvent"
        | "animate"
        | "blur"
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
        "getComputedStyle" => "computed_style".into(),
        "selectionStart" | "selectionEnd" => "selection".into(),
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
    if name == "getComputedStyle" {
        entry["jsTs"] = json!("getComputedStyle");
    }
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
