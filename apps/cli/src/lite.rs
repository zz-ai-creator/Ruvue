//! Lite discovery is closed by default. Native signature discovery is not authorization.
use super::*;
use std::sync::LazyLock;

static POLICY: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("lite-policy.json")).unwrap());
// Generated offline from pinned WebRef. Never consulted by released() or validate().
static WEBREF: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("webref.json")).unwrap());
static INDEX: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("lite-index.json")).unwrap());
static RUST: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("signatures.json")).unwrap());

pub(super) fn policy() -> &'static Value {
    &POLICY
}

fn released(profile: &str, key: &str) -> bool {
    let qualified = format!("{profile}.{key}");
    policy()["profiles"][format!("ruvue::{profile}")]["released"] == true
        && policy()["allowedMembers"]
            .as_array()
            .is_some_and(|members| {
                members
                    .iter()
                    .any(|m| m.as_str() == Some(qualified.as_str()))
            })
}

pub(super) fn enum_names(name: &str) -> Value {
    Value::Array(
        RUST[name]["variants"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| Value::String(v.as_str().unwrap().to_ascii_lowercase()))
            .collect(),
    )
}

fn url_record(key: &str) -> Option<Value> {
    let (owner, member) = key.split_once('.').unwrap_or((key, "new"));
    let owner = match owner {
        "URL" => "Url",
        "URLSearchParams" => "UrlSearchParams",
        _ => return None,
    };
    let member = match member {
        "canParse" => "can_parse",
        "searchParams" => "search_params",
        "toJSON" => "to_json",
        "getAll" => "get_all",
        name => name,
    };
    let mut record = json!({"rust":format!("{owner}::{member}"),"level":"partial","timing":"synchronous, no I/O","limitations":"Rust strings are Unicode scalar values. Use explicit null for Option::None. URLSearchParams accepts the string initializer only; use an empty string for empty parameters."});
    let setter = format!("{owner}::set_{member}");
    if RUST.get(&setter).is_some() {
        record["rustSetter"] = setter.into();
    }
    Some(record)
}

