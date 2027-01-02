use serde_json::Value;
use std::{fs, path::Path, process::Command};

const APP: &str = r#"<script lang="rust">
#[derive(Default)] struct State { title:String,notes:String,count:i32 }
impl State {fn save(&mut self){self.count+=1;}}
</script>
<template title="Editor" width="320px" height="300px">
    <label for="title">Document title</label>
    <input id="title" class="field" type="text" v-model="title" aria-label="Title" />
    <label for="body">Notes</label>
    <textarea class="notes" id="body" v-model="notes" />
    <button class="field" @click="save()">Save</button>
    <text>{{ count }}</text>
  </template>
<style scoped>
.field { width: 180px; height: 36px; }
.notes { width: 180px; height: 84px; }
</style>"#;

fn invoke(dir: &Path, args: &[&str], host: &str, success: bool) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .current_dir(dir)
        .env("RUVUE_CACHE_DIR", root.join("target/ruvue"))
        .env("RUVUE_DEV_HOST", host)
        .env_remove("RUVUE_OUTPUT_DIR")
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let data: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(out.status.success(), success, "{args:?} {data}");
    data
}

#[test]
fn contracts_are_available_without_a_project_and_during_repairs() {
    let dir = std::env::temp_dir().join(format!("ruvue-tag-contracts-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let cli = |args: &[&str]| invoke(&dir, args, "auto", true);
    let list = cli(&["list"]);
    let capabilities = cli(&["capabilities"]);
    let registry = &capabilities["propertyRegistry"];
    assert_eq!(registry["grantsAccess"], false);
    let rows = &registry["properties"];
    for (i, probe) in capabilities["cssContract"]["probes"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        assert_eq!(rows[probe["property"].as_str().unwrap()]["probe"], i);
    }
    assert_eq!(rows["background-color"]["inlineSlot"], "background");
    assert_eq!(rows["opacity"]["valueKind"], "Opacity");
    assert_eq!(rows["opacity"]["impact"], "Composite");
    assert_eq!(rows["margin-left"]["valueKind"], "SignedLength");
    assert_eq!(rows["padding-left"]["valueKind"], "Length");
    assert_eq!(rows["column-gap"]["boundString"], true);
    assert_eq!(rows["transform"]["boundString"], false);
    assert_eq!(rows["max-height"]["boundString"], true);
    assert!(rows["offset-distance"].get("inlineSlot").is_none());
    assert!(rows["background-color"].get("declarationKey").is_none());
    assert_eq!(rows["grid-gap"]["declarationKey"], "gap");
    assert_eq!(rows["--*"]["customFamily"], true);
    let tags = &capabilities["elementContracts"];
    assert_eq!(
        tags["input"]["attributeState"]["checked"]["content"],
        "defaultChecked"
    );
    assert_eq!(
        tags["input"]["attributeState"]["checked"]["current"],
        "checked"
    );
    assert_eq!(
        tags["option"]["attributeState"]["selected"]["content"],
        "defaultSelected"
    );
    assert_eq!(
        tags["textarea"]["attributeState"]["value"]["content"],
        Value::Null
    );
    assert_eq!(
        tags["textarea"]["attributeState"]["value"]["current"],
        "value"
    );
    assert_eq!(tags["label"]["attributeAliases"]["htmlFor"], "for");
    assert_eq!(list["registered"], capabilities["elements"]);
    let mut css = capabilities["cssContract"].clone();
    let rows = css.as_object_mut().unwrap().remove("probes").unwrap();
    assert_eq!(css, list["cssContract"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 496);
    for row in rows {
        assert_eq!(
            row["state"],
            if row["outcome"] == "accepted" {
                "partial"
            } else {
                "unsupported"
            }
        );
        for profile in std::iter::once(row).chain(row.get("renderer")) {
            let gates = profile["stageGates"].as_object().unwrap();
            assert_eq!(gates.len(), 6);
            for stage in css["evidence"].as_array().unwrap() {
                let gate = &gates[stage.as_str().unwrap()];
                if let Some(path) = gate.as_str() {
                    assert!(
                        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("../..")
                            .join(path)
                            .is_file(),
                        "{path}"
                    );
                } else {
                    assert!(gate.is_null());
                }
            }
        }
    }
    assert_eq!(
        rows.iter()
            .map(|r| r["property"].as_str().unwrap())
            .collect::<std::collections::HashSet<_>>()
            .len(),
        rows.len()
    );
    let contracts = &capabilities["elementContracts"];
    for (tag, attr, expected) in [
        ("div", "popover", true),
        ("section", "popover", true),
        ("text", "popover", true),
        ("button", "popover", true),
        ("button", "popovertarget", true),
        ("button", "popovertargetaction", true),
        ("div", "popovertarget", false),
        ("input", "popover", false),
        ("span", "popover", false),
        ("select", "popover", false),
    ] {
        assert_eq!(
            contracts[tag]["attributes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x == attr),
            expected,
            "{tag} {attr}"
        );
    }
    assert_eq!(
        capabilities["cssLite"]["popover"]["modes"],
        serde_json::json!(["auto", "hint", "manual"])
    );
    for tag in capabilities["elements"].as_array().unwrap() {
        let tag = tag.as_str().unwrap();
        let mut data = cli(&["inspect", tag]);
        data.as_object_mut().unwrap().remove("ok");
        data.as_object_mut().unwrap().remove("schemaVersion");
        assert_eq!(data, contracts[tag]);
        assert_eq!(
            data["cssContract"]["samples"],
            rows.iter().filter(|r| r["tag"] == tag).count()
        );
    }
    for tag in ["strong", "b"] {
        assert_eq!(contracts[tag]["defaults"]["fontWeight"], 700);
    }
    for (tag, name) in [
        ("div", "data-*"),
        ("div", "scrollbars"),
        ("div", "@scroll"),
        ("div", "@scrollend"),
        ("div", "@dblclick"),
        ("div", "@contextmenu"),
        ("button", "@dblclick"),
        ("button", "@contextmenu"),
        ("button", "aria-current"),
        ("input", "aria-hidden"),
        ("textarea", "rows"),
        ("input", "@input"),
        ("button", "@focus"),
        ("input", "indeterminate"),
        ("div", "@pointerenter"),
    ] {
        assert!(
            contracts[tag]["attributes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == name),
            "{tag} {name}"
        );
    }
    for contract in contracts.as_object().unwrap().values() {
        assert!(
            !contract["attributes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == "@layout" || a == "@viewport")
        );
    }
    assert_eq!(contracts["nav"]["defaults"]["role"], "navigation");
    assert_eq!(contracts["section"]["defaults"]["display"], "block");
    assert_eq!(contracts["div"]["defaults"]["display"], "block");
    assert_eq!(contracts["div"]["content"]["text"], true);
    assert_eq!(contracts["div"]["content"]["mixed"], true);
    assert_eq!(contracts["button"]["defaults"]["role"], "button");
    assert_eq!(contracts["textarea"]["defaults"]["multiline"], true);
    assert_eq!(contracts["input"]["defaults"]["multiline"], false);
    assert!(
        !contracts["textarea"]["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|attr| attr == "type")
    );
    fs::write(dir.join("App.rv"), APP).unwrap();
    assert_eq!(
        &cli(&["context", "App.rv"])["capabilities"]["elementContracts"],
        contracts
    );
    assert_eq!(
        cli(&["context", "App.rv"])["capabilities"]["cssContract"],
        css
    );
    fs::write(
        dir.join("App.rv"),
        APP.replace("<textarea ", r#"<textarea type="text" "#),
    )
    .unwrap();
    let failed = invoke(&dir, &["context", "App.rv"], "auto", false);
    assert_eq!(&failed["capabilities"]["elementContracts"], contracts);
    assert_eq!(failed["capabilities"]["cssContract"], css);
    assert!(failed["diagnostics"][0]["line"].as_u64().is_some());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Builds real shared and specialized Ruvis editor hosts"]
fn tree_and_automation_preserve_editor_and_button_types() {
    let dir = std::env::temp_dir().join(format!("ruvue-tag-scenarios-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("App.rv"), APP).unwrap();
    fs::write(dir.join("test.json"),r#"[
        {"inspect":"Title"},{"inspect":"Notes"},{"inspect":"Save"},
        {"assertSemantics":{"label":"Title","role":"TextInput","multiline":false}},
        {"assertSemantics":{"label":"Notes","role":"TextInput","multiline":true}},
        {"click":"Document title"},{"assertFocused":"Title"},{"type":"A"},{"key":"Enter"},{"assertValue":{"label":"Title","value":"A"}},
        {"focus":"Notes"},{"type":"B"},{"key":"Enter"},{"type":"C"},
        {"assertValue":{"label":"Notes","value":"B\nC"}},
        {"focus":"Save"},{"key":"Enter"},{"assertVisible":"1"},{"key":"Space"},{"assertVisible":"2"}
    ]"#).unwrap();
    for host in ["required", "off"] {
        let tree = invoke(&dir, &["tree", "App.rv"], host, true);
        let steps = invoke(
            &dir,
            &["test", "App.rv", "--scenario", "test.json"],
            host,
            true,
        );
        for (index, (name, ty)) in [
            ("Title", "input"),
            ("Notes", "textarea"),
            ("Save", "button"),
        ]
        .into_iter()
        .enumerate()
        {
            let node = tree["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["label"] == name && n["type"] == ty)
                .unwrap_or_else(|| panic!("{name}: {tree}"));
            assert_eq!(steps["steps"][index]["type"], ty);
            if ty != "button" {
                assert_eq!(node["multiline"], ty == "textarea");
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn block_diagnostics_and_unsupported_markup() {
    let dir = std::env::temp_dir().join(format!("ruvue-tag-check-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let check = |template: &str, css: &str, ok| {
        fs::write(
            dir.join("App.rv"),
            format!("<template>{template}</template>\n<style scoped>\n.row {{ {css} }}\n</style>"),
        )
        .unwrap();
        invoke(&dir, &["check", "App.rv"], "auto", ok)
    };
    let block = r#"<div class="row">First</div>"#;
    let d = check(block, "flex-direction: column;", true);
    assert_eq!(d["diagnostics"][0]["code"], "RV9101");
    let plain = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .current_dir(&dir)
        .args(["check", "App.rv", "--fast", "--strict"])
        .output()
        .unwrap();
    assert_eq!(plain.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&plain.stderr).contains("RV9101"));
    assert_eq!(d["diagnostics"][0]["line"], 3);
    assert_eq!(d["diagnostics"][0]["severity"], "warning");
    assert_eq!(
        check(block, "display: flex; flex-direction: column;", true)["diagnostics"],
        serde_json::json!([])
    );
    for (markup, reason) in [
        ("<div>First <text>Second</text></div>", "Mixed inline"),
        (
            "<button><button>Nested</button></button>",
            "interactive descendants",
        ),
        (
            r#"<button type="send()">Submit</button>"#,
            "Unsupported button type",
        ),
        (r#"<input type="date"/>"#, "Unsupported input type"),
        ("<button/>", "text label"),
    ] {
        let result = check(markup, "", false);
        assert!(
            result["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains(reason),
            "{result}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Requires shared and specialized Ruvis hosts with text runs"]
fn rich_text_updates_across_sections_and_links() {
    let dir = std::env::temp_dir().join(format!("ruvue-inline-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("App.rv"), r##"<script lang="rust">
struct State { title:String }
fn init()->State { State { title:"World".into() } }
impl State { fn update(&mut self){self.title="Hello".into();} }
</script>
<template class="page" width="480px" height="260px">
    <h2>Hello <span class="bold">{{ title }}</span></h2>
    <p>  A   <span class="blue"> B  <span class="bold"> {{ title }} </span>   C</span> <br/>    D</p>
    <a href="#section" @click="update()">Update</a>
  </template>
<style scoped>
.page { display: block; padding: 12px; font-size: 16px; }
.bold { font-weight: 700; }
.blue { color: #003399; }
</style>"##).unwrap();
    fs::write(
        dir.join("test.json"),
        r##"[
        {"assertVisible":"Hello World"},
        {"assertVisible":"A B World C\nD"},
        {"assertSemantics":{"label":"Hello World","role":"Heading","level":2}},
        {"assertSemantics":{"label":"Update","role":"Link","href":"#section"}},
        {"key":"Tab"},{"assertFocused":"Update"},
        {"key":"Space"},{"assertVisible":"Hello World"},
        {"key":"Enter"},{"assertVisible":"Hello Hello"},
        {"assertVisible":"A B Hello C\nD"}
    ]"##,
    )
    .unwrap();
    for host in ["required", "off"] {
        let tree = invoke(&dir, &["tree", "App.rv"], host, true);
        let elements = tree["elements"].as_array().unwrap();
        let link = elements.iter().find(|n| n["type"] == "a").unwrap();
        assert_eq!(link["href"], "#section");
        let steps = invoke(
            &dir,
            &["test", "App.rv", "--scenario", "test.json"],
            host,
            true,
        );
        assert_eq!(steps["steps"].as_array().unwrap().len(), 11);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Requires shared and specialized Ruvis hosts with native controls"]
fn implicit_choice_models_commit_changes_once() {
    let dir = std::env::temp_dir().join(format!("ruvue-choices-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("App.rv"),
        r#"<script lang="rust">
struct State { status:i32, updates:i32, notify:bool, channel:String, format:String }
fn init()->State { State { status:2,updates:0,notify:true,channel:"main".into(),format:"Plain".into() } }
impl State { fn changed(&mut self){self.updates+=1;} }
</script>
<template width="360px" height="360px">
    <label for="check">Notify</label>
    <input id="check" type="checkbox" v-model="notify" @change="changed()"/>
    <input type="radio" name="channel" aria-label="Main" v-model="channel" value="main"/>
    <input type="radio" name="channel" aria-label="Backup" v-model="channel" value="backup"/>
    <select aria-label="Format" v-model="format" @change="changed()">
      <option>Plain</option>
      <option disabled>Locked</option>
      <option>HTML</option>
    </select>
    <progress :value="status" max="1" aria-label="Download"/>
    <div>{{ updates }}</div>
  </template>"#,
    )
    .unwrap();
    fs::write(
        dir.join("test.json"),
        r#"[
        {"inspect":"Notify"},{"key":"Tab"},{"key":"Space"},{"inspect":"Notify"},
        {"key":"Tab"},{"key":"ArrowDown"},{"inspect":"Backup"},
        {"key":"Tab"},{"inspect":"Format"},{"key":"Space"},{"key":"ArrowDown"},
        {"inspect":"Format"},{"key":"Escape"},{"inspect":"Format"},{"assertVisible":"2"}
    ]"#,
    )
    .unwrap();
    for host in ["required", "off"] {
        let tree = invoke(&dir, &["tree", "App.rv"], host, true);
        let elements = tree["elements"].as_array().unwrap();
        let progress = elements.iter().find(|n| n["type"] == "progress").unwrap();
        assert_eq!(progress["valueNow"], 1.0);
        let result = invoke(
            &dir,
            &["test", "App.rv", "--scenario", "test.json"],
            host,
            true,
        );
        let steps = &result["steps"];
        assert_eq!(steps[0]["semantics"]["checked"], true);
        assert_eq!(steps[3]["semantics"]["checked"], false);
        assert_eq!(steps[6]["semantics"]["checked"], true);
        assert_eq!(steps[8]["semantics"]["value"], "Plain");
        assert_eq!(steps[11]["semantics"]["value"], "Plain");
        assert_eq!(steps[11]["semantics"]["expanded"], true);
        assert_eq!(steps[13]["semantics"]["value"], "HTML");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "builds both native hosts"]
fn required_form_and_masked_value() {
    let dir = std::env::temp_dir().join(format!("ruvue-secret-form-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("App.rv"),
        r#"<script lang="rust">
struct State { sent:i32, password:String, needed:String }
fn init()->State { State { sent:0,password:"sample-secret".into(),needed:String::new() } }
impl State { fn send(&mut self){self.sent+=1;} }
</script>
<template width="360px" height="360px">
    <form aria-label="Account" @submit.prevent="send()">
      <input type="password" v-model="password" aria-label="Secret"/>
      <input aria-label="Needed" v-model="needed" required/>
      <button>Send</button>
      <button type="reset">Restore</button>
    </form>
    <div>Sent {{ sent }}</div>
  </template>"#,
    )
    .unwrap();
    fs::write(
        dir.join("test.json"),
        r#"[
      {"click":"Send"},{"assertFocused":"Needed"},{"assertVisible":"Sent 0"},
      {"type":"A"},{"key":"Enter"},{"assertVisible":"Sent 1"},
      {"click":"Restore"},{"assertValue":{"label":"Needed","value":""}},{"inspect":"Secret"}
    ]"#,
    )
    .unwrap();
    for host in ["required", "off"] {
        let tree = invoke(&dir, &["tree", "App.rv"], host, true);
        assert!(!tree.to_string().contains("sample-secret"));
        let result = invoke(
            &dir,
            &["test", "App.rv", "--scenario", "test.json"],
            host,
            true,
        );
        assert!(!result.to_string().contains("sample-secret"));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "runs a shared development host and a standalone application"]
fn css_file_edits_reuse_the_host_and_restore_local_styles() {
    let dir = std::env::temp_dir().join(format!("ruvue-cascade-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("App.rv"),
        r#"<script lang="rust">
struct State { class_name:String,layout:String }
fn init()->State { State { class_name:"small".into(),layout:"width: 108px".into() } }
impl State { fn toggle(&mut self){self.class_name="large".into();self.layout.clear();} }
</script>
<template width="300px" height="180px">
<button :class="[class_name]" :style="layout" @click="toggle()">Resize</button>
</template>
<style scoped src="./main.css"></style>"#,
    )
    .unwrap();
    fs::write(
        dir.join("main.css"),
        "@import './leaf.css'; .small { width: 92px; }",
    )
    .unwrap();
    let mut exe = None;
    for (width, host) in [(144, "required"), (164, "required"), (164, "off")] {
        fs::write(
            dir.join("leaf.css"),
            format!(".large {{ width: {width}px; }}"),
        )
        .unwrap();
        let steps = serde_json::json!([
          {"assertBounds":{"label":"Resize","width":108,"tolerance":0}},
          {"click":"Resize"},
          {"assertBounds":{"label":"Resize","width":width,"tolerance":0}}
        ]);
        fs::write(dir.join("test.json"), steps.to_string()).unwrap();
        let report = invoke(
            &dir,
            &["test", "App.rv", "--scenario", "test.json"],
            host,
            true,
        );
        if host == "required" {
            let path = report["executable"].as_str().unwrap().to_string();
            if let Some(previous) = exe.replace(path.clone()) {
                assert_eq!(previous, path);
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "checks root fallthrough in compiled and shared hosts"]
fn caller_inline_priority_over_live_component_defaults() {
    let dir = std::env::temp_dir().join(format!("ruvue-bound-root-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("Item.rv"),
        r#"<script lang="rust">
struct State { width:String }
fn init()->State { State { width:"80px".into() } }
</script>
<template><button :style="{width}">Change</button></template>"#,
    )
    .unwrap();
    fs::write(
        dir.join("App.rv"),
        r#"<script lang="rust">
use crate::views::Item;
struct State { big:bool }
fn init()->State { State { big:false } }
impl State { fn flip(&mut self){self.big=!self.big;} }
</script>
<template width="320px" height="200px">
<Item @click="flip()" :style="{width:big ? '160px' : null}" />
</template>"#,
    )
    .unwrap();
    fs::write(
        dir.join("test.json"),
        r#"[
        {"assertBounds":{"label":"Change","width":80}},
        {"click":"Change"},{"assertBounds":{"label":"Change","width":160}},
        {"click":"Change"},{"assertBounds":{"label":"Change","width":80}}
    ]"#,
    )
    .unwrap();
    for host in ["required", "off"] {
        invoke(
            &dir,
            &["test", "App.rv", "--scenario", "test.json"],
            host,
            true,
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rust_tag_boundaries_are_checked_before_host_compilation() {
    let dir = std::env::temp_dir().join(format!("ruvue-native-tags-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let probe = |body: &str, ok| {
        fs::write(
            dir.join("App.rv"),
            format!(
                r#"<template>{body}</template><script lang="rust">type State=String;</script>"#
            ),
        )
        .unwrap();
        invoke(&dir, &["context", "App.rv"], "auto", ok)
    };
    probe(
        r#"<nav aria-label="Map"><section><p><strong>Title <b>{{ state }}</b></strong></p></section></nav><progress aria-label="Load"/><select aria-label="Mode" v-model="state"><option>First</option></select>"#,
        true,
    );
    probe(
        "<section>\n<strong>First</strong>\n<button>Go</button></section>",
        true,
    );
    probe(
        r#"<p><em>One</em><i>I</i><u>U</u><ins cite="file" datetime="2026">Added</ins><small>S</small><mark>M</mark><code>C</code><kbd>K</kbd><samp>S</samp><var>V</var><cite>Book</cite><abbr title="Long">A</abbr><time datetime="2026">Now</time><data value="42">Answer</data><dfn>D</dfn></p>"#,
        true,
    );
    probe(
        r#"<figure><figcaption>Caption</figcaption></figure><blockquote cite="file">Q</blockquote><address>A</address><hgroup><h3>H</h3></hgroup><dl><dt>T</dt><dd>D</dd></dl><search/><ul><li>Item</li></ul><ol><li>Item</li></ol><fieldset aria-label="Group"><legend>L</legend><output>Value</output></fieldset>"#,
        true,
    );
    probe(
        r#"<div ROLE="HEADING" aria-level="2">Title</div><button aria-current="PAGE" data-state="Ready" autofocus>Open</button><div hidden/><div ariaHidden="TRUE"/>"#,
        true,
    );
    for kind in ["SEARCH", "email", "url", "tel"] {
        probe(
            &format!(
                r#"<label htmlFor="entry">Name</label><input ID="entry" type="{kind}" v-model="state" size="12" ariaLabel="Name"/><textarea aria-label="Notes" rows="4" cols="24" v-model="state"/>"#
            ),
            true,
        );
    }
    for (body, reason) in [
        (r#"<div aria-level="4"/>"#, "requires a heading"),
        (r#"<div role="heading" aria-level="7"/>"#, "aria-level"),
        (
            r#"<button autofocus>A</button><button autofocus>B</button>"#,
            "Only one autofocus",
        ),
        (r#"<fieldset disabled/>"#, "descendant propagation"),
        (
            r#"<input size="0" aria-label="Name" v-model="state"/>"#,
            "positive integer",
        ),
        (
            r#"<textarea rows="x" aria-label="Notes" v-model="state"/>"#,
            "positive integer",
        ),
        (
            "<div>Raw <strong>word</strong><button>Go</button></div>",
            "Mixed inline",
        ),
        (r#"<option>First</option>"#, "inside select"),
        (
            r#"<select multiple v-model="state"><option>First</option></select>"#,
            "single-choice",
        ),
        (
            r#"<select v-model="state"><option>First</option><option>First</option></select>"#,
            "Duplicate option",
        ),
        (
            r#"<select v-model="state"><option>{{ state }}</option></select>"#,
            "plain option",
        ),
        (
            r#"<p><strong><button>Go</button></strong></p>"#,
            "Inline runs",
        ),
        (r#"<nav role="button"/>"#, "Unexpected role"),
    ] {
        let result = probe(body, false);
        assert!(
            result["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains(reason),
            "{result}"
        );
    }
}

#[test]
#[ignore = "Builds a Rust control host for interactive semantics"]
fn checkbox_visibility_and_description() {
    let dir = std::env::temp_dir().join(format!("ruvue-interactive-tags-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("App.rv"),r#"<template width="400px" height="400px"><input TYPE="CHECKBOX" v-model="state" aria-label="Ready" :indeterminate="state" autofocus aria-description="Select all"/><button :hidden="state">Action</button></template><script lang="rust">type State=bool;</script>"#).unwrap();
    fs::write(dir.join("test.json"),r#"[{"assertFocused": "Ready"}, {"assertSemantics": {"label": "Ready", "checked": false, "description": "Select all"}}, {"assertVisible": "Action"}, {"click": "Ready"}, {"assertSemantics": {"label": "Ready", "checked": "mixed"}}, {"assertHidden": "Action"}, {"click": "Ready"}, {"assertVisible": "Action"}]"#).unwrap();
    for host in ["required", "off"] {
        let result = invoke(
            &dir,
            &[
                "test",
                "App.rv",
                "--scenario",
                "test.json",
                "--engine",
                "native",
            ],
            host,
            true,
        );
        assert_eq!(result["steps"].as_array().unwrap().len(), 8);
    }
    // Chrome 159 at 1x measures 121px.
    let contact_width = 121;
    let contact_steps = serde_json::json!([
        {"assertFocused":"Contact"},
        {"assertBounds":{"label":"Contact","width":contact_width,"tolerance":1}},
        {"assertBounds":{"label":"Notes","width":105,"height":51,"tolerance":1}},
        {"type":"A"},
        {"assertValue":{"label":"Notes","value":"A"}}
    ])
    .to_string();
    for (source, steps) in [
        (
            r#"<template><div hidden><button autofocus>Gone</button></div><button>Visible</button></template>"#,
            r#"[{"assertVisible":"Visible"},{"assertHidden":"Gone"}]"#,
        ),
        (
            r#"<template width="400px" height="400px"><div><input type="EMAIL" aria-label="Contact" size="12" v-model="state" autofocus/><textarea aria-label="Notes" cols="12" rows="3" v-model="state"/></div></template><script lang="rust">type State=String;</script><style>input[type="email"] {background:#abcdef;}</style>"#,
            contact_steps.as_str(),
        ),
    ] {
        fs::write(dir.join("App.rv"), source).unwrap();
        fs::write(dir.join("test.json"), steps).unwrap();
        for host in ["required", "off"] {
            invoke(
                &dir,
                &[
                    "test",
                    "App.rv",
                    "--scenario",
                    "test.json",
                    "--engine",
                    "native",
                ],
                host,
                true,
            );
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn strict_css_uses_the_definition_file_and_collects_recovered_values() {
    let dir = std::env::temp_dir().join(format!("rv-strict-definition-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let frames = "@keyframes x{to{background-position-x:2px;opacity:1}}";
    let animation = ".item{animation:x 1s}";
    let run = |inline: &str, external: &str| {
        fs::write(dir.join("App.rv"),format!(r#"<template><div class="item"/></template><style>{inline}</style><style src="./local.css"></style>"#)).unwrap();
        fs::write(dir.join("local.css"), external).unwrap();
        invoke(
            &dir,
            &["check", "App.rv", "--fast", "--strict"],
            "auto",
            false,
        )
    };
    for (inline, external) in [
        ("", ".item{width:13px;--x:red;width:var(--x)}"),
        (animation, frames),
    ] {
        let result = run(inline, external);
        let d = &result["diagnostics"][0];
        assert_eq!(d["code"], "RV9102", "{result}");
        assert!(d["file"].as_str().unwrap().ends_with("local.css"));
    }
    let strict = run(frames, animation);
    assert_ne!(strict["diagnostics"][0]["code"], "RV9102", "{strict}");
    fs::write(dir.join("frames.css"), frames).unwrap();
    let nested = run("", &format!(r#"@import "frames.css"; {animation}"#));
    let diagnostic = &nested["diagnostics"][0];
    assert!(
        diagnostic["file"].as_str().unwrap().ends_with("frames.css"),
        "{nested}"
    );
    assert_eq!(
        diagnostic["byte"],
        frames.find("background-position-x").unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn strict_check_reports_external_declarations_at_original_source_offsets() {
    let dir = std::env::temp_dir().join(format!("rv-strict-css-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("App.rv"),
        r#"<template><div class="item"/></template><style src="./local.css"></style>"#,
    )
    .unwrap();
    let css = "/* 示例 */\n.item { color: red; border-bottom: 1px solid blue; }";
    fs::write(dir.join("local.css"), css).unwrap();
    let supported = invoke(
        &dir,
        &["check", "App.rv", "--fast", "--strict"],
        "auto",
        true,
    );
    assert_eq!(supported["diagnostics"], serde_json::json!([]));
    // Exercise the same shorthand and byte offset with an unsupported line style.
    let css = css.replace("solid", "dashed");
    fs::write(dir.join("local.css"), &css).unwrap();
    let normal = invoke(&dir, &["check", "App.rv", "--fast"], "auto", true);
    let strict = invoke(
        &dir,
        &["check", "App.rv", "--fast", "--strict"],
        "auto",
        false,
    );
    assert_eq!(normal["diagnostics"], strict["diagnostics"]);
    let d = &strict["diagnostics"][0];
    assert_eq!(d["code"], "RV9102");
    assert_eq!(d["severity"], "warning");
    assert_eq!(d["line"], 2);
    assert_eq!(d["byte"], css.find("border-bottom").unwrap());
    assert_eq!(d["column"], ".item { color: red; ".chars().count() + 1);
    assert!(d["file"].as_str().unwrap().ends_with("local.css"));
    fs::write(dir.join("local.css"), ".item { color: red; bad ???; }").unwrap();
    let recovery = invoke(
        &dir,
        &["check", "App.rv", "--fast", "--strict"],
        "auto",
        false,
    );
    assert!(
        recovery["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("CSS recovery")
    );
    fs::write(dir.join("local.css"), ".item { color: red; }").unwrap();
    invoke(
        &dir,
        &["check", "App.rv", "--fast", "--strict"],
        "auto",
        true,
    );
    fs::remove_dir_all(dir).unwrap();
}
