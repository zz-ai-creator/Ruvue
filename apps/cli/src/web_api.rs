//! Project-independent lookup for code generation and editor diagnostics.
use super::*;

pub(super) fn lookup(name: Option<&str>, api: &Value) -> Result<Value> {
    let Some(name) = name else {
        return Ok(api.clone());
    };
    let mut entry = describe(name, api)?;
    if entry["level"] != "unsupported" {
        let path = entry["jsTs"].as_str().unwrap_or_default();
        let owner = if path.starts_with("document.defaultView.performance") {
            "Performance"
        } else if path.starts_with("CanvasRenderingContext2D.") {
            "CanvasRenderingContext2D"
        } else if path.starts_with("document.defaultView.") {
            "Window"
        } else if path.starts_with("document") {
            "Document"
        } else if path.starts_with("navigator.clipboard") {
            "Clipboard"
        } else if entry["module"] == "ruvue/timers" {
            "Window"
        } else if path.starts_with("WebElement.") {
            "Element"
        } else {
            "Host"
        };
        entry["owner"] = json!(owner);
        entry["requiresVm"] = json!({"rust":false,"jsTs":true});
        entry["timing"] = json!(match name {
            "animate" => "synchronous handle, asynchronous playback",
            "scrollTo" | "scrollBy" => "synchronous acceptance, asynchronous smooth motion",
            "matchMedia" => "synchronous last presented viewport, readiness-driven changes",
            "requestAnimationFrame" => "before layout, asynchronous delivery",
            "addEventListener" | "removeEventListener" =>
                "synchronous registration, passive worker delivery",
            "PerformanceObserver" => "worker delivery on matching entries",
            "ResizeObserver" | "IntersectionObserver" => "presented layout, coalesced delivery",
            "readText" | "writeText" => "desktop asynchronous",
            "getBoundingClientRect" | "offsetWidth" | "offsetHeight" => "last visible layout",
            "setTimeout" | "setInterval" => "worker deadline",
            _ => "synchronous",
        });
        if matches!(
            name,
            "scrollTo"
                | "scrollBy"
                | "scrollLeft"
                | "scrollTop"
                | "offsetWidth"
                | "offsetHeight"
                | "getBoundingClientRect"
        ) {
            entry["coordinates"] = json!("logical-px");
        }
        if name == "scrollIntoView" {
            entry["parameters"] = json!(["boolean", "{block?,inline?,behavior?}"]);
            entry["alignment"] = json!(["start", "center", "end", "nearest"]);
            entry["scope"] = json!(
                "horizontal writing, non-default alignment and smooth motion require visible geometry"
            );
        }
        if matches!(name, "scrollTo" | "scrollBy") {
            entry["parameters"] = json!(["x,y", "{left?,top?,behavior?}"]);
            entry["behavior"] = json!(["auto", "instant", "smooth"]);
        }
        if owner == "Element" {
            entry["lifetime"] = json!("mounted instance")
        }
        if entry.get("module").is_none() {
            entry["module"] = json!("ruvue/host")
        }
        entry["reference"] = json!("docs/script-api.zh-CN.md");
    }
    Ok(entry)
}
fn describe(name: &str, api: &Value) -> Result<Value> {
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
        _ if listed(&api["canvas"]["methods"]) || listed(&api["canvas"]["state"]) => (
            "partial",
            "CanvasRenderingContext2D",
            "CanvasRenderingContext2D",
            "canvas",
        ),
        "getContext" | "CanvasRenderingContext2D" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebElement::get_context_2d","jsTs":"WebElement.getContext('2d')","scope":"initial logical size, exclusive ownership, paths, #rrggbb fill"}),
            );
        }
        method
            if method.starts_with("performance.")
                && (listed(&api["window"]["methods"]) || listed(&api["window"]["properties"]))
                && method != "performance.now" =>
        {
            let suffix = method.trim_start_matches("performance.");
            let rust = suffix.chars().fold(String::new(), |mut out, c| {
                if c.is_ascii_uppercase() {
                    out.push('_')
                }
                out.push(c.to_ascii_lowercase());
                out
            });
            return Ok(
                json!({"name":name,"level":"partial","rust":format!("WebWindow::{rust}"),"jsTs":format!("document.defaultView.{name}"),"capacity":512,"scope":"window"}),
            );
        }
        "performance.now" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebWindow::performance_now","jsTs":"document.defaultView.performance.now()"}),
            );
        }
        "DOMRectReadOnly.fromRect"
        | "DOMRectReadOnly.toJSON"
        | "DOMPoint.fromPoint"
        | "DOMPointReadOnly.fromPoint"
        | "DOMPointReadOnly.matrixTransform"
        | "DOMPoint.toJSON"
        | "DOMPointReadOnly.toJSON"
        | "DOMMatrix.fromMatrix"
        | "AbortSignal.throwIfAborted"
        | "AbortSignal.aborted"
        | "AbortSignal.reason"
        | "DOMRectReadOnly"
        | "DOMPoint"
        | "DOMPointReadOnly"
        | "DOMMatrix"
        | "DOMMatrix.transformPoint"
        | "DOMPoint.matrixTransform"
        | "NodeList.entries"
        | "NodeList.keys"
        | "NodeList.values"
        | "NodeList.forEach"
        | "AbortSignal.addEventListener"
        | "AbortSignal.removeEventListener"
        | "AbortSignal.onabort"
        | "DOMRect"
        | "DOMRect.fromRect"
        | "DOMRect.toJSON"
        | "NodeList.item"
        | "HTMLCollection.namedItem"
        | "IntersectionObserver.takeRecords"
        | "PerformanceObserver.supportedEntryTypes"
        | "AbortSignal.abort"
        | "AbortSignal.timeout"
        | "AbortSignal.any" => {
            let (rust, scope) = match name {
                "HTMLCollection.namedItem" => ("HtmlCollection::named_item", "id only"),
                "DOMRectReadOnly.fromRect" | "DOMRectReadOnly.toJSON" | "DOMRectReadOnly" => {
                    ("DomRect::new", "signed extents")
                }
                "DOMPoint.fromPoint"
                | "DOMPointReadOnly.fromPoint"
                | "DOMPointReadOnly.matrixTransform"
                | "DOMPoint.toJSON"
                | "DOMPointReadOnly.toJSON"
                | "DOMPoint"
                | "DOMPointReadOnly"
                | "DOMPoint.matrixTransform" => ("DomPoint", "homogeneous point, 2D transform"),
                "DOMMatrix.fromMatrix" | "DOMMatrix" | "DOMMatrix.transformPoint" => {
                    ("DomMatrix", "six coefficients, 2D only")
                }
                "NodeList.entries" | "NodeList.keys" | "NodeList.values" | "NodeList.forEach" => {
                    ("slice::iter", "static membership")
                }
                "NodeList.item" => ("slice::get", "static membership"),
                "IntersectionObserver.takeRecords" => {
                    ("LayoutObserver::take_record", "latest per target")
                }
                "PerformanceObserver.supportedEntryTypes" => {
                    ("WebWindow::observe_performance", "mark and measure")
                }
                "DOMRect.toJSON" => ("DomRect via Serialize", "logical pixels"),
                "DOMRect" | "DOMRect.fromRect" => ("DomRect::new", "signed extents"),
                _ => (
                    "Subscription drop or Tasks::cancel",
                    "listener groups, timeout 0..2147483647 ms",
                ),
            };
            return Ok(
                json!({"name":name,"level":"partial","rust":rust,"jsTs":name,"scope":scope}),
            );
        }
        "PerformanceObserver" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebWindow::observe_performance","jsTs":"document.defaultView.PerformanceObserver","entryTypes":["mark","measure"],"delivery":"on readiness, 512 pending per observer"}),
            );
        }
        "AbortController" | "AbortSignal" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"Subscription drop or WebElement::remove_event_listener","jsTs":format!("document.defaultView.{name}"),"scope":"listener cancellation, reason, throwIfAborted"}),
            );
        }
        "ResizeObserver" | "IntersectionObserver" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebElement::observe","jsTs":format!("document.defaultView.{name}"),"scope":"presented border box or clipped intersection thresholds, coalesced"}),
            );
        }
        "animate" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebElement::animate","jsTs":"WebElement.animate","scope":"2-128 equally spaced opacity keyframes, duration u32 ms, pause/play/cancel while active"}),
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
    if contract == "canvas" && listed(&api["canvas"]["state"]) {
        entry["rustSetter"] = json!(format!("CanvasRenderingContext2D.set_{snake}"));
    }
    if contract == "commands" {
        entry["returns"] = api["returns"].clone();
    }
    Ok(entry)
}