fn semantics(key: &str) -> Option<Value> {
    if INDEX[key][0] == "url" {
        let (effect, failure) = match key {
            "URL" => (
                "parse URL and optional base",
                "TypeError on invalid base or URL",
            ),
            "URL.href" => (
                "serialize or replace URL and refresh parameters",
                "TypeError leaves URL unchanged",
            ),
            "URL.parse" => ("parse URL and optional base", "None on failure"),
            "URL.canParse" => (
                "check parseability independently of resource access",
                "false on failure",
            ),
            "URL.searchParams" => (
                "same live object; changes update search and href",
                "read-only reference",
            ),
            "URLSearchParams" => (
                "parse form-urlencoded string, strip one initial question mark",
                "sequence and record initializers not exposed",
            ),
            "URLSearchParams.sort" => (
                "stable sort by UTF-16 code units and update query",
                "infallible",
            ),
            "URLSearchParams.get" => ("first value by name", "None if absent"),
            "URLSearchParams.getAll" => ("values in insertion order", "empty if absent"),
            "URLSearchParams.has" | "URLSearchParams.delete" => (
                "match name and optional exact value; delete updates query",
                "absent is not an error",
            ),
            "URLSearchParams.set" => (
                "replace first, remove duplicates or append; update query",
                "infallible",
            ),
            "URLSearchParams.append" => ("append pair and update query", "infallible"),
            "URLSearchParams.size" => ("count pairs including duplicates", "read only"),
            _ => (
                "WHATWG URL component or serialization; setters follow component state machine",
                "no resource lookup or authorization",
            ),
        };
        return Some(
            json!({"effect":effect,"failure":failure,"host":"Rust value","lifetime":"shared object"}),
        );
    }
    let (effect, errors) = match key {
        "Document.fonts" => (
            "live document-local application font set",
            "no readiness or loading events",
        ),
        "FontFace" => (
            "take ownership of binary face zero, defer decoding to add",
            "InvalidFont or ResourceLimit; no URLs or descriptors",
        ),
        "FontFace.family" => ("borrow the supplied family name", "no setter"),
        "FontFaceSet.add" => (
            "decode and register once per membership, identity-idempotent, layout at next presentation",
            "InvalidFont, FontFamilyConflict, ResourceLimit or transport failure",
        ),
        "FontFaceSet.has" => ("test face identity in this document", "transport failure"),
        "FontFaceSet.delete" => (
            "remove this identity, layout at next presentation",
            "false if absent or error on transport failure",
        ),
        "app.isReady" => (
            "first presentation reached, native run alive",
            "false before readiness or after termination",
        ),
        "app.whenReady" => (
            "once at first presentation or inline when ready, nonblocking Rust callback",
            "capacity or terminated run",
        ),
        "app.on" | "app.once" | "BrowserWindow.on" | "BrowserWindow.once" => (
            "register in order; once removed before synchronous dispatch; no replay; returns ListenerId; max 128 listeners per emitter",
            "Destroyed, Capacity or Unsupported; callbacks must not block, panic vetoes cancellable events",
        ),
        "app.off" | "BrowserWindow.off" => (
            "remove by event and ListenerId, current emission keeps its snapshot",
            "false for unknown token, Destroyed after retirement",
        ),
        "Event.preventDefault" | "Event.defaultPrevented" => (
            "borrowed LifecycleEvent; synchronous cancellation for BeforeQuit and Close only",
            "no cancellation after last window; WillQuit observational",
        ),
        "app.quit" => (
            "synchronous BeforeQuit veto then cancellable closes in reverse creation order; WillQuit and Quit after last close",
            "busy, unsupported or rejected. Cancellation stops remaining requests",
        ),
        "BrowserWindow.getAllWindows" => (
            "App registry, includes reserved windows before Ready",
            "empty after run ends",
        ),
        "BrowserWindow.fromId" => (
            "App registry lookup including reservations, opaque WindowId only",
            "None for stale or foreign IDs",
        ),
        "BrowserWindow.id" => (
            "opaque WindowId scoped to this run, stable across observations",
            "not an OS handle or numeric ID",
        ),
        "BrowserWindow.constructor" => (
            "reserve an independent window and select its compiled view at initialization, Ready confirms presentation",
            "invalid options, stale opener, capacity, transport rejection or later OpenFailed",
        ),
        "BrowserWindow.show" => (
            "request visibility then focus",
            "focus may fail after visibility is queued",
        ),
        "BrowserWindow.maximize" => (
            "request visibility then maximize without explicit focus",
            "maximize may fail after visibility is queued",
        ),
        "BrowserWindow.restore" => (
            "clear minimization, keep maximization",
            "not ready, destroyed or rejected",
        ),
        "BrowserWindow.hide"
        | "BrowserWindow.focus"
        | "BrowserWindow.minimize"
        | "BrowserWindow.unmaximize"
        | "BrowserWindow.setResizable" => (
            "submit native window request, observe actual changes via window events",
            "not ready, destroyed or rejected",
        ),
        "BrowserWindow.isVisible"
        | "BrowserWindow.isFocused"
        | "BrowserWindow.isMinimized"
        | "BrowserWindow.isMaximized"
        | "BrowserWindow.isFullScreen" => (
            "read latest observed flag, request query_snapshot for asynchronous refresh",
            "Unavailable for missing observation, Destroyed for retired handle",
        ),
        "BrowserWindow.getParentWindow" => (
            "registered owner or None, independent opener excluded",
            "Destroyed for retired handle",
        ),
        "BrowserWindow.getChildWindows" => (
            "direct owned registrations in creation order, including reservations",
            "Destroyed for retired handle",
        ),
        "screen.getAllDisplays" | "screen.getPrimaryDisplay" => (
            "read observed layout in desktop DIP from BrowserWindow::screen()",
            "Unavailable without a usable layout or requested primary",
        ),
        "screen.getDisplayNearestPoint" | "screen.getDisplayMatching" => (
            "desktop DIP, largest intersection then shortest distance, primary wins ties",
            "invalid empty rectangle, missing layout or destroyed window",
        ),
        "screen.getCursorScreenPoint" => (
            "Windows pointer at last observation in desktop DIP, refresh via query_snapshot",
            "Unsupported without global cursor capability, Unavailable for missing sample",
        ),
        "Display.workArea" => (
            "observed work area in desktop DIP",
            "Unsupported without work area capability, Unavailable for missing sample",
        ),
        "Display.bounds" | "Display.scaleFactor" | "Display.id" => (
            "immutable observed display, DIP, scale factor, event-loop-local ID",
            "infallible on a captured display",
        ),
        "BrowserWindow.getBounds" | "BrowserWindow.getPosition" | "BrowserWindow.getSize" => (
            "last observed outer frame in desktop DIP",
            "Unavailable for missing geometry",
        ),
        "BrowserWindow.getContentBounds" => (
            "last observed client rectangle in desktop DIP",
            "Unavailable for missing geometry",
        ),
        "BrowserWindow.setBounds" | "BrowserWindow.setSize" | "BrowserWindow.setPosition" => (
            "Windows outer frame request in DIP, full fields only, no animation",
            "Unsupported elsewhere, invalid dimensions, unavailable observation or rejected command",
        ),
        "Menu.buildFromTemplate" => (
            "immutable flat menu, literal labels, unique positive action IDs, disabled empty ID zero separates groups",
            "1..128 items, no leading/trailing or consecutive separators",
        ),
        "Menu.popup" => (
            "Windows modeless popup at pointer, WindowEvent::MenuClosed returns optional selection",
            "Busy, Capacity, Unsupported or MenuFailed",
        ),
        "Tray.constructor" => (
            "Windows, one icon per owner, 32 by 32 straight RGBA8, wait for TrayReady or TrayFailed",
            "Busy, Capacity, Unsupported, invalid byte length or rejected command",
        ),
        "Tray.setContextMenu" => (
            "Windows right click opens immutable menu, None clears",
            "Unsupported without popup capability when attaching, Destroyed, rejected command or TrayFailed",
        ),
        "Tray.setToolTip" => (
            "Windows notification area hover text",
            "127 UTF-16 units, no NUL, destroyed or rejected",
        ),
        "Tray.destroy" => (
            "idempotent retirement, implicit on Rust drop or window close",
            "submission may be rejected",
        ),
        "Tray.isDestroyed" => (
            "check retirement or owner loss",
            "false includes pending installation",
        ),
        "nativeTheme.shouldUseDarkColors" => (
            "read latest window dark preference, NativeThemeUpdated follows observed changes",
            "Unavailable until reported or Destroyed",
        ),
        "BrowserWindow.close" => ("request cancellable close", "busy, unsupported or rejected"),
        "BrowserWindow.destroy" => (
            "request force close bypassing cancellation",
            "not ready, destroyed or rejected",
        ),
        "BrowserWindow.isDestroyed" => {
            ("check lease retirement", "false includes reserved windows")
        }
        "BrowserWindow.getContentSize" => (
            "last client snapshot divided by scale, DIP",
            "unavailable until observed",
        ),
        "BrowserWindow.setContentSize" => (
            "request logical client size, DIP",
            "invalid dimensions or dispatch failure",
        ),
        "BrowserWindow.getTitle" | "BrowserWindow.isResizable" | "BrowserWindow.isAlwaysOnTop" => (
            "last native observation; query_snapshot requests a refresh, queued changes are not observations",
            "Unsupported driver, Unavailable observation, Destroyed",
        ),
        "BrowserWindow.center" => (
            "center outer frame in current display work area, physical pixels rounded down",
            "Unsupported, Unavailable, NotReady, Destroyed or Rejected",
        ),
        "BrowserWindow.setMinimumSize" | "BrowserWindow.setMaximumSize" => (
            "outer DIP pair, [0,0] clears this bound; preserve opposite bound, native client minimum one pixel",
            "InvalidArgument on mixed zero or crossed bounds, Unsupported, NotReady, Destroyed or Rejected",
        ),
        "BrowserWindow.setIcon" => (
            "submit one owned 32x32 straight RGBA8 window icon, no path lookup",
            "InvalidArgument, Unsupported, NotReady, Destroyed or Rejected",
        ),
        "BrowserWindow.setAlwaysOnTop" | "BrowserWindow.setSkipTaskbar" => (
            "submit boolean request only, no level or relative offset",
            "Unsupported, NotReady, Destroyed or Rejected",
        ),
        "BrowserWindow.setTitle" => (
            "submit a title for the current window",
            "WindowError on invalid title, missing target or rejected dispatch",
        ),
        "BrowserWindow.setFullScreen" => (
            "request full screen for the current window",
            "WindowError on rejection, success does not confirm OS state",
        ),
        "Document.getElementById" => (
            "first mounted match in document order",
            "None on no match or unavailable host",
        ),
        "Document.querySelector" | "Element.querySelector" | "Element.closest" => (
            "first match within the receiver's search scope",
            "UnsupportedSelector or no match; unavailable host may yield None",
        ),
        "Element.querySelectorAll" | "Document.querySelectorAll" => (
            "static matches in tree order",
            "UnsupportedSelector or empty list on no match",
        ),
        "Element.classList"
        | "DOMTokenList.value"
        | "DOMTokenList.contains"
        | "DOMTokenList.item" => (
            "live ordered unique tokens, zero-based item",
            "empty or absent on disconnection",
        ),
        "DOMTokenList.add" | "DOMTokenList.remove" | "DOMTokenList.toggle" => (
            "one token, one independent local :class binding after literals, template change reclaims ownership",
            "SyntaxError, InvalidCharacterError, NotSupportedError outside compiled mask, transport errors",
        ),
        "Element.style"
        | "CSSStyleDeclaration.getPropertyValue"
        | "CSSStyleDeclaration.getPropertyPriority"
        | "CSSStyleDeclaration.setProperty"
        | "CSSStyleDeclaration.removeProperty" => (
            "live imperative opacity only, canonical number, empty removes before priority, normal yields to important, removal returns prior value",
            "NotSupportedError for other properties or template binding, invalid syntax or priority ignored, transport errors",
        ),
        "Element.matches" => (
            "test mounted instance",
            "UnsupportedSelector; unavailable instance can return false",
        ),
        "Element.scrollTo" | "Element.scrollBy" => (
            "absolute or relative CSS pixels; omitted axes unchanged; reduced motion suppresses smooth animation",
            "false on rejection; true does not imply animation completion",
        ),
        "Element.scrollIntoView" => (
            "scroll ancestors; reduced motion suppresses smooth animation",
            "false without a scroll ancestor or on rejection; true does not imply animation completion",
        ),
        "Element.setSelectionRange" => (
            "UTF-16 code units; clamp to length; collapse start to end if reversed",
            "false on password, invalid boundary or unavailable editor",
        ),
        "Element.getBoundingClientRect" => (
            "read pre-transform viewport snapshot without forcing layout",
            "None if unavailable",
        ),
        _ => return None,
    };
    Some(
        json!({"effect":effect,"failure":errors,"host":if key=="Menu.buildFromTemplate" || INDEX[key][0]=="url"{"pure data"}else{"mounted desktop"},"lifetime":if matches!(key,"BrowserWindow.fromId"|"BrowserWindow.getAllWindows"){"application run"}else if key.starts_with("Menu."){"immutable menu value"}else if key.starts_with("Tray.")||key.starts_with("nativeTheme."){"owner window"}else if key.starts_with("Display."){"immutable observation"}else if key.starts_with("BrowserWindow.") || key.starts_with("screen."){"window lease"}else if key.starts_with("app."){"application run"}else{"current document instance"}}),
    )
}

