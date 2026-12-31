//! Lite discovery is closed by default. Native signature discovery is not authorization.
use super::*;
use std::sync::LazyLock;

static POLICY: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("lite-policy.json")).unwrap());
static INDEX: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("lite-index.json")).unwrap());
static RUST: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("signatures.json")).unwrap());

pub(super) fn policy() -> &'static Value {
    &POLICY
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

fn semantics(key: &str) -> Option<Value> {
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
        "BrowserWindow.setTitle" => (
            "submit a title for the current window",
            "false on NUL, exceeding maxBytes in UTF-8 or rejected dispatch",
        ),
        "BrowserWindow.setFullScreen" => (
            "request full screen for the current window",
            "false on rejected dispatch; true does not confirm OS state",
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
        json!({"effect":effect,"failure":errors,"host":"mounted desktop","lifetime":"current document instance"}),
    )
}

fn describe_parameter(p: &mut Value, key: &str) {
    let ty = p["type"].as_str().unwrap_or_default().to_owned();
    match ty.as_str() {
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
        "ScrollBehavior" | "ScrollAlignment" | "SelectionDirection" => {
            p["allowed"] = RUST[&ty]["variants"].clone();
        }
        "String" if key == "FontFace" => {
            p["syntax"] =
                "ruvue_web::valid_font_family (one ASCII identifier, 1-64 bytes, no generic, CSS-wide, Arial or Consolas)".into()
        }
        "Vec<u8>" if key == "FontFace" => {
            p["maxBytes"] = RUST["FontFace::MAX_BYTES"].clone();
            p["validationExample"] = json!({"byteLength":1});
        }
        "&FontFace" => p["validationExample"] = json!({"rustType":"FontFace"}),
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
        && variants.len() == 1
        && variants[0]["parameters"].is_array()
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
        for (k, x) in input {
            let sub = fields
                .get(k)
                .ok_or_else(|| format!("{path}.{k}: unknown field"))?;
            validate(sub, x, &format!("{path}.{k}"))?;
        }
        return Ok(());
    }
    let valid = match ty {
        "String" if p.get("syntax").is_some() => {
            v.as_str().is_some_and(ruvue_web::valid_font_family)
        }
        "Vec<u8>" => {
            v.as_object().is_some_and(|o| o.len() == 1)
                && v["byteLength"]
                    .as_u64()
                    .is_some_and(|n| n > 0 && n <= p["maxBytes"].as_u64().unwrap_or(0))
        }
        "&FontFace" => *v == json!({"rustType":"FontFace"}),
        "String" => v.as_str().is_some_and(|s| {
            p["maxBytes"].as_u64().is_some_and(|m| s.len() as u64 <= m) && !s.contains('\0')
        }),
        "bool" => v.is_boolean(),
        "&str" => v
            .as_str()
            .is_some_and(|s| p.get("syntax").is_none() || ruvue_web::Selector::parse(s).is_ok()),
        "usize" => v.as_u64().is_some_and(|n| n <= p["max"].as_u64().unwrap()),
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

fn check(signature: &Value, args: &str) -> std::result::Result<(), String> {
    let values: Vec<Strict> = serde_json::from_str(args).map_err(|e| e.to_string())?;
    let params = signature["parameters"]
        .as_array()
        .ok_or("missing signature")?;
    if params.len() != values.len() {
        return Err(format!("expected {} positional arguments", params.len()));
    }
    for (p, v) in params.iter().zip(values) {
        validate(p, &v.0, p["name"].as_str().unwrap())?;
    }
    Ok(())
}

pub(super) fn query(name: Option<&str>, args: Option<&str>, api: &Value) -> Result<Value> {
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
        out["module"] = meta[0].clone();
        out["declaredBy"] = meta[1].clone();
        out["auditStatus"] = meta[2].clone();
        out["member"] = key.as_str().into();
        reject = "unreleased or excluded member";
        let record = if desktop {
            match key.as_str() {
                "BrowserWindow.setTitle" => Some("BrowserWindow::set_title"),
                "BrowserWindow.setFullScreen" => Some("BrowserWindow::set_full_screen"),
                _ => None,
            }.map(|binding| json!({"rust":binding,"level":"partial","timing":"dispatch only, OS completion not confirmed"}))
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
            let sig = &desc["overloads"][0];
            if path != key {
                let parts = &path[key.len() + 1..];
                let mut split = parts.split('.');
                let top = split.next().unwrap();
                let mut current = sig["parameters"]
                    .as_array()
                    .and_then(|ps| ps.iter().find(|p| p["name"] == top));
                for field in split {
                    current = current.and_then(|p| p["fields"].get(field));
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
            let declared = policy()["profiles"][format!("ruvue::{profile}")]["released"] == true
                && policy()["allowedMembers"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(format!("{profile}.{key}")));
            if (profile == "native" || declared) && desc["reviewed"] == true {
                if let Some(args) = args {
                    match check(sig, args) {
                        Ok(()) => {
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
