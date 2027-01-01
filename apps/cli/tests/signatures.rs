//! Generate from the shipped Rust sources. No build-time access to sibling crates.
use quote::ToTokens;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, process::Command};
use syn::{FnArg, ImplItem, Item, ReturnType, Visibility};

type Index = BTreeMap<String, Value>;
fn tokens(t: &impl ToTokens) -> String {
    t.to_token_stream()
        .to_string()
        .replace(" :: ", "::")
        .replace(" < ", "<")
        .replace(" >", ">")
        .replace("& ", "&")
        .replace(" ,", ",")
}

fn scan(dir: &Path, index: &mut Index) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scan(&path, index);
            continue;
        }
        if !path.extension().is_some_and(|x| x == "rs") {
            continue;
        }
        let file = syn::parse_file(&fs::read_to_string(&path).unwrap()).unwrap();
        for item in file.items {
            match item {
                Item::Impl(i) if i.trait_.is_none() => {
                    let syn::Type::Path(ty) = &*i.self_ty else {
                        continue;
                    };
                    let owner = &ty.path.segments.last().unwrap().ident;
                    for it in i.items {
                        let ImplItem::Fn(f) = it else { continue };
                        if !matches!(f.vis, Visibility::Public(_)) {
                            continue;
                        }
                        let mut parameters = Vec::new();
                        for arg in &f.sig.inputs {
                            if let FnArg::Typed(a) = arg {
                                parameters.push(json!({"name":tokens(&a.pat).trim_start_matches("mut "), "type":tokens(&a.ty)}));
                            }
                        }
                        let ret = match &f.sig.output {
                            ReturnType::Default => "()".into(),
                            ReturnType::Type(_, t) => tokens(t),
                        };
                        let key = format!("{owner}::{}", f.sig.ident);
                        let v = json!({"parameters":parameters,"returns":ret,"signature":tokens(&f.sig)});
                        index
                            .entry(key)
                            .and_modify(|old| {
                                if *old != v {
                                    *old = Value::Null
                                }
                            })
                            .or_insert(v);
                    }
                }
                Item::Struct(st) => {
                    for f in &st.fields {
                        if let Some(id) = &f.ident
                            && matches!(f.vis, Visibility::Public(_))
                        {
                            index.insert(
                                format!("{}::{id}", st.ident),
                                json!({"field":tokens(&f.ty)}),
                            );
                        }
                    }
                }
                Item::Enum(e)
                    if matches!(
                        e.ident.to_string().as_str(),
                        "ScrollBehavior" | "ScrollAlignment" | "SelectionDirection"
                    ) =>
                {
                    let values: Vec<_> = e.variants.iter().map(|v| v.ident.to_string()).collect();
                    index.insert(e.ident.to_string(), json!({"variants":values}));
                }
                _ => (),
            }
        }
    }
}