fn describe_parameter(p: &mut Value, key: &str) {
    let ty = p["type"].as_str().unwrap_or_default().to_owned();
    match ty.as_str() {
        "&str" if key.starts_with("CSSStyleDeclaration.") => {
            p["syntax"]=match p["name"].as_str(){Some("property")=>"opacity",Some("priority")=>"empty or important",_=>"empty or unit opacity number or percentage"}.into();
        }
        "&str" if key.starts_with("DOMTokenList.") && key!="DOMTokenList.contains" => p["syntax"]="class token".into(),
        "usize" if key=="DOMTokenList.item"=>{p["min"]=0.into();p["max"]=u32::MAX.into();}

        "ScrollOptions" | "ScrollIntoViewOptions" => {
            let prefix = format!("{ty}::");
            let mut fields = serde_json::Map::new();
            for (k, v) in RUST.as_object().unwrap() {
                if let Some(name) = k.strip_prefix(&prefix)
                    && v.get("field").is_some()
                {
                    let mut field = json!({"type":v["field"],"name":name,"default":v["default"]});
                    describe_parameter(&mut field, key);
                    fields.insert(name.to_owned(), field);
                }
            }
            p["fields"] = fields.into();
            p["additionalProperties"] = false.into();
        }
        "ListenerId"=>p["placeholder"]=json!({"rustType":"ListenerId"}),
        t if t.starts_with("impl Fn (") && t.contains("LifecycleEvent")=>p["placeholder"]=json!({"rustType":"LifecycleCallback"}),
        "AppLifecycle" | "WindowLifecycle" | "ScrollBehavior" | "ScrollAlignment" | "SelectionDirection" => {
            p["allowed"] = RUST[&ty]["variants"].clone();
        }
        "String" if key == "FontFace" => {
            p["syntax"] =
                "ruvue_web::valid_font_family (one ASCII identifier, 1-64 bytes, no generic, CSS-wide, Arial or Consolas)".into()
        }
        "Vec<MenuItem>"=>{
            p["minItems"]=1.into();p["maxItems"]=128.into();
            p["items"]=json!({"required":["id","label","enabled"],"additionalProperties":false,
                "id":{"type":"u32","max":i32::MAX,"uniqueExceptZero":true},"label":{"type":"String","maxBytes":256,"controls":false},"enabled":{"type":"bool"}});
        }
        "Vec<u8>" if matches!(key,"Tray.constructor"|"BrowserWindow.setIcon")=>{p["exactBytes"]=4096.into();p["format"]="32x32 RGBA8".into();p["validationExample"]=json!({"byteLength":4096});}
        "Option<&Menu>"=>{p["nullable"]=true.into();p["placeholder"]=json!({"rustType":"Menu"});}
        "String" if key=="Tray.setToolTip"=>{p["maxUtf16"]=127.into();p["nul"]=false.into();}
        "Vec<u8>" if key == "FontFace" => {
            p["maxBytes"] = RUST["FontFace::MAX_BYTES"].clone();
            p["validationExample"] = json!({"byteLength":1});
        }
        "&FontFace" => {
            p["placeholder"] = json!({"rustType":"FontFace"});
            p["validationExample"] = p["placeholder"].clone();
        }
        "Point" | "Rectangle" => {
            let mut fields = serde_json::Map::new();
            for name in ["x","y","width","height"] {
                if let Some(field)=RUST.get(format!("{ty}::{name}")){
                    let mut member=json!({"type":field["field"],"name":name,"required":true,"unit":"DIP"});
                    describe_parameter(&mut member,key);
                    fields.insert(name.into(),member);
                }
            }
            p["fields"]=fields.into();
            p["additionalProperties"]=false.into();
        }
        "i32" => {p["min"]=i32::MIN.into();p["max"]=i32::MAX.into();p["unit"]="DIP".into();}
        "u32" if key=="screen.getDisplayMatching"=>{p["min"]=1.into();p["max"]=u32::MAX.into();p["unit"]="DIP".into();}
        "u32" if matches!(key,"BrowserWindow.setMinimumSize"|"BrowserWindow.setMaximumSize")=>{p["min"]=0.into();p["max"]=16384.into();p["unit"]="DIP".into();p["zeroOnlyAsPair"]=true.into();}
        "u32" if matches!(key,"BrowserWindow.setContentSize"|"BrowserWindow.setSize"|"BrowserWindow.setBounds")=>{p["min"]=1.into();p["max"]=16384.into();p["unit"]="DIP".into();}
        "impl FnOnce () + Send + 'static" => p["placeholder"]=json!({"rustType":"ReadyCallback"}),
        "WindowId"=>p["placeholder"]=json!({"rustType":"WindowId"}),
        "&BrowserWindow"=>p["placeholder"]=json!({"rustType":"BrowserWindow"}),
        "BrowserWindowOptions"=>{
            let mut fields=serde_json::Map::new();
            for (name,field) in RUST.as_object().unwrap() {
                if let Some(name)=name.strip_prefix("BrowserWindowOptions::") {
                    fields.insert(name.to_string(),json!({"name":name,"type":field["field"],"required":false,"default":field["default"]}));
                }
            }
            for name in ["width","height"] {
                fields[name]["min"]=1.into();
                fields[name]["max"]=16384.into();
                fields[name]["unit"]="client DIP".into();
            }
            fields["title"]["maxBytes"]=RUST["BrowserWindow::MAX_TITLE_BYTES"].clone();
            fields["title"]["nul"]=false.into();
            fields["data"]["maxBytes"]=65536.into();
            fields["show"]["falseRequires"]="hidden_frame".into();
            fields["show"]["falseExcludes"]="modal".into();
            fields["modal"]["whenTrueRequires"]="parent".into();
            fields["parent"]["nullable"]=true.into();
            fields["parent"]["placeholder"]=json!({"rustType":"WindowId","of":"opener"});
            p["additionalProperties"]=false.into();
            p["fields"]=fields.into();
        }
        "String" if key == "BrowserWindow.setTitle" => {
            p["maxBytes"] = RUST["BrowserWindow::MAX_TITLE_BYTES"].clone();
            p["nul"] = false.into();
        }
        "&str"
            if matches!(
                key,
                "Document.querySelector"
                    | "Document.querySelectorAll"
                    | "Element.matches"
                    | "Element.closest"
                    | "Element.querySelector"
                    | "Element.querySelectorAll"
            ) =>
        {
            p["syntax"] = "ruvue_web::Selector::parse".into()
        }
        "usize" if key == "Element.setSelectionRange" => {
            p["min"] = 0.into();
            p["max"] = u32::MAX.into();
            p["unit"] = "UTF-16 code unit".into();
        }
        "Option<f64>" if matches!(key, "Element.scrollTo" | "Element.scrollBy") => {
            p["finite"] = true.into();
            p["unit"] = "css-pixel".into();
        }
        _ => (),
    }
}

