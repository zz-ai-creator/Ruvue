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
                        let mut v = json!({"parameters":parameters,"returns":ret,"signature":tokens(&f.sig)});
                        if f.attrs.iter().any(|a| {
                            a.path().is_ident("doc")
                                && a.parse_args::<syn::Ident>().is_ok_and(|v| v == "hidden")
                        }) {
                            v["hidden"] = true.into();
                        }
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
                Item::Enum(e) if matches!(e.vis, Visibility::Public(_)) => {
                    for variant in &e.variants {
                        index.insert(
                            format!("{}::{}", e.ident, variant.ident),
                            json!({"variant":tokens(&variant.fields)}),
                        );
                    }
                    if matches!(
                        e.ident.to_string().as_str(),
                        "AppLifecycle"
                            | "WindowLifecycle"
                            | "ScrollBehavior"
                            | "ScrollAlignment"
                            | "SelectionDirection"
                    ) {
                        let values: Vec<_> =
                            e.variants.iter().map(|v| v.ident.to_string()).collect();
                        index.insert(e.ident.to_string(), json!({"variants":values}));
                    }
                }
                _ => (),
            }
        }
    }
}

// Read the two public facades rather than maintaining a second list of types.
fn facade_types(root: &Path) -> Index {
    fn add(tree: &syn::UseTree, names: &mut Vec<String>, browser: &[String]) {
        match tree {
            syn::UseTree::Name(n) => names.push(n.ident.to_string()),
            syn::UseTree::Path(p) => add(&p.tree, names, browser),
            syn::UseTree::Group(g) => {
                for t in &g.items {
                    add(t, names, browser);
                }
            }
            syn::UseTree::Glob(_) => names.extend_from_slice(browser),
            _ => panic!("review renamed facade export"),
        }
    }
    let parse =
        |path: &str| syn::parse_file(&fs::read_to_string(root.join(path)).unwrap()).unwrap();
    let browser = parse("app/browser.rs")
        .items
        .into_iter()
        .filter_map(|i| match i {
            Item::Struct(s) if matches!(s.vis, Visibility::Public(_)) => Some(s.ident.to_string()),
            Item::Enum(s) if matches!(s.vis, Visibility::Public(_)) => Some(s.ident.to_string()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut out = Index::new();
    for item in parse("lib.rs").items {
        let Item::Mod(m) = item else { continue };
        if m.ident != "electron" && m.ident != "web" {
            continue;
        }
        let mut names = Vec::new();
        for member in m.content.unwrap().1 {
            if let Item::Use(u) = member
                && matches!(u.vis, Visibility::Public(_))
            {
                if tokens(&u.tree).contains('*') {
                    assert_eq!(tokens(&u.tree), "crate::app::browser::*");
                }
                add(&u.tree, &mut names, &browser);
            }
        }
        for n in names {
            assert!(out.insert(n, json!(m.ident.to_string())).is_none());
        }
    }
    out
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
    let types = facade_types(&root.join("../../crates/ruvue-runtime/src"));
    assert_eq!(types["App"], "electron");
    assert_eq!(types["Document"], "web");
    for (k, v) in index {
        if types.contains_key(k.split("::").next().unwrap()) {
            selected.insert(k, v);
        }
    }
    selected.insert("@facades".into(), json!(types));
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
    let o = ruvue_runtime::electron::BrowserWindowOptions::default();
    for (field, value) in [
        ("title", json!(o.title)),
        ("width", json!(o.width)),
        ("height", json!(o.height)),
        ("data", json!(o.data)),
        ("show", json!(o.show)),
        ("modal", json!(o.modal)),
        ("parent", json!(o.parent)),
    ] {
        selected
            .get_mut(&format!("BrowserWindowOptions::{field}"))
            .unwrap()["default"] = value;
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
        .args(["api", "--platform", "windows"])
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
fn standard_evidence_is_discovery_only() {
    let catalog = api(&["lite"], true);
    assert_eq!(catalog["decision"], "deny");
    assert_eq!(
        catalog["members"]["web.Document.querySelector"]["standard"]["declarations"][0]["owner"],
        "ParentNode"
    );
    for (name, status) in [
        ("reset", "payload-listed"),
        ("input", "payload-gap"),
        ("search", "unlisted"),
    ] {
        let query = format!("event.{name}");
        let row = api(&[&query], true);
        assert_eq!(row["decision"], "deny");
        assert_eq!(row["standard"]["status"], status);
        assert_eq!(row["dispatch"], catalog["events"][name]["dispatch"]);
        assert_eq!(row["standard"], catalog["events"][name]["standard"]);
    }
    let scroll = &catalog["events"]["scroll"]["standard"];
    assert_eq!(scroll["behaviorVerified"], false);
    let targets: Vec<_> = scroll["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|e| e["targets"].as_array().unwrap())
        .collect();
    assert!(
        targets
            .iter()
            .any(|t| t["target"] == "Document" && t["bubbles"] == true)
    );
    assert!(
        targets
            .iter()
            .any(|t| t["target"] == "Element" && t["bubbles"] == false)
    );
    api(&["event.click.extra"], false);
    api(&["event.click", "--arguments", "[]"], false);
}

#[test]
fn deny_unreleased_unknown_and_unreviewed_calls() {
    let range = api(&["web.Element.setSelectionRange"], true);
    assert_eq!(
        range["standardReceivers"],
        serde_json::json!(["HTMLInputElement", "HTMLTextAreaElement"])
    );
    for (member, args) in [
        ("web.URL.href", "[null,null]"),
        ("web.URL.href", "[1]"),
        ("web.Element.scrollTo", r#"[{"left":2,"left":3}]"#),
        ("web.Element.setSelectionRange", r#"[-1,0,"Forward"]"#),
    ] {
        assert_eq!(
            api(&[member, "--arguments", args], false)["decision"],
            "deny"
        );
    }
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
        125
    );
    for member in base["liteContract"]["allowedMembers"].as_array().unwrap() {
        let result = api(&[member.as_str().unwrap()], true);
        assert_eq!(result["nativeBinding"]["reviewed"], true);
    }
    for (key, args) in [
        ("web.Document.getElementById", r#"["root"]"#),
        ("electron.BrowserWindow.setTitle", r#"["Demo"]"#),
        ("electron.BrowserWindow.setFullScreen", "[false]"),
        ("electron.BrowserWindow.setMinimumSize", "[0,0]"),
        ("electron.BrowserWindow.setMaximumSize", "[1234,567]"),
        ("electron.BrowserWindow.setIcon", r#"[{"byteLength":4096}]"#),
        ("electron.BrowserWindow.setAlwaysOnTop", "[true]"),
        ("electron.BrowserWindow.setSkipTaskbar", "[false]"),
        (
            "electron.app.once",
            r#"["BeforeQuit",{"rustType":"LifecycleCallback"}]"#,
        ),
        (
            "electron.BrowserWindow.on",
            r#"["ReadyToShow",{"rustType":"LifecycleCallback"}]"#,
        ),
        (
            "electron.BrowserWindow.off",
            r#"["Close",{"rustType":"ListenerId"}]"#,
        ),
        (
            "electron.BrowserWindow.constructor",
            r#"[{"rustType":"BrowserWindow"},{"show":false}]"#,
        ),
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

#[test]
fn facade_and_platform_contracts_are_closed() {
    api(
        &[
            "electron.app.on",
            "--arguments",
            r#"["Close",{"rustType":"LifecycleCallback"}]"#,
        ],
        false,
    );
    api(
        &[
            "electron.BrowserWindow.on",
            "--arguments",
            r#"["Ready",{"rustType":"LifecycleCallback"}]"#,
        ],
        false,
    );
    api(
        &[
            "electron.BrowserWindow.constructor",
            "--arguments",
            r#"[{"rustType":"BrowserWindow"},{"show":false,"modal":true,"parent":{"rustType":"WindowId","of":"opener"}}]"#,
        ],
        false,
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args([
            "api",
            "electron.BrowserWindow.constructor",
            "--platform",
            "linux",
            "--json",
            "--arguments",
            r#"[{"rustType":"BrowserWindow"},{"show":false}]"#,
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let item: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(item["reason"], "Unsupported");
    for method in ["getTitle", "isResizable", "isAlwaysOnTop"] {
        let item = api(&[&format!("electron.BrowserWindow.{method}")], true);
        assert_eq!(item["nativeBinding"]["timing"], "synchronous snapshot");
        assert_eq!(item["platform"]["matrix"]["linux"], false);
        assert_eq!(
            item["platform"]["matrix"]["macos"],
            method != "isAlwaysOnTop"
        );
    }
    for (name, args) in [
        ("setMinimumSize", "[0,50]"),
        ("setMaximumSize", "[16385,1]"),
        ("setIcon", r#"[{"byteLength":1}]"#),
        ("setAlwaysOnTop", r#"[true,"floating"]"#),
    ] {
        api(
            &[
                &format!("electron.BrowserWindow.{name}"),
                "--arguments",
                args,
            ],
            false,
        );
    }
    let catalog = api(&["lite"], true);
    for key in [
        "ScrollBehavior::Smooth",
        "ScrollAlignment::Nearest",
        "SelectionDirection::Forward",
    ] {
        assert!(catalog["rust"][key]["signature"]["variant"].is_string());
    }
    assert!(catalog["rust"].get("ScrollAlignment::distance").is_none());
    assert_eq!(
        catalog["rust"]["App::get_all_windows"]["standard"],
        json!(["electron.BrowserWindow.getAllWindows"])
    );
    assert_eq!(
        catalog["rust"]["BrowserWindow::resolve_close"]["classification"],
        "native-only"
    );
    assert_eq!(api(&["rust.App.from_id"], true)["decision"], "deny");
    assert_eq!(
        api(&["electron.Menu.buildFromTemplate.items.items.label"], true)["parameter"]["maxBytes"],
        256
    );
    assert_eq!(
        api(&["electron.BrowserWindow.constructor.options.width"], true)["parameter"]["default"],
        800
    );
    api(
        &[
            "electron.BrowserWindow.constructor",
            "--arguments",
            r#"[{"rustType":"BrowserWindow"},{"parent":null}]"#,
        ],
        true,
    );
    api(
        &[
            "electron.BrowserWindow.constructor",
            "--arguments",
            r#"[{"rustType":"BrowserWindow"},{"parent":null,"modal":true}]"#,
        ],
        false,
    );
    api(
        &[
            "electron.BrowserWindow.fromId",
            "--arguments",
            r#"[{"rustType":"WindowId"}]"#,
        ],
        true,
    );
    api(
        &["electron.BrowserWindow.fromId", "--arguments", "[1]"],
        false,
    );
    for os in ["linux", "macos"] {
        let out = Command::new(env!("CARGO_BIN_EXE_ruvue"))
            .args([
                "api",
                "electron.BrowserWindow.setSize",
                "--arguments",
                "[20,40]",
                "--platform",
                os,
                "--json",
            ])
            .output()
            .unwrap();
        assert!(!out.status.success());
        let item: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(item["reason"], "Unsupported");
        assert_eq!(item["platform"]["matrix"][os], false);
    }
}

#[test]
fn declaration_arguments() {
    for (member, args, ok) in [
        ("DOMTokenList.toggle", r#"["hot",null]"#, true),
        ("DOMTokenList.add", r#"["two words"]"#, false),
        (
            "CSSStyleDeclaration.setProperty",
            r#"["opacity","50%","important"]"#,
            true,
        ),
        (
            "CSSStyleDeclaration.setProperty",
            r#"["opacity","","ignored"]"#,
            true,
        ),
        (
            "CSSStyleDeclaration.setProperty",
            r#"["opacity","1.",""]"#,
            false,
        ),
        (
            "CSSStyleDeclaration.setProperty",
            r#"["opacity","1","bad"]"#,
            false,
        ),
        ("CSSStyleDeclaration.removeProperty", r#"["width"]"#, false),
    ] {
        api(&[&format!("web.{member}"), "--arguments", args], ok);
    }
}