#[test]
fn generated_signatures_match_rust() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut index = Index::new();
    for dir in ["ruvue-runtime", "ruvue-web", "ruvue-view"] {
        scan(&root.join("../../crates").join(dir).join("src"), &mut index);
    }
    let output = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args(["api", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let api: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut selected = Index::new();
    let audit: Value = serde_json::from_str(include_str!("../src/lite-index.json")).unwrap();
    for (member, entry) in api["contracts"].as_object().unwrap() {
        assert!(audit.get(member).is_some(), "missing scope for {member}");
        for source in ["rust", "rustOverload", "rustSetter"] {
            let Some(raw) = entry[source].as_str() else {
                continue;
            };
            let key = raw
                .replace("tasks.host().document().", "Document::")
                .replace("tasks.host().", "Host::")
                .trim_end_matches("()")
                .replace('.', "::");
            if let Some(v) = index.get(&key).filter(|v| !v.is_null()) {
                selected.insert(raw.into(), v.clone());
            } else {
                assert!(
                    matches!(
                        (member.as_str(), source, raw),
                        ("AbortSignal", "rust", "AbortSignal")
                            | (
                                "DOMPoint.toJSON"
                                    | "DOMPointReadOnly.toJSON"
                                    | "DOMRect.toJSON"
                                    | "DOMRectReadOnly.toJSON",
                                "rust",
                                "serde::Serialize"
                            )
                            | (
                                "NodeList.entries"
                                    | "NodeList.forEach"
                                    | "NodeList.keys"
                                    | "NodeList.values",
                                "rust",
                                "slice::iter"
                            )
                            | ("NodeList.item", "rust", "slice::get")
                    ),
                    "unresolved {member}.{source}: {raw}"
                );
            }
        }
    }
    selected.insert(
        "FontFace::MAX_BYTES".into(),
        json!(ruvue_runtime::web::FontFace::MAX_BYTES),
    );
    selected.insert(
        "FontFaceSet::CAPACITY".into(),
        json!(ruvue_runtime::web::FontFaceSet::CAPACITY),
    );
    for (k, v) in index {
        if matches!(
            k.as_str(),
            "Document::fonts"
                | "FontFace::new"
                | "FontFace::family"
                | "FontFaceSet::add"
                | "FontFaceSet::has"
                | "FontFaceSet::delete"
        ) || k.starts_with("Url::")
            || k.starts_with("UrlSearchParams::")
            || k.starts_with("NativeTheme::")
            || k.starts_with("Menu::")
            || k.starts_with("MenuItem::")
            || k.starts_with("Tray::")
            || k.starts_with("Screen::")
            || k.starts_with("Display::")
            || k.starts_with("Rectangle::")
            || k.starts_with("Point::")
            || k.starts_with("BrowserWindow::")
            || k.starts_with("App::")
            || k.starts_with("ScrollOptions::")
            || k.starts_with("ScrollIntoViewOptions::")
            || v.get("variants").is_some()
        {
            selected.insert(k, v);
        }
    }
    selected.insert(
        "BrowserWindow::MAX_TITLE_BYTES".into(),
        json!(ruvue_runtime::electron::BrowserWindow::MAX_TITLE_BYTES),
    );
    use ruvue_runtime::app::{ScrollIntoViewOptions, ScrollOptions};
    let a = ScrollOptions::default();
    let b = ScrollIntoViewOptions::default();
    for (key, value) in [
        (
            "ScrollOptions::behavior",
            json!(format!("{:?}", a.behavior)),
        ),
        ("ScrollOptions::left", json!(a.left)),
        ("ScrollOptions::top", json!(a.top)),
        (
            "ScrollIntoViewOptions::behavior",
            json!(format!("{:?}", b.behavior)),
        ),
        (
            "ScrollIntoViewOptions::block",
            json!(format!("{:?}", b.block)),
        ),
        (
            "ScrollIntoViewOptions::inline",
            json!(format!("{:?}", b.inline)),
        ),
    ] {
        selected.get_mut(key).unwrap()["default"] = value;
    }
    let path = root.join("src/signatures.json");
    let generated = serde_json::to_string(&selected).unwrap() + "\n";
    if std::env::var("RUVUE_GENERATE_SIGNATURES").as_deref() == Ok("1") {
        fs::write(&path, &generated).unwrap();
    }
    assert!(
        fs::read_to_string(path).unwrap().replace("\r\n", "\n") == generated,
        "stale signatures, regenerate with RUVUE_GENERATE_SIGNATURES=1"
    );
}

fn api(args: &[&str], success: bool) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .arg("api")
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.success(), success, "{args:?} {value}");
    assert_eq!(value["ok"], success);
    value
}