fn native(key: &str, record: &Value) -> Value {
    let mut variants = Vec::new();
    for source in ["rust", "rustOverload", "rustSetter"] {
        if let Some(binding) = record[source].as_str() {
            let mut sig = RUST
                .get(binding)
                .cloned()
                .unwrap_or_else(|| json!({"unresolved":true}));
            sig["binding"] = binding.into();
            sig["role"] = source.into();
            if let Some(params) = sig["parameters"].as_array_mut() {
                for p in params {
                    p["required"] = true.into();
                    describe_parameter(p, key);
                }
            }
            variants.push(sig);
        }
    }
    let behavior = semantics(key);
    let reviewed = behavior.is_some()
        && (variants.len() == 1 || (INDEX[key][0] == "url" && variants.len() == 2))
        && variants.iter().all(|v| v["parameters"].is_array())
        && INDEX[key][2] == "partial"
        && record["level"] == "partial";
    json!({"overloads":variants,"behavior":behavior,"reviewed":reviewed,
           "timing":record["timing"],"constraints":record.get("limitations"),
           "scope":record.get("scope"),"unknownParameters":"deny"})
}

fn validate(p: &Value, v: &Value, path: &str) -> std::result::Result<(), String> {
    let ty = p["type"].as_str().unwrap_or_default();
    if let Some(fields) = p["fields"].as_object() {
        let input = v
            .as_object()
            .ok_or_else(|| format!("{path}: expected {ty} object"))?;
        for (name, field) in fields {
            if field["required"] == true && !input.contains_key(name) {
                return Err(format!("{path}.{name}: missing field"));
            }
        }
        for (k, x) in input {
            let sub = fields
                .get(k)
                .ok_or_else(|| format!("{path}.{k}: unknown field"))?;
            if *x == true
                && let Some(required) = sub["whenTrueRequires"].as_str()
                && input.get(required).is_none_or(Value::is_null)
            {
                return Err(format!("{path}.{k}: requires {required}"));
            }
            validate(sub, x, &format!("{path}.{k}"))?;
        }
        return Ok(());
    }
    let valid = match ty {
        "Option<&str>" => v.is_null() || v.is_string(),
        "String" if p.get("syntax").is_some() => {
            v.as_str().is_some_and(ruvue_web::valid_font_family)
        }
        "Vec<MenuItem>" => v.as_array().is_some_and(|items| {
            let mut seen = std::collections::BTreeSet::new();
            let mut separator = true;
            items.len() <= p["maxItems"].as_u64().unwrap_or_default() as usize
                && items.iter().all(|item| {
                    let (Some(obj), Some(id), Some(label), Some(enabled)) = (
                        item.as_object(),
                        item["id"].as_u64(),
                        item["label"].as_str(),
                        item["enabled"].as_bool(),
                    ) else {
                        return false;
                    };
                    if obj.len() != 3 {
                        return false;
                    }
                    if id == 0 {
                        let allowed = !separator && label.is_empty() && !enabled;
                        separator = true;
                        allowed
                    } else {
                        separator = false;
                        id <= p["items"]["id"]["max"].as_u64().unwrap_or_default()
                            && seen.insert(id)
                            && !label.trim().is_empty()
                            && label.len()
                                <= p["items"]["label"]["maxBytes"].as_u64().unwrap_or_default()
                                    as usize
                            && !label.chars().any(char::is_control)
                    }
                })
                && !separator
        }),
        "String" if p["maxUtf16"].is_number() => v.as_str().is_some_and(|s| {
            s.encode_utf16().count() as u64 <= p["maxUtf16"].as_u64().unwrap_or(0)
                && !s.contains(char::from(0))
        }),
        "Vec<u8>" if p["exactBytes"].is_number() => *v == json!({"byteLength":p["exactBytes"]}),
        "Vec<u8>" => {
            v.as_object().is_some_and(|o| o.len() == 1)
                && v["byteLength"]
                    .as_u64()
                    .is_some_and(|n| n > 0 && n <= p["maxBytes"].as_u64().unwrap_or(0))
        }
        "i32" => v.as_i64().is_some_and(|n| i32::try_from(n).is_ok()),
        "u32" if p.get("min").is_some() => v.as_u64().is_some_and(|n| {
            p["min"].as_u64().is_some_and(|min| n >= min)
                && p["max"].as_u64().is_some_and(|max| n <= max)
        }),
        _ if p["placeholder"].is_object() => {
            *v == p["placeholder"] || (p["nullable"] == true && v.is_null())
        }
        "String" => v.as_str().is_some_and(|s| {
            p["maxBytes"].as_u64().is_some_and(|m| s.len() as u64 <= m)
                && (p["nul"] != false || !s.contains('\0'))
        }),
        "bool" => v.is_boolean(),
        "&str" => v.as_str().is_some_and(|s| match p["syntax"].as_str() {
            None => true,
            Some("opacity") => s.eq_ignore_ascii_case("opacity"),
            Some("empty or important") => s.is_empty() || s.eq_ignore_ascii_case("important"),
            Some("class token") => !s.is_empty() && !s.bytes().any(|b| b.is_ascii_whitespace()),
            Some("empty or unit opacity number or percentage") => {
                s.is_empty()
                    || ruvue_compiler::properties::inline_property("opacity")
                        .unwrap()
                        .scalar(s)
                        .is_some()
            }
            _ => ruvue_web::Selector::parse(s).is_ok(),
        }),
        "usize" => v.as_u64().is_some_and(|n| {
            p["min"].as_u64().is_some_and(|min| n >= min)
                && p["max"].as_u64().is_some_and(|max| n <= max)
        }),
        "Option<bool>" => v.is_null() || v.is_boolean(),
        "Option<f64>" => v.is_null() || v.as_f64().is_some_and(f64::is_finite),
        _ => v.is_string() && p["allowed"].as_array().is_some_and(|a| a.contains(v)),
    };
    if !valid {
        return Err(format!("{path}: invalid value for {ty}"));
    }
    Ok(())
}

