//! Project-independent lookup for code generation and editor diagnostics.
use super::*;

pub(super) fn lookup(name: Option<&str>, api: &Value) -> Result<Value> {
    if let Some(key) = name
        && (!key.contains('.') || api["members"].get(key).is_some())
    {
        return resolve(key, api, false);
    }
    let mut index = serde_json::Map::new();
    let mut add = |key: String, record: Value| -> Result<()> {
        if index.insert(key.clone(), record).is_some() {
            return Err(format!("Duplicate mounted API {key}").into());
        }
        Ok(())
    };
    for (owner, path) in [
        ("Document", "document"),
        ("Window", "document.defaultView"),
        ("MediaQueryList", "MediaQueryList"),
    ] {
        for method in api["events"]["methods"].as_array().unwrap() {
            let leaf = method.as_str().unwrap();
            if leaf == "click" {
                continue;
            }
            let key = format!("{owner}.{leaf}");
            if name.is_some_and(|n| n != key) {
                continue;
            }
            let record = json!({"name":leaf,"owner":owner,"kind":"method","level":"partial",
                "module":"ruvue/host","jsTs":format!("{path}.{leaf}"),"rust":null,
                "requiresVm":{"jsTs":true,"rust":null},"timing":"synchronous script event target",
                "reference":"docs/event-dispatch.zh-CN.md"});
            add(key, record)?;
        }
    }
    for key in api["members"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|_| name.is_none())
    {
        add(key.clone(), resolve(key, api, false)?)?;
    }
    for (owner, group) in [
        ("Document", &api["queries"]),
        ("Element", &api["elementQueries"]),
        ("Element", &api["properties"]),
        ("Element", &api["commands"]),
        ("Element", &api["style"]),
        ("Element", &api["events"]["methods"]),
        ("Element", &api["canvasExport"]),
        ("CanvasRenderingContext2D", &api["canvas"]["methods"]),
        ("CanvasRenderingContext2D", &api["canvas"]["state"]),
        ("Window", &api["window"]["methods"]),
        ("Window", &api["window"]["properties"]),
    ] {
        for item in group.as_array().unwrap() {
            let leaf = item.as_str().unwrap();
            let key = if let Some(method) = leaf.strip_prefix("performance.") {
                format!("Performance.{method}")
            } else if leaf == "getComputedStyle" {
                "Window.getComputedStyle".to_owned()
            } else {
                format!("{owner}.{leaf}")
            };
            if name.is_none_or(|n| n == key) {
                add(key, resolve(leaf, api, owner == "Element")?)?;
            }
        }
    }
    for key in [
        "document",
        "takeWebError",
        "watchHost",
        "getBoundingClientRect",
        "overlayGeometry",
        "selectedOverlayCandidate",
        "getContext",
        "animate",
        "PerformanceObserver",
        "ResizeObserver",
        "IntersectionObserver",
        "readText",
        "writeText",
        "setTimeout",
        "setInterval",
        "clearTimeout",
        "clearInterval",
    ] {
        if name.is_some_and(|n| n.rsplit('.').next() != Some(key)) {
            continue;
        }
        let record = resolve(key, api, false)?;
        let qualified = match record["owner"].as_str().unwrap() {
            owner @ ("Element" | "Clipboard") => format!("{owner}.{key}"),
            "Window" if record["kind"] == "function" => format!("Window.{key}"),
            _ => key.to_owned(),
        };
        add(qualified, record)?;
    }
    if let Some(name) = name {
        if let Some(record) = index.remove(name) {
            return Ok(record);
        }
        return resolve(name, api, false);
    }
    let mut inventory = api.clone();
    inventory["contracts"] = Value::Object(index);
    Ok(inventory)
}