#[test]
fn deny_unreleased_unknown_and_unreviewed_calls() {
    for (name, args) in [
        ("web.URL", r#"["asset:///a",null]"#),
        ("web.URL.href", "[]"),
        ("web.URL.href", r#"["https://example.org/"]"#),
        ("web.URLSearchParams.has", r#"["q",null]"#),
    ] {
        assert_eq!(api(&[name, "--arguments", args], true)["decision"], "allow");
    }
    for (name, args) in [
        (
            "electron.BrowserWindow.setBounds",
            r#"[{"x":1,"y":0,"width":2}]"#,
        ),
        (
            "electron.BrowserWindow.setBounds",
            r#"[{"x":1,"y":0,"width":16385,"height":1}]"#,
        ),
        (
            "electron.screen.getDisplayNearestPoint",
            r#"[{"x":2147483648,"y":0}]"#,
        ),
        (
            "electron.screen.getDisplayNearestPoint",
            r#"[{"x":1,"y":0,"z":2}]"#,
        ),
        (
            "electron.Menu.buildFromTemplate",
            r#"[[{"id":1,"label":"A","enabled":true,"role":"quit"}]]"#,
        ),
        (
            "electron.Tray.constructor",
            r#"[{"rustType":"BrowserWindow"},{"byteLength":32}]"#,
        ),
        ("electron.Tray.setToolTip", r#"["invalid\u0000"]"#),
        ("web.URL.origin", r#"["x"]"#),
        ("web.URL.href", "[true]"),
        ("web.URLSearchParams", "[{}]"),
    ] {
        api(&[name, "--arguments", args], false);
    }
    for field in ["web.URL.href.value", "web.URL.search.value"] {
        assert_eq!(api(&[field], true)["role"], "rustSetter");
    }
    api(&["web.URL.origin.value"], false);
    for member in [
        "electron.Display.workArea",
        "electron.screen.getCursorScreenPoint",
    ] {
        let result = api(&[member], true);
        let failure = result["nativeBinding"]["behavior"]["failure"]
            .as_str()
            .unwrap();
        assert!(failure.contains("Unsupported") && failure.contains("Unavailable"));
    }
    let all = api(&["native"], true);
    let base = api(&[], true);
    assert_eq!(base["liteContract"], all["liteContract"]);
    assert_eq!(
        base["liteContract"]["allowedMembers"]
            .as_array()
            .unwrap()
            .len(),
        93
    );
    for member in base["liteContract"]["allowedMembers"].as_array().unwrap() {
        let result = api(&[member.as_str().unwrap()], true);
        assert_eq!(result["nativeBinding"]["reviewed"], true);
    }
    for (key, args) in [
        ("web.Document.getElementById", r#"["root"]"#),
        ("electron.BrowserWindow.setTitle", r#"["Demo"]"#),
        ("electron.BrowserWindow.setFullScreen", "[false]"),
        ("electron.BrowserWindow.show", "[]"),
        ("electron.BrowserWindow.hide", "[]"),
        ("electron.BrowserWindow.focus", "[]"),
        ("electron.BrowserWindow.minimize", "[]"),
        ("electron.BrowserWindow.restore", "[]"),
        ("electron.BrowserWindow.maximize", "[]"),
        ("electron.BrowserWindow.unmaximize", "[]"),
        ("electron.BrowserWindow.setResizable", "[true]"),
        ("electron.BrowserWindow.isVisible", "[]"),
        ("electron.BrowserWindow.isFocused", "[]"),
        ("electron.BrowserWindow.isMinimized", "[]"),
        ("electron.BrowserWindow.isMaximized", "[]"),
        ("electron.BrowserWindow.isFullScreen", "[]"),
        ("electron.BrowserWindow.getParentWindow", "[]"),
        ("electron.BrowserWindow.getChildWindows", "[]"),
        (
            "electron.Menu.buildFromTemplate",
            r#"[[{"id":1,"label":"Inspect","enabled":true}]]"#,
        ),
        ("electron.Menu.popup", r#"[{"rustType":"BrowserWindow"}]"#),
        (
            "electron.Tray.constructor",
            r#"[{"rustType":"BrowserWindow"},{"byteLength":4096}]"#,
        ),
        ("electron.Tray.setContextMenu", "[null]"),
        ("electron.Tray.setToolTip", r#"["Ruvue"]"#),
        ("electron.nativeTheme.shouldUseDarkColors", "[]"),
        ("electron.BrowserWindow.getBounds", "[]"),
        ("electron.BrowserWindow.setPosition", "[-1600,0]"),
        (
            "electron.BrowserWindow.setBounds",
            r#"[{"x":-1,"y":0,"width":300,"height":400}]"#,
        ),
        (
            "electron.screen.getDisplayNearestPoint",
            r#"[{"x":-1,"y":0}]"#,
        ),
        (
            "electron.screen.getDisplayMatching",
            r#"[{"x":0,"y":0,"width":20000,"height":1}]"#,
        ),
        ("electron.Display.bounds", "[]"),
        ("electron.BrowserWindow.close", "[]"),
        ("electron.BrowserWindow.setContentSize", "[800,600]"),
        ("electron.BrowserWindow.isDestroyed", "[]"),
        ("electron.app.isReady", "[]"),
        ("electron.app.quit", "[]"),
        (
            "electron.app.whenReady",
            r#"[{"rustType":"ReadyCallback"}]"#,
        ),
        (
            "electron.BrowserWindow.constructor",
            r#"[{"rustType":"BrowserWindow"},{"width":300,"height":400}]"#,
        ),
    ] {
        assert_eq!(api(&[key, "--arguments", args], true)["decision"], "allow");
    }
    for (key, input) in [
        ("web.Document.fonts", "[]"),
        ("web.FontFace", r#"["Demo",{"byteLength":5}]"#),
        ("web.FontFaceSet.add", r#"[{"rustType":"FontFace"}]"#),
    ] {
        assert_eq!(api(&[key, "--arguments", input], true)["decision"], "allow");
    }
    for bad in [
        r#"["system-ui",{"byteLength":2}]"#,
        r#"["Demo",{"byteLength":0}]"#,
        r#"["Demo","url(x)"]"#,
    ] {
        api(&["web.FontFace", "--arguments", bad], false);
    }
    for bad in [r#"["\u0000"]"#, "[42]"] {
        api(
            &["electron.BrowserWindow.setTitle", "--arguments", bad],
            false,
        );
    }
    assert_eq!(
        all["members"].as_object().unwrap().len(),
        base["contracts"].as_object().unwrap().len()
    );
    assert_eq!(
        all["members"]["Element.getAttribute"]["overloads"][0]["parameters"][0]["syntax"],
        Value::Null
    );
    assert_eq!(
        all["members"]["Element.scrollTo"]["overloads"][0]["parameters"][0]["fields"]["behavior"]["default"],
        "Auto"
    );
    for key in [
        "web.Element.scrollTo",
        "electron.BrowserWindow.setContentBounds",
        "web.Window.fetch",
        "native.Document.getElementByID",
        "native.Clipboard.readText",
        "native.Element.blur",
        "native.Element.scrollTo.options.other",
        "web.URL.createObjectURL",
        "web.FontFaceSet.ready",
        "native.Element.scrollTo.options.behavior",
        "native.Element.scrollTo.",
    ] {
        assert_eq!(api(&[key, "--arguments", "[]"], false)["decision"], "deny");
    }
    for bad in ["[0,2]", "[42,16385]", "[1.5,2]"] {
        api(
            &["electron.BrowserWindow.setContentSize", "--arguments", bad],
            false,
        );
    }
    for bad in [
        r#"[{"rustType":"BrowserWindow"},{"modal":true}]"#,
        r#"[{"rustType":"BrowserWindow"},{"width":0}]"#,
        r#"[{"rustType":"BrowserWindow"},{"webPreferences":{}}]"#,
    ] {
        api(
            &["electron.BrowserWindow.constructor", "--arguments", bad],
            false,
        );
    }
    for extra in ["--engine", "--target", "--entry", "--manifest-path"] {
        api(
            &[
                "native.Element.scrollTo",
                "--arguments",
                "[{}]",
                extra,
                "bogus",
            ],
            false,
        );
    }
    api(&["native.Element.scrollTo", "extra"], false);
}

#[test]
fn native_calls_are_bound_to_the_actual_signature() {
    for (key, valid, invalid) in [
        ("Document.getElementById", r#"["editor"]"#, "[null]"),
        ("Element.getBoundingClientRect", "[]", "[{}]"),
        ("Document.querySelector", r#"[".hot"]"#, r#"["["]"#),
        ("Element.scrollBy", r#"[{"left":-1.5,"top":null}]"#, "[0,0]"),
        (
            "Element.scrollTo",
            r#"[{"behavior":"Smooth"}]"#,
            r#"[{"behavior":"smooth"}]"#,
        ),
        ("Element.scrollIntoView", r#"[{"block":"End"}]"#, "[true]"),
        (
            "Element.setSelectionRange",
            r#"[0,3,"Backward"]"#,
            r#"[0,4294967296,"Backward"]"#,
        ),
    ] {
        let member = format!("native.{key}");
        let value = api(&[&member, "--arguments", valid], true);
        assert_eq!(value["decision"], "allow");
        assert_eq!(
            api(&[&member, "--arguments", invalid], false)["decision"],
            "deny"
        );
        if key == "Element.scrollIntoView" {
            assert!(
                value["nativeBinding"]["timing"]
                    .as_str()
                    .unwrap()
                    .contains("asynchronous")
            );
        }
    }
    for bad in [
        r#"[{"x":0}]"#,
        r#"[{"top":0,"top":1}]"#,
        r#"[{"top":"0"}]"#,
        "[{},{}]",
        "[]",
        "{}",
        "[null]",
        "[1e999]",
    ] {
        api(&["native.Element.scrollTo", "--arguments", bad], false);
    }
    let value = api(&["native.Element.scrollIntoView.options.inline"], true);
    assert_eq!(value["parameter"]["default"], "Nearest");
    assert_eq!(value["decision"], "deny");
    assert_eq!(
        value["parameter"]["allowed"],
        json!(["Start", "Center", "End", "Nearest"])
    );
}