// Reject repeated keys instead of silently retaining the last JSON field.
struct Strict(Value);
impl<'de> serde::Deserialize<'de> for Strict {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Reader;
        impl<'de> serde::de::Visitor<'de> for Reader {
            type Value = Strict;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON argument")
            }
            fn visit_str<E>(self, v: &str) -> std::result::Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_unit<E>(self) -> std::result::Result<Strict, E> {
                Ok(Strict(Value::Null))
            }
            fn visit_bool<E>(self, v: bool) -> std::result::Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> std::result::Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> std::result::Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> std::result::Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Strict, A::Error> {
                let mut out = Vec::new();
                while let Some(Strict(v)) = seq.next_element::<Strict>()? {
                    out.push(v);
                }
                Ok(Strict(Value::Array(out)))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Strict, A::Error> {
                let mut out = serde_json::Map::new();
                while let Some((k, Strict(v))) = map.next_entry::<String, Strict>()? {
                    if out.insert(k, v).is_some() {
                        return Err(serde::de::Error::custom("duplicate field"));
                    }
                }
                Ok(Strict(out.into()))
            }
        }
        d.deserialize_any(Reader)
    }
}

fn check(signature: &Value, values: &[Strict], platform: &str) -> std::result::Result<(), String> {
    let params = signature["parameters"]
        .as_array()
        .ok_or("missing signature")?;
    if params.len() != values.len() {
        return Err(format!("expected {} positional arguments", params.len()));
    }
    if params.first().is_some_and(|p| p["zeroOnlyAsPair"] == true)
        && values.iter().filter(|v| v.0 == 0).count() == 1
    {
        return Err("width and height must both be zero to clear a bound".into());
    }
    for (p, v) in params.iter().zip(values) {
        if signature["binding"] == "CssStyleDeclaration::set_property"
            && p["name"] == "priority"
            && values[1].0 == ""
            && v.0.is_string()
        {
            continue;
        }
        validate(p, &v.0, p["name"].as_str().unwrap())?;
        if p["type"] == "BrowserWindowOptions"
            && v.0["show"] == false
            && (p["fields"]["show"]["falseExcludes"]
                .as_str()
                .is_none_or(|field| v.0[field] == true)
                || p["fields"]["show"]["falseRequires"]
                    .as_str()
                    .is_none_or(|feature| PLATFORMS[platform][feature] != true))
        {
            return Err("Unsupported".into());
        }
    }
    Ok(())
}

static PLATFORMS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("lite-platforms.json")).unwrap());

fn requires(key: &str) -> &'static [&'static str] {
    match key {
        "BrowserWindow.getTitle" | "BrowserWindow.isResizable" => &["properties"],
        "BrowserWindow.center" => &["frame", "work_area"],
        "BrowserWindow.setMinimumSize" | "BrowserWindow.setMaximumSize" => &["frame"],
        "BrowserWindow.setAlwaysOnTop" | "BrowserWindow.isAlwaysOnTop" => &["topmost"],
        "BrowserWindow.setSkipTaskbar" => &["taskbar"],
        "BrowserWindow.setIcon" => &["icon"],
        "Menu.popup" => &["popup"],
        "Tray.setContextMenu" => &["tray", "popup"],
        k if k.starts_with("Tray.") => &["tray"],
        "BrowserWindow.setBounds" | "BrowserWindow.setSize" | "BrowserWindow.setPosition" => {
            &["frame"]
        }
        "screen.getCursorScreenPoint" => &["cursor"],
        "Display.workArea" => &["work_area"],
        _ => &[],
    }
}

fn audit_key(path: &str) -> Option<&'static str> {
    Some(match path {
        "CanvasRenderingContext2D::clip_with_rule" => "CanvasRenderingContext2D.clip",
        "CanvasRenderingContext2D::fill_with_rule" => "CanvasRenderingContext2D.fill",
        "Element::animate_with_options" => "Element.animate",
        "Element::client_width" => "Element.clientWidth",
        "Element::client_height" => "Element.clientHeight",
        "Element::observe_intersection" => "IntersectionObserver",
        "Element::set_scroll_left" => "Element.scrollLeft",
        "Element::set_scroll_top" => "Element.scrollTop",
        "Element::set_value" => "Element.value",
        "Window::mark_with_detail" => "Performance.mark",
        "AppLifecycle::Ready" => "app.event.ready",
        "AppLifecycle::BeforeQuit" => "app.event.before-quit",
        "AppLifecycle::WillQuit" => "app.event.will-quit",
        "AppLifecycle::Quit" => "app.event.quit",
        "WindowLifecycle::ReadyToShow" => "BrowserWindow.event.ready-to-show",
        "WindowLifecycle::Close" => "BrowserWindow.event.close",
        "WindowLifecycle::Closed" => "BrowserWindow.event.closed",
        "AppLifecycle::WindowAllClosed" | "AppEvent::WindowAllClosed" => {
            "app.event.window-all-closed"
        }
        "WindowEvent::NativeThemeUpdated" => "nativeTheme.event.updated",
        "WindowEvent::DisplayAdded" => "screen.event.display-added",
        "WindowEvent::DisplayRemoved" => "screen.event.display-removed",
        "WindowEvent::DisplayMetricsChanged" => "screen.event.display-metrics-changed",
        "AppEvent::Closed" => "BrowserWindow.event.closed",
        _ => return None,
    })
}

