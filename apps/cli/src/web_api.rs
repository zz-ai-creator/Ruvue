//! Project-independent lookup for code generation and editor diagnostics.
use super::*;

pub(super) fn lookup(name: Option<&str>, api: &Value) -> Result<Value> {
    let Some(name) = name else {
        return Ok(api.clone());
    };
    let listed = |items: &Value| {
        items
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item == name))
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
        _ if listed(&api["queries"]) => {
            ("partial", "tasks.host().document()", "document", "queries")
        }
        _ if api["geometry"].get(name).is_some() => {
            ("partial", "WebElement", "WebElement", "geometry")
        }
        _ if listed(&api["events"]["methods"]) => ("partial", "WebElement", "WebElement", "events"),
        "watchLayout" => ("native", "Tasks", "WebElement", "watchLayout"),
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
        "readText" | "writeText" => {
            return Ok(
                json!({"name":name,"level":"partial","module":"ruvue/host","jsTs":format!("navigator.clipboard.{name}"),"rust":if name=="readText"{"Host::read_text"}else{"Host::write_text"},"desktopOnly":true,"completion":"Host::take_text_result(id) / Promise"}),
            );
        }
        "getContext" | "CanvasRenderingContext2D" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebElement::get_context_2d","jsTs":"WebElement.getContext('2d')","scope":"initial logical size, exclusive ownership, paths, #rrggbb fill"}),
            );
        }
        "performance.now" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebWindow::performance_now","jsTs":"document.defaultView.performance.now()"}),
            );
        }
        "ResizeObserver" | "IntersectionObserver" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebElement::observe","jsTs":format!("document.defaultView.{name}"),"scope":"presented border box or viewport threshold zero, coalesced"}),
            );
        }
        "animate" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebElement::animate","jsTs":"WebElement.animate","scope":"two opacity keyframes, duration u32 ms, pause/play/cancel while active"}),
            );
        }
        _ if listed(&api["window"]["properties"]) || listed(&api["window"]["methods"]) => {
            ("partial", "WebWindow", "document.defaultView", "window")
        }
        _ if listed(&api["unsupported"]) || listed(&api["limitations"]) => {
            return Ok(
                json!({"name":name,"level":"unsupported","reference":"docs/script-api.zh-CN.md",
                "reason":"No equivalent retained data, ownership or timing contract."}),
            );
        }
        _ => {
            let group = ["elementQueries", "properties", "style", "commands"]
                .into_iter()
                .find(|key| listed(&api[*key]))
                .ok_or_else(|| format!("Unknown mounted API {name}. Run ruvue api --json."))?;
            ("partial", "WebElement", "WebElement", group)
        }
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
    if matches!(name, "getAttribute" | "hasAttribute") {
        entry["attributes"] = api["attributes"].clone()
    }
    if matches!(name, "children" | "classList") {
        entry["collection"] = api["collections"].clone()
    }
    if matches!(name, "selectionDirection" | "setSelectionRange") {
        entry["selection"] = api["selection"].clone()
    }
    if contract == "commands" {
        entry["returns"] = api["returns"].clone();
    }
    Ok(entry)
}