fn resolve(name: &str, api: &Value, element: bool) -> Result<Value> {
    let mut entry = describe(name, api, element)?;
    if entry["level"] != "unsupported" {
        let path = entry["jsTs"].as_str().unwrap_or_default();
        let owner = if name == "getComputedStyle" {
            "Window"
        } else if path.starts_with("document.defaultView.performance") {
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
        if entry.get("owner").is_none() {
            entry["owner"] = json!(owner);
        }
        if entry.get("kind").is_none() {
            let property = ["properties"].iter().any(|key| {
                api[*key]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|x| x == name))
            }) || api["canvas"]["state"]
                .as_array()
                .is_some_and(|v| v.iter().any(|x| x == name))
                || api["window"]["properties"]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|x| x == name))
                || matches!(
                    name,
                    "activeElement"
                        | "fullscreenElement"
                        | "defaultView"
                        | "hidden"
                        | "visibilityState"
                        | "parentElement"
                        | "isConnected"
                        | "children"
                        | "childElementCount"
                        | "firstElementChild"
                        | "lastElementChild"
                        | "previousElementSibling"
                        | "nextElementSibling"
                        | "ownerDocument"
                        | "nodeType"
                        | "textContent"
                        | "localName"
                        | "tagName"
                        | "nodeName"
                        | "classList"
                );
            entry["kind"] = json!(if property {
                "property"
            } else if name.ends_with("Observer") {
                "constructor"
            } else if entry["module"] == "ruvue/timers"
                || matches!(name, "getComputedStyle" | "takeWebError")
            {
                "function"
            } else {
                "method"
            })
        }
        entry["requiresVm"] =
            json!({"rust":if entry["rust"].is_null(){None}else{Some(false)},"jsTs":true});
        entry["timing"] = json!(match name {
            "toBlob" => "synchronous snapshot, script callback on component timer",
            "animate" => "synchronous handle, asynchronous playback",
            "scrollTo" | "scrollBy" => "synchronous acceptance, asynchronous smooth motion",
            "matchMedia" => "synchronous last presented viewport, readiness-driven changes",
            "requestAnimationFrame" =>
                "before layout, asynchronous delivery. Setup requests wait for the first viewport",
            "click" =>
                "synchronous script activation, Rust listener frames or Tasks::click callback",
            "dispatchEvent" =>
                "synchronous script and Rust listener dispatch, deferred Tasks::dispatch_event callback",
            "addEventListener" | "removeEventListener" =>
                "synchronous registration and script dispatch, Rust subscriptions drain notices",
            "PerformanceObserver" => "worker delivery on matching entries",
            "ResizeObserver" | "IntersectionObserver" => "presented layout, coalesced delivery",
            "readText" | "writeText" => "desktop asynchronous",
            "scrollWidth" => "scrolling area in whole CSS pixels (scroll-width=1)",
            "scrollHeight" => "scrolling area in whole CSS pixels (scroll-height=1)",
            "getBoundingClientRect" => "last committed layout",
            "overlayGeometry" | "selectedOverlayCandidate" | "offsetWidth" | "offsetHeight" =>
                "last visible layout",
            "watchHost" => "explicit sampling interval",
            "setTimeout" | "setInterval" => "worker deadline",
            _ => "synchronous",
        });
        if matches!(
            name,
            "scrollTo"
                | "scrollBy"
                | "scrollLeft"
                | "scrollTop"
                | "scrollWidth"
                | "scrollHeight"
                | "offsetWidth"
                | "offsetHeight"
                | "getBoundingClientRect"
        ) {
            entry["coordinates"] = json!("logical-px");
        }
        if name == "dispatchEvent" {
            entry["rustListener"] = event_contract::nested_custom_event();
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
        if name == "getBoundingClientRect" {
            entry["standard"] = json!("CSSOM View");
            entry["coordinateSpace"] = json!("viewport");
            entry["unit"] = json!("css-pixel");
            entry["forcesLayout"] = json!(false);
            entry["limitations"] = json!([
                "Pending layout changes may not be reflected",
                "Mounted elements without a CSS box return an empty rectangle"
            ]);
            entry["returns"] = json!({"rust":"Option<DomRect>","jsTs":"DOMRect | null"});
        }
        if entry["owner"] == "Element" {
            entry["lifetime"] = json!("mounted instance")
        }
        if entry.get("module").is_none() {
            entry["module"] = json!("ruvue/host")
        }
        if entry.get("reference").is_none() {
            entry["reference"] = json!("docs/script-api.zh-CN.md");
        }
    }
    Ok(entry)
}
fn describe(name: &str, api: &Value, element: bool) -> Result<Value> {
    if let Some(member) = api["members"].get(name) {
        return Ok(member.clone());
    }
    let listed = |items: &Value| {
        items
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item == name))
    };
    let (level, rust, script, contract) = match name {
        "click" | "dispatchEvent" => {
            let (rust, completion) = if name == "click" {
                (
                    "WebElement::click",
                    "returns (). Use Tasks::click for an activation result",
                )
            } else {
                (
                    "Tasks::dispatch_event",
                    "Rust callback receives the cancellation result after the state borrow ends",
                )
            };
            return Ok(json!({
                "name":name,"level":"partial","kind":"method","owner":"Element",
                "rust":rust,"jsTs":format!("WebElement.{name}"),"completion":completion,
                "scriptSynchronous":true,"reference":"docs/event-dispatch.zh-CN.md"
            }));
        }
        "takeWebError" => {
            return Ok(
                json!({"name":name,"level":"native","module":"ruvue/host","rust":"tasks.host().take_web_error()","jsTs":name,"contract":api["transport"]}),
            );
        }
        "document" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"tasks.host().document()","jsTs":"document","kind":"object","module":"ruvue/host"}),
            );
        }
        _ if !element && listed(&api["queries"]) => {
            ("partial", "tasks.host().document()", "document", "queries")
        }
        "overlayGeometry" | "selectedOverlayCandidate" => {
            ("native", "WebElement", "WebElement", "geometry")
        }
        "getBoundingClientRect" => ("partial", "WebElement", "WebElement", "geometry"),
        _ if listed(&api["events"]["methods"]) => ("partial", "WebElement", "WebElement", "events"),
        "watchHost" => {
            return Ok(
                json!({"name":name,"level":"native","owner":"Tasks","kind":"function","rust":"Tasks::watch_host","jsTs":"watchHost","module":"ruvue/timers"}),
            );
        }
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
        "toDataURL" | "toBlob" => {
            return Ok(
                json!({"name":name,"level":"partial","jsTs":format!("WebElement.{name}"),"kind":"method","rust":if name=="toBlob"{"WebElement::to_blob"}else{"WebElement::to_data_url"},"scope":"initialized 2D only, PNG/JPEG/WebP, bounded snapshot","maxPixels":api["canvas"]["maxPixels"]}),
            );
        }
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
        "PerformanceObserver" => {
            return Ok(
                json!({"name":name,"level":"partial","rust":"WebWindow::observe_performance","jsTs":"document.defaultView.PerformanceObserver","entryTypes":["mark","measure"],"delivery":"on readiness, 512 pending per observer"}),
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
    if name == "type" && contract == "properties" {
        entry["rust"] = Value::Null;
        entry["scope"] = json!(
            "Read-only script property. Rust get_attribute returns the raw attribute without input defaults."
        );
    }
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
    if let Some(method) = match name {
        "fillStyle" => Some("set_fill_gradient"),
        "strokeStyle" => Some("set_stroke_gradient"),
        "fill" => Some("fill_path"),
        "stroke" => Some("stroke_path"),
        "clip" => Some("clip_path"),
        _ => None,
    } {
        entry["rustOverload"] = json!(format!("CanvasRenderingContext2D::{method}"))
    }
    if contract == "commands" {
        entry["returns"] = api["returns"].clone();
    }
    Ok(entry)
}

/// Owner and access form cannot be inferred from capitalization or a dotted name.
/// Feed both the capability dump and individual lookups from the same records.
pub(crate) fn document() -> Value {
    let mut doc = json!({
        "level":"partial","source":"UI thread Live / Scene","aliases":false,
        "queries":["getElementById","querySelector","querySelectorAll","activeElement","fullscreenElement","defaultView","hasFocus","hidden","visibilityState"],
        "window":{"properties":["innerWidth","innerHeight","devicePixelRatio","performance.timeOrigin"],"events":["resize","focus","blur"],"documentEvents":["visibilitychange"],"mediaEvents":["change"],"methods":["performance.now","performance.mark","performance.measure","performance.clearMarks","performance.clearMeasures","performance.getEntries","performance.getEntriesByName","performance.getEntriesByType","requestAnimationFrame","cancelAnimationFrame","matchMedia"],"frames":"Scene before layout, asynchronous worker delivery, 256 pending","media":"single width/height in px, orientation, prefers-color-scheme, prefers-reduced-motion; change on presented transitions"},
        "elementQueries":["querySelector","querySelectorAll","matches","closest","parentElement","isConnected","children","childElementCount","firstElementChild","lastElementChild","previousElementSibling","nextElementSibling","ownerDocument","isSameNode","contains","nodeType","textContent","localName","tagName","nodeName","getAttribute","hasAttribute"],
        "properties":["scrollWidth","scrollHeight","scrollTop","scrollLeft","readOnly","selectionStart","selectionEnd","selectedText","id","className","type","disabled","placeholder","value","textLength","selectionDirection","offsetWidth","offsetHeight","checked","indeterminate","required"],
        "selectors":"ASCII tag, *, #id, .class, [id], space, >, comma. 4096 UTF-8 bytes max",
        "selectorError":"Rust UnsupportedSelector / JS RangeError RUVUE-DOM-0012",
        "geometry":{"overlayGeometry":"Ruvue only, nullable, physical side and logical viewport boxes for anchor and popup after shifting and before pixel snapping","selectedOverlayCandidate":"Ruvue only, nullable, zero-based index and physical side and alignment of the last visible ordered placement","getBoundingClientRect":"logical viewport, pre-transform, nullable"},
        "style":["classList","getComputedStyle"],
        "timers":{"rust":["Tasks::after","Tasks::every","Tasks::cancel","Tasks::after_frame","Tasks::on_web_ready"],"jsTs":"ruvue/timers"},
        "compatibility":{"query":"partial","eventTarget":"partial","layout":"native","style":"native","animation":"partial","observer":"partial"},
        "animate":"2-128 equally spaced linear opacity keyframes, unsigned duration ms, active currentTime/playState/pause/play/cancel",
        "attributes":["id","class","placeholder","disabled","tabindex","role","name","value"],
        "cancellation":{"AbortController":"listener group","AbortSignal":[],"rust":"AbortController::abort, Subscription drop or remove_event_listener"},
        "observers":{"PerformanceObserver":format!("mark and measure, supportedEntryTypes, JSON mark detail up to {} bytes, 512 pending",ruvue_compiler::web::WebChanges::MAX_DETAIL),"ResizeObserver":"presented content, border and device pixel content boxes","IntersectionObserver":"rectangular clip, takeRecords, time, rootBounds, element or viewport root, signed rootMargin in px or %, up to 128 thresholds","delivery":"coalesced worker"},
        "canvas":{"api":"getContext(2d)","state":["textAlign","textBaseline","font","globalAlpha","strokeStyle","lineWidth","fillStyle","lineDashOffset","lineCap","lineJoin","globalCompositeOperation","imageSmoothingEnabled","miterLimit","shadowBlur","shadowOffsetX","shadowOffsetY","shadowColor"],"methods":["createLinearGradient","createRadialGradient","createConicGradient","save","restore","beginPath","closePath","fill","stroke","clip","fillRect","strokeRect","clearRect","rect","moveTo","lineTo","translate","scale","rotate","arc","quadraticCurveTo","bezierCurveTo","reset","resetTransform","setTransform","transform","setLineDash","arcTo","ellipse","roundRect","getLineDash","getTransform","measureText","isPointInPath","isPointInStroke","getImageData","createImageData","putImageData","drawImage","fillText","strokeText"],"maxPixels":ruvue_compiler::web::WebChanges::MAX_PIXELS,"maxDash":ruvue_compiler::web::WebChanges::MAX_DASH,"scope":"initial logical size, exclusive, straight RGBA8, mounted 2D drawImage source, 2D DOMMatrix"},
        "canvasExport":["toDataURL","toBlob"],"commands":["setPointerCapture","hasPointerCapture","releasePointerCapture","focus","blur","scrollTo","scrollBy","scrollIntoView","setSelectionRange","select","insertText","undo"],
        "returns":"synchronous boolean","selection":"UTF-16 offsets, explicit direction retained while endpoints match",
        "transport":{"error":"takeWebError","errors":["callbackException","queueFull","expired","disconnected","unsupportedEvent","listenerLimit","unsupportedMedia","resourceLimit","frameLimit"],"queueCapacity":256,"acceptanceDeadlineMs":1000,"afterAcceptance":"wait for UI result"},
        "identity":"window + mount id; scope-owned wrappers","delivery":"window readiness notification, batched frames and observations by owner, no periodic Web timer",
        "events":{"rust":"WebElement::add_event_listener / Subscription::drain","requires":ruvue_build::STANDARD_INPUT,"registryAvailable":false,"methods":["addEventListener","removeEventListener","click","dispatchEvent"],"nativeInput":"synchronous script listeners on the Rust Router; passive only when requested"},
        "unsupported":["dataset","getAttributeNames","MutationObserver","innerHTML","clientWidth","clientHeight","createElement","appendChild","removeChild","setAttribute","removeAttribute","elementFromPoint"],
        "limitations":["live CSSOM"],
        "collections":"live read-only children with id-only namedItem, static NodeList.item, NodeList.forEach, NodeList.entries, NodeList.keys, NodeList.values, iteration snapshots membership",
        "eventFields":["type","currentTarget","target","eventPhase","bubbles","cancelable","timeStamp","isTrusted","defaultPrevented","composed"]
    });
    doc["exceptionCodes"] = json!(ruvue_compiler::events::DomException::CODES);
    doc["contractVersion"] = json!(1);
    doc["contractLevels"] = json!({"partial":"Only the documented subset","native":"Host extension","unsupported":"Unavailable"});
    register(&mut doc);
    doc
}

fn register(doc: &mut Value) {
    let mut members = serde_json::Map::new();
    let mut add = |owner: &str, member: &str, kind: &str, rust: Option<&str>| {
        let qualified = if member.is_empty() {
            owner.to_string()
        } else {
            format!("{owner}.{member}")
        };
        let path = match kind {
            "constructor" | "static" | "staticProperty" | "interface" => {
                format!("document.defaultView.{qualified}")
            }
            _ => qualified.clone(),
        };
        let record = json!({"name":qualified,"owner":if member.is_empty(){"Window"}else{owner},
            "kind":kind,"jsTs":path,"rust":rust,"level":"partial"});
        assert!(members.insert(qualified, record).is_none());
    };
    add("Path2D", "", "constructor", Some("WebWindow::new_path_2d"));
    add("Path2D", "rect", "method", Some("Path2D::rect"));
    for (key, rust) in [
        ("moveTo", "move_to"),
        ("lineTo", "line_to"),
        ("closePath", "close_path"),
        ("quadraticCurveTo", "quadratic_curve_to"),
        ("bezierCurveTo", "bezier_curve_to"),
    ] {
        add("Path2D", key, "method", Some(&format!("Path2D::{rust}")));
    }
    for (name, constructor, factory) in [
        ("DOMRect", "DomRect::new", "fromRect"),
        ("DOMRectReadOnly", "DomRect::new", "fromRect"),
        ("DOMPoint", "DomPoint::new", "fromPoint"),
        ("DOMPointReadOnly", "DomPoint::new", "fromPoint"),
        ("DOMMatrix", "DomMatrix::new", "fromMatrix"),
        ("DOMMatrixReadOnly", "DomMatrix::new", "fromMatrix"),
    ] {
        add(name, "", "constructor", Some(constructor));
        add(name, factory, "static", Some(constructor));
        if !name.starts_with("DOMMatrix") {
            add(name, "toJSON", "method", Some("serde::Serialize"))
        }
        if name.starts_with("DOMPoint") {
            add(
                name,
                "matrixTransform",
                "method",
                Some("DomPoint::matrix_transform"),
            )
        }
    }
    for owner in ["DOMMatrixReadOnly", "DOMMatrix"] {
        for (name, method) in [
            ("transformPoint", "transform_point"),
            ("multiply", "multiply"),
            ("translate", "translate"),
            ("rotate", "rotate"),
            ("scale", "scale"),
            ("flipX", "flip_x"),
            ("flipY", "flip_y"),
            ("skewX", "skew_x"),
            ("skewY", "skew_y"),
            ("inverse", "inverse"),
            ("toFloat32Array", "to_float32_array"),
            ("toFloat64Array", "to_float64_array"),
            ("isIdentity", "is_identity"),
            ("is2D", "is_2d"),
        ] {
            add(
                owner,
                name,
                if name.starts_with("is") {
                    "property"
                } else {
                    "method"
                },
                Some(&format!("DomMatrix::{method}")),
            );
        }
    }
    for (name, method) in [
        ("multiplySelf", "multiply_self"),
        ("preMultiplySelf", "pre_multiply_self"),
        ("translateSelf", "translate_self"),
        ("scaleSelf", "scale_self"),
        ("rotateSelf", "rotate_self"),
        ("skewXSelf", "skew_x_self"),
        ("skewYSelf", "skew_y_self"),
        ("invertSelf", "invert_self"),
    ] {
        add(
            "DOMMatrix",
            name,
            "method",
            Some(&format!("DomMatrix::{method}")),
        );
    }
    add(
        "CanvasGradient",
        "addColorStop",
        "method",
        Some("CanvasGradient::add_color_stop"),
    );
    add("DOMException", "", "constructor", Some("DomException::new"));
    for member in ["name", "message", "code"] {
        add(
            "DOMException",
            member,
            "property",
            Some(&format!("DomException::{member}")),
        );
    }
    add(
        "AbortController",
        "",
        "constructor",
        Some("AbortController::new"),
    );
    add(
        "AbortController",
        "signal",
        "property",
        Some("AbortController::signal"),
    );
    add(
        "AbortController",
        "abort",
        "method",
        Some("AbortController::abort"),
    );
    add("AbortSignal", "", "interface", None);
    for (kind, names) in [
        ("static", &["abort", "any", "timeout"][..]),
        ("property", &["aborted", "reason", "onabort"][..]),
        (
            "method",
            &["addEventListener", "removeEventListener", "throwIfAborted"][..],
        ),
    ] {
        for name in names {
            let rust = match *name {
                "aborted" => Some("AbortSignal::aborted"),
                "reason" => Some("AbortSignal::reason"),
                "throwIfAborted" => Some("AbortSignal::throw_if_aborted"),
                _ => None,
            };
            add("AbortSignal", name, kind, rust)
        }
    }
    for name in ["entries", "keys", "values", "forEach", "item"] {
        add(
            "NodeList",
            name,
            "method",
            Some(if name == "item" {
                "slice::get"
            } else {
                "slice::iter"
            }),
        );
    }
    add(
        "HTMLCollection",
        "namedItem",
        "method",
        Some("HtmlCollection::named_item"),
    );
    add(
        "IntersectionObserver",
        "takeRecords",
        "method",
        Some("LayoutObserver::take_record"),
    );
    add(
        "PerformanceObserver",
        "supportedEntryTypes",
        "staticProperty",
        Some("WebWindow::observe_performance"),
    );
    // Fields are part of existing types. Preserve Rust's field access form
    // and distinguish computed edges from mutable JS coordinates.
    for (base, rust, fields) in [
        (
            "DOMRect",
            "DomRect",
            &[
                "x", "y", "width", "height", "top", "right", "bottom", "left",
            ][..],
        ),
        ("DOMPoint", "DomPoint", &["x", "y", "z", "w"][..]),
        (
            "DOMMatrix",
            "DomMatrix",
            &["a", "b", "c", "d", "e", "f"][..],
        ),
    ] {
        for suffix in ["", "ReadOnly"] {
            let owner = format!("{base}{suffix}");
            for &field in fields {
                let name = format!("{owner}.{field}");
                let writable =
                    suffix.is_empty() && !matches!(field, "top" | "right" | "bottom" | "left");
                let record = json!({"name":name,"owner":owner,"kind":"property","jsTs":name,
                    "rust":format!("{rust}.{field}"),"writable":writable,"type":"number","level":"partial"});
                assert!(members.insert(name, record).is_none());
            }
        }
    }
    for owner in ["DOMMatrix", "DOMMatrixReadOnly"] {
        members.get_mut(&format!("{owner}.scale")).unwrap()["rustOverload"] =
            json!("DomMatrix::scale_at");
    }
    for (key, entry) in &members {
        if let Some((owner, name)) = key.split_once('.')
            && ["DOMRect", "DOMPoint", "DOMMatrix"]
                .iter()
                .any(|prefix| owner.starts_with(prefix))
        {
            let index = &mut doc["geometry"][owner];
            if index.is_null() {
                *index = json!([])
            }
            index.as_array_mut().unwrap().push(json!(name));
        }
        if entry["owner"] == "AbortSignal" {
            doc["cancellation"]["AbortSignal"]
                .as_array_mut()
                .unwrap()
                .push(json!(key.split_once('.').unwrap().1))
        }
    }
    members["AbortController.abort"]["rustOverload"] = json!("AbortController::abort_with_reason");
    doc["members"] = Value::Object(members);
}