fn rust_key(raw: &str) -> String {
    raw.replace("tasks.host().document().", "Document::")
        .replace("tasks.host().", "Host::")
        .trim_end_matches("()")
        .replace('.', "::")
}

fn audit(api: &Value, platform: &str) -> Result<Value> {
    let mut members = serde_json::Map::new();
    let mut rust = serde_json::Map::new();
    for (path, sig) in RUST.as_object().unwrap() {
        let Some((owner, _)) = path.split_once("::") else {
            continue;
        };
        if sig["hidden"] == true {
            continue;
        }
        if let Some(profile) = RUST["@facades"][owner].as_str() {
            rust.insert(
                path.clone(),
                json!({"profile":profile,"signature":sig,"audit":{},"standard":[],"decision":"deny"}),
            );
        }
    }
    for name in policy()["allowedMembers"].as_array().unwrap() {
        let name = name.as_str().unwrap();
        let mut row = member(Some(name), None, api, platform)?;
        row.as_object_mut().unwrap().remove("liteContract");
        if row["nativeBinding"]["reviewed"] != true || row["ok"] != true {
            return Err(format!("unresolved allowed member {name}").into());
        }
        for overload in row["nativeBinding"]["overloads"].as_array().unwrap() {
            let path = rust_key(overload["binding"].as_str().unwrap());
            let r = rust
                .get_mut(&path)
                .ok_or_else(|| format!("undeclared facade binding {path}"))?;
            if !name.starts_with(&format!("{}.", r["profile"].as_str().unwrap())) {
                return Err(format!("wrong facade for {name}").into());
            }
            r["standard"].as_array_mut().unwrap().push(json!(name));
        }
        members.insert(name.into(), row);
    }
    let contracts = web_api::lookup(None, api)?;
    for (key, entry) in contracts["contracts"].as_object().unwrap() {
        for role in ["rust", "rustOverload", "rustSetter"] {
            let Some(raw) = entry[role].as_str() else {
                continue;
            };
            let path = rust_key(raw);
            if let Some(r) = rust.get_mut(&path) {
                r["audit"]
                    .as_object_mut()
                    .expect("audit map")
                    .insert(key.clone(), INDEX[key].clone());
            }
        }
    }
    for (path, record) in &mut rust {
        if let Some(key) = audit_key(path) {
            record["audit"][key] = INDEX
                .get(key)
                .ok_or_else(|| format!("unregistered standard owner {key}"))?
                .clone();
        }
        record["classification"] = json!(if !record["standard"].as_array().unwrap().is_empty() {
            "released-subset"
        } else if !record["audit"].as_object().unwrap().is_empty() {
            "audit-only"
        } else if record["signature"]["parameters"].is_array() {
            "native-only"
        } else {
            "rust-data"
        });
    }
    Ok(
        json!({"decision":"deny","reason":"discovery only","target":platform,"driverCapabilities":*PLATFORMS,"types":RUST["@facades"],"members":members,"rust":rust,"liteContract":policy()}),
    )
}

pub(super) fn query(
    name: Option<&str>,
    args: Option<&str>,
    target: Option<&str>,
    capabilities: &Value,
) -> Result<Value> {
    let api = &capabilities["nativeHost"]["document"];
    let platform = target.unwrap_or(std::env::consts::OS);
    if target.is_some() && PLATFORMS.get(platform).is_none() {
        return Err("unknown desktop platform".into());
    }
    if let Some(event) = name.and_then(|n| n.strip_prefix("event.")) {
        let spec = capabilities["eventContract"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == event);
        let Some(spec) = spec.filter(|_| args.is_none()) else {
            return Ok(json!({"ok":false,"query":name,"decision":"deny",
                "reason":"unknown event or arguments supplied to discovery"}));
        };
        return Ok(
            json!({"ok":true,"query":name,"decision":"deny","reason":"discovery only",
            "dispatch":spec,"standard":WEBREF["events"][event],"indexHash":WEBREF["indexHash"]}),
        );
    }
    if name == Some("lite") || name.is_some_and(|n| n.starts_with("rust.")) {
        if args.is_some() {
            return Err("discovery does not accept arguments".into());
        }
        let mut catalog = audit(api, platform)?;
        if let Some(key) = name.and_then(|n| n.strip_prefix("rust.")) {
            if key.contains(':') {
                return Err("expected rust.TYPE.MEMBER".into());
            }
            let mut result = catalog["rust"]
                .get(key.replace('.', "::"))
                .cloned()
                .ok_or("unknown public Rust member")?;
            result["query"] = json!(name);
            result["reason"] = "discovery only; validate a profile-qualified call".into();
            return Ok(result);
        }
        catalog["indexHash"] = WEBREF["indexHash"].clone();
        let mut events = serde_json::Map::new();
        for spec in capabilities["eventContract"]["events"].as_array().unwrap() {
            let event = spec["name"].as_str().unwrap();
            events.insert(
                event.into(),
                json!({"dispatch":spec,"standard":WEBREF["events"][event]}),
            );
        }
        catalog["events"] = events.into();
        return Ok(catalog);
    }
    member(name, args, api, platform)
}

fn member(name: Option<&str>, args: Option<&str>, api: &Value, platform: &str) -> Result<Value> {
    let Some((profile, path)) = name
        .and_then(|s| s.split_once('.'))
        .filter(|(p, _)| matches!(*p, "web" | "electron" | "native"))
    else {
        if args.is_some() {
            return Err("--arguments requires a profile-qualified member".into());
        }
        if name == Some("native") {
            let all = web_api::lookup(None, api)?;
            let mut catalog = serde_json::Map::new();
            for (key, entry) in all["contracts"].as_object().unwrap() {
                let mut item = native(key, entry);
                item["module"] = INDEX[key][0].clone();
                item["declaredBy"] = INDEX[key][1].clone();
                item["auditStatus"] = INDEX[key][2].clone();
                catalog.insert(key.clone(), item);
            }
            return Ok(
                json!({"liteContract":policy(),"members":catalog,"decision":"deny","reason":"discovery only"}),
            );
        }
        let mut output = web_api::lookup(name, api)?;
        if name.is_none() {
            output["liteContract"] = policy().clone();
        }
        return Ok(output);
    };
    let mut out = json!({"liteContract":policy(),"query":name,"profile":profile,"decision":"deny","ok":false});
    let mut reject = "unknown member or profile mismatch";
    let key = INDEX
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| {
            path == *k
                || path
                    .strip_prefix(*k)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
        .max_by_key(|k| k.len());
    if let Some(key) = key {
        let meta = &INDEX[key];
        let module = meta[0].as_str().unwrap();
        let desktop = module.starts_with("electron/");
        if desktop != (profile == "electron") || (profile == "web" && module == "native") {
            out["reason"] = reject.into();
            return Ok(out);
        }
        let needs = requires(key);
        let published = released(if profile == "native" { "web" } else { profile }, key);
        let supported = |os: &str| {
            published
                && PLATFORMS
                    .get(os)
                    .is_some_and(|caps| needs.iter().all(|k| caps[*k] == true))
        };
        let matrix = PLATFORMS
            .as_object()
            .unwrap()
            .keys()
            .map(|os| (os.clone(), json!(supported(os))))
            .collect::<serde_json::Map<_, _>>();
        out["platform"] = json!({"target":platform,"requires":needs,"driverAvailable":supported(platform),"matrix":matrix,"scope":"static driver prerequisites only; no guarantee of runtime availability or verification"});
        out["module"] = meta[0].clone();
        out["declaredBy"] = meta[1].clone();
        if let Some(standard) = WEBREF["web"].get(key) {
            out["standard"] = standard.clone();
            if standard["status"] == "receiver-specific" {
                out["standardReceivers"] = standard["declarations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|d| d["owner"].clone())
                    .collect::<Vec<_>>()
                    .into();
            }
        }
        out["auditStatus"] = meta[2].clone();
        out["member"] = key.as_str().into();
        if let Some((owner, _)) = path.split_once(".event.")
            && desktop
            && path == key
        {
            out["delivery"] = match owner {
                "app" | "BrowserWindow" => {
                    json!({"owner":owner,"model":"synchronous typed lifecycle callback","cancelable":matches!(key.as_str(),"app.event.before-quit"|"BrowserWindow.event.close"),"registration":format!("electron.{owner}.on")})
                }
                _ => json!({"owner":owner,"model":"observation queue, not a synchronous callback"}),
            };
        }
        reject = "unreleased or excluded member";
        let record = if module == "url" && profile == "web" {
            url_record(key)
        } else if desktop {
            match key.as_str() {
                "app.isReady" => Some("App::is_ready"),
                "app.on" => Some("App::on"),
                "app.once" => Some("App::once"),
                "app.off" => Some("App::off"),
                "BrowserWindow.on" => Some("BrowserWindow::on"),
                "BrowserWindow.once" => Some("BrowserWindow::once"),
                "BrowserWindow.off" => Some("BrowserWindow::off"),
                "Event.preventDefault" => Some("LifecycleEvent::prevent_default"),
                "Event.defaultPrevented" => Some("LifecycleEvent::default_prevented"),
                "app.quit" => Some("App::quit"),
                "app.whenReady" => Some("App::when_ready"),
                "BrowserWindow.getAllWindows" => Some("App::get_all_windows"),
                "BrowserWindow.fromId" => Some("App::from_id"),
                "BrowserWindow.id" => Some("BrowserWindow::id"),
                "BrowserWindow.constructor" => Some("BrowserWindow::new"),
                "BrowserWindow.show" => Some("BrowserWindow::show"),
                "BrowserWindow.hide" => Some("BrowserWindow::hide"),
                "BrowserWindow.focus" => Some("BrowserWindow::focus"),
                "BrowserWindow.minimize" => Some("BrowserWindow::minimize"),
                "BrowserWindow.restore" => Some("BrowserWindow::restore"),
                "BrowserWindow.maximize" => Some("BrowserWindow::maximize"),
                "BrowserWindow.unmaximize" => Some("BrowserWindow::unmaximize"),
                "BrowserWindow.setResizable" => Some("BrowserWindow::set_resizable"),
                "BrowserWindow.isVisible" => Some("BrowserWindow::is_visible"),
                "BrowserWindow.isFocused" => Some("BrowserWindow::is_focused"),
                "BrowserWindow.isMinimized" => Some("BrowserWindow::is_minimized"),
                "BrowserWindow.isMaximized" => Some("BrowserWindow::is_maximized"),
                "BrowserWindow.isFullScreen" => Some("BrowserWindow::is_full_screen"),
                "BrowserWindow.getParentWindow" => Some("BrowserWindow::get_parent_window"),
                "BrowserWindow.getChildWindows" => Some("BrowserWindow::get_child_windows"),
                "BrowserWindow.getBounds" => Some("BrowserWindow::get_bounds"),
                "BrowserWindow.getContentBounds" => Some("BrowserWindow::get_content_bounds"),
                "BrowserWindow.setBounds" => Some("BrowserWindow::set_bounds"),
                "BrowserWindow.getSize" => Some("BrowserWindow::get_size"),
                "BrowserWindow.setSize" => Some("BrowserWindow::set_size"),
                "BrowserWindow.getPosition" => Some("BrowserWindow::get_position"),
                "BrowserWindow.setPosition" => Some("BrowserWindow::set_position"),
                "screen.getPrimaryDisplay" => Some("Screen::get_primary_display"),
                "screen.getAllDisplays" => Some("Screen::get_all_displays"),
                "screen.getDisplayNearestPoint" => Some("Screen::get_display_nearest_point"),
                "screen.getDisplayMatching" => Some("Screen::get_display_matching"),
                "screen.getCursorScreenPoint" => Some("Screen::get_cursor_screen_point"),
                "Display.id" => Some("Display::id"),
                "Display.bounds" => Some("Display::bounds"),
                "Display.workArea" => Some("Display::work_area"),
                "Display.scaleFactor" => Some("Display::scale_factor"),
                "Menu.buildFromTemplate" => Some("Menu::build_from_template"),
                "Menu.popup" => Some("Menu::popup"),
                "Tray.constructor" => Some("Tray::new"),
                "Tray.setToolTip" => Some("Tray::set_tool_tip"),
                "Tray.setContextMenu" => Some("Tray::set_context_menu"),
                "Tray.destroy" => Some("Tray::destroy"),
                "Tray.isDestroyed" => Some("Tray::is_destroyed"),
                "nativeTheme.shouldUseDarkColors" => Some("NativeTheme::should_use_dark_colors"),
                "BrowserWindow.close" => Some("BrowserWindow::close"),
                "BrowserWindow.destroy" => Some("BrowserWindow::destroy"),
                "BrowserWindow.isDestroyed" => Some("BrowserWindow::is_destroyed"),
                "BrowserWindow.getContentSize" => Some("BrowserWindow::get_content_size"),
                "BrowserWindow.setContentSize" => Some("BrowserWindow::set_content_size"),
                "BrowserWindow.getTitle" => Some("BrowserWindow::get_title"),
                "BrowserWindow.isResizable" => Some("BrowserWindow::is_resizable"),
                "BrowserWindow.setMinimumSize" => Some("BrowserWindow::set_minimum_size"),
                "BrowserWindow.setMaximumSize" => Some("BrowserWindow::set_maximum_size"),
                "BrowserWindow.center" => Some("BrowserWindow::center"),
                "BrowserWindow.setAlwaysOnTop" => Some("BrowserWindow::set_always_on_top"),
                "BrowserWindow.isAlwaysOnTop" => Some("BrowserWindow::is_always_on_top"),
                "BrowserWindow.setSkipTaskbar" => Some("BrowserWindow::set_skip_taskbar"),
                "BrowserWindow.setIcon" => Some("BrowserWindow::set_icon"),
                "BrowserWindow.setTitle" => Some("BrowserWindow::set_title"),
                "BrowserWindow.setFullScreen" => Some("BrowserWindow::set_full_screen"),
                _ => None,
            }.map(|binding| json!({"rust":binding,"level":"partial","timing":match key.as_str(){
 "BrowserWindow.getTitle"|"BrowserWindow.isResizable"|"BrowserWindow.isAlwaysOnTop"|
 "BrowserWindow.getAllWindows"|"BrowserWindow.fromId"|"BrowserWindow.id"|"BrowserWindow.isVisible"|"BrowserWindow.isFocused"|"BrowserWindow.isMinimized"|"BrowserWindow.isMaximized"|"BrowserWindow.isFullScreen"|"BrowserWindow.getParentWindow"|"BrowserWindow.getChildWindows"|
 "BrowserWindow.getBounds"|"BrowserWindow.getContentBounds"|"BrowserWindow.getSize"|"BrowserWindow.getPosition"|"screen.getPrimaryDisplay"|"screen.getAllDisplays"|"screen.getDisplayNearestPoint"|"screen.getDisplayMatching"|"screen.getCursorScreenPoint"|"Display.id"|"Display.bounds"|"Display.workArea"|"Display.scaleFactor"|
 "BrowserWindow.isDestroyed"|"app.isReady"|"BrowserWindow.getContentSize"=>"synchronous snapshot",
 "Menu.buildFromTemplate"=>"synchronous construction",
 "Tray.isDestroyed"|"nativeTheme.shouldUseDarkColors"=>"synchronous snapshot",
 "app.on"|"app.once"|"app.off"|"BrowserWindow.on"|"BrowserWindow.once"|"BrowserWindow.off"|"Event.preventDefault"|"Event.defaultPrevented"=>"synchronous",
 "app.quit"=>"synchronous BeforeQuit then queued window requests",
 "app.whenReady"=>"first presentation or inline",
 _=>"dispatch only, OS completion not confirmed"
 }}))
        } else {
            match key.as_str(){
                "Document.fonts"=>Some("Document::fonts"),
                "FontFace"=>Some("FontFace::new"),
                "FontFace.family"=>Some("FontFace::family"),
                "FontFaceSet.add"=>Some("FontFaceSet::add"),
                "FontFaceSet.has"=>Some("FontFaceSet::has"),
                "FontFaceSet.delete"=>Some("FontFaceSet::delete"),
                _=>None,
            }.map(|binding| json!({"rust":binding,"level":"partial","timing":"synchronous, no layout flush","limitations":{"maxFaces":RUST["FontFaceSet::CAPACITY"],"oneFacePerFamily":true,"scope":"Scene text and editors only, exact family spelling, no Canvas, no URLs","listeners":"has only in synchronous event dispatch; add/delete return FontMutationDuringDispatch","validation":"typed placeholders only, runtime checks identity and decoding"}})).or_else(||web_api::lookup(Some(key),api).ok())
        };
        if let Some(record) = record {
            let desc = native(key, &record);

            if path != key {
                let parts = &path[key.len() + 1..];
                let mut split = parts.split('.');
                let top = split.next().unwrap();
                let mut candidates = desc["overloads"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|s| {
                        s["parameters"]
                            .as_array()?
                            .iter()
                            .find(|p| p["name"] == top)
                            .map(|param| (s, param))
                    });
                let Some((binding, param)) = candidates.next() else {
                    out["reason"] = "unknown parameter".into();
                    return Ok(out);
                };
                if candidates.next().is_some() {
                    out["reason"] = "ambiguous parameter".into();
                    return Ok(out);
                }
                out["binding"] = binding["binding"].clone();
                out["role"] = binding["role"].clone();
                let mut current = Some(param);
                for field in split {
                    current = current.and_then(|p| {
                        if p["items"].is_object() && field == "items" {
                            p.get("items")
                        } else if p["required"].is_array() {
                            p.get(field).filter(|v| v["type"].is_string())
                        } else {
                            p["fields"].get(field)
                        }
                    });
                }
                let Some(param) = current else {
                    out["reason"] = "unknown parameter".into();
                    return Ok(out);
                };
                out["parameter"] = param.clone();
                if args.is_some() {
                    out["reason"] = "validate arguments on a member, not a field".into();
                    return Ok(out);
                }
            }
            out["nativeBinding"] = desc.clone();
            if published && desc["reviewed"] == true {
                if let Some(args) = args {
                    if !supported(platform) {
                        out["reason"] = "Unsupported".into();
                        return Ok(out);
                    }
                    let values = match serde_json::from_str::<Vec<Strict>>(args) {
                        Ok(values) => values,
                        Err(e) => {
                            out["reason"] = e.to_string().into();
                            return Ok(out);
                        }
                    };
                    let mut candidates =
                        desc["overloads"].as_array().unwrap().iter().filter(|sig| {
                            sig["parameters"]
                                .as_array()
                                .is_some_and(|p| p.len() == values.len())
                        });
                    let Some(selected) = candidates.next() else {
                        out["reason"] = "invalid positional argument count".into();
                        return Ok(out);
                    };
                    if candidates.next().is_some() {
                        out["reason"] = "ambiguous overload".into();
                        return Ok(out);
                    }
                    match check(selected, &values, platform) {
                        Ok(()) => {
                            out["binding"] = selected["binding"].clone();
                            out["decision"] = "allow".into();
                            out["ok"] = true.into();
                            return Ok(out);
                        }
                        Err(e) => {
                            out["reason"] = e.into();
                            return Ok(out);
                        }
                    }
                }
                out["ok"] = true.into();
                reject = "discovery only; validate a complete argument list";
            } else if profile == "native" {
                reject = "no reviewed native call contract";
            }
        }
    }
    out["reason"] = reject.into();
    Ok(out)
}
