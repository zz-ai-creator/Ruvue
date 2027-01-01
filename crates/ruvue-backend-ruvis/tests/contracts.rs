use ruvue_backend_ruvis::{Adapter, Capabilities, Primitive};
use ruvue_compiler::{Access, Contract, Property, ValueType};
use std::{collections::BTreeMap, fs, path::PathBuf};

fn catalog() -> Capabilities {
    let mut primitives = BTreeMap::new();
    for name in ["window", "Box", "Label"] {
        let mut contract = Contract {
            slot: name != "Label",
            ..Default::default()
        };
        if name == "Label" {
            contract.properties.insert(
                "text".into(),
                Property {
                    ty: ValueType::String,
                    access: Access::Input,
                    required: true,
                },
            );
            contract
                .events
                .insert("change".into(), vec![ValueType::String]);
        }
        primitives.insert(
            name.into(),
            Primitive {
                contract,
                default_model: None,
                content: None,
            },
        );
    }
    Capabilities {
        version: 1,
        roots: ["window".into()].into(),
        primitives,
    }
}
struct Project(PathBuf);
impl Project {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "ruvue-ruvis-{}-{name}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(path.join("nested")).unwrap();
        Self(path)
    }
    fn write(&self, file: &str, src: &str) {
        fs::write(self.0.join(file), src).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
#[test]
fn flex_warnings_follow_the_effective_declaration_across_matches() {
    let p = Project::new("flex-warnings");
    p.write(
        "App.rv",
        r#"<template><window>
          <div class="local body"/><div class="tools"/><div class="plain"/>
        </window></template>
        <style src="./shared.css"></style>
        <style src="./unused.css"></style>"#,
    );
    // The first selector matches a block, but this declaration also takes
    // effect on the toolbar. A later wrap rule must not erase that origin.
    let shared = ".local,.tools { flex-direction:row; display:flex }";
    let unused = ".plain,.other { flex-direction:row; }";
    assert_eq!(shared.find("flex-direction"), unused.find("flex-direction"));
    p.write(
        "shared.css",
        &format!("{shared} .body.local {{ display:block }} .tools {{ flex-wrap:wrap }}"),
    );
    // Same byte offset, different source. In the wide variant the original
    // declaration is overridden, so it never participates in a flex layout.
    p.write(
        "unused.css",
        &format!("{unused} @media (min-width:300px) {{ .plain {{ display:flex; flex-direction:column }} }}"),
    );
    let compile = || {
        ruvue_backend_ruvis::compile_development(&p.0.join("App.rv"), false, None)
            .unwrap()
            .layout_warnings
    };
    let warnings = compile();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].file.ends_with("unused.css"));
    assert_eq!(warnings[0].byte, unused.find("flex-direction").unwrap());
    // Keeping the same declaration active in both variants makes it useful.
    p.write(
        "unused.css",
        &format!("{unused} @media (min-width:300px) {{ .plain {{ display:flex }} }}"),
    );
    assert!(compile().is_empty());

    // A flex-flow declaration still supplies wrap when direction changes.
    // A grid match alone cannot make the same declaration useful.
    let shorthand = ".local,.tools { flex-flow: row wrap }";
    p.write("shared.css", shorthand);
    p.write("unused.css", ".tools {display:flex;flex-direction:column}");
    assert!(compile().is_empty());
    p.write("unused.css", ".tools {display:grid}");
    let warnings = compile();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].file.ends_with("shared.css"));
    assert_eq!(warnings[0].byte, shorthand.find("flex-flow").unwrap());
}

#[test]
fn inline_span_shares_only_the_same_computed_line_height() {
    let p = Project::new("inline-line-height");
    for (value, shared) in [
        ("20px", true),
        ("var(--leading)", true),
        ("1.25", true),
        ("inherit", true),
        ("normal", false),
        ("19px", false),
        ("1.5", false),
    ] {
        p.write(
            "App.rv",
            &format!(
                r#"<template><window>
            <div class="row"><span class="part">Start</span>End</div>
        </window></template>
        <script lang="rust">#[derive(Default)] struct State {{}}</script>
        <style scoped>
          .row {{display:block; --leading:20px; font-size:14px; line-height:20px}}
          .part {{line-height:{value}; font-size:16px}}
        </style>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_for_renderer(
            &p.0.join("App.rv"),
            false,
            None,
            false,
            false,
            Default::default(),
        );
        if shared {
            let program = result.unwrap();
            let bytes = program.binary_view("software", "desktop").unwrap();
            let view = ruvue_view::binary::decode(&bytes).unwrap();
            let leaf = view
                .nodes
                .iter()
                .find(|n| n.bindings.runs.len() == 2)
                .unwrap();
            assert_eq!(view.styles[leaf.styles[0]].line, Some(20.0));
        } else {
            assert!(
                result.err().unwrap().message.contains("line-height"),
                "{value}"
            );
        }
    }
}

#[test]
fn generated_inline_content_round_trips_without_extra_dom_spans() {
    let p = Project::new("generated-inline");
    p.write("App.rv", r#"<template><window>
      <div role="group" aria-labelledby="head"><span class="title" id="head">{{ title }}</span>Next</div>
      <div class="title">Text</div>
      <button class="title"><span>Action</span></button>
    </window></template>
    <script lang="rust">#[derive(Default)] struct State { title: String }</script>
    <style scoped>.title::after {content:" "}</style>"#);
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        Default::default(),
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let mut runs = view
        .nodes
        .iter()
        .map(|n| &n.bindings)
        .filter(|b| b.runs.iter().any(|r| r.0 == 3));
    let title = runs.next().unwrap();
    assert_eq!(title.run_ids.len(), 1);
    assert_eq!(title.run_ids[0].1, 2);
    assert_eq!(
        title.runs,
        [(1, "rvView0".into()), (3, " ".into()), (0, "Next".into())]
    );
    assert_eq!(
        runs.next().unwrap().runs,
        [(0, "Text".into()), (3, " ".into())]
    );
    assert_eq!(runs.next().unwrap().runs, [(3, " ".into())]);
    assert!(runs.next().is_none());
}

#[test]
fn anonymous_items_wrap_normally_and_inherit_explicit_white_space() {
    let p = Project::new("anonymous-white-space");
    p.write("App.rv", r#"<template><window>
      <div class="row"><span/>Long caption</div>
      <div class="row nowrap"><span/>Long caption</div>
      <div class="grid"><span/>Long caption</div>
      <div class="grid pre"><span/>Long caption</div>
    </window></template>
    <script lang="rust">#[derive(Default)] struct State {}</script>
    <style>.row{display:flex}.grid{display:grid}.nowrap{white-space:nowrap}.pre{white-space:pre}</style>"#);
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        Default::default(),
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let wrapping = view
        .nodes
        .iter()
        .filter(|n| n.source_tag.is_empty())
        .map(|node| {
            let owner = node.style_owner.map_or(node, |i| &view.nodes[i]);
            view.styles[owner.styles[0]].wrap
        })
        .collect::<Vec<_>>();
    assert_eq!(wrapping, [true, false, true, false]);
}

#[test]
fn linear_gradient_boundary_round_trips_in_the_view() {
    let p = Project::new("linear-hard-stop");
    p.write("App.rv",r#"<template><window><div/></window></template>
    <script lang="rust">#[derive(Default)] struct State {}</script>
    <style>div {color-scheme:dark; --ink:light-dark(red,blue); border-radius:0 0 4px 4px;
        background-image:linear-gradient(0deg,var(--ink) 0%,var(--ink) 50%,transparent 50%,transparent 100%)}</style>"#);
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        ruvue_backend_ruvis::RendererFeatures {
            precise_layers: true,
            ..Default::default()
        },
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let mut view = ruvue_view::binary::decode(&bytes).unwrap();
    let style = view
        .styles
        .iter_mut()
        .find(|s| s.effects.layer_background.is_some())
        .unwrap();
    assert_eq!(style.radii, [0., 0., 4., 4.]);
    let fill = style.effects.layer_background.as_mut().unwrap();
    assert_eq!(fill.stops, [(0., 0xffff), (0.5, 0xffff), (0.5, 0), (1., 0)]);
    fill.stops[2].0 = 0.25;
    assert!(view.validate_tables().is_err());
}

#[test]
fn background_clip_round_trips_without_clipping_descendants() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    use ruvue_view::binary::{BackgroundClip, decode};
    let p = Project::new("background-clip");
    p.write("App.rv",r#"<template><window><div class="content"><div/></div><div class="padding"/><div class="reset"/></window></template>
    <script lang="rust">#[derive(Default)] struct State {}</script>
    <style>.content {background:red; background-clip:content-box; background-color:blue}
    .padding {background-clip:padding-box;clip-path:inset(4px)}
    .reset {background-clip:content-box; background:red}</style>"#);
    let program = compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        RendererFeatures {
            clip_polygon: true,
            clip_inset: true,
            background_color_clip: true,
            ..Default::default()
        },
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = decode(&bytes).unwrap();
    let effects: Vec<_> = view
        .nodes
        .iter()
        .filter(|n| n.source_tag == "div")
        .map(|node| {
            let owner = node.style_owner.map_or(node, |i| &view.nodes[i]);
            &view.styles[owner.styles[0]].effects
        })
        .collect();
    assert_eq!(
        effects
            .iter()
            .map(|fx| fx.background_clip)
            .collect::<Vec<_>>(),
        [
            Some(BackgroundClip::Content),
            None,
            Some(BackgroundClip::Padding),
            None
        ]
    );
    assert!(effects[0].clip_inset.is_none());
    assert!(effects[2].clip_inset.is_some());
}

#[test]
fn mixed_clip_insets_round_trip_separately_from_mask_and_empty() {
    let p = Project::new("mixed-inset");
    p.write("App.rv",r#"<template><window><div class="mixed"/><div class="empty"/><div class="relative"/></window></template>
    <script lang="rust">#[derive(Default)] struct State {}</script>
    <style>.mixed { --line:4px; clip-path:inset(calc(100% - var(--line) / 2) -1px 0 10%) }
    .empty{clip-path:inset(50%)}.relative{clip-path:inset(25% 0)}</style>"#);
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        ruvue_backend_ruvis::RendererFeatures {
            clip_polygon: true,
            clip_inset: true,
            empty_clip: true,
            ..Default::default()
        },
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let mut view = ruvue_view::binary::decode(&bytes).unwrap();
    assert!(view.styles.iter().any(|s| s.effects.empty_clip));
    assert!(
        view.styles
            .iter()
            .any(|s| s.effects.clip_polygon.len() == 4)
    );
    let i = view
        .styles
        .iter()
        .position(|s| s.effects.clip_inset.is_some())
        .unwrap();
    assert_eq!(
        view.styles[i].effects.clip_inset,
        Some([[-2., 1.], [-1., 0.], [0., 0.], [0., 0.1]])
    );
    view.styles[i].effects.empty_clip = true;
    assert!(view.validate_tables().is_err());
    view.styles[i].effects.empty_clip = false;
    view.styles[i].effects.clip_inset.as_mut().unwrap()[0][1] = f32::INFINITY;
    assert!(view.validate_tables().is_err());
}

#[test]
fn explicit_inline_text_spans_keep_boxes_and_line_metrics() {
    let p = Project::new("inline-text-box");
    p.write(
        "App.rv",
        r#"<template><window>
    <label class="title">
        <span>Name</span>
        <span v-if="true" class="mark" aria-hidden="true">*</span>
    </label>
    <div class="caption" dir="rtl"><span>One</span><span>Two</span></div>
    <div class="flex"><span>A</span><span>B</span></div>
    <p>Before <span>middle</span> after</p>
    </window></template>
    <script lang="rust">#[derive(Default)] struct State {}</script>
    <style>
    .caption{display:block;line-height:28px}
    .caption span{display:inline; width:80px; height:64px}
    .title{display:block}
    .mark{display:inline;padding-inline-start:4px}
    p span{display:inline}
    .flex{display:flex}
    </style>"#,
    );
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        ruvue_backend_ruvis::RendererFeatures {
            inline_direction: true,
            ..Default::default()
        },
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let mut boxes = Vec::new();
    for node in &view.nodes {
        if node.source_tag != "span" {
            continue;
        }
        let owner = node.style_owner.map_or(node, |i| &view.nodes[i]);
        let style = &view.styles[owner.styles[0]];
        if style.inline_text {
            assert!(!style.layout.contains_key("size.width"));
            assert!(!style.layout.contains_key("size.height"));
        }
        let parent = &view.nodes[node.parent.unwrap()];
        let owner = parent.style_owner.map_or(parent, |i| &view.nodes[i]);
        boxes.push((
            style.inline_text,
            view.styles[owner.styles[0]].inline_direction,
        ));
    }
    assert_eq!(
        boxes,
        [
            (true, Some(false)),
            (true, Some(false)),
            (true, Some(true)),
            (true, Some(true)),
            (false, None),
            (false, None)
        ]
    );
}

#[test]
fn grid_and_flex_spans_wrap_and_middle_activates_only_inline_layout() {
    let p = Project::new("middle-spans");
    p.write(
        "App.rv",
        r#"<template><window>
      <div class="row"><span>Long caption</span><span class="nowrap">Long caption</span></div>
      <div class="grid"><span>Long caption</span></div>
      <div class="grid nowrap"><span>Long caption</span></div>
      <div><div class="icon"/></div>
      <div class="rtl"><div class="icon"/></div>
      <div class="row"><div class="icon"/></div>
    </window></template>
    <script lang="rust">#[derive(Default)] struct State {}</script>
    <style>.row{display:flex}.grid{display:grid}.nowrap{white-space:nowrap}
    .icon{display:inline-block;vertical-align:middle;width:32px;height:32px}
    .rtl{direction:rtl}</style>"#,
    );
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        ruvue_backend_ruvis::RendererFeatures {
            inline_direction: true,
            inline_middle: true,
            ..Default::default()
        },
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let mut wrap = Vec::new();
    let mut lines = Vec::new();
    for node in &view.nodes {
        let owner = node.style_owner.map_or(node, |i| &view.nodes[i]);
        let style = &view.styles[owner.styles[0]];
        if node.source_tag == "span" {
            wrap.push(style.wrap);
        }
        if style.inline_middle {
            let parent = &view.nodes[node.parent.unwrap()];
            let owner = parent.style_owner.map_or(parent, |i| &view.nodes[i]);
            lines.push(view.styles[owner.styles[0]].inline_direction);
        }
    }
    assert_eq!(wrap, [true, false, true, false]);
    assert_eq!(lines, [Some(false), Some(true), None]);
}

#[test]
fn anonymous_layout_items_preserve_adjacent_controls_and_selection() {
    let p = Project::new("document-text");
    p.write(
        "App.rv",
        r#"<template><window>
          <div class="row" @selectstart.prevent="block()"><span>A</span>Today <span>B</span></div>
          <div class="grid"><div/>Tomorrow<button>Next</button></div>
        </window></template>
        <script lang="rust">#[derive(Default)] struct State {}
        impl State { fn block(&mut self) {} }</script>
        <style>.row {display:flex} .grid {display:grid}</style>"#,
    );
    let features = ruvue_backend_ruvis::RendererFeatures {
        raw_input: true,
        standard_input: true,
        selection: true,
        ..Default::default()
    };
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        features,
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let tags = view
        .nodes
        .iter()
        .map(|n| n.source_tag.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        &tags[1..],
        &["div", "span", "", "span", "div", "div", "", "button", ""]
    );
    let code = program.static_host("software", "desktop", "");
    let code = features.assemble(&code);
    assert!(code.contains("scene.set_document_text("));
    assert!(code.contains("scene.document_selection_target("));
}

#[test]
fn positioned_stacking_keeps_auto_distinct_from_explicit_zero() {
    let p = Project::new("positioned-stacking");
    p.write(
        "App.rv",
        r#"<template><window>
          <div style="position:relative"/>
          <div style="position:relative;z-index:0"/>
          <div style="position:relative;z-index:1;z-index:auto"/>
          <div style="position:absolute;z-index:-1"/>
          <div style="position:absolute;pointer-events:none;z-index:1"/>
        </window></template>
        <script lang="rust">#[derive(Default)] struct State {}</script>"#,
    );
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &p.0.join("App.rv"),
        false,
        None,
        false,
        false,
        ruvue_backend_ruvis::RendererFeatures {
            pointer_events: true,
            positioned_paint: true,
            ..Default::default()
        },
    )
    .unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let levels = view.nodes[1..]
        .iter()
        .map(|node| {
            let owner = node.style_owner.map_or(node, |i| &view.nodes[i]);
            view.styles[owner.styles[0]].effects.z
        })
        .collect::<Vec<_>>();
    assert_eq!(levels, [None, Some(0), None, Some(-1), Some(1)]);
    assert_eq!(ruvue_view::binary::encode(view).unwrap(), bytes);
    let code = program.static_host("software", "desktop", "");
    assert!(code.contains("z:None,gradient:"));
    assert!(code.contains("z:Some(0),gradient:"));
    assert!(code.contains("set_positioned_z_index(h, fx.z)"));
}

#[test]
fn native_graphics_sources_are_distinct_and_opaque() {
    let p = Project::new("native-graphics");
    let compile = |body: &str| {
        let source = format!(
            r#"<template><window>{body}</window></template>
<script lang="rust">
use ruvue_runtime::graphics::{{CanvasSource, DrawingSource}};
#[derive(Default)]
struct State {{ a: DrawingSource, b: DrawingSource, ink: CanvasSource, flag: bool }}
</script>"#
        );
        p.write("App.rv", &source);
        ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
    };
    let program = compile(r#"<drawing :source="flag ? a : b"/><canvas :source="ink"/>"#).unwrap();
    let ir = program.development_ir("software", "inspect").unwrap();
    assert_eq!(ir["nodes"][1]["bindings"]["graphics"][0], true);
    assert_eq!(ir["nodes"][2]["bindings"]["graphics"][0], false);
    for invalid in [
        r#"<drawing :source="ink"/>"#,
        r#"<drawing :source="flag ? a : ink"/>"#,
        r#"<canvas :source="b"/>"#,
        r#"<drawing :source="flag"/>"#,
        r#"<canvas source="ink"/>"#,
        r#"<drawing/>"#,
        r#"<drawing :source="a"><div/></drawing>"#,
        r#"<surface :source="a"/>"#,
        r#"<text>{{ ink }}</text>"#,
    ] {
        assert!(compile(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn pointer_group_gestures_are_typed_and_preserve_drag() {
    let p = Project::new("pointer-group");
    let source = r#"<template><window><div @dblclick="open($event.clientX,$event.clientY)" @contextmenu="open($event.clientX,$event.clientY)"><text>Row</text></div></window></template>
<script lang="rust">
#[derive(Default)]
struct State { x: f64 }
impl State {
    fn next(&mut self) {}
    fn open(&mut self, x: f64, _y: f64) { self.x = x; }
}
</script>"#;
    let compile = |s: &str| {
        p.write("App.rv", s);
        ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
    };
    let doc = compile(source)
        .unwrap()
        .development_ir("software", "inspect")
        .unwrap();
    let bindings = &doc["nodes"][1]["bindings"];
    assert!(bindings["role"].is_null());
    assert!(bindings["gestures"].is_null());
    assert_eq!(bindings["standard"][0][0], "dblclick");
    assert_eq!(bindings["standard"][1][0], "contextmenu");
    assert!(compile(&source.replace("open($event.clientX,$event.clientY)", "open")).is_err());
    assert!(compile(&source.replace("x: f64, _y", "x: String, _y")).is_err());
    assert!(compile(&source.replace("<div ", r#"<div tabindex="0" "#)).is_ok());
    assert!(compile(&source.replace("<div ", r#"<div tabindex="1" "#)).is_err());
    let button = source
        .replace("<div ", r#"<button @click="next()" draggable="true" @drag="open($event.clientX,$event.clientY)" "#)
        .replace("</div>", "</button>");
    assert!(compile(&button).is_ok());
}

#[test]
fn standard_drag_has_client_coordinates_and_no_cancel_alias() {
    let p = Project::new("native-drag");
    let src = r#"<template><window><button @click="done()" draggable="TrUe" @drag="move_by($event.clientX,$event.clientY)" @dragend="done()">Seek</button></window></template>
<script lang="rust">
#[derive(Default)]
struct State { offset: f64 }
impl State {
    fn move_by(&mut self, x: f64, _y: f64) { self.offset = x; }
    fn done(&mut self) {}
}
</script>"#;
    let compile = |s: &str| {
        p.write("App.rv", s);
        ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
    };
    let program = compile(src).unwrap();
    let ir = program.development_ir("software", "inspect").unwrap();
    let bindings = &ir["nodes"][1]["bindings"];
    assert_eq!(bindings["draggable"], serde_json::json!([false, "true"]));
    assert_eq!(bindings["standard"][1][0], "drag");
    assert!(compile(&src.replace("x: f64", "x: String")).is_err());
    assert!(compile(&src.replace("$event.clientX", "$event.dx")).is_err());
    assert!(compile(&src.replace("@dragend", "@dragcancel")).is_err());
    assert!(compile(&src.replace(r#"@drag="move_by($event.clientX,$event.clientY)""#, "")).is_ok());
}

#[test]
fn version_and_catalog_validation() {
    for version in [0, 2, u32::MAX] {
        let mut c = catalog();
        c.version = version;
        assert!(Adapter::new(c).err().unwrap().contains("version"));
    }
    let mut c = catalog();
    c.primitives.get_mut("Label").unwrap().default_model = Some("text".into());
    assert!(Adapter::new(c).is_err());
    let mut c = catalog();
    c.roots.insert("Missing".into());
    assert!(Adapter::new(c).is_err());
}

#[test]
fn imported_progress_uses_the_component_value_contract() {
    let p = Project::new("progress-property");
    p.write("Progress.rv",r#"<script lang="rust">struct Props { value:String }</script><template><text>{{value}}</text></template>"#);
    p.write("App.rv",r#"<script lang="rust">use crate::views::Progress; type State=i32;</script><template><window><Progress value="ok"/></window></template>"#);
    ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
}

#[test]
fn rust_imports_are_distinct_from_semantic_aliases_and_native_controls() {
    use ruvue_backend_ruvis::{compile_program, compile_watch};
    let p = Project::new("lowercase-component");
    p.write(
        "Child.rv",
        r#"<template><div><text>Child</text></div></template>"#,
    );
    for alias in ["Nav", "Summary", "Select", "Details"] {
        p.write("App.rv",&format!(r#"<script lang="rust">use crate::views::Child as {alias}; type State=i32;</script><template><window><{alias}/></window></template>"#));
        for watch in [false, true] {
            let path = p.0.join("App.rv");
            let program = if watch {
                compile_watch(&path, None)
            } else {
                compile_program(&path)
            }
            .unwrap_or_else(|e| panic!("{alias}, watch={watch}: {e:?}"));
            let view = program.development_ir("software", "inspect").unwrap();
            assert!(view.to_string().contains("Child"), "{alias}, watch={watch}");
        }
    }
}

#[test]
fn a_component_root_title_is_metadata() {
    let p = Project::new("component-root-title");
    p.write("App.rv", r#"<script lang="rust">use crate::views::Panel; type State=i32;</script><template><window><Panel/></window></template>"#);
    p.write("Panel.rv", r#"<template><div title="source"/></template>"#);
    ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
}

#[test]
fn resolves_diamond_once_per_source() {
    let p = Project::new("graph");
    p.write("App.rv",r#"<script lang="rust">use crate::views::{Left,Right}; type State=i32;</script><template><window><Left/><Right/></window></template>"#);
    for name in ["Left", "Right"] {
        p.write(&format!("{name}.rv"),&format!(r#"<script lang="rust">use crate::views::Shared; type State=i32;</script><template><Shared label="{name}"/></template>"#));
    }
    p.write("Shared.rv",r#"<script lang="rust">struct Props { label:String }</script><template><text>{{label}}</text></template>"#);
    let app = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
    assert_eq!(
        app.contracts
            .keys()
            .filter(|p| p.ends_with("Shared.rv"))
            .count(),
        1
    );
    for name in ["Left.rv", "Right.rv"] {
        assert!(app.contracts.keys().any(|p| p.ends_with(name)));
    }
}

#[test]
fn errors_belong_to_the_declaring_file() {
    let p = Project::new("source");
    let app = r#"<script lang="rust">use crate::views::Child; type State=i32;</script><template><window><Child/></window></template>"#;
    p.write("App.rv", app);
    for (body, token) in [
        (
            "<div><button @click='missing()'>Test</button></div>",
            "missing",
        ),
        ("<div><input v-model='missing'/></div>", "v-model"),
        ("<div>{{ missing }}</div>", "missing"),
    ] {
        let child =
            format!("<script lang='rust'>type State=i32;</script>\n<template>\n{body}</template>");
        p.write("Child.rv", &child);
        let err = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
            .err()
            .expect(token);
        assert!(err.file.ends_with("Child.rv"), "{err}");
        assert_eq!(err.line, 3, "{err}");
    }
}
#[test]
fn checks_model_access_event_types_and_required_inputs() {
    let p = Project::new("links");
    p.write(
        "Row.rv",
        r#"<script lang="rust">
struct Props { label:String }
struct Models { enabled:bool }
enum Emit { UpdateEnabled(bool), Saved(String) }
</script><template><div><text>{{label}}</text><slot/></div></template>"#,
    );
    let src = r#"<script lang="rust">use crate::views::Row;
#[derive(Default)] struct State {flag:bool}
impl State {fn save(&mut self,s:String){} fn readonly(&self)->bool{false}}
</script><template><window><Row label="hello" v-model:enabled="flag" @saved="save"><div/></Row></window></template>"#;
    let path = p.0.join("App.rv");
    p.write("App.rv", src);
    ruvue_backend_ruvis::compile_program(&path).unwrap();
    for (before, after) in [
        (r#"label="hello""#, ""),
        (r#"="flag""#, r#"="readonly""#),
        ("flag:bool", "flag:i32"),
        ("s:String", "s:i32"),
        ("@saved", "@other"),
        ("enabled=", "label="),
        ("use crate::views::Row;", "use crate::views::{Row,Row};"),
    ] {
        p.write("App.rv", &src.replace(before, after));
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{before} -> {after}"
        );
    }
}
#[cfg(feature = "json")]
#[test]
fn check_command_reports_version_and_hello() {
    use std::process::Command;
    let exe = env!("CARGO_BIN_EXE_ruvue-ruvis-check");
    let output = Command::new(exe)
        .args(["tests/fixtures/capabilities.json", "examples/Hello.rv"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data["graph"]["modules"].as_object().unwrap().len(), 1);
    let p = Project::new("version");
    p.write("other.json", r#"{"version":99,"future":true}"#);
    let output = Command::new(exe)
        .arg(p.0.join("other.json"))
        .arg("missing.rv")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("version 99"));
}

#[test]
fn rejects_unresolved_types_inside_contracts() {
    let mut caps = catalog();
    caps.primitives
        .get_mut("Label")
        .unwrap()
        .contract
        .events
        .insert(
            "change".into(),
            vec![ValueType::List(Box::new(ValueType::Inferred))],
        );
    assert!(Adapter::new(caps).err().unwrap().contains("Label.change"));
}

#[test]
fn static_tree_is_deterministic_and_interns_resources() {
    let project = Project::new("static");
    project.write("App.rv",r#"<template><window title="Hello"><div><text>Hello</text><text>你好 "Rust"</text></div><text text="Hello"/></window></template>"#);
    let path = project.0.join("App.rv");
    let ui = ruvue_backend_ruvis::compile_static(&path).unwrap();
    assert_eq!(ui.resources(), &["Hello", "你好 \"Rust\""]);
    assert_eq!(
        ui.nodes().iter().map(|n| n.parent).collect::<Vec<_>>(),
        [None, Some(0), Some(1), Some(1), Some(0)]
    );
    let code = ui.rust();
    assert_eq!(
        code,
        ruvue_backend_ruvis::compile_static(&path).unwrap().rust()
    );
    assert_eq!(code.matches("scene.append(").count(), 4);
    assert!(code.contains(r#"你好 \"Rust\""#));
    assert!(!code.contains("<template>"));
}

#[test]
fn unsupported_static_inputs_fail_before_generation() {
    let project = Project::new("reject");
    for (src, expected) in [
        (r#"<template><window width="50%"/></template>"#, "pixels"),
        (
            r#"<template><window width="9000px" height="9000px"/></template>"#,
            "surface",
        ),
        (
            r#"<template><window><text>{{ value }}</text></window></template>"#,
            "Interpolation",
        ),
        (
            r#"<template><window><text/></window></template>"#,
            "Missing property",
        ),
        (
            r#"<script lang="rust">#[derive(Default)] struct State { n:i32 }</script><template><window/></template>"#,
            "script-free",
        ),
        (
            r#"<template><window class="test"/></template><style scoped>.test { bogus: 20px; }</style>"#,
            "CSS",
        ),
    ] {
        project.write("App.rv", src);
        let e = ruvue_backend_ruvis::compile_static(&project.0.join("App.rv")).unwrap_err();
        assert!(e.message.contains(expected), "{e}");
    }
}

#[test]
fn css_grid_keeps_css_line_numbers_and_resolves_scoped_styles() {
    let project = Project::new("layout");
    let src = r#"<template><window class="theme"><div class="b a"><text>Title</text></div></window></template>
<style scoped>
.theme { --ink: #abc; color: var(--ink); }
.a { grid-column: 2 / span 3; width: 20%; margin: 4px 8px; }
.b { width: 60%; margin-left: 12px; }
</style>"#;
    let ir = ruvue_compiler::compile(src, &project.0).unwrap();
    let decl = &ir.styles[1].values[0];
    assert_eq!(decl.name, "grid-column");
    assert_eq!(
        decl.value,
        ruvue_css::Measure::GridPlacement { start: 2, span: 3 }
    );
    project.write("App.rv", src);
    let code = ruvue_backend_ruvis::compile_static(&project.0.join("App.rv"))
        .unwrap()
        .rust();
    for fragment in [
        "line(2)",
        "span(3)",
        "size.width = percent(0.6)",
        "margin.left = length(12.0)",
        "Ink::Rgb(11189196)",
    ] {
        assert!(code.contains(fragment), "{code}");
    }
}
#[test]
fn grid_lines_and_scroll_axes_follow_the_cascade() {
    let project = Project::new("named-lines");
    project.write("App.rv",r#"<template><window class="grid"><div class="item" /></window></template>
<style scoped>
.grid { display: grid; grid-template-columns: repeat(2, [slot] minmax(20px, 1fr) [end]); grid-auto-flow: dense row; }
.item { grid-column: slot 2 / span end; grid-row-start: -2; overflow: auto scroll; overflow-y: clip; scrollbar-width: thin; align-self: baseline; }
</style>"#);
    let code = ruvue_backend_ruvis::compile_static(&project.0.join("App.rv"))
        .unwrap()
        .rust();
    for fragment in [
        "GridAutoFlow::RowDense",
        "GridPlacement::NamedLine(\"slot\".into(),2)",
        "GridPlacement::NamedSpan(\"end\".into(),0)",
        "line(-2)",
        "overflow.y = ui::taffy::Overflow::Hidden",
        "scrollbar_width = 8.0",
        "AlignSelf::BASELINE",
        "[true, false]",
    ] {
        assert!(code.contains(fragment), "missing {fragment}");
    }
}
#[test]
fn style_diagnostics_are_local_and_fail_closed() {
    let project = Project::new("css-errors");
    for decl in [
        "width: -1px",
        "color: var(--missing)",
        "--a: var(--a); background: var(--a)",
        "opacity: 1.5",
        "flex: -1",
        "width: calc(1px / 0)",
        "width: calc(1px + 1)",
        "height: calc(2px * 3px)",
        "transform: scale(2) translateX(1bad)",
        "transform: rotate(8px)",
        "background: linear-gradient(red, green 50px, blue)",
        "transition: opacity -1ms",
        "z-index: 1.5",
        "color: rgb(1, red, 4)",
        "display: unsupported",
        "font-size: NaNpx",
    ] {
        let src = format!(
            "<template><window><div class=\"x\"/></window></template>\n<style scoped>\n.x {{ {decl}; }}\n</style>"
        );
        project.write("App.rv", &src);
        let error = ruvue_backend_ruvis::compile_static(&project.0.join("App.rv")).unwrap_err();
        assert_eq!(error.line, 3, "{error}");
    }
}

#[test]
fn host_styles_validate_inactive_variants_and_bindings() {
    use ruvue_backend_ruvis::compile_with_switches;
    let project = Project::new("switches");
    let path = project.0.join("App.rv");
    let src = r#"<template><window><switch v-model="dark" :class="{ enabled: dark }"/></window></template>
<style scoped>.enabled { background: var(--missing); }</style>"#;
    project.write("App.rv", src);
    assert_eq!(compile_with_switches(&path, &["dark"]).unwrap_err().line, 2);
    project.write("App.rv", &src.replace("var(--missing)", "#123"));
    assert!(compile_with_switches(&path, &[]).is_err());
    assert!(compile_with_switches(&path, &["dark", "dark"]).is_err());
    assert!(compile_with_switches(&path, &["dark", "extra"]).is_err());
    let code = compile_with_switches(&path, &["dark"]).unwrap().rust();
    assert!(code.contains("Change::Visual(nodes[1]"));
    assert!(!code.contains("Change::Layout(nodes["));
}

#[test]
fn static_editors_require_native_state_before_host_generation() {
    let project = Project::new("static-editors");
    for body in [
        r#"<input aria-label="Name" value="A"/>"#,
        "<textarea/>",
        "<select/>",
    ] {
        project.write(
            "App.rv",
            &format!("<template><window>{body}</window></template>"),
        );
        let error = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv"))
            .err()
            .unwrap();
        assert!(error.message.contains("require a Rust root"), "{error:?}");
    }
}

#[test]
fn live_bindings_report_invalid_lifetimes() {
    let project = Project::new("live");
    let path = project.0.join("App.rv");
    for (body, expected) in [
        (
            r#"<text v-for="p in people">{{ p.name }}</text>"#,
            "requires :key",
        ),
        (
            r#"<text v-for="p in people" :key="p.id">{{ q.name }}</text>"#,
            "Unknown Rust view field or getter q.name",
        ),
        (
            r#"<text v-if="!visible">Test</text>"#,
            "Unknown Rust view field or getter visible",
        ),
        (
            r#"<switch v-model="dark" @click="go"/>"#,
            "Duplicate click listener",
        ),
    ] {
        project.write(
            "App.rv",
            &format!("<script lang=\"rust\">struct Person {{ id:i32, name:String }} #[derive(Default)] struct State {{ people:Vec<Person>, dark:bool }} impl State {{ fn go(&mut self) {{}} }}</script><template><window>\n{body}\n</window></template>"),
        );
        let error = ruvue_backend_ruvis::compile_program(&path).err().unwrap();
        assert!(error.message.contains(expected), "{error}");
        assert_eq!(error.line, 2);
    }
}

#[test]
fn resize_belongs_to_window_only() {
    let project = Project::new("window-resize");
    let entry = project.0.join("App.rv");
    let source = r#"<script lang="rust">#[derive(Default)] struct State {  } impl State { fn resized(&mut self) {} }</script><template><window @resize="resized()"><div/></window></template>"#;
    project.write("App.rv", source);
    ruvue_backend_ruvis::compile_program(&entry).unwrap();
    project.write(
        "App.rv",
        &source.replace(
            r#"<window @resize="resized()"><div/>"#,
            r#"<window><div @resize.capture="resized()"/>"#,
        ),
    );
    let failure = ruvue_backend_ruvis::compile_program(&entry).err().unwrap();
    assert!(
        failure.message.contains("resize targets window only"),
        "{failure}"
    );
}

#[test]
fn reject_nonstandard_layout_listeners() {
    let project = Project::new("layout-event");
    let path = project.0.join("App.rv");
    let app = r#"<script lang="rust">#[derive(Default)] struct State {  } impl State { fn measured(&mut self, event:Event) {} }</script><template><window><div @layout="measured"/></window></template>"#;
    project.write("App.rv", app);
    for bad in [
        app.replace("@layout=", "@viewport="),
        app.replace("@layout=", "v-on:viewport="),
    ] {
        project.write("App.rv", &bad);
        let error = ruvue_backend_ruvis::compile_program(&path).err().unwrap();
        assert!(error.message.contains("@viewport"), "{error}");
    }
    for bad in [
        app.to_owned(),
        app.replace("@layout=", "v-on:layout="),
        app.replace("@layout=", "@layout.once="),
        app.replace("<div ", "<button "),
        app.replace("@layout=\"measured\"", "@layout=\"measured()\""),
        app.replace("function measured(box) {}", "const other = ref(0)"),
        app[app.find("<template>").unwrap()..].to_owned(),
    ] {
        project.write("App.rv", &bad);
        let error = ruvue_backend_ruvis::compile_program(&path).err().unwrap();
        assert!(error.message.contains("@layout"), "{error}");
    }
}

#[test]
fn layout_emits_live_component_links() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/Layout.rv");
    let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let code = program.behavior.unwrap().source;
    for field in ["people", "details", "remove", "summary"] {
        assert!(code.contains(field), "{field}");
    }
}

#[test]
fn native_contracts_fail_at_the_element() {
    let project = Project::new("native");
    let path = project.0.join("App.rv");
    for (tag, msg) in [
        (
            r#"<input v-model="active" accessible-label="Name"/>"#,
            "writable String",
        ),
        (r#"<input v-model="name"/>"#, "accessible-label"),
        (
            r#"<Timer :running="active" interval="0ms" @triggered="tick"/>"#,
            "ruvue/timers",
        ),
        (
            r#"<div @click="missing.show()"/>"#,
            "Expected a registered Rust action",
        ),
        (
            r#"<dialog v-model="panel" height="90px"/>"#,
            "width and height",
        ),
    ] {
        project.write("App.rv",&format!("<script lang=\"rust\">#[derive(Default)] struct State {{ panel:bool, active:bool, name:String }} impl State {{ fn tick(&mut self, event:Event) {{}} }}</script>\n<template><window>\n{tag}\n</window></template>"));
        let error = ruvue_backend_ruvis::compile_program(&path).err().unwrap();
        assert!(error.message.contains(msg), "{error}");
        assert_eq!(error.line, 3);
    }
}

#[test]
fn style_profile_expands_shorthands_and_validates_states() {
    let project = Project::new("style-profile");
    let path = project.0.join("App.rv");
    let view = |css: &str| {
        format!(
            r#"<template><window><div class="x"><text>Sample</text></div></window></template>
<style scoped>
.x {{ {css} }}
</style>"#
        )
    };
    project.write("App.rv",&view("margin: -1px 4%; inset: -5px 2px; left: 7px; gap: 4px 8px; flex: 2 1 20%; justify-items: center; justify-self: end; border: 1px solid #abcdef80; overflow: hidden; font-family: sans-serif; text-align: right; white-space: normal; background: var(--missing, #abc)"));
    let code = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
    for value in [
        "inset.left = length(7.0)",
        "inset.top = length(-5.0)",
        "gap.height = length(4.0)",
        "gap.width = length(8.0)",
        "flex_grow = 2.0",
        "AlignSelf::END",
        "ui::Ink::Rgba(2882400128)",
        "ui::TextAlign::Right",
        "Ink::Rgb(11189196)",
    ] {
        assert!(code.contains(value), "{value}");
    }
    project.write(
        "App.rv",
        &view("box-shadow: rgba(0, 0, 0, 0.14) 0 8px 16px, 0 0 2px -1px #0000001f"),
    );
    let layered = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
    project.write(
        "App.rv",
        &view("box-shadow: inset 0 0 0 1px #000, 0 1px #abc, 0 0 0 2px #fff inset"),
    );
    let mixed = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
    assert!(mixed.contains("&[(1.0,ui::Ink::Rgb(0)),(2.0,ui::Ink::Rgb(16777215)),]"));
    assert!(layered.contains("set_box_shadows"));
    for rule in [
        "box-shadow: 0 0 0 1px #000 inset",
        "box-shadow: inset 0 0 0 1px light-dark(#000, #fff), 0 2px #000",
    ] {
        project.write("App.rv", &view(rule));
        let code = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
        assert!(code.contains("inset_shadows:&[&[(1.0,ui::Ink::Rgb(0))"));
    }
    assert!(layered.contains("ui::Shadow{x:0.0,y:8.0,blur:16.0,spread:0.0,color:ui::Ink::Rgba(36)},ui::Shadow{x:0.0,y:0.0,blur:2.0,spread:-1.0,color:ui::Ink::Rgba(31)}"));
    project.write("App.rv",&view("--shade: light-dark(#00000024, #00000047); box-shadow: 0 0 2px light-dark(#0000001f, #0000003d), 0 8px 16px var(--shade)"));
    let themed = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
    for alpha in [31, 61, 36, 71] {
        assert!(themed.contains(&format!("ui::Ink::Rgba({alpha})")));
    }
    project.write("App.rv", &view("inset: 1em; font-size: 13px"));
    assert!(
        ruvue_backend_ruvis::compile_program(&path)
            .unwrap()
            .rust
            .contains("inset.top = length(13.0)")
    );
    for decl in [
        "padding: -2px",
        "inset: 1unknown",
        "grid-template-areas: \"a a\" \"a b\"",
        "grid-template-areas: \"a a\" \"b\"",
        "grid-auto-columns: [line] 20px",
        "grid-column: span -2",
        "grid-row-start: 0",
        "grid-template-columns: [auto] 1fr",
        "overflow: auto hidden scroll",
        "border-color: #aaa #aaa #aaa #aaa #aaa",
        "border-right-color: #aaa #fff",
        "contain: size",
        "float: inline-start",
        "clear: all",
        "text-align: legacy-center",
        "flex-wrap: balance-reverse",
        "flex-wrap: nowrap balance",
        "flex-wrap: balance balance",
        "flex-line-count: 0",
        "flex-line-count: -1",
        "flex-line-count: 2.5",
        "flex-line-count: 65536",
        "flex-line-count: 2 3",
        "border-width: 1px -1px",
        "grid-template-columns: repeat(257, 1fr)",
        "grid-template-columns: repeat(0, 1fr)",
        "box-shadow: 0 0 -1px #000",
        "box-shadow: inset 0 0 1px 1px #000",
        "box-shadow: inset 0 0 0 1px #000 inset",
        "box-shadow: inset 0 0 0 -1px #000",
        "box-shadow: 0 1px #000,",
        "box-shadow: 0 1px #000, inset 0 2px #fff",
        "border: 1px dashed #fff",
        "line-height: -1",
        "line-height: -1px",
        "line-height: -1%",
        "color-scheme: sepia",
        "flex: 1 -2 auto",
        "--a: var(--b); --b: var(--a); color: var(--a)",
    ] {
        project.write("App.rv", &view(decl));
        let err = ruvue_backend_ruvis::compile_program(&path)
            .err()
            .expect(decl);
        assert_eq!(err.line, 3, "{decl}");
    }
    project.write(
        "App.rv",
        &view("--a: var(--b); --b: var(--a); color: var(--a, #fff)"),
    );
    ruvue_backend_ruvis::compile_program(&path).unwrap();
    project.write(
        "App.rv",
        &view("background: #fff").replace("</style>", ".x:hover { color: broken; }</style>"),
    );
    assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
}

#[test]
fn inline_style_requires_known_scalar_slots() {
    let project = Project::new("style-bindings");
    let path = project.0.join("App.rv");
    for expr in [
        "width: missing",
        "width: enabled + size",
        "color: size && enabled",
        "width: size, width: size",
        "width: size +",
    ] {
        project.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">#[derive(Default)] struct State {{ enabled:bool, size:i32 }}</script>
<template><window><div :style="{{ {expr} }}"/></window></template>"#
            ),
        );
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{expr}"
        );
    }
}

#[test]
fn component_boundaries_are_checked_before_emission() {
    let p = Project::new("components");
    let entry = p.0.join("App.rv");
    for (child, usage, why) in [
        (
            "<template><div>{{ secret }}</div></template>",
            "<Item/>",
            "Unknown Rust view field",
        ),
        (
            "<template><div><slot/></div></template>",
            "<Item><template #default>A</template><template #default>B</template></Item>",
            "Duplicate named slot",
        ),
        (
            "<template><div/></template>",
            "<Item><text slot='other'>x</text></Item>",
            "Unknown slot",
        ),
        (
            "<template><div/></template>",
            "<Item ref='first'/><Item ref='first'/>",
            "Declare component refs",
        ),
        (
            "<script lang=\"rust\">use crate::views::Item; type State=i32;</script><template><div><Item/></div></template>",
            "<Item/>",
            "ecurs",
        ),
        (
            r#"<script lang="rust">struct Props { label:String }</script><template><div/></template>"#,
            "<Item/>",
            "Missing prop",
        ),
        (
            r#"<script lang="rust">struct Models { value:String } enum Emit {UpdateValue(String)}</script><template><div/></template>"#,
            "<Item v-model:value='fixed'/>",
            "writable",
        ),
        (
            r#"<script lang="rust">type State=i32; enum Emit { Change(String) }</script><template><div/></template>"#,
            "<Item @change='receive'/>",
            "Expected Bool, got String",
        ),
    ] {
        p.write("Item.rv", child);
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">
use crate::views::Item;
#[derive(Default)] struct State {{ secret:String }}
impl State {{ fn fixed(&self)->String{{self.secret.clone()}} fn receive(&mut self,value:bool){{}} }}
 </script><template><window>{usage}</window></template>"#
            ),
        );
        let error = ruvue_backend_ruvis::compile_program(&entry)
            .err()
            .expect(why);
        assert!(error.message.contains(why), "{why}: {error}");
    }
}
#[test]
fn rust_native_method_receives_only_a_real_event() {
    let p = Project::new("event-snapshot");
    for expr in [
        "text",
        "text($event)",
        "record('fake')",
        "record($event.type)",
        "start",
        "pair",
    ] {
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">
#[derive(Default)] struct State {{}}
impl State {{
 fn record(&mut self, e:Event){{}}
 fn pair(&mut self, e:Event, value:String){{}}
 fn start(&mut self){{}}
 fn text(&mut self, value:String){{}}
}}
</script>
<template><window><button @click="{expr}">Run</button></window></template>"#
            ),
        );
        let error = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
            .err()
            .expect("invalid snapshot binding");
        assert!(error.message.contains("Event"), "{expr}: {}", error.message);
    }
}

#[test]
fn event_path_requires_a_native_method_call_and_typed_destination() {
    let p = Project::new("event-path");
    for expr in [
        "path('fake')",
        "text($event.composedPath())",
        "path($event.composedPath(1))",
    ] {
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">
#[derive(Default)] struct State {{}}
impl State {{
 fn path(&mut self, route:EventPath){{}}
 fn text(&mut self, text:String){{}}
}}
</script>
<template><window><button @click="{expr}">Run</button></window></template>"#
            ),
        );
        let error = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
            .err()
            .expect("invalid path binding");
        assert!(
            error.message.contains("EventPath"),
            "{expr}: {}",
            error.message
        );
    }
}

#[test]
fn event_controls_require_standalone_calls() {
    let p = Project::new("event-controls");
    for expr in [
        "$event.preventDefault(1)",
        "if (state) $event.preventDefault()",
        "if ($event.bubbles) { update(); $event.stopPropagation() }",
        "if ($event.cancelable) $event.preventDefault(); else update()",
        "$event.stopPropagation(); update()",
        "update(); $event.stopImmediatePropagation()",
    ] {
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">#[derive(Default)] struct State {{  }} impl State {{ fn update(&mut self, event:Event) {{}} }}</script>
<template><window><button @click="{expr}">Run</button></window></template>"#
            ),
        );
        let error = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
            .err()
            .expect("expected control diagnostic");
        assert!(
            error.message.contains("standalone"),
            "{expr}: {}",
            error.message
        );
    }
}

#[test]
fn dynamic_native_listener_contract() {
    let p = Project::new("dynamic-native");
    let src = r#"<script lang="rust">#[derive(Default)] struct State { name:String } impl State { fn record(&mut self, event:Event) {} }</script>
<template><window><button @[name].once="record">Target</button></window></template>"#;
    for (before, after, expected) in [
        ("event:Event", "event:bool", "Event"),
        (
            "name:String",
            "name:bool",
            "Expected a string field for the event name",
        ),
        (
            "[name].once",
            "[name].passive.prevent",
            "Invalid dynamic event modifiers",
        ),
    ] {
        p.write("App.rv", &src.replace(before, after));
        let error = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
            .err()
            .expect("expected dynamic listener error");
        assert!(error.message.contains(expected), "{}", error.message);
    }
}

#[test]
fn component_payloads_win_over_native_names() {
    let p = Project::new("component-payloads");
    let entry = p.0.join("App.rv");
    p.write(
        "Item.rv",
        r#"<script lang="rust">type State=i32; enum Emit { Select(i32,bool), Click }
</script><template><button>Choose</button></template>"#,
    );
    for (binding, accepted) in [
        ("@select='both' @click='noop'", true),
        ("v-on:select='first($event)'", true),
        ("v-on='{select:both,click:noop}'", true),
        ("v-on='{select:wrong,select:both}'", true),
        ("v-on='{select:wrong}'", false),
        ("v-on='{click:noop()}'", false),
        ("v-on='{[key]:both}'", false),
        ("v-on='{...listeners}'", false),
        ("@select='wrong'", false),
        ("@click='first'", false),
        ("@click.once='noop'", true),
        ("@click.prevent='noop'", false),
        ("v-on:select.stop.once='both'", false),
    ] {
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">
use crate::views::Item;
type State=i32;
fn both(state:&mut State,id:i32,flag:bool){{}}
fn first(state:&mut State,id:i32){{}}
fn wrong(state:&mut State,id:bool,flag:bool){{}}
fn noop(state:&mut State){{}}
</script><template><window><Item {binding}/></window></template>"#
            ),
        );
        let error = ruvue_backend_ruvis::compile_program(&entry).err();
        if accepted {
            assert!(error.is_none(), "{binding}: {error:?}");
        } else {
            let expected = match binding {
                "v-on='{click:noop()}'" => "v-on expects method references",
                "v-on='{[key]:both}'" | "v-on='{...listeners}'" => "Expected an object literal",
                "@click.prevent='noop'" | "v-on:select.stop.once='both'" => {
                    "require a forwarded DOM event"
                }
                "@click='first'" => "argument",
                _ => "Expected Bool",
            };
            let message = error.unwrap().message;
            assert!(message.contains(expected), "{binding}: {message}");
        }
    }
    p.write(
        "Item.rv",
        r#"<script lang="rust">
#[derive(Default)]
struct State {}
enum Emit { Select(i32,bool) }
</script><template><button>Choose</button></template>"#,
    );
    for handler in ["both", "first($event)", "noop()", "first", "noop"] {
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">
use crate::views::Item;
#[derive(Default)]
struct State {{}}
impl State {{
 fn both(&mut self,id:i32,flag:bool){{}}
 fn first(&mut self,id:i32){{}}
 fn noop(&mut self){{}}
}}
</script><template><window><Item @select="{handler}"/></window></template>"#
            ),
        );
        let error = ruvue_backend_ruvis::compile_program(&entry).err();
        if matches!(handler, "first" | "noop") {
            assert!(error.unwrap().message.contains("supplies 2 arguments"));
        } else {
            assert!(error.is_none(), "{handler}: {error:?}");
        }
    }
}

#[test]
fn require_explicit_component_and_clock_apis() {
    let p = Project::new("contracts");
    for decl in [
        "const a=input(false)",
        "const b=output(0)",
        "const c=model(0)",
        "const d=event<string>()",
        "import { sleep } from 'ruvue/timers'",
    ] {
        p.write(
            "App.rv",
            &format!("<script setup>{decl}</script><template><window/></template>"),
        );
        assert!(
            ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).is_err(),
            "{decl}"
        );
    }
}

#[test]
fn vue_binding_forms_and_source_offsets() {
    let project = Project::new("vue-forms");
    let entry = project.0.join("App.rv");
    project.write(
        "Field.rv",
        r#"<script lang="rust">
struct Props { label:Option<String>, inactive:bool }
struct Models { count:i32 }
enum Emit {UpdateCount(i32)}
</script><template><div :disabled="inactive"><slot name="detail"/></div></template>"#,
    );
    let app = r#"<script lang="rust">
use crate::views::Field;
#[derive(Default)] struct State {n:i32}
impl State {fn changed(&mut self,value:i32){}}
</script><template><window>
<Field inactive v-model:count="n" @update:count="changed">
<template #detail><text>Detail</text></template>
</Field></window></template>"#;
    project.write("App.rv", app);
    let program = ruvue_backend_ruvis::compile_program(&entry).unwrap();
    let contract = program.contracts.values().next().unwrap();
    assert_eq!(contract.models.len(), 1);
    assert!(contract.models["count"].required);
    assert!(!contract.props["label"].required);
    assert_eq!(contract.emits["update:count"], [ValueType::Int]);
    for (from, to, msg) in [
        ("inactive v-model", ":inactive=\"n\" v-model", "Bool"),
        ("v-model:count=\"n\"", "", "Missing prop"),
        (
            "</Field>",
            "<template v-slot:detail><text>x</text></template></Field>",
            "Duplicate named slot",
        ),
        ("value:i32", "value:bool", "Expected Bool"),
        ("#detail", "#typo", "Unknown slot"),
    ] {
        project.write("App.rv", &app.replace(from, to));
        let err = ruvue_backend_ruvis::compile_program(&entry)
            .err()
            .expect(msg);
        assert!(err.message.contains(msg), "{err}");
    }
    let src = "<template><window><div disabled/><div disabled/><Unknown/></window></template>";
    project.write("App.rv", src);
    let err = ruvue_backend_ruvis::compile_program(&entry).err().unwrap();
    assert_eq!(err.byte, src.find("<Unknown").unwrap());
}

#[test]
fn binding_errors_use_the_original_template() {
    let project = Project::new("dynamic-errors");
    let path = project.0.join("App.rv");
    for (body, why) in [
        (
            r#"<div aria-label="First" accessible-label="Other"/>"#,
            "Duplicate attribute",
        ),
        (
            r#"<div aria-label="First" :aria-label="title"/>"#,
            "Duplicate attribute",
        ),
        (
            r#"<div :style="{ flexGrow: 1, 'flex-grow': 2 }"/>"#,
            "Duplicate binding key",
        ),
        (r#"<div v-show="title"/>"#, "Expected Bool"),
        (r#"<div v-on:click="bad("/>"#, "template expression"),
        (r#"<text>{{ count++ }}</text>"#, "event handler"),
        (
            r#"<div v-if="count > missing"/>"#,
            "Unknown Rust view field",
        ),
    ] {
        let src = format!(
            r#"<script lang="rust">#[derive(Default)] struct State {{ title:String, count:i32 }}</script>
<template><window><div disabled v-show="count < 3 && count > 0"/>
{body}</window></template>"#
        );
        project.write("App.rv", &src);
        let err = ruvue_backend_ruvis::compile_program(&path)
            .err()
            .expect(why);
        assert!(err.message.contains(why), "{why}: {err}");
        assert_eq!(
            err.line,
            src[..src.find(body).unwrap()].lines().count() + 1,
            "{err}"
        );
    }
    project.write("App.rv",r#"<script lang="rust">type State=i32;</script><template><window><button @click="absent()">Go</button></window></template>"#);
    assert!(
        ruvue_backend_ruvis::compile_program(&path)
            .err()
            .unwrap()
            .message
            .contains("absent")
    );
}

#[test]
fn rust_keyboard_listener_rejects_retired_positional_signatures() {
    let p = Project::new("keyboard-rust-contract");
    let path = p.0.join("App.rv");
    for edge in ["keydown", "keyup"] {
        for (params, valid) in [
            ("event: KeyboardEvent", true),
            ("key: String", false),
            (
                "key: String, code: String, shift: bool, ctrl: bool, alt: bool, meta: bool, repeat: bool",
                false,
            ),
        ] {
            p.write(
                "App.rv",
                &format!(
                    r#"<script lang="rust">
#[derive(Default)] struct State {{}}
impl State {{ fn handle(&mut self, {params}) {{}} }}
</script>
<template><window><button @{edge}="handle">Go</button></window></template>"#
                ),
            );
            for result in [
                ruvue_backend_ruvis::compile_program(&path),
                ruvue_backend_ruvis::compile_watch(&path, None),
            ] {
                assert_eq!(
                    result.is_ok(),
                    valid,
                    "{edge} {params}: {:?}",
                    result.err().map(|e| e.message)
                );
            }
        }
    }
}

#[test]
fn keyboard_and_semantic_bindings_validate_their_contracts() {
    let p = Project::new("keyboard");
    let path = p.0.join("App.rv");
    let source = |attrs: &str| {
        format!(
            r#"<script lang="rust">
#[derive(Default)] struct State {{ n:i32 }}
impl State {{
 fn run(&mut self,event:Event){{}}
 fn positional(&mut self,key:String,code:String,shift:bool,ctrl:bool,alt:bool,meta:bool,repeat:bool){{}}
 fn needsArg(&mut self,n:i32){{}}
}}
</script>
<template><window><div aria-label="Choose" @click="run" {attrs}/></window></template>"#
        )
    };
    p.write(
        "App.rv",
        &source(r#"role="option" aria-selected="true" v-on:keydown.down.prevent="run""#),
    );
    ruvue_backend_ruvis::compile_program(&path).unwrap();
    for bad in [
        r#"@keydown.prevent="positional""#,
        r#"v-on:keyup="positional""#,
        r#"@keydown.fiction="run""#,
        r#"@keydown.down="run" @keydown.arrow-down.prevent="run""#,
        r#"@keyup.enter="needsArg""#,
        r#"role="checkbox""#,
        r#"role="radio" aria-checked="mixed""#,
        r#"role="button" aria-checked="true""#,
        r#"role="option" aria-expanded="false""#,
        r#"role="combobox" :aria-expanded="n""#,
        r#"role="combobox" aria-expanded="yes""#,
        r#"role="combobox" :aria-valuetext="missing""#,
    ] {
        p.write("App.rv", &source(bad));
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn bound_corner_radius_uses_a_runtime_value_without_class_variants() {
    let project = Project::new("bound-radius");
    let path = project.0.join("App.rv");
    let source = r#"<script lang="rust">#[derive(Default)] struct State { radius:String }</script>
        <template><window><button :style="{ borderRadius: radius }">Apply</button>
        <div :style="{ 'border-radius': radius }"/></window></template>"#;
    project.write("App.rv", source);
    let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let ui = serde_json::to_value(&app.ui).unwrap();
    for node in &ui["nodes"].as_array().unwrap()[1..3] {
        assert!(node["class_fields"].as_array().unwrap().is_empty());
    }
    assert!(app.native_source().contains("\"border-radius\""));
    project.write("App.rv", &source.replace("<div ", "<text "));
    assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
}

#[test]
fn slot_presence_is_resolved_per_instance_before_projection() {
    let project = Project::new("slot-presence");
    let path = project.0.join("App.rv");
    let field = r#"<template>
        <div class="row" :class="{ leading: !!$slots.before }">
            <slot name="before"><text>Fallback</text></slot>
            <text v-if="$slots.before">Separator</text>
            <div v-if="!$slots.default"><text>Empty</text></div>
            <div :class="{ body: $slots.default }"><slot/></div>
        </div>
    </template><style scoped>
        .row { display: flex; font-size: 12px; }
        .leading { font-size: 16px; }
        .body { font-size: 20px; }
    </style>"#;
    project.write("Field.rv", field);
    project.write(
        "App.rv",
        r#"<script lang="rust">use crate::views::Field; type State=i32;</script><template><window>
        <Field/>
        <Field><template #before><text>$</text></template><text>42</text></Field>
    </window></template>"#,
    );
    let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let ui = serde_json::to_value(&app.ui).unwrap();
    let nodes = ui["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 14);
    assert_eq!(nodes[1]["styles"][0]["size"], 12.0);
    assert_eq!(nodes[7]["styles"][0]["size"], 16.0);
    assert_eq!(nodes[12]["styles"][0]["size"], 20.0);
    // Slot presence can share an object with live component bindings.
    let mixed = format!(
        "<script lang=\"rust\">#[derive(Default)] struct State {{ active:bool }}</script>{}",
        field
            .replace(
                "leading: !!$slots.before",
                "leading: !!$slots.before, live: active"
            )
            .replace("</style>", ".live { font-size: 22px; }</style>")
    );
    project.write("Field.rv", &mixed);
    let mixed_ui =
        serde_json::to_value(ruvue_backend_ruvis::compile_program(&path).unwrap().ui).unwrap();
    for i in [1, 7] {
        assert_eq!(
            mixed_ui["nodes"][i]["class_fields"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    for (predicate, dynamic) in [
        ("!!active || !!$slots.before", 1),
        ("$slots.before && active", 7),
        ("!!active || !!$slots.default || !!$slots.before", 1),
        ("$slots.before && active && $slots.default", 7),
        ("!$slots.default && !$slots.before && active", 1),
    ] {
        project.write(
            "Field.rv",
            &mixed.replace("!!$slots.before, live: active", predicate),
        );
        let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let ui = serde_json::to_value(&app.ui).unwrap();
        let plan = &app.behavior.as_ref().unwrap().plan;
        for index in [1, 7] {
            let fields = ui["nodes"][index]["class_fields"].as_array().unwrap();
            let varies = fields
                .iter()
                .filter(|field| slot_values(plan, field) == [false, true])
                .count();
            assert_eq!(varies, usize::from(index == dynamic), "{predicate} {index}");
        }
    }
    project.write("Field.rv", &field.replace("$slots.before", "$slots.typo"));
    let error = ruvue_backend_ruvis::compile_program(&path).err().unwrap();
    assert!(error.message.contains("Unknown slot typo"), "{error}");
}

#[test]
fn image_roles_allow_nested_image_lifecycle_events_only() {
    let project = Project::new("image-role-events");
    let path = project.0.join("App.rv");
    for event in ["", r#"@click="loaded""#] {
        project.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">#[derive(Default)] struct State {{  }} impl State {{ fn loaded(&mut self, event:Event) {{}} fn failed(&mut self, event:Event) {{}} }}</script>
<template><window><div role="img" aria-label="Portrait"><div>
<img src="demo://mark" alt="" aria-hidden="true" @load="loaded" @error="failed" {event}/>
</div></div></window></template>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_program(&path);
        if event.is_empty() {
            result.unwrap();
        } else {
            assert!(result.err().unwrap().message.contains("noninteractive div"));
        }
    }
}

#[test]
fn only_statically_hidden_image_roles_may_decorate_an_image() {
    let project = Project::new("decorative-image");
    let path = project.0.join("App.rv");
    for (wrapper, attrs, body, valid) in [
        (r#"aria-hidden="true""#, "", "", true),
        ("", r#"aria-hidden="true""#, "", true),
        ("", "", "", false),
        (r#":aria-hidden="hidden""#, "", "", false),
        (r#"aria-hidden="false""#, "", "", false),
        (r#"aria-hidden="true""#, r#"@click="activate""#, "", false),
        (r#"aria-hidden="true""#, r#"tabindex="0""#, "", false),
        (r#"aria-hidden="true""#, "", "<button>Open</button>", false),
    ] {
        project.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">#[derive(Default)] struct State {{ hidden:bool }} impl State {{ fn activate(&mut self, event:Event) {{}} }}</script>
<template><window><div role="img" aria-label="Portrait">
<div {wrapper}><div><div role="img" aria-label="Decoration" {attrs}>{body}</div></div></div>
</div></window></template>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_program(&path);
        assert_eq!(
            result.is_ok(),
            valid,
            "{wrapper} {attrs} {body} {:?}",
            result.err()
        );
    }
}

#[test]
fn image_roles_require_a_name_or_decorative_state() {
    let project = Project::new("image-role");
    let path = project.0.join("App.rv");
    for (attributes, content, valid) in [
        (r#"aria-label="More""#, "<div/>", true),
        (r#"aria-hidden="true""#, "", true),
        (r#"aria-hidden="false""#, "", false),
        ("", "", false),
        (r#"aria-label="More""#, "<button>Open</button>", false),
    ] {
        project.write("App.rv", &format!(r#"<template><window><div role="img" {attributes}>{content}</div></window></template>"#));
        let result = ruvue_backend_ruvis::compile_program(&path);
        assert_eq!(result.is_ok(), valid, "{attributes} {content}");
        if let Ok(program) = result {
            assert!(
                program
                    .native_source()
                    .contains("scene.set_image_alt(h, d.label.clone())")
            );
            let ir = program.development_ir("software", "test").unwrap();
            assert_eq!(ir["nodes"][1]["bindings"]["role"], "img");
        }
    }
}

#[test]
fn label_slots_fold_per_call_and_preserve_hidden_markers() {
    let project = Project::new("label-slots");
    let path = project.0.join("App.rv");
    let component = r#"<script lang="rust">#[derive(Default)] struct State { required:bool, target:String, caption:String }</script><template>
        <label :for="target" :aria-label="caption">
            <slot/>
            <div v-if="required || !!$slots.marker" aria-hidden="true">
                <slot name="marker"><text>*</text></slot>
            </div>
        </label>
    </template>"#;
    project.write("Caption.rv", component);
    project.write(
        "App.rv",
        r#"<script lang="rust">use crate::views::Caption; type State=i32;</script><template><window>
        <Caption><text>First</text></Caption>
        <Caption><text>Second</text><template #marker><text>!</text></template></Caption>
        <label>Standalone</label>
    </window></template>"#,
    );
    let load = || {
        let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
        assert!(program.native_source().contains("set_accessibility_hidden"));
        program.development_ir("software", "test").unwrap()
    };
    let ir = load();
    let nodes = ir["nodes"].as_array().unwrap();
    let markers: Vec<_> = nodes
        .iter()
        .filter(|n| n["bindings"]["aria_hidden"].is_array())
        .collect();
    assert_eq!(markers.len(), 2);
    let check = |nodes: Vec<&serde_json::Value>, expected: [[bool; 2]; 2]| {
        let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let plan = &program.behavior.as_ref().unwrap().plan;
        for (node, want) in nodes.into_iter().zip(expected) {
            assert_eq!(slot_values(plan, &node["bindings"]["condition"]), want);
        }
    };
    check(markers, [[false, true], [true, true]]);
    for text in ["First", "Second", "Standalone"] {
        assert!(ir["strings"].as_array().unwrap().iter().any(|s| s == text));
    }
    project.write(
        "Caption.rv",
        &component.replace("required || !!$slots.marker", "$slots.marker && required"),
    );
    let ir = load();
    let markers = ir["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["bindings"]["aria_hidden"].is_array())
        .collect::<Vec<_>>();
    assert_eq!(markers.len(), 2);
    check(markers, [[false, false], [false, true]]);
    project.write(
        "Caption.rv",
        &component.replace("$slots.marker", "$slots.missing"),
    );
    assert!(
        ruvue_backend_ruvis::compile_program(&path)
            .err()
            .unwrap()
            .message
            .contains("Unknown slot missing")
    );
}

#[test]
fn paint_variants_share_inherited_style_keys() {
    let project = Project::new("inherited");
    project.write("App.rv", r#"<script lang="rust">#[derive(Default)] struct State { enabled:bool }</script>
<template>
  <window>
    <div :class="{ a: enabled, b: enabled, c: enabled, d: enabled, e: enabled, f: enabled }">
      <div :class="{ a: enabled, b: enabled, c: enabled, d: enabled, e: enabled, f: enabled, g: enabled, h: enabled }"/>
    </div>
  </window>
</template>
<style scoped>
.a { background: #aaa; }
.b { border: 1px solid #ccc; }
.c { border-radius: 3px; }
.d { opacity: 0.5; }
.e { padding: 1px; }
.f { margin: 1px; }
.g { height: 5px; }
.h { width: 6px; }
</style>"#);
    ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).unwrap();
}

#[test]
fn native_form_metadata_is_typed_and_scoped_to_fields() {
    let example =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/key-route/Fields.rv");
    let program = ruvue_backend_ruvis::compile_program(&example).unwrap();
    let links = &serde_json::to_value(&program).unwrap()["links"];
    assert_eq!(
        links[1]["placeholder"],
        serde_json::json!([true, "rvView2"])
    );
    assert_eq!(links[2]["readonly"], serde_json::json!([false, "true"]));
    assert_eq!(links[3]["invalid"], serde_json::json!([true, "rvView5"]));
    let project = Project::new("field-metadata");
    let path = project.0.join("App.rv");
    let source = fs::read_to_string(example).unwrap();
    for (from, to, expected) in [
        (
            ":readonly=\"locked\"",
            ":readonly=\"hint\"",
            "Expected Bool",
        ),
        (
            ":placeholder=\"hint\"",
            ":placeholder=\"absent\"",
            "Unknown Rust view",
        ),
        (
            ":aria-invalid=\"locked\"",
            ":aria-invalid=\"hint\"",
            "Expected Bool",
        ),
        (" readonly", " readonly=\"false\"", "Use bare readonly"),
        (
            "aria-invalid=\"false\"",
            "aria-invalid=\"maybe\"",
            "Expected true or false",
        ),
        (
            "role=\"combobox\"",
            "role=\"button\"",
            "aria-invalid requires input, combobox, checkbox, radio or radiogroup",
        ),
        (
            " readonly",
            " readonly v-bind:readonly=\"locked\"",
            "Duplicate readonly",
        ),
    ] {
        project.write("App.rv", &source.replace(from, to));
        let error = ruvue_backend_ruvis::compile_program(&path)
            .err()
            .expect(expected);
        assert!(error.message.contains(expected), "{error}");
    }
}

#[test]
fn inline_vectors_validate_the_path_before_emission() {
    let project = Project::new("vectors");
    let path = project.0.join("App.rv");
    let src = include_str!("fixtures/key-route/Vector.rv");
    project.write("App.rv", src);
    assert!(
        ruvue_backend_ruvis::compile_program(&path)
            .unwrap()
            .rust
            .contains("ui::Image::svg")
    );
    for bad in [
        src.replace("0 0 20 20", "0 0 -1 20"),
        src.replace("M5", "nope"),
        src.replace("currentColor", "url(image)"),
        src.replace("<path", "<path onload=\"action()\""),
        src.replace("</svg>", "<script/></svg>"),
    ] {
        project.write("App.rv", &bad);
        assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
    }
}

#[test]
fn vector_templates_retain_current_color_for_inline_updates() {
    let project = Project::new("vector-ink");
    let path = project.0.join("App.rv");
    let src = include_str!("fixtures/key-route/Vector.rv")
        .replace(
            "<template>",
            r##"<script lang="rust">#[derive(Default)] struct State { ink:String }</script><template>"##,
        )
        .replace("<svg ", r#"<div :style="{ color: ink }"><svg "#)
        .replace("</svg>", "</svg></div>");
    project.write("App.rv", &src);
    let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let ir = program.development_ir("software", "test").unwrap();
    let vector = ir["nodes"][2]["bindings"]["vector"].as_str().unwrap();
    assert!(vector.contains("currentColor"));
    assert!(
        program
            .native_source()
            .contains(&format!("vector:Some({vector:?})"))
    );
}

#[test]
fn switch_change_validates_listener_and_model() {
    let project = Project::new("switch-change");
    let path = project.0.join("App.rv");
    let src = r#"<script lang="rust">#[derive(Default)] struct State { flag:bool } impl State { fn changed(&mut self, event:Event) {} }</script>
<template><window><input type="checkbox" role="switch" aria-label="Toggle" v-model="flag" @change="changed"/></window></template>"#;
    project.write("App.rv", src);
    ruvue_backend_ruvis::compile_program(&path).unwrap();
    for bad in [
        src.replace("event:Event", "value:bool"),
        src.replace("event:Event", "value:String"),
        src.replace("flag:bool", "flag:i32"),
        src.replace("@change=\"changed\"", "@change=\"missing\""),
    ] {
        project.write("App.rv", &bad);
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{bad}"
        );
    }
    for script in [r#"<script lang="rust">
#[derive(Default)]
struct State { flag:bool }
impl State { fn changed(&mut self,value:bool){self.flag=value;} }
</script>"#]
    {
        for listener in [
            "@change",
            "v-on:change",
            "@change.once",
            r#"@click="changed" @change"#,
        ] {
            let old = format!(
                r#"{script}
<template><window><switch v-model="flag" {listener}="changed"/></window></template>"#
            );
            project.write("App.rv", &old);
            let Err(error) = ruvue_backend_ruvis::compile_program(&path) else {
                panic!("accepted obsolete {old}");
            };
            assert!(
                error.to_string().contains("event.target.checked"),
                "{error}"
            );
        }
    }
}

#[test]
fn signed_outline_offsets_preserve_layout() {
    let project = Project::new("outline");
    let path = project.0.join("App.rv");
    let src = r#"<template><window><div class="target"/></window></template>
<style scoped>
.target { --ink: light-dark(#000, #fff); width: 80px; }
.target:focus-visible { outline: 2px solid var(--ink); outline-offset: -2px; }
</style>"#;
    project.write("App.rv", src);
    let code = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
    assert!(code.contains("Some((2.0,ui::Ink::Rgb(16777215)))"));
    assert!(code.contains("Some((2.0,ui::Ink::Rgb(0)))"));
    for offset in ["", "outline-offset: 0px;", "outline-offset: 0;"] {
        project.write("App.rv", &src.replace("outline-offset: -2px;", offset));
        let code = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
        assert!(code.contains("outer_outlines:&[None,Some((2.0,"));
    }
    for offset in ["1.5", "-1.5", "-4.0"] {
        project.write("App.rv", &src.replace("-2px", &format!("{offset}px")));
        let code = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
        assert!(code.contains(&format!("outline_offsets:&[0.0,{offset},")));
        assert!(code.contains("set_outline_offset(h, offset)"));
    }
    for bad in [
        src.replace("-2px", "1%"),
        src.replace("-2px", "invalid"),
        src.replace("solid", "double"),
    ] {
        project.write("App.rv", &bad);
        assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
    }
}

#[test]
fn wrapping_text_shares_only_an_in_flow_block_context() {
    let project = Project::new("text-flow");
    for (parent, rule, expected) in [
        ("block", "", Some("Display::Block")),
        ("block", "display: flex", Some("Display::Flex")),
        ("block", "display: grid", Some("Display::Grid")),
        ("block", "display: none", Some("Display::None")),
        ("block", "white-space: nowrap", None),
        ("block", "position: absolute", None),
        ("block", "contain: layout", None),
        ("block", "float: right", None),
        ("flex", "", None),
        ("grid", "", None),
    ] {
        project.write("App.rv",&format!(r#"<template><window class="page"><text class="copy">Content</text></window></template>
<style scoped>.page {{ display: {parent}; white-space: normal; }} .copy {{ color: #222; {rule} }}</style>"#));
        let ui = ruvue_backend_ruvis::compile_static(&project.0.join("App.rv")).unwrap();
        let data = serde_json::to_value(ui).unwrap();
        let layout = &data["nodes"][1]["styles"][0]["layout"];
        assert_eq!(
            layout["display"].as_str(),
            expected,
            "{parent} {rule}: {layout}"
        );
    }
}

#[test]
fn grouped_roles_tab_stops_and_progress_validate_semantic_bindings() {
    let project = Project::new("group-roles");
    let path = project.0.join("App.rv");
    let compile = |content: &str| {
        project.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">#[derive(Default)] struct State {{ checked:String, active:bool, value:i32, direction:String }} impl State {{ fn select(&mut self) {{}} }}</script>
<template><window>{content}</window></template>"#
            ),
        );
        ruvue_backend_ruvis::compile_program(&path)
    };
    compile(
        r#"<div role="tablist" aria-label="Pages" @click="select()" @focusin="select()">
        <button role="tab" aria-selected="true">Home</button>
        <button role="tab" disabled>Locked</button>
    </div>"#,
    )
    .unwrap();

    let program = compile(r#"
        <div role="tablist" aria-label="Pages" :aria-orientation="direction">
          <div role="tab" aria-label="One" :aria-selected="active" :tabindex="active ? 0 : -1" @click="select()"/>
          <div role="tab" aria-label="Two" aria-selected="false" tabindex="-1" @click="select()"/>
        </div>
        <div role="radiogroup" aria-label="Delivery" aria-orientation="horizontal">
          <div role="radio" aria-label="Mail" aria-checked="true" :tabindex="0" @click="select()"/>
        </div>
        <div role="checkbox" aria-label="First" aria-checked="mixed" @click="select()"/>
        <div role="checkbox" aria-label="Second" :aria-checked="checked" @click="select()"/>
        <div role="checkbox" aria-label="Third" :aria-checked="active ? 'mixed' : 'false'" @click="select()"/>
        <div role="progressbar" aria-label="Progress" :aria-valuemin="0" :aria-valuemax="100" :aria-valuenow="value"/>
        <div role="progressbar" aria-label="Pending" aria-valuetext="Starting"/>
        <div role="progressbar" aria-label="Offset" aria-valuemin="-10" :aria-valuemax="value" aria-valuenow="0.5"/>
        <div role="separator" aria-orientation="horizontal"/>
        <div role="separator" :aria-orientation="direction"/>
    "#).unwrap();
    let model = serde_json::to_value(&program).unwrap();
    let links = model["links"].as_array().unwrap();
    assert_eq!(
        links[1]["orientation"],
        serde_json::json!([true, "rvView0"])
    );
    assert_eq!(links[3]["tab_index"], serde_json::json!([false, "-1"]));
    assert_eq!(links[6]["checked"], serde_json::json!([false, "mixed"]));
    assert_eq!(links[7]["checked"], serde_json::json!([true, "rvView3"]));
    assert_eq!(links[9]["value_min"], serde_json::json!([false, "0"]));
    assert_eq!(links[9]["value_max"], serde_json::json!([false, "100"]));
    assert_eq!(links[9]["value_now"], serde_json::json!([true, "rvView5"]));
    assert_eq!(
        links[12]["orientation"],
        serde_json::json!([false, "horizontal"])
    );
    assert_eq!(
        links[13]["orientation"],
        serde_json::json!([true, "rvView7"])
    );
    for attrs in [
        r#"role="tab" @click="select()""#,
        r#"role="tablist" aria-orientation="diagonal""#,
        r#"role="separator" aria-orientation="diagonal""#,
        r#"role="separator" :aria-orientation="missing""#,
        r#"role="separator" @click="select()""#,
        r#"role="radiogroup" :aria-orientation="missing""#,
        r#"role="radiogroup" aria-checked="true""#,
        r#"role="radio" :aria-checked="checked" @click="select()""#,
        r#"role="radio" :aria-checked="'mixed'" @click="select()""#,
        r#"role="tablist" :aria-orientation="'diagonal'""#,
        r#"role="tablist" tabindex="0""#,
        r#"role="button" @click="select()" tabindex="1""#,
        r#"role="button" @click="select()" :tabindex="2""#,
        r#"role="button" @click="select()" :tabindex="direction""#,
        r#"role="button" @click="select()" aria-valuenow="0""#,
        r#"role="progressbar" aria-valuenow="NaN""#,
        r#"role="progressbar" :aria-valuenow="missing""#,
        r#"role="progressbar" aria-valuemin="10" :aria-valuemax="10""#,
        r#"role="progressbar" aria-valuenow="-1""#,
        r#"role="progressbar" aria-valuenow="101""#,
        r#"role="progressbar" aria-valuenow="5" :aria-valuenow="value""#,
        r#"role="progressbar" aria-orientation="vertical""#,
    ] {
        assert!(
            compile(&format!(r#"<div aria-label="Demo" {attrs}/>"#)).is_err(),
            "{attrs}"
        );
    }
}

#[test]
fn anchored_popovers_and_disclosure_semantics_compile_without_conflating_state() {
    let project = Project::new("disclosure-menu");
    let path = project.0.join("App.rv");
    let compile = |body: &str| {
        project.write(
            "App.rv",
            &format!(
                r#"
<script lang="rust">#[derive(Default)] struct State {{ opened:bool, locked:bool, target:String }} impl State {{ fn toggle(&mut self, event:Event) {{}} }}</script>
<template><window>{body}</window></template>"#
            ),
        );
        ruvue_backend_ruvis::compile_program(&path)
    };
    let program = compile(r#"
<div aria-label="Actions" @click="toggle" aria-haspopup="menu" :aria-expanded="opened" :aria-controls="target"/>
<dialog popover="auto" v-model="opened" width="138px" height="110px" gap="0px">
  <div role="menu" id="commands" aria-label="Commands">
    <div role="group" aria-label="Edit">
      <div role="menuitem" aria-label="Paste" @click="toggle" :aria-disabled="locked"/>
      <div role="separator"/>
      <div role="menuitemcheckbox" aria-label="Pin" @click="toggle" :aria-checked="locked" :aria-expanded="opened"/>
      <div role="menuitemradio" aria-label="Small" @click="toggle" aria-checked="true"/>
    </div>
  </div>
</dialog>
<div role="button" aria-label="Details" @click="toggle" :aria-expanded="'false'" aria-controls="panel" aria-disabled="true"/>
<div id="panel"/>
"#).unwrap();
    let data = serde_json::to_value(&program).unwrap();
    let links = &data["links"];
    assert_eq!(links[1]["expanded"], serde_json::json!([true, "rvView0"]));
    assert_eq!(links[1]["controls"], serde_json::json!([true, "rvView1"]));
    assert_eq!(links[1]["has_popup"], true);
    assert_eq!(
        links[2]["popup"],
        serde_json::json!(["rvView2", 138, 110, true])
    );
    assert_eq!(links[2]["popup_gap"], 0);
    assert_eq!(
        links[5]["aria_disabled"],
        serde_json::json!([true, "rvView3"])
    );
    assert!(links[5]["disabled"].is_null());
    assert_eq!(links[6]["role"], "separator");
    assert_eq!(links[7]["expanded"], serde_json::json!([true, "rvView5"]));
    assert_eq!(links[7]["checked"], serde_json::json!([true, "rvView4"]));
    assert!(
        program
            .native_source()
            .contains(r#"role:Some("menuitemcheckbox"),state:Some((true, "rvView4"))"#)
    );
    assert_eq!(links[9]["expanded"], serde_json::json!([false, "false"]));
    let matched = compile(r#"<div aria-label="Open" @click="toggle"/><dialog popover="auto" v-model="opened" width="100%" height="40px"/>"#).unwrap();
    let matched = serde_json::to_value(&matched).unwrap();
    assert_eq!(
        matched["links"][2]["popup"],
        serde_json::json!(["rvView0", 0, 40, true])
    );
    assert!(matched["links"][2]["popup_gap"].is_null());
    for attrs in [
        r#"width="0px" popover="auto""#,
        r#"width="50%" popover="auto""#,
        r#"width="auto" popover="auto" placement="invalid""#,
        r#"width="50px" autofocus"#,
        r#"width="50px" placement="above-center""#,
        r#"width="50px" popover="auto" :placement="absent""#,
        r#"width="100%""#,
        r#"width="40px" gap="1px""#,
        r#"width="100%" popover="auto" gap="-1px""#,
        r#"width="100%" popover="auto" gap="4em""#,
    ] {
        assert!(
            compile(&format!(
                r#"<dialog v-model="opened" height="40px" {attrs}/>"#
            ))
            .is_err(),
            "{attrs}"
        );
    }
    // A group may observe a bubbling key without becoming a button or a Tab stop.
    compile(r#"<div aria-label="Example" role="group" @click="toggle" @keydown.enter.prevent="toggle"><button>Child</button></div>"#).unwrap();
    for index in ["0", "-1"] {
        let item = compile(&format!(
            r#"<div role="listitem" tabindex="{index}" aria-labelledby="title" aria-describedby="body" @keydown.enter="toggle"><div id="title">Saved</div><div id="body">Document</div></div>"#
        )).unwrap();
        for role in ["none", "presentation"] {
            let sentinel = compile(&format!(
                r#"<div role="{role}" tabindex="{index}" aria-hidden="true"/>"#
            ))
            .unwrap();
            assert_eq!(
                serde_json::to_value(sentinel).unwrap()["links"][1]["role"],
                role
            );
        }
        let value = serde_json::to_value(&item).unwrap();
        let link = &value["links"][1];
        assert_eq!(link["role"], "listitem");
        assert_eq!(link["tab_index"][1], index);
        assert!(link["click"].is_null());
    }
    assert!(compile(r#"<div role="listitem" tabindex="1"/>"#).is_err());
    // A menu may listen for bubbling clicks without acquiring button semantics.
    let menu = compile(r#"<div aria-label="Example" role="menu" @click="toggle"/>"#).unwrap();
    let links = &serde_json::to_value(&menu).unwrap()["links"];
    assert_eq!(links[1]["role"], "menu");
    assert!(links[1]["tab_index"].is_null());
    assert!(compile(r#"<button role="menu">Invalid</button>"#).is_err());
    for attrs in [
        r#"role="separator" @click="toggle""#,
        r#"role="group" @click="toggle" tabindex="1""#,
        r#"role="menuitem""#,
        r#"role="menuitemcheckbox" @click="toggle""#,
        r#"role="menuitemradio" @click="toggle" aria-checked="mixed""#,
        r#"role="button" @click="toggle" aria-controls="a b""#,
        r#"role="button" @click="toggle" :aria-controls="missing""#,
        r#"role="button" @click="toggle" aria-expanded="unknown""#,
        r#"role="button" @click="toggle" aria-pressed="mixed""#,
        r#"role="listitem" @click="toggle""#,
        r#"role="navigation" tabindex="0""#,
        r#"role="button" @click="toggle" aria-current="other""#,
        r#"role="separator" aria-pressed="true""#,
        r#"role="button" @click="toggle" :aria-pressed="target""#,
        r#"role="button" @click="toggle" aria-haspopup="dialog""#,
        r#"role="button" @click="toggle" aria-disabled="yes""#,
        r#"role="menuitem" @click="toggle" :aria-disabled="target""#,
    ] {
        assert!(
            compile(&format!(r#"<div aria-label="Example" {attrs}/>"#)).is_err(),
            "{attrs}"
        );
    }
}

#[test]
fn field_id_references_and_required_state_are_typed() {
    let project = Project::new("field-refs");
    let path = project.0.join("App.rv");
    let compile = |attrs: &str| {
        project.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">#[derive(Default)] struct State {{ value:String, hints:String, mandatory:bool }}</script>
<template><window><input v-model="value" {attrs}/><text id="name">Name</text></window></template>"#
            ),
        );
        ruvue_backend_ruvis::compile_program(&path)
    };
    let app = compile(
        r#"aria-labelledby="name" :aria-describedby="hints" required :aria-required="mandatory" :aria-invalid="'false'""#,
    )
    .unwrap();
    let data = serde_json::to_value(&app).unwrap();
    let field = &data["links"][1];
    assert_eq!(field["labelled_by"], serde_json::json!([false, "name"]));
    assert_eq!(field["described_by"], serde_json::json!([true, "rvView1"]));
    assert_eq!(field["required"], serde_json::json!([false, "true"]));
    assert_eq!(field["invalid"], serde_json::json!([false, "false"]));
    assert_eq!(field["aria_required"], serde_json::json!([true, "rvView2"]));
    for attrs in [
        r#"required="false""#,
        r#"aria-required="sometimes""#,
        r#"aria-labelledby=" ""#,
        r#"aria-describedby=" ""#,
        r#"aria-describedby="hint" :aria-describedby="hints""#,
    ] {
        assert!(
            compile(&format!(r#"aria-label="Name" {attrs}"#)).is_err(),
            "{attrs}"
        );
    }
}

#[test]
fn supplied_models_accept_read_only_values_without_aliasing_them() {
    let t = Project::new("controlled");
    t.write(
        "Edit.rv",
        r#"<script lang="rust">struct Models {text:String} enum Emit {UpdateText(String)}</script>
<template><input v-model="text" aria-label="Text"/></template>"#,
    );
    let app = r#"<script lang="rust">
use crate::views::Edit;
#[derive(Default)] struct State {name:String}
impl State {fn value(&self)->String {self.name.clone()} fn update(&mut self,next:String){self.name=next;}}
</script><template><window><Edit :text="value" @update:text="update"/></window></template>"#;
    let entry = t.0.join("App.rv");
    t.write("App.rv", app);
    ruvue_backend_ruvis::compile_program(&entry).unwrap();
    for (from, to, why) in [
        (" :text=", " v-model:text=", "writable"),
        (" :text=", r#" v-model:text="name" :text="#, "Duplicate"),
        ("next:String", "next:bool", "Expected Bool"),
    ] {
        t.write("App.rv", &app.replace(from, to));
        let err = ruvue_backend_ruvis::compile_program(&entry)
            .err()
            .expect(why);
        assert!(err.message.contains(why), "{err}");
    }
}

#[test]
fn keyed_projection_rejects_a_script_child() {
    let p = Project::new("script-child");
    p.write(
        "Item.rv",
        r#"<script setup>const name=ref(1)</script><template><text>{{name}}</text></template>"#,
    );
    p.write(
        "App.rv",
        r#"<script lang="rust">use crate::views::Item; type State=i32;</script>
        <template><window><Item/></window></template>"#,
    );
    let error = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
        .err()
        .unwrap();
    assert!(error.message.contains("Only <script"), "{error:?}");
}

#[test]
fn image_sources_are_package_scoped_and_checked_before_generation() {
    let project = Project::new("image-scope");
    let path = project.0.join("App.rv");
    let compile = |attrs: &str| {
        project.write("App.rv", &format!(r#"<template><window width="100px" height="100px"><img {attrs}/></window></template>"#));
        ruvue_backend_ruvis::compile_program(&path)
    };
    project.write(
        "mark.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="20"/>"#,
    );
    fs::create_dir_all(project.0.join("assets")).unwrap();
    fs::copy(project.0.join("mark.svg"), project.0.join("assets/a b.svg")).unwrap();
    for uri in ["asset:///a%20b.svg", "/assets/a%20b.svg", "@assets/a b.svg"] {
        let program = compile(&format!(r#"src="{uri}" alt="Mark""#)).unwrap();
        assert!(
            program
                .sources
                .contains(&project.0.join("assets/a b.svg").canonicalize().unwrap())
        );
    }
    for uri in [
        "asset://host/a.svg",
        "asset:///../mark.svg",
        "asset:///%2e%2e/mark.svg",
        "file:///mark.svg",
        "C://mark.svg",
    ] {
        assert!(compile(&format!(r#"src="{uri}" alt="Mark""#)).is_err());
    }
    let program = compile(r#"src="./mark.svg" alt="Mark" width="20px""#).unwrap();
    assert!(
        program
            .sources
            .contains(&project.0.join("mark.svg").canonicalize().unwrap())
    );
    for attrs in [
        r#"alt="Missing""#,
        r#"src="./absent.png""#,
        r#"src="@assets/../mark.svg""#,
        r#"src="FILE://mark.svg""#,
        r#"src="mark.svg""#,
    ] {
        assert!(compile(attrs).is_err(), "{attrs}");
    }
    assert!(compile(r#"src="custom://mark""#).is_ok());
    fs::create_dir_all(project.0.join("theme")).unwrap();
    project.write("theme/mark.svg", "<svg/>");
    project.write("theme/site.css",".icon { background-image:url(./mark.svg); background-repeat:no-repeat; background-size:cover; }");
    project.write("App.rv",r#"<template><window width="100px" height="100px"><div class="icon"/></window></template><style src="./theme/site.css"></style>"#);
    let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
    assert!(
        program
            .sources
            .contains(&project.0.join("theme/mark.svg").canonicalize().unwrap())
    );
    assert!(
        !program
            .sources
            .contains(&project.0.join("mark.svg").canonicalize().unwrap())
    );
}

#[test]
fn font_rules_resolve_from_the_stylesheet_and_reject_ambiguous_faces() {
    let project = Project::new("font-sheet");
    let path = project.0.join("App.rv");
    fs::create_dir_all(project.0.join("theme")).unwrap();
    project.write("theme/brand.ttf", "placeholder");
    project.write("App.rv",r#"<template><window width="100px" height="100px"><div>test</div></window></template><style src="./theme/site.css"></style>"#);
    project.write(
        "theme/site.css",
        "@font-face{font-family:Brand;src:url(brand.ttf)}div{font-family:Brand, sans-serif}",
    );
    let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
    assert!(
        program
            .sources
            .contains(&project.0.join("theme/brand.ttf").canonicalize().unwrap())
    );
    for bad in [
        "@font-face{font-family:A;src:url(demo://bad);font-weight:100 300}@font-face{font-family:B;src:url(demo://ok);font-weight:100 900}div{font-family:A,B;font-weight:650}",
        "@font-face{font-family:A;src:url(demo://ok),url(file:///secret.ttf)}",
        "@font-face{font-family:A;src:url(demo://a);font-weight:100 650}@font-face{font-family:a;src:url(demo://b);font-weight:650 900}",
        "@font-face{font-family:Brand;src:url(file:///secret.ttf)}",
        "@font-face{font-family:Brand;src:url(https://pw@example.org/a.ttf)}",
        "@font-face{font-family:Brand;src:url(asset:///../a.ttf)}",
        "@font-face{font-family:Brand;src:url(demo://one)}@font-face{font-family:brand;src:url(demo://two)}",
    ] {
        project.write("App.rv",&format!(r#"<template><window width="100px" height="100px"><div/></window></template><style>{bad}</style>"#));
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn image_styles_validate_fit_and_position() {
    let project = Project::new("image-style");
    for fit in ["fill", "contain", "cover", "none", "scale-down", "crop"] {
        project.write("App.rv", &format!(r#"<template><window width="100px" height="100px"><img src="demo://mark" class="photo"/></window></template>
<style scoped>.photo {{ object-fit: {fit}; object-position: bottom right; border-radius: 50%; }}</style>"#));
        let result = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv"));
        assert_eq!(result.is_ok(), fit != "crop", "{fit}: {:?}", result.err());
    }
}

#[test]
fn inline_fragments_share_one_text_leaf_and_keep_role_and_style_metadata() {
    let project = Project::new("phrasing");
    let path = project.0.join("App.rv");
    project.write("App.rv",r##"<script lang="rust">#[derive(Default)] struct State { title:String } impl State { fn open(&mut self, event:Event) {} }</script>
<template>
  <window class="page">
    <h2>Introduction</h2>
    <p class="line">Hello <span class="alt"><span class="weight">{{ title }}</span></span><br/>Again</p>
    <hr/>
    <a href="#chapter" @click="open">Jump</a>
  </window>
</template>
<style scoped>
.page { font-size: 16px; }
.line { margin: 0; overflow-x: clip; }
.alt { color: #123456; font-style: italic; }
a:any-link[href] { color: #135790; }
.weight { font-weight: bold; }
</style>"##);
    let p = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let ir = p.development_ir("software", "inspect").unwrap();
    let nodes = ir["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 8);
    assert_eq!(nodes[1]["bindings"]["role"], "h2");
    let overflow = |i: usize| &ir["styles"][nodes[i]["styles"][0].as_u64().unwrap() as usize]["visible_overflow"];
    assert_eq!(overflow(1), &serde_json::json!([true, true]));
    assert_eq!(overflow(3), &serde_json::json!([false, true]));
    assert_eq!(overflow(4), &serde_json::json!([true, true]));
    let text = &nodes[4];
    assert_eq!(text["parent"], 3);
    assert_eq!(
        text["bindings"]["runs"],
        serde_json::json!([[0, "Hello "], [1, "rvView0"], [2, ""], [0, "Again"]])
    );
    let paint = &ir["styles"][text["styles"][0].as_u64().unwrap() as usize]["runs"];
    assert_eq!(
        paint[1],
        serde_json::json!([
            16.0,
            700,
            0x123456,
            false,
            true,
            false,
            [[], null, false, false],
            [0.0, [], []],
            [null, null]
        ])
    );
    assert_eq!(nodes[5]["bindings"]["role"], "separator");
    assert_eq!(nodes[6]["bindings"]["role"], "link");
    assert_eq!(
        ir["styles"][nodes[6]["styles"][0].as_u64().unwrap() as usize]["color"],
        0x135790
    );
    assert_eq!(nodes[6]["bindings"]["href"], "#chapter");
    assert!(p.native_source().contains("set_text_runs"));
    assert!(p.native_source().contains("Role::Heading(2)"));
}

#[test]
fn invalid_phrasing_fails_before_layout() {
    let project = Project::new("bad-phrasing");
    project.write(
        "App.rv",
        "<template><window><p><span id='title'>Title</span> body</p></window></template>",
    );
    assert!(ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).is_ok());
    for (content, why) in [
        ("<p>Text <div>Block</div></p>", "Mixed inline"),
        ("<hr>Invalid</hr>", "hr must be empty"),
        ("<p><br>Invalid</br></p>", "br must be empty"),
        ("<a>Invalid</a>", "href"),
        (
            "<button><a href='url'>Nested</a></button>",
            "interactive descendants",
        ),
        (
            "<p><span id='bad' tabindex='0'>Bad</span></p>",
            "static classes",
        ),
    ] {
        project.write(
            "App.rv",
            &format!("<template><window>{content}</window></template>"),
        );
        let diagnostic = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv"))
            .err()
            .unwrap();
        assert!(diagnostic.message.contains(why), "{diagnostic}");
    }
}

#[test]
fn css_dependencies_expand_in_place_and_keep_diagnostic_origins() {
    let p = Project::new("cascade");
    p.write("leaf.css", ".item { width: 42px }");
    p.write("left.css", r#"@import "leaf.css"; .item { width: 12px }"#);
    p.write("nested/right.css", r#"@import "../leaf.css";"#);
    let src = r#"<template><window><div class="item"/></window></template>
<style src="left.css"></style>
<style scoped>@import "./nested/right.css";</style>"#;
    p.write("App.rv", src);
    let c = ruvue_compiler::compile(src, &p.0).unwrap();
    assert_eq!(
        c.styles
            .iter()
            .map(|s| s.values[0].source.as_str())
            .collect::<Vec<_>>(),
        ["42px", "12px", "42px"]
    );
    assert_eq!(
        c.styles.iter().map(|s| s.scope).collect::<Vec<_>>(),
        [None, None, Some(0)]
    );
    assert_eq!(c.setup.files.len(), 3);
    p.write("leaf.css", "\n.item {\n bad-key: 7px;\n}");
    let err = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
        .err()
        .unwrap();
    assert_eq!(err.line, 3);
    assert!(format!("{err:?}").contains("leaf.css"));
    p.write("leaf.css", r#"@import "left.css";"#);
    let err = ruvue_compiler::compile(src, &p.0).err().unwrap().message;
    assert!(err.contains("cycle") && err.contains("left.css") && err.contains("leaf.css"));
}

#[test]
fn stylesheet_boundaries_fail_closed() {
    let p = Project::new("imports");
    p.write("outside.css", ".x{height:1px}");
    p.write("nested/Cargo.toml", "[package]");
    for style in [
        r#"<style src="../outside.css"></style>"#,
        r#"<style src="a.css">.x{}</style>"#,
        r#"<style>@import "https://example.org/a.css";</style>"#,
        r#"<style>.x{} @import "a.css";</style>"#,
        r#"<style>@import "a.css" screen;</style>"#,
        "<style>.x{height:2px !important bogus}</style>",
        "<style>@layer base, theme{.x{}}</style>",
    ] {
        let s = format!("<template><window/></template>{style}");
        assert!(
            ruvue_compiler::compile(&s, &p.0.join("nested")).is_err(),
            "{style}"
        );
    }
}

#[test]
fn resolver_applies_the_same_boundaries_to_every_file_kind() {
    use ruvue_compiler::{PackagePaths, Resolver, ResourceKind};
    let p = Project::new("resource-paths");
    for sub in ["src", "assets", "shared"] {
        fs::create_dir_all(p.0.join(sub)).unwrap();
    }
    let root = p.0.canonicalize().unwrap();
    let mut scope = PackagePaths::new(root.clone());
    scope.aliases.insert("ui".into(), root.join("shared"));
    let resolver = Resolver::packages(BTreeMap::from([("local".into(), scope)]));
    for (kind, ext) in [
        (ResourceKind::Component, "rv"),
        (ResourceKind::Component, "vue"),
        (ResourceKind::Component, "ruvue"),
        (ResourceKind::Style, "css"),
        (ResourceKind::Image, "svg"),
        (ResourceKind::Font, "ttf"),
        (ResourceKind::Font, "otf"),
    ] {
        for (prefix, dir) in [("@", "src"), ("@assets", "assets"), ("ui", "shared")] {
            let name = format!("file.{ext}");
            let file = root.join(dir).join(&name);
            fs::write(&file, "").unwrap();
            if dir == "assets" {
                for uri in [format!("asset:///{name}"), format!("/assets/{name}")] {
                    let resolved = resolver.resolve(&root, kind, &uri);
                    if matches!(kind, ResourceKind::Image | ResourceKind::Font) {
                        let target = resolved.unwrap();
                        assert_eq!(
                            resolver
                                .package(&target)
                                .unwrap()
                                .resource_key(&target)
                                .unwrap(),
                            format!("@assets/{name}")
                        );
                    } else {
                        assert!(resolved.is_err())
                    }
                }
            }
            for path in [format!("{prefix}/{name}"), format!("./{dir}/{name}")] {
                assert_eq!(resolver.resolve(&root, kind, &path).unwrap(), file);
            }
            assert_eq!(
                resolver
                    .resolve(&root.join("nested"), kind, &format!("../{dir}/{name}"))
                    .unwrap(),
                file
            );
            for path in [
                format!("{prefix}/../{dir}/{name}"),
                format!("{prefix}//{name}"),
                format!("file://{name}"),
                format!("unknown/{name}"),
                format!("./{dir}/{name}.txt"),
            ] {
                assert!(resolver.resolve(&root, kind, &path).is_err(), "{path}");
            }
        }
    }
    let nested = Resolver::standalone(&root.join("nested"));
    let mut isolated = PackagePaths::new(root.join("nested"));
    isolated.aliases.insert("outside".into(), root.join("src"));
    let isolated = Resolver::packages(BTreeMap::from([("test".into(), isolated)]));
    assert!(
        isolated
            .resolve(
                &root.join("nested"),
                ResourceKind::Component,
                "outside/file.rv"
            )
            .is_err()
    );
    assert!(
        nested
            .resolve(&root.join("nested"), ResourceKind::Style, "../src/file.css")
            .is_err()
    );
    let link = root.join("nested/link.rv");
    #[cfg(windows)]
    let created = std::os::windows::fs::symlink_file(root.join("src/file.rv"), &link);
    #[cfg(unix)]
    let created = std::os::unix::fs::symlink(root.join("src/file.rv"), &link);
    #[cfg(any(windows, unix))]
    if created.is_ok() {
        assert!(
            nested
                .resolve(&root.join("nested"), ResourceKind::Component, "./link.rv")
                .is_err()
        );
    }
}

#[test]
fn keyed_event_alias_is_local_to_its_subtree() {
    let project = Project::new("loop-scope");
    let path = project.0.join("App.rv");
    let src = r#"<script lang="rust">
struct SceneItem { id:i32, label:String }
#[derive(Default)] struct State {scenes:Vec<SceneItem>, result:i32}
impl State {fn pick(&mut self,id:i32){self.result=id;}}
</script>
<template><window>
<div v-for="scene in scenes" :key="scene.id" @click="pick(scene.id)" :aria-label="scene.label"/>
</window></template>"#;
    project.write("App.rv", src);
    ruvue_backend_ruvis::compile_program(&path).unwrap();
    let outside = r#"<div aria-label="Other" @click="pick(scene.id)"/>"#;
    project.write(
        "App.rv",
        &src.replace("</window>", &format!("{outside}</window>")),
    );
    let error = ruvue_backend_ruvis::compile_program(&path).err().unwrap();
    assert!(error.message.contains("scene"), "{error}");
}

#[test]
fn surface_contract_and_deferred_host() {
    use ruvue_backend_ruvis::{compile_development, compile_program};
    let dir = Project::new("surface");
    let file = dir.0.join("App.rv");
    let app = include_str!("../../../examples/surface/App.rv");
    dir.write("App.rv", app);
    let host = compile_program(&file).unwrap();
    assert!(host.native_source().contains("set_surface_intrinsic"));
    assert!(host.native_source().contains("ImageFit::Contain"));
    assert!(
        compile_development(&file, false, None)
            .unwrap()
            .native_source()
            .contains("WindowPresentation")
    );
    // Only the native binding knows whether the source needs a child window.
    for (selector, declaration, property) in [
        (".stage", "opacity: 0.5", "opacity"),
        (".stage", "border-radius: 50%", "border-radius"),
        (".stage", "transform: scale(2)", "transform"),
        (".page", "border-radius: 8px", "border-radius"),
        (".page", "opacity: 0.5", "opacity"),
        (".page", "transform: translateX(1px)", "transform"),
    ] {
        let style = format!("{selector} {{ {declaration}; }}</style>");
        dir.write("App.rv", &app.replace("</style>", &style));
        let generated = compile_program(&file).unwrap().native_source().into_owned();
        assert!(generated.contains("validate_window_surface"));
        assert!(generated.contains(&format!("=> Some({property:?})")));
    }
    for (old, new, reason) in [
        (":source=", "source=", "surface source"),
        (":height=", "data-other=", "intrinsic"),
        ("preview\"", "create_preview()\"", "SurfaceSource"),
    ] {
        dir.write("App.rv", &app.replace(old, new));
        let err = compile_program(&file)
            .err()
            .expect("invalid surface accepted");
        assert!(err.message.contains(reason), "{err}");
    }
}

#[test]
fn reduced_motion_reaches_only_the_scoped_deep_branch() {
    let p = Project::new("motion-scope");
    p.write(
        "Widget.rv",
        r#"<template><div><div class="surface"/></div></template>"#,
    );
    p.write(
        "App.rv",
        r#"<script lang="rust">use crate::views::Widget; type State=i32;</script>
    <template><window><div class="frame"><Widget/></div><Widget/></window></template>
    <style scoped>
      :global(.surface) { width: 33px }
      @media (prefers-reduced-motion: reduce) {
        .frame :deep(.surface) { width: 42px }
      }
    </style>"#,
    );
    let ir = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
        .unwrap()
        .development_ir("software", "embed")
        .unwrap();
    let mut branches = Vec::new();
    for node in ir["nodes"].as_array().unwrap() {
        let owner = node["styleOwner"]
            .as_u64()
            .map_or(node, |i| &ir["nodes"][i as usize]);
        let widths = owner["styles"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| {
                ir["styles"][i.as_u64().unwrap() as usize]["layout"]["size.width"].as_str()
            })
            .collect::<std::collections::BTreeSet<_>>();
        if widths.contains("length(33.0)") {
            branches.push(widths.contains("length(42.0)"));
        }
    }
    assert_eq!(branches, [true, false]);
}

#[test]
fn scope_escapes_require_a_local_anchor_or_a_whole_global_selector() {
    let p = Project::new("scope-escape");
    p.write(
        "Widget.rv",
        r#"<template><div><div class="inside"><div class="leaf"/></div></div></template>"#,
    );
    p.write(
        "App.rv",
        r#"<script lang="rust">use crate::views::Widget; type State=i32;</script>
    <template><window><div class="anchor"><Widget/></div><Widget/></window></template>
    <style scoped>
      .leaf { width: 91px }
      .anchor:deep(.inside .leaf) { width: 33px }
      :global(.leaf) { height: 42px }
    </style>"#,
    );
    let program = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
    let ir = program.development_ir("software", "embed").unwrap();
    let mut widths = vec![];
    for node in ir["nodes"].as_array().unwrap() {
        let owner = node["styleOwner"]
            .as_u64()
            .map_or(node, |i| &ir["nodes"][i as usize]);
        let style = &ir["styles"][owner["styles"][0].as_u64().unwrap() as usize]["layout"];
        if style["size.height"] == "length(42.0)" {
            widths.push(style["size.width"].clone());
        }
    }
    assert_eq!(
        widths,
        vec![serde_json::json!("length(33.0)"), serde_json::Value::Null]
    );
    for invalid in [
        ":deep()",
        ":deep(.x,.y)",
        ".x :global(.y)",
        ":global(.x) .y",
        ":deep(:deep(.x))",
    ] {
        let src =
            format!("<template><div/></template><style scoped>{invalid}{{color:red}}</style>");
        assert!(ruvue_compiler::compile(&src, &p.0).is_err(), "{invalid}");
    }
    assert!(
        ruvue_compiler::compile(
            "<template><div/></template><style>:global(.x){width:1px}</style>",
            &p.0
        )
        .is_err()
    );
}

#[test]
fn named_layers_reverse_important_order_and_preserve_inline_priority() {
    let p = Project::new("layer-order");
    p.write(
        "theme.css",
        r#"
      @layer base,theme;
      @layer theme { .x { width: 18px; height: 77px !important; padding: 9px 8px !important; } }
      @layer base {
        @layer nested { .x.x {width: 90px; height: 22px !IMPORTANT;} }
        .x.x { width: 91px; height: 78px !important; }
      }
      .x { height: 93px !important; min-width: 30px; }
    "#,
    );
    p.write("App.rv",r#"<template><window><div class="x" style="height: 96px; padding-left: 16px !important"/></window></template>
      <style src="./theme.css"></style><style>@layer theme { .x.x { min-width: 88px; } }</style>"#);
    let code = ruvue_backend_ruvis::compile_static(&p.0.join("App.rv"))
        .unwrap()
        .rust();
    for part in [
        "size.width = length(18.0)",
        "size.height = length(22.0)",
        "min_size.width = length(30.0)",
        "padding.left = length(16.0)",
        "padding.right = length(8.0)",
    ] {
        assert!(code.contains(part), "{part}");
    }
}

#[test]
fn repeated_imports_keep_last_winner_and_same_length_edits_invalidate_only_changed_css() {
    let p = Project::new("cached-sheet");
    p.write("a.css", ".x{width:41px}");
    p.write("b.css", ".x{width:12px}");
    p.write(
        "App.rv",
        r#"<template><window><div class="x"/></window></template>
        <style>@import "a.css"; @import "b.css"; @import "a.css";</style>"#,
    );
    let compile = || {
        ruvue_backend_ruvis::compile_static(&p.0.join("App.rv"))
            .unwrap()
            .rust()
    };
    assert!(compile().contains("size.width = length(41.0)"));
    let before = ruvue_css::cache_stats();
    p.write("a.css", ".x{width:42px}");
    assert!(compile().contains("size.width = length(42.0)"));
    let after = ruvue_css::cache_stats();
    assert_eq!(after.parses - before.parses, 1);
    assert!(after.hits >= before.hits + 2);
}

#[test]
fn layer_order_can_precede_an_import_and_each_import_keeps_its_layer() {
    let p = Project::new("import-layers");
    p.write("x.css", ".x { width: 61px; height: 42px !important; }");
    p.write(
        "App.rv",
        r#"<template><window><div class="x"/></window></template>
        <style>@layer a, b, c; @import "x.css" layer(a); @import "x.css" layer(c);
        @layer b { .x.x { width: 91px; height: 99px !important } }</style>"#,
    );
    let code = ruvue_backend_ruvis::compile_static(&p.0.join("App.rv"))
        .unwrap()
        .rust();
    assert!(code.contains("size.width = length(61.0)"));
    assert!(code.contains("size.height = length(42.0)"));
}

#[test]
fn ancestor_paths_only_expand_in_branches_that_can_consume_them() {
    let p = Project::new("selector-branches");
    p.write("App.rv",r#"<script lang="rust">#[derive(Default)] struct State { enabled:bool }</script>
<template><window>
<div :class="{ a: enabled, b: enabled, c: enabled, d: enabled, e: enabled, f: enabled }">
    <div :class="{ g: enabled, h: enabled, i: enabled, j: enabled, k: enabled, l: enabled, m: enabled, n: enabled }"/>
    <div><div :class="{ target: enabled }"/></div>
</div>
</window></template>
<style scoped>
.a .target { width: 11px }
.b .target { height: 12px }
.c .target { margin: 1px }
.d .target { padding: 2px }
.e .target { background: #abcdef }
.f :deep(.target) { border-radius: 2px }
.g,.h,.i,.j,.k,.l,.m,.n { width: 20px }
</style>"#);
    let program =
        ruvue_backend_ruvis::compile_development(&p.0.join("App.rv"), false, None).unwrap();
    let ir = program.development_ir("software", "embed").unwrap();
    let nodes = &ir["nodes"];
    assert_eq!(nodes[2]["lookup"].as_array().unwrap().len(), 256);
    assert_eq!(nodes[3]["lookup"].as_array().unwrap().len(), 64);
    assert_eq!(nodes[4]["lookup"].as_array().unwrap().len(), 128);
    // Selector paths remain on compiler variants, but the visual dictionary
    // must contain all 64 distinct outputs of the dynamic target.
    let distinct = nodes[4]["styles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_u64().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(distinct.len(), 64);
}

#[test]
fn logical_alignment_resolves_after_inheritance_for_both_hosts() {
    let p = Project::new("logical-align");
    for (align, ltr, rtl) in [
        ("start", "Left", "Right"),
        ("end", "Right", "Left"),
        ("left", "Left", "Left"),
        ("right", "Right", "Right"),
    ] {
        p.write("App.rv",&format!(r#"<template><window class="root"><div dir="ltr">One</div><div dir="rtl">Two</div></window></template><style>.root {{ text-align: {align} }}</style>"#));
        let program =
            ruvue_backend_ruvis::compile_development(&p.0.join("App.rv"), false, None).unwrap();
        let ir = program.development_ir("software", "embed").unwrap();
        let values = ir["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|node| node["tag"] == "text")
            .map(|node| {
                ir["styles"][node["styles"][0].as_u64().unwrap() as usize]["align"]
                    .as_str()
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(values, [ltr, rtl]);
        let code = program.native_source();
        for expected in [ltr, rtl] {
            assert!(code.contains(&format!("align:ui::TextAlign::{expected}")));
        }
    }
}

#[test]
fn text_ink_follows_the_line_box_across_overflow_variants() {
    let p = Project::new("line-box-ink");
    p.write(
        "App.rv",
        r#"<script lang="rust">#[derive(Default)] struct State { open:bool }</script>
<template><window><div class="line" :class="{open:open}"><text>Ink</text></div></window></template>
<style scoped>
.line { overflow: clip }
.open { overflow-x: visible }
</style>"#,
    );
    let program =
        ruvue_backend_ruvis::compile_development(&p.0.join("App.rv"), false, None).unwrap();
    let ir = program.development_ir("software", "embed").unwrap();
    let variants = ir["nodes"][2]["styles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| ir["styles"][i.as_u64().unwrap() as usize]["visible_overflow"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        variants,
        vec![
            serde_json::json!([false, false]),
            serde_json::json!([true, false])
        ]
    );
}

#[test]
fn radial_masks_use_border_box_offsets_and_two_alpha_stops() {
    let project = Project::new("radial-mask");
    let path = project.0.join("App.rv");
    for (value, valid) in [
        (
            "circle at bottom 6px right 6px, transparent 6.75px, white 7.25px",
            true,
        ),
        (
            "circle at left 3px bottom 3px, #0000 3.75px, #fff 4.25px",
            true,
        ),
        ("circle, white 0, transparent 1px", true),
        (
            "circle at right 6px left 6px, transparent 1px, white 2px",
            false,
        ),
        ("circle, white 2px, transparent 1px", false),
        ("ellipse, white 0, transparent 2px", false),
        ("circle, white 0, transparent 2px, white 3px", false),
    ] {
        project.write(
            "App.rv",
            &format!(
                r#"<template><window><div class="tile"/></window></template>
<style scoped>.tile {{ mask-image: radial-gradient({value}); }}</style>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_program(&path);
        assert_eq!(
            result.is_ok(),
            valid,
            "{value}: {:?}",
            result.as_ref().err()
        );
        if value.starts_with("circle at bottom") {
            let program = result.unwrap();
            assert!(
                program
                    .native_source()
                    .contains("mask:Some([[1.0, 1.0], [-6.0, -6.0], [6.75, 7.25], [0.0, 1.0]])")
            );
            let ir = program.development_ir("software", "test").unwrap();
            assert!(
                ir.to_string()
                    .contains("[[1.0,1.0],[-6.0,-6.0],[6.75,7.25],[0.0,1.0]]")
            );
        }
    }
}

#[test]
fn development_tables_share_styles_without_sharing_bindings() {
    let project = Project::new("style-owner");
    project.write(
        "App.rv",
        r#"<script lang="rust">#[derive(Default)] struct State { first:bool, second:bool }</script>
<template><window><div :class="{hot:first}"/><div :class="{hot:second}"/></window></template>
<style scoped>.hot {color:red;}</style>"#,
    );
    let program = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).unwrap();
    let ir = program.development_ir("software", "inspect").unwrap();
    let nodes = &ir["nodes"];
    assert_eq!(nodes[2]["styleOwner"], 1);
    assert!(nodes[2]["lookup"].is_null());
    assert!(nodes[1]["lookup"].is_array());
    assert_ne!(nodes[1]["classes"], nodes[2]["classes"]);
}

#[test]
fn independent_properties_survive_static_and_bound_transform_lists() {
    use ruvue_view::binary::motion::CssValue;
    let p = Project::new("independent-transform");
    p.write(
        "App.rv",
        r#"<template><window>
          <div class="box fixed"/>
          <div class="box" :style="{ transform: shift }"/>
        </window></template>
        <script lang="rust">#[derive(Default)] struct State { shift: String }</script>
        <style>
        .box { translate: 20% 0; translate: 4px 0; scale: 2; rotate: 90deg; }
        .fixed { transform: translate3d(50%, 0, 0); }
        </style>"#,
    );
    let program = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    assert_eq!(view.nodes.len(), 3);
    for node in &view.nodes[1..] {
        let owner = node.style_owner.map_or(node, |i| &view.nodes[i]);
        let fx = &view.styles[owner.styles[0]].effects;
        let base = &fx.motion.as_ref().unwrap().base;
        for (name, value) in [
            ("translate", CssValue::Position([[4., 0.], [0., 0.]])),
            ("rotate", CssValue::Scalar(std::f32::consts::FRAC_PI_2)),
            ("scale", CssValue::Pair([2.; 2])),
        ] {
            assert_eq!(base.iter().filter(|(k, _)| k == name).count(), 1);
            assert!(base.contains(&(name.into(), value)));
        }
    }
}

#[test]
fn translate3d_tracks_keep_their_source_in_both_hosts() {
    use ruvue_view::binary::motion::{CssOp, CssValue};
    let project = Project::new("translate3d");
    let path = project.0.join("App.rv");
    let src = r#"<template><window><div class="panel"/></window></template>
<script lang="rust">#[derive(Default)] struct State {}</script>
<style>
.panel {
    --depth: 0px;
    transform: translate3d(0, 0, var(--depth));
    animation: enter 400ms linear both;
}
@keyframes enter {
    from { translate: 0 10px; }
    to { translate: 0 0; }
}
</style>"#;
    project.write("App.rv", src);
    let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let plan = view
        .styles
        .iter()
        .filter_map(|s| s.effects.motion.as_ref())
        .find(|m| !m.animations.is_empty())
        .unwrap();
    assert!(plan.base.contains(&(
        "transform".into(),
        CssValue::Transform(vec![CssOp::Translate3d([[0.; 4]; 2])])
    )));
    let channel = &plan.animations[0].tracks[0];
    assert_eq!(channel.0, "translate");
    assert!(matches!(channel.1[0].value, Some(CssValue::Position(_))));
    assert_eq!(ruvue_view::binary::encode(view).unwrap(), bytes);
    let code = program.static_host("software", "desktop", "");
    assert!(code.contains("CssOp::Translate3d([[0.0"));
    assert!(code.contains("T::Translate3d(p.map(resolve_axis))"));

    let mixed = src
        .replace("translate: 0 10px", "transform: translateX(10%)")
        .replace("translate: 0 0", "transform: translate3d(10vw, 0, 0)");
    project.write("App.rv", &mixed);
    assert!(ruvue_backend_ruvis::compile_program(&path).is_ok());
    project.write("App.rv", &mixed.replace("translateX(10%)", "rotate(20deg)"));
    assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
    for depth in ["1px", "0%", "calc(0% + 0px)"] {
        project.write(
            "App.rv",
            &src.replace("--depth: 0px", &format!("--depth: {depth}")),
        );
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{depth}"
        );
    }
}

#[test]
fn motion_variants_resolve_local_keyframes_and_gradient_stops() {
    let project = Project::new("motion");
    let path = project.0.join("App.rv");
    let src = r#"<template><window><div class="indicator"/></window></template>
<style scoped>
.indicator {
    --edge: light-dark(#fff,#222);
    background-color: #123456;
    background-image: linear-gradient(to right, var(--edge) 0%, transparent 50%, var(--edge) 100%);
    animation: travel 2s linear infinite;
}
@keyframes travel { from { transform: translateX(-50%); } to { transform: translateX(150%); } }
@media (prefers-reduced-motion: reduce) { .indicator { animation: fade 900ms linear infinite; } }
@keyframes fade { 0% { opacity: .25; } 50% { opacity: 1; } 100% { opacity: .25; } }
</style>"#;
    project.write("App.rv", src);
    let p = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let ir = p.development_ir("software", "test").unwrap();
    assert_eq!(ir["motionMedia"], true);
    let effects = ir["styles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["effects"])
        .filter(|f| f["motion"]["animations"].is_array())
        .collect::<Vec<_>>();
    // The current IR stores the authored tracks, including the percentage axis.
    let player = |name: &str| {
        effects
            .iter()
            .map(|f| &f["motion"]["animations"][0])
            .find(|a| a["timing"]["name"] == name)
            .unwrap()
    };
    let travel = player("travel");
    assert_eq!(travel["timing"]["duration"], 2_000_000_000);
    assert_eq!(travel["tracks"][0][0], "transform");
    let keys = &travel["tracks"][0][1];
    for (i, x) in [-0.5, 1.5].into_iter().enumerate() {
        assert_eq!(keys[i]["offset"], i as f64);
        assert_eq!(
            keys[i]["value"]["Transform"][0]["Translate"][0],
            serde_json::json!([0.0, x])
        );
    }
    let fade = player("fade");
    assert_eq!(fade["timing"]["duration"], 900_000_000);
    assert_eq!(fade["tracks"][0][0], "opacity");
    for (i, alpha) in [0.25, 1.0, 0.25].into_iter().enumerate() {
        let key = &fade["tracks"][0][1][i];
        assert_eq!(key["offset"], i as f64 / 2.);
        assert_eq!(key["value"]["Scalar"], alpha);
    }
    assert!(
        effects
            .iter()
            .all(|f| f["overlay"][2][1] == serde_json::json!([0.5, 0]))
    );
    for valid in [
        src.replace("150%", "150px"),
        src.replace("--edge:", "transform: scale(2) translateX(1px); --edge:"),
        src.replace("900ms", "0ms"),
        src.replace("50% { opacity", "25% { opacity"),
    ] {
        project.write("App.rv", &valid);
        ruvue_backend_ruvis::compile_program(&path).unwrap();
    }
    for invalid in [
        src.replace("travel 2s", "missing 2s"),
        src.replace("150%", "150bogus"),
        src.replace("900ms", "-1ms"),
        src.replace("opacity: 1", "opacity: 2"),
        src.replace("50% { opacity", "125% { opacity"),
        src.replace("transparent 50%", "transparent 100%"),
    ] {
        project.write("App.rv", &invalid);
        assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
    }
}

#[test]
fn record_inputs_reject_ambiguous_or_nested_fields() {
    let project = Project::new("record-fields");
    let path = project.0.join("App.rv");
    for fields in [
        "id: String",
        "id: Vec<bool>",
        "id: Unknown",
        "id: Vec<Unknown>",
    ] {
        project.write("App.rv",&format!(
                r#"<script lang="rust">struct Row {{ {fields} }} #[derive(Default)] struct State {{items:Vec<Row>}}</script><template><window><div v-for="row in items" :key="row.id"/></window></template>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_program(&path);
        assert_eq!(
            result.is_ok(),
            fields == "id: String",
            "{fields}: {:?}",
            result.err()
        );
    }
}

#[test]
fn scoped_focus_rules_do_not_expand_unrelated_state_masks() {
    let project = Project::new("scope-mask");
    project.write(
        "App.rv",
        r#"<script lang="rust">use crate::views::Child; type State=i32;</script><template><window><div class="outline"/><Child/></window></template>"#,
    );
    project.write(
        "Child.rv",
        r#"<template><div><div class="outline"/></div></template>
<style scoped>.outline:focus { color: #ff0000; }</style>"#,
    );
    let code = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv"))
        .unwrap()
        .native_source()
        .to_string();
    assert_eq!(code.matches("mask:32,system:").count(), 1);
}

#[test]
fn motion_cascade_across_imports_is_property_local_and_recomputed() {
    let project = Project::new("motion-imports");
    let path = project.0.join("App.rv");
    let src = r#"<template><window><div class="item"/></window></template>
<style scoped>
@import "./keys.css";
.item { --peak: .8; animation: turn 1s ease both, pulse 2s linear alternate 1.5;
animation-delay: -50ms; transition: all 2s, rotate 80ms linear; }
@keyframes pulse {
  12.5% {opacity: .2; rotate: 20deg}
  12.5% {opacity: var(--peak); animation-timing-function:linear}
  100% {opacity: 0}
}
</style>"#;
    project.write("App.rv", src);
    for angle in [360, 720] {
        project.write(
            "keys.css",
            &format!("@keyframes turn {{ to {{ rotate: {angle}deg }} }}"),
        );
        let program = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let ir = program.development_ir("software", "test").unwrap();
        let plan = ir["styles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| &v["effects"]["motion"])
            .find(|p| p["animations"].is_array())
            .unwrap();
        let a = &plan["animations"];
        assert_eq!(a[0]["timing"]["delay"], -50_000_000);
        assert_eq!(a[1]["timing"]["delay"], -50_000_000);
        assert_eq!(a[1]["timing"]["iterations"], 1.5);
        assert_eq!(
            a[0]["tracks"][0][1][1]["value"]["Scalar"].as_f64().unwrap() as f32,
            (angle as f32).to_radians()
        );
        let frames = &a[1]["tracks"][0][1];
        assert!(frames[0]["value"].is_null());
        assert_eq!(frames[1]["offset"], 0.125);
        assert_eq!(frames[1]["value"]["Scalar"].as_f64().unwrap() as f32, 0.8);
        assert_eq!(a[1]["tracks"][1][1][1]["offset"], 0.125);
        assert_eq!(plan["transitions"][1]["duration"], 80_000_000);
    }
    project.write(
        "App.rv",
        &src.replace("rotate: 20deg", "transform: scale(2)")
            .replace("opacity: 0", "transform: rotate(1turn)"),
    );
    assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
}
#[test]
fn animation_global_keywords_resolve_before_keyframe_lookup() {
    let project = Project::new("css-wide-animation");
    let path = project.0.join("App.rv");
    let compile = |css: &str| {
        project.write("App.rv",&format!(r#"<template><window><div class="parent"><div class="child"/></div></window></template>
        <style>@keyframes slide {{from {{opacity:0}} to {{opacity:1}}}} {css}</style>"#));
        ruvue_backend_ruvis::compile_program(&path)
    };
    let durations = |css: &str| {
        let ir = compile(css)
            .unwrap()
            .development_ir("software", "test")
            .unwrap();
        ir["styles"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["effects"]["motion"]["animations"][0]["timing"]["duration"].as_u64())
            .collect::<Vec<_>>()
    };
    for reset in ["initial", "UNSET", "revert", "revert-layer", "none"] {
        assert_eq!(
            durations(&format!(
                ".parent{{animation:slide 1s}} .child{{animation:slide 4s;animation:{reset}}}"
            )),
            vec![1_000_000_000]
        );
    }
    for inherit in [
        "animation:Inherit",
        "animation:var(--missing,inherit)",
        "animation-name:inherit;animation-duration:inherit",
    ] {
        assert_eq!(
            durations(&format!(
                ".parent{{animation:slide 1s}} .child{{{inherit};animation-delay:2s}}"
            )),
            vec![1_000_000_000; 2]
        );
    }
    assert_eq!(
        durations(
            ".parent{animation-duration:3s}.child{animation:slide 1s;animation-duration:inherit}"
        ),
        vec![3_000_000_000]
    );
    assert_eq!(
        durations(
            "@layer a,b; @layer a{.child{animation:slide 2s}} @layer b{.child{animation-duration:4s;animation-duration:revert-layer}}"
        ),
        vec![2_000_000_000]
    );
    assert!(
        durations(
            "@layer a,b; @layer a{.child{animation:slide 2s}} @layer b{.child{animation:revert}}"
        )
        .is_empty()
    );
    for invalid in ["missing", "inherit 2s", "slide 1s,initial"] {
        assert!(compile(&format!(".child{{animation:{invalid}}}")).is_err());
    }
}

#[test]
fn software_text_background_requires_a_bounded_box() {
    let project = Project::new("text-background");
    let path = project.0.join("App.rv");
    for (css, supported) in [
        ("overflow:clip;background:red", true),
        ("background:red;overflow:hidden", true),
        ("overflow:visible;background:red", false),
        ("overflow:clip;border-radius:3px;background:red", false),
        ("overflow:visible;background:red;background:none", true),
    ] {
        project.write("App.rv",&format!(r#"<template><window><div><text class="sample">Text</text></div></window></template><style>.sample {{{css}}}</style>"#));
        let result = ruvue_backend_ruvis::compile_program(&path);
        assert_eq!(result.is_ok(), supported, "{css}");
        if let Err(err) = result {
            assert!(format!("{err:?}").contains("rectangular, clipped text box"));
        }
    }
}

#[test]
fn modal_restore_is_explicit_and_round_trips() {
    let p = Project::new("modal-restore");
    let path = p.0.join("App.rv");
    let fixture = include_str!("../../../tools/events/DialogRestore.rv");
    for value in ["false", "true"] {
        p.write("App.rv", &fixture.replace("false\"", &format!("{value}\"")));
        let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let bytes = app.binary_view("software", "desktop").unwrap();
        let mut view = ruvue_view::binary::decode(&bytes).unwrap();
        let policies = view
            .nodes
            .iter()
            .filter(|n| n.bindings.viewport_modal)
            .map(|n| n.bindings.skip_restore)
            .collect::<Vec<_>>();
        assert_eq!(policies, vec![value == "false", false]);
        view.nodes[0].bindings.skip_restore = true;
        assert!(view.validate_tables().is_err());
    }
    for invalid in [
        fixture.replace("restore-focus=\"false\"", "restore-focus=\"none\""),
        fixture.replace("restore-focus=\"false\"", ":restore-focus=\"shown\""),
        fixture.replace("width=\"100%\"", "width=\"200px\""),
    ] {
        p.write("App.rv", &invalid);
        assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
    }
}

#[test]
fn nested_backdrop_focus_is_explicit_and_exclusive() {
    let p = Project::new("backdrop-focus");
    let path = p.0.join("App.rv");
    let fixture = include_str!("../../../tools/events/BackdropFocus.rv");
    p.write("App.rv", fixture);
    let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let bytes = app.binary_view("software", "desktop").unwrap();
    let mut view = ruvue_view::binary::decode(&bytes).unwrap();
    let backdrop = view
        .nodes
        .iter_mut()
        .find(|n| n.bindings.dismiss_within)
        .unwrap();
    assert!(!backdrop.bindings.dismiss_clear);
    backdrop.bindings.dismiss_clear = true;
    assert!(view.validate_tables().is_err());
    for invalid in [
        fixture.replace("clear-within-modal", "unexpected"),
        fixture.replace(r#"@click="hide()""#, ""),
    ] {
        p.write("App.rv", &invalid);
        assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
    }
}

#[test]
fn manual_popover_keeps_source_and_invoker_metadata() {
    let p = Project::new("ordinary-popover");
    let path = p.0.join("App.rv");
    let wrap = |body: &str| {
        format!(
            r#"<template><window>{body}</window></template><script lang="rust">type State=();</script>"#
        )
    };
    p.write(
        "App.rv",
        &wrap(
            r#"<section id="help" popover="MANUAL"><button>Inside</button></section>
        <button popovertarget="help" popovertargetaction="SHOW">Open</button>"#,
        ),
    );
    let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let bytes = app.binary_view("software", "desktop").unwrap();
    let mut view = ruvue_view::binary::decode(&bytes).unwrap();
    let target = view
        .nodes
        .iter()
        .find(|n| n.source_tag == "section")
        .unwrap();
    assert_eq!(target.bindings.popover.as_ref().unwrap()[0], "manual");
    assert!(target.bindings.popup.is_none());
    let invoker = view
        .nodes
        .iter_mut()
        .find(|n| n.bindings.popover.as_ref().is_some_and(|p| p[1] == "help"))
        .unwrap();
    assert_eq!(invoker.bindings.popover.as_ref().unwrap()[2], "show");
    invoker.bindings.popover.as_mut().unwrap()[2] = "unexpected".into();
    assert!(view.validate_tables().is_err());
    for (value, expected) in [
        ("", "auto"),
        ("auto", "auto"),
        ("HINT", "hint"),
        ("manual", "manual"),
    ] {
        p.write(
            "App.rv",
            &wrap(&format!(r#"<div id="help" popover="{value}"/>"#)),
        );
        let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let bytes = app.binary_view("software", "desktop").unwrap();
        let view = ruvue_view::binary::decode(&bytes).unwrap();
        let target = view
            .nodes
            .iter()
            .find_map(|n| n.bindings.popover.as_ref())
            .unwrap();
        assert_eq!(target[0], expected);
    }
    for invalid in [
        r#"<div popovertarget="help"/>"#,
        r#"<button popovertarget="a b">Bad</button>"#,
        r#"<div popover="invalid"/>"#,
    ] {
        p.write("App.rv", &wrap(invalid));
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn panel_layer_background_accepts_visible_overflow() {
    let project = Project::new("layer-overflow");
    let path = project.0.join("App.rv");
    for css in [
        "overflow:clip",
        "overflow:visible;overflow:hidden",
        "overflow:visible",
        "overflow:visible;background-image:none",
    ] {
        project.write("App.rv",&format!(r#"<template><window><div class="sample"/></window></template><style>.sample {{width:64px;height:32px;background-image:linear-gradient(to top right,red,blue);{css}}}</style>"#));
        ruvue_backend_ruvis::compile_program(&path).unwrap();
    }
}

#[test]
fn progress_range_normalization_is_specific_to_html_controls() {
    let project = Project::new("progress-parts");
    let path = project.0.join("App.rv");
    for (body, valid) in [
        (r#"<progress aria-label="A" value="12" max="4"/>"#, true),
        (r#"<progress aria-label="A" value="-2" max="0"/>"#, true),
        (
            r#"<div aria-label="A" role="progressbar" aria-valuenow="12" aria-valuemax="4"/>"#,
            false,
        ),
        (
            r#"<div aria-label="A" role="progressbar" aria-valuenow="-2" aria-valuemax="0"/>"#,
            false,
        ),
    ] {
        project.write(
            "App.rv",
            &format!(
                r#"<template><window>{body}</window></template>
        <style>progress{{appearance:none}}progress::-moz-progress-bar{{background:blue}}</style>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_program(&path);
        assert_eq!(result.is_ok(), valid, "{body}: {:?}", result.as_ref().err());
    }
}

#[test]
fn scrollbar_rules_never_apply_to_the_owner_box() {
    let project = Project::new("scrollbar-parts");
    for (css, valid) in [
        (
            ".pane::-webkit-scrollbar{display:none!important; display:block}",
            true,
        ),
        (".pane::-webkit-scrollbar{display:flex}", false),
        (".pane::-webkit-scrollbar{background:red}", false),
        (".pane::-webkit-scrollbar{width:10px}", false),
        (".pane:-webkit-scrollbar{display:none}", false),
    ] {
        project.write(
            "App.rv",
            &format!(
                r#"<template><window><div class="pane" scrollbars="auto"/></window></template>
<style>.pane{{overflow:auto}}{css}</style>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv"));
        assert_eq!(result.is_ok(), valid, "{css}: {:?}", result.as_ref().err());
    }
}

#[test]
fn select_indicator_display_is_independent_from_owner_and_other_controls() {
    let project = Project::new("select-indicator");
    for (css, valid) in [
        ("select::picker-icon{display:none}", true),
        ("::-ms-expand{display:none}", true),
        ("select::picker-icon{color:red}", false),
        ("select::picker-icon{display:flex}", false),
        ("select:picker-icon{display:none}", false),
    ] {
        project.write("App.rv",&format!(r#"<template><window><select aria-label="Mode" v-model="mode"><option value="">First</option></select><button>Other</button></window></template>
<script lang="rust">
#[derive(Default)]
struct State {{ mode:String }}
</script>
<style>{css}</style>"#));
        let result = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv"));
        assert_eq!(result.is_ok(), valid, "{css}: {:?}", result.as_ref().err());
    }
}

#[test]
fn pointer_events_require_renderer_support_and_html_values() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("pointer-events");
    let path = project.0.join("App.rv");
    let compile = |pointer_events| {
        compile_for_renderer(
            &path,
            false,
            None,
            false,
            false,
            RendererFeatures {
                pointer_events,
                ..Default::default()
            },
        )
    };
    for value in [
        "none",
        "auto",
        "inherit",
        "initial",
        "unset",
        "visiblePainted",
    ] {
        project.write("App.rv",&format!("<template><window><div><button>Hit</button></div></window></template><style>div{{pointer-events:{value}}}</style>"));
        assert!(
            compile(false)
                .err()
                .unwrap()
                .to_string()
                .contains("pointer-events")
        );
        assert_eq!(compile(true).is_ok(), value != "visiblePainted", "{value}");
    }
}

#[test]
fn renderer_capabilities_gate_independent_paint_and_scroll_requests() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("paint-scroll-revisions");
    let path = project.0.join("App.rv");
    let compile = |features| compile_for_renderer(&path, false, None, false, false, features);
    for (css, features) in [
        (
            "visibility:hidden",
            RendererFeatures {
                visibility: true,
                ..Default::default()
            },
        ),
        (
            "background:red;overflow:visible",
            RendererFeatures {
                text_background: true,
                ..Default::default()
            },
        ),
        (
            "overscroll-behavior:none auto",
            RendererFeatures {
                scroll_axes: true,
                ..Default::default()
            },
        ),
    ] {
        let tag = if features.scroll_axes { "div" } else { "text" };
        project.write("App.rv",&format!("<template><window><{tag}>Example</{tag}></window></template><style>{tag}{{{css}}}</style>"));
        assert!(compile(RendererFeatures::default()).is_err(), "{css}");
        if let Err(err) = compile(features) {
            panic!("{css}: {err:?}")
        }
    }
}

#[test]
fn wrapping_text_uses_css_initial_and_inherited_break_policies() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("css-wrap");
    for (parent, child, expected) in [
        ("", "", Some(0)),
        ("", "overflow-wrap:normal", Some(0)),
        ("", "overflow-wrap:anywhere", Some(1)),
        ("overflow-wrap:break-word", "", Some(2)),
        ("overflow-wrap:anywhere", "overflow-wrap:initial", Some(0)),
        ("", "white-space:nowrap", None),
    ] {
        project.write(
            "App.rv",
            &format!(
                r#"<template><window><div style="display:flex;{parent}"><span style="width:52px;{child}">Document</span></div></window></template>"#
            ),
        );
        let ir = compile_for_renderer(
            &project.0.join("App.rv"),
            false,
            None,
            false,
            false,
            RendererFeatures {
                paragraph_style: true,
                ..Default::default()
            },
        )
        .unwrap()
        .development_ir("software", "test")
        .unwrap();
        let styles = ir["styles"].as_array().unwrap();
        let text = styles.last().unwrap();
        assert_eq!(
            text["paragraph"][2].as_u64(),
            expected,
            "{parent} / {child}"
        );
    }
}

#[test]
fn default_button_uses_inline_metrics_only_in_normal_block_flow() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("button-inline");
    for (container, css, expected) in [
        ("block", "", true),
        ("block", "margin-top:4px", true),
        ("block", "display:inline-block", true),
        ("block", "display:block", false),
        ("block", "display:flex", false),
        ("block", "display:none", false),
        ("block", "position:absolute", false),
        ("flex", "", false),
        ("grid", "", false),
    ] {
        project.write(
            "App.rv",
            &format!(
                r#"<template><window><div style="display:{container}"><button style="{css}">Pending</button></div></window></template>"#
            ),
        );
        let ir = compile_for_renderer(
            &project.0.join("App.rv"),
            false,
            None,
            false,
            false,
            RendererFeatures {
                inline_direction: true,
                ..Default::default()
            },
        )
        .unwrap()
        .development_ir("software", "test")
        .unwrap();
        let styles = ir["styles"].as_array().unwrap();
        assert_eq!(
            styles.iter().any(|s| s["inline_direction"] == false),
            expected,
            "{container} {css}"
        );
    }
}

#[test]
fn inline_flex_uses_parent_strut_only_in_block_flow() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("inline-flex-strut");
    for (container, item, expected) in [
        ("block", "inline-flex", true),
        ("flex", "inline-flex", false),
        ("grid", "inline-flex", false),
        ("block", "flex", false),
        ("block", "none", false),
        ("block", "inline-flex;position:absolute", false),
    ] {
        project.write("App.rv", &format!(r#"<template><window><div style="display:{container};font-size:14px;line-height:20px"><div style="display:{item}"><div style="width:20px;height:20px"/></div></div></window></template>"#));
        let ir = compile_for_renderer(
            &project.0.join("App.rv"),
            false,
            None,
            false,
            false,
            RendererFeatures {
                inline_direction: true,
                ..Default::default()
            },
        )
        .unwrap()
        .development_ir("software", "test")
        .unwrap();
        assert_eq!(
            ir["styles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["inline_direction"] == false),
            expected,
            "{container} {item}"
        );
    }
}

#[test]
fn inline_svg_uses_parent_strut_only_in_block_flow() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("svg-strut");
    for (container, svg, expected) in [
        ("block", "", true),
        ("block", "display:block", false),
        ("flex", "", false),
        ("block", "position:absolute", false),
    ] {
        project.write("App.rv", &format!(r#"<template><window><div style="display:{container};font-size:12px;line-height:16px"><svg style="width:1em;height:1em;{svg}" viewBox="0 0 20 20"><path fill="currentColor" d="M5 5H15V15Z"/></svg></div></window></template>"#));
        let ir = compile_for_renderer(
            &project.0.join("App.rv"),
            false,
            None,
            false,
            false,
            RendererFeatures {
                inline_direction: true,
                ..Default::default()
            },
        )
        .unwrap()
        .development_ir("software", "test")
        .unwrap();
        assert_eq!(
            ir["styles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["inline_direction"] == false),
            expected,
            "{container} {svg}"
        );
    }
}

#[test]
fn atomic_bidi_and_span_paragraphs_require_renderer_support() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("atomic-bidi");
    let path = project.0.join("App.rv");
    let compile = |modern| {
        compile_for_renderer(
            &path,
            false,
            None,
            false,
            false,
            RendererFeatures {
                inline_direction: true,
                inline_bidi: modern,
                paragraph_style: true,
                run_paragraphs: modern,
                text_language: true,
                ..Default::default()
            },
        )
    };
    for (mode, base) in [
        ("isolate", 1),
        ("bidi-override", 3),
        ("isolate-override", 5),
    ] {
        for (direction, delta) in [("ltr", 0), ("rtl", 1)] {
            project.write("App.rv",&format!(r#"<template><window><div style="display:block"><div style="display:inline-block;unicode-bidi:{mode};direction:{direction}"/></div></window></template>"#));
            assert!(compile(false).is_err());
            let ir = compile(true)
                .unwrap()
                .development_ir("software", "test")
                .unwrap();
            assert!(
                ir["styles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["inline_bidi"] == base + delta)
            );
        }
    }
    for attr in [r#"lang="ja""#, r#"style="word-break:break-all""#] {
        project.write(
            "App.rv",
            &format!("<template><window><p>X<span {attr}>ABC</span>Z</p></window></template>"),
        );
        assert!(compile(false).is_err());
        compile(true).unwrap();
    }
    project.write("App.rv",r#"<template><window><div style="display:flex"><div style="unicode-bidi:isolate"/></div></window></template>"#);
    assert!(compile(true).is_err());
}

#[test]
fn span_keeps_its_nested_editor_and_selector() {
    let project = Project::new("span-editor");
    project.write(
        "App.rv",
        r#"<script lang="rust">#[derive(Default)] struct State { value:String }</script>
<template><window><span class="field"><input aria-label="Name" v-model="value"/></span></window></template>
<style>span.field { display:flex; --stroke:light-dark(red,blue); border:1px solid var(--stroke) }</style>"#,
    );
    let app = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).unwrap();
    let data = serde_json::to_value(&app).unwrap();
    assert_eq!(data["links"].as_array().unwrap().len(), 3);
}

#[test]
fn sole_span_keeps_its_line_metrics_and_interpolation() {
    let project = Project::new("sole-span");
    project.write(
        "App.rv",
        r#"<script lang="rust">#[derive(Default)] struct State { title:String }</script>
<template><window><div> <span class="body">{{ title }}</span> </div></window></template>
<style scoped>div {line-height:18px} .body {line-height:24px; text-align:start; overflow:visible}</style>"#,
    );
    let app = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).unwrap();
    let ir = app.development_ir("software", "inspect").unwrap();
    let nodes = ir["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 3);
    let style = |i: usize| &ir["styles"][nodes[i]["styles"][0].as_u64().unwrap() as usize];
    assert_eq!(style(1)["line"], 18.0);
    assert_eq!(style(2)["line"], 24.0);
    assert_eq!(
        nodes[2]["bindings"]["runs"],
        serde_json::json!([[1, "rvView0"]])
    );
}

#[test]
fn zero_line_height_is_inherited_without_falling_back_to_normal() {
    let project = Project::new("zero-line-height");
    for height in ["0", "0px", "0%"] {
        project.write(
            "App.rv",
            &format!(
                r#"<template><window><div><text>Sample</text></div></window></template>
<style>div {{ line-height:{height} }} text {{ font-size:24px }}</style>"#
            ),
        );
        let app = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).unwrap();
        assert!(app.rust.contains("line_height:Some(0.0)"), "{height}");
        let ir = app.development_ir("software", "inspect").unwrap();
        let nodes = ir["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 3);
        for node in &nodes[1..] {
            let id = node["styles"][0].as_u64().unwrap() as usize;
            assert_eq!(ir["styles"][id]["line"], 0.0, "{height}");
        }
    }
}

#[test]
fn flex_span_items_keep_independent_line_heights() {
    let project = Project::new("flex-span-items");
    project.write(
        "App.rv",
        r#"<script lang="rust">#[derive(Default)] struct State { title:String }</script>
<template><window><div class="stack"><span class="title">{{ title }}</span><span>Body</span></div></window></template>
<style>.stack {display:flex;flex-direction:column} .title {line-height:32px}</style>"#,
    );
    let app = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).unwrap();
    let data = serde_json::to_value(&app).unwrap();
    assert_eq!(data["links"].as_array().unwrap().len(), 4);
}

#[test]
fn nested_flex_span_preserves_conditional_text_items() {
    let project = Project::new("nested-flex-span");
    project.write(
        "App.rv",
        r#"<script lang="rust">#[derive(Default)] struct State { visible:bool }</script>
<template><window><button><span class="stack"><span>Create</span><span v-if="visible" class="detail">New file</span></span></button></window></template>
<style>button {display:flex} span.stack {display:flex;flex-direction:column} .detail {line-height:12px}</style>"#,
    );
    let app = ruvue_backend_ruvis::compile_program(&project.0.join("App.rv")).unwrap();
    let data = serde_json::to_value(&app).unwrap();
    assert_eq!(data["links"].as_array().unwrap().len(), 5);
}

#[test]
fn nested_grid_span_preserves_conditional_text_items() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("nested-grid-span");
    let source = r#"<script lang="rust">#[derive(Default)] struct State { show:bool, title:String }</script>
<template><window><button><span class="stack"><span class="label">{{ title }}</span><span class="reserve" v-if="show" aria-hidden="true" :inert="true">{{ title }}</span></span></button></window></template>
<style scoped>
button { display:flex }
.stack { display:grid;grid-template-columns:auto;grid-template-rows:auto }
.label, .reserve { grid-column:1;grid-row:1 }
.reserve { visibility:hidden;font-weight:600 }
</style>"#;
    let entry = project.0.join("App.rv");
    let compile = || {
        compile_for_renderer(
            &entry,
            false,
            None,
            false,
            false,
            RendererFeatures {
                visibility: true,
                ..Default::default()
            },
        )
    };
    for display in ["grid", "inline-grid"] {
        project.write(
            "App.rv",
            &source.replace("display:grid", &format!("display:{display}")),
        );
        let app = compile().unwrap();
        let ir = app.development_ir("software", "inspect").unwrap();
        let nodes = ir["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 5);
        let style = |i: usize| &ir["styles"][nodes[i]["styles"][0].as_u64().unwrap() as usize];
        assert_eq!(style(2)["layout"]["display"], "Grid");
        for i in [3, 4] {
            assert_eq!(style(i)["layout"]["grid_column.start"], "line(1)");
            assert_eq!(style(i)["layout"]["grid_row.start"], "line(1)");
            assert_eq!(
                nodes[i]["bindings"]["runs"],
                serde_json::json!([[1, if i == 3 { "rvView0" } else { "rvView3" }]])
            );
        }
    }
    // A nested phrasing run still cannot own independent element attributes.
    project.write("App.rv", &source.replace("display:grid", "display:inline"));
    let error = compile().err().unwrap();
    assert!(
        error.message.contains("static classes"),
        "{}",
        error.message
    );
}

#[test]
fn scoped_slot_binding_preserves_lexical_ownership() {
    let p = Project::new("rust-scoped-slot");
    p.write(
        "Provider.rv",
        r#"<template><div><slot :aria-label="caption" @focus="observe()"/></div></template>
<script lang="rust">
#[derive(Default)] struct State { caption:String }
impl State { fn observe(&mut self) {} }
</script>"#,
    );
    p.write(
        "Leaf.rv",
        r#"<template><button :aria-label="aria_label"><slot/></button></template>
<script lang="rust">struct Props { aria_label:Option<String> }
#[derive(Default)] struct State {}</script>"#,
    );
    let entry = p.0.join("App.rv");
    let app = r#"<template><window><Provider><template #default="trigger">
        <Leaf v-bind="trigger">{{ message }}</Leaf>
    </template></Provider></window></template>
<script lang="rust">use crate::views::{Leaf,Provider};
#[derive(Default)] struct State { message:String }</script>"#;
    p.write("App.rv", app);
    ruvue_backend_ruvis::compile_program(&entry).unwrap();
    p.write(
        "App.rv",
        &app.replace("v-bind=\"trigger\"", "v-bind=\"missing\""),
    );
    let error = ruvue_backend_ruvis::compile_program(&entry).err().unwrap();
    assert!(
        error.message.contains("Bind the slot parameter explicitly"),
        "{error:?}"
    );
}

#[test]
fn slot_data_is_read_only_and_cannot_escape_its_outlet() {
    let p = Project::new("slot-data");
    p.write(
        "Provider.rv",
        r#"<template><div><slot label="Inside"/></div></template>
<script lang="rust">#[derive(Default)] struct State {}</script>"#,
    );
    let entry = p.0.join("App.rv");
    let app = r#"<template><window><Provider><template #default="{ label }">
        <text>{{ label }}</text>
    </template></Provider><input aria-label="Outside" v-model="label"/></window></template>
<script lang="rust">use crate::views::Provider;
#[derive(Default)] struct State { label:String }</script>"#;
    p.write("App.rv", app);
    ruvue_backend_ruvis::compile_program(&entry).unwrap();
    for (bad, reason) in [
        (
            app.replace(
                "<text>{{ label }}</text>",
                r#"<input aria-label="Inside" v-model="label"/>"#,
            ),
            "read-only",
        ),
        (
            app.replace("{ label }", "{ missing }"),
            "Missing scoped slot property",
        ),
        (
            app.replace("{ label }", "{ label, label }"),
            "in scoped slot",
        ),
    ] {
        p.write("App.rv", &bad);
        let error = ruvue_backend_ruvis::compile_program(&entry).err().unwrap();
        assert!(error.message.contains(reason), "{error:?}");
    }
}

#[test]
fn script_slot_data_in_a_nested_caller_uses_the_same_lowering() {
    let p = Project::new("nested-slot-data");
    p.write(
        "App.rv",
        r#"<script lang="rust">use crate::views::Wrapper; type State=i32;</script>
<template><window><Wrapper/></window></template>"#,
    );
    p.write(
        "Wrapper.rv",
        r#"<script lang="rust">use crate::views::Provider; type State=i32;</script>
<template><div><Provider><template #default="{ label: name }">
    <text>{{ name }}</text>
</template></Provider></div></template>"#,
    );
    p.write(
        "Provider.rv",
        r#"<script lang="rust">#[derive(Default)] struct State { value:String }</script>
<template><div><slot label="Inside"/></div></template>"#,
    );
    ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
}

#[test]
fn declared_component_ports_win_over_native_title_and_input() {
    let p = Project::new("declared-native-names");
    p.write(
        "Field.rv",
        r#"<script lang="rust">
struct Props {title:String}
enum Emit { Input(String) }
fn send(props:&Props)->Emit{Emit::Input(props.title.clone())}
</script><template><button @click="send()">{{title}}</button></template>"#,
    );
    let app = r#"<script lang="rust">
use crate::views::Field;
#[derive(Default)] struct State {log:String}
impl State {fn receive(&mut self,value:String){self.log=value;}}
</script>
<template><window><Field title="Message" @input="receive"/><text>{{ log }}</text></window></template>"#;
    let entry = p.0.join("App.rv");
    p.write("App.rv", app);
    ruvue_backend_ruvis::compile_program(&entry).unwrap();
    p.write("App.rv", &app.replace("value:String", "value:bool"));
    let error = ruvue_backend_ruvis::compile_program(&entry).err().unwrap();
    assert!(
        error.message.contains("Expected Bool, got String"),
        "{error:?}"
    );
}

#[test]
fn keyboard_filters_are_unique_per_source_before_fallthrough() {
    let p = Project::new("component-key-filter");
    p.write(
        "Field.rv",
        r#"<script lang="rust">#[derive(Default)] struct State {  } impl State { fn inner(&mut self, event:Event) {} }</script>
<template><button @keydown.enter="inner">Run</button></template>"#,
    );
    let app = r#"<script lang="rust">
use crate::views::Field;
#[derive(Default)] struct State {} impl State { fn outer(&mut self, event:Event) {} }
</script>
<template><window><Field @keydown.enter="outer"/></window></template>"#;
    let entry = p.0.join("App.rv");
    p.write("App.rv", app);
    ruvue_backend_ruvis::compile_program(&entry).unwrap();
    p.write(
        "App.rv",
        &app.replace("Field @", r#"Field @keydown.enter.prevent="outer" @"#),
    );
    let error = ruvue_backend_ruvis::compile_program(&entry).err().unwrap();
    assert!(
        error.message.contains("Duplicate normalized keyboard"),
        "{error:?}"
    );
}

#[test]
fn rust_forwards_default_slot_without_a_wrapper() {
    let p = Project::new("rust-forwarded-slot");
    p.write(
        "Leaf.rv",
        r#"<template><span><slot/></span></template>
<script lang="rust">#[derive(Default)] struct State {}</script>"#,
    );
    p.write(
        "Heading.rv",
        r#"<template><Leaf><slot/></Leaf></template>
<script lang="rust">use crate::views::Leaf;
#[derive(Default)] struct State {}</script>"#,
    );
    let entry = p.0.join("App.rv");
    let app = r#"<template><window><Heading>{{ title }}</Heading></window></template>
<script lang="rust">use crate::views::Heading;
#[derive(Default)] struct State { title: String }</script>"#;
    p.write("App.rv", app);
    ruvue_backend_ruvis::compile_program(&entry).unwrap();
    p.write(
        "App.rv",
        &app.replace("{{ title }}", "<template #missing>Invalid</template>"),
    );
    let error = ruvue_backend_ruvis::compile_program(&entry).err().unwrap();
    assert!(error.message.contains("Unknown slot missing"));
}

#[test]
fn native_event_parameters_follow_declared_control_interfaces() {
    let p = Project::new("native-event-types");
    for (binding, ty, ok) in [
        ("click", "PointerEvent", true),
        ("click", "MouseEvent", true),
        ("click", "KeyboardEvent", false),
        ("keydown", "KeyboardEvent", true),
        ("keydown", "InputEvent", false),
        ("click", "EventSnapshot", false),
    ] {
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">
#[derive(Default)] struct State {{}}
impl State {{fn handler(&mut self,e:{ty}){{}}}}
</script>
<template><window><button @{binding}="handler">Action</button></window></template>"#
            ),
        );
        let result = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"));
        assert_eq!(result.is_ok(), ok, "{binding} {ty}: {:?}", result.err());
    }
}

#[test]
fn embedded_rust_css_errors_point_to_the_declaring_file() {
    for scope in ["", " scoped"] {
        let p = Project::new("rust-css-owner");
        p.write(
            "Part.rv",
            &format!(
                r#"<template><div class="owned">Text</div></template>
<script lang="rust">#[derive(Default)] struct State {{}}</script>
<style{scope}>
.owned {{
  unsupported-property: 4px;
}}
</style>"#
            ),
        );
        p.write(
            "App.rv",
            r#"<template><window><Part/></window></template>
<script lang="rust">use crate::views::Part;
#[derive(Default)] struct State {}</script>"#,
        );
        let err = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"))
            .err()
            .unwrap();
        assert!(err.message.contains("unsupported-property"), "{err}");
        assert!(err.file.ends_with("Part.rv"), "{err}");
        assert_eq!(err.line, 5, "{err}");
    }
}

#[test]
fn compositing_hint_tracks_css_and_renderer_support() {
    use ruvue_backend_ruvis::{RendererFeatures, compile_for_renderer};
    let project = Project::new("compositing-hint");
    for (value, enabled) in [
        ("transform", true),
        ("opacity, transform", true),
        ("auto", false),
    ] {
        project.write(
            "App.rv",
            &format!(r#"<template><window><div style="will-change:{value}"/></window></template>"#),
        );
        let compile = |compositing_hint| {
            compile_for_renderer(
                &project.0.join("App.rv"),
                false,
                None,
                false,
                false,
                RendererFeatures {
                    compositing_hint,
                    ..Default::default()
                },
            )
        };
        if enabled {
            assert!(compile(false).is_err());
        }
        let ir = compile(true)
            .unwrap()
            .development_ir("software", "test")
            .unwrap();
        assert_eq!(
            ir["styles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|style| style["compositing_hint"] == true),
            enabled,
            "{value}"
        );
    }
}

#[test]
fn physical_popover_placements_are_explicit() {
    let p = Project::new("physical-popover");
    for side in [
        "below-left",
        "below-right",
        "left-start",
        "right-start",
        "right-start, right-center,right-end,left-start,left-center,left-end,above-center",
        "above-left,above-right,below-left,below-center,below-right",
        "above-start,below-left",
        ",left-start",
        "left-start,",
        "left-start,,right-start",
        "left-start,other",
        "bogus",
    ] {
        p.write(
            "App.rv",
            &format!(
                r#"<script lang="rust">
#[derive(Default)]
struct State {{ open:bool }}
impl State {{ fn show(&mut self){{self.open=true;}} }}
</script>
<template><window><button @click="show()">Menu</button>
<dialog popover="auto" v-model="open" placement="{side}" width="138px" height="80px">
<button>Child</button></dialog></window></template>"#
            ),
        );
        let program = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv"));
        if matches!(
            side,
            "bogus"
                | "above-start,below-left"
                | ",left-start"
                | "left-start,"
                | "left-start,,right-start"
                | "left-start,other"
        ) {
            assert!(program.is_err());
            continue;
        }
        let ir = serde_json::to_value(program.unwrap()).unwrap();
        let expected = serde_json::json!([false, side]);
        assert!(
            ir["links"]
                .as_array()
                .unwrap()
                .iter()
                .any(|link| link["popup_placement"] == expected)
        );
    }
}

#[test]
fn rust_dialog_placement_projects_a_derived_string() {
    let p = Project::new("dialog-placement");
    p.write(
        "App.rv",
        r#"<script lang="rust">
#[derive(Default)]
struct State { open:bool }
impl State {
    fn placement(&self)->String {"right-start".to_owned()}
    fn show(&mut self){self.open=true;}
}
</script>
<template><window>
<button @click="show()">Menu</button>
<dialog popover="auto" v-model="open" :placement="placement" width="auto" height="auto" autofocus>
<button>Child</button>
</dialog></window></template>"#,
    );
    let program = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
    let ir = serde_json::to_value(program).unwrap();
    assert!(
        ir["links"]
            .as_array()
            .unwrap()
            .iter()
            .any(|link| link["popup_placement"][0] == true)
    );
}

#[test]
fn fixed_table_preserves_header_scope_and_rejects_unimplemented_layouts() {
    let project = Project::new("fixed-table");
    let html = r#"<template><window><table aria-label="Inventory">
        <thead><tr><th scope="col">Name</th><th>Count</th></tr></thead>
        <tbody><tr><th scope="row">Book</th><td>2</td></tr></tbody>
    </table></window></template>
    <style>table { width:100%; table-layout:fixed; border-collapse:collapse; }</style>"#;
    let path = project.0.join("App.rv");
    project.write("App.rv", html);
    let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let bytes = app.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let cells: Vec<_> = view
        .nodes
        .iter()
        .filter(|n| matches!(n.source_tag.as_str(), "td" | "th"))
        .map(|n| n.bindings.role.as_deref())
        .collect();
    assert_eq!(
        cells,
        [
            Some("columnheader"),
            Some("columnheader"),
            Some("rowheader"),
            Some("cell")
        ]
    );
    for token in ["none", "ascending", "descending", "other"] {
        let sorted = html.replace("<th ", &format!(r#"<th aria-sort="{token}" "#));
        project.write("App.rv", &sorted);
        let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let bytes = app.binary_view("software", "desktop").unwrap();
        let view = ruvue_view::binary::decode(&bytes).unwrap();
        let sorts: Vec<_> = view
            .nodes
            .iter()
            .filter(|n| n.source_tag == "th")
            .map(|n| {
                n.bindings
                    .aria_sort
                    .as_ref()
                    .map(|(bound, s)| (*bound, s.as_str()))
            })
            .collect();
        assert_eq!(sorts, [Some((false, token)), None, Some((false, token))]);
    }
    for (from, to, message) in [
        ("<td>", r#"<td aria-sort="ascending">"#, "aria-sort"),
        ("<th>", r#"<th aria-sort="asc">"#, "aria-sort"),
        ("fixed", "auto", "table-layout"),
        ("100%", "auto", "width"),
        ("collapse;", "separate;", "border-collapse"),
        ("<td>", r#"<td colspan="2">"#, "colspan"),
        (r#"scope="row""#, r#"scope="colgroup""#, "scope"),
    ] {
        project.write("App.rv", &html.replace(from, to));
        let diagnostic = ruvue_backend_ruvis::compile_program(&path)
            .err()
            .expect("unsupported table");
        assert!(diagnostic.message.contains(message), "{diagnostic}");
    }
}

#[test]
fn scoped_autofocus_and_manual_anchor_order_round_trip() {
    let project = Project::new("scoped-autofocus");
    let path = project.0.join("App.rv");
    let src = include_str!("../../../tools/events/NoteAutofocus.rv").replacen(
        "tab-order=",
        r#"cross-offset="-2.5px" tab-order="#,
        1,
    );
    project.write("App.rv", &src);
    let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
    let bytes = app.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let anchors: Vec<_> = view
        .nodes
        .iter()
        .filter(|n| n.bindings.overlay_tab_anchor)
        .collect();
    assert_eq!(anchors.len(), 2);
    assert_eq!(
        anchors[0].bindings.popup_cross_offset,
        Some((false, "-2.5px".into()))
    );
    assert_eq!(anchors[1].bindings.popup_cross_offset, None);
    assert_eq!(
        view.nodes.iter().filter(|n| n.bindings.autofocus).count(),
        2
    );
    for (bad, reason) in [
        (
            src.replace("<button>Inside", "<button autofocus>Inside"),
            "Only one autofocus control per dialog",
        ),
        (
            src.replace("<button @click", "<button autofocus @click"),
            "Only one autofocus control per document",
        ),
        (src.replace("-2.5px", "NaNpx"), "cross-offset"),
        (src.replace("manual", "auto"), "tab-order"),
    ] {
        project.write("App.rv", &bad);
        let error = ruvue_backend_ruvis::compile_program(&path)
            .err()
            .expect("invalid overlay");
        assert!(error.message.contains(reason), "{error:?}");
    }
}

#[test]
fn manual_overlay_trap_focus_is_opt_in() {
    let project = Project::new("overlay-trap-focus");
    let path = project.0.join("App.rv");
    let src = include_str!("../../../tools/events/TrapFocus.rv");
    for (attr, expected) in [
        ("trap-focus", true),
        ("trap-focus=\"false\"", false),
        ("", false),
    ] {
        project.write("App.rv", &src.replace("trap-focus", attr));
        let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let bytes = app.binary_view("software", "desktop").unwrap();
        let view = ruvue_view::binary::decode(&bytes).unwrap();
        let overlay = view
            .nodes
            .iter()
            .find(|n| n.bindings.manual_overlay)
            .unwrap();
        assert_eq!(overlay.bindings.overlay_trap_focus, expected);
    }
    for bad in [
        src.replace("manual", "auto"),
        src.replace("trap-focus", "trap-focus=\"maybe\""),
    ] {
        project.write("App.rv", &bad);
        assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
    }
}

#[test]
fn inherited_dir_prunes_only_fixed_component_inputs() {
    let p = Project::new("direction-prop");
    p.write(
        "Part.rv",
        r#"<template><div :dir="dir"><button>Child</button></div></template>
<script lang="rust">struct Props {dir:Option<String>}
#[derive(Default)] struct State {}</script>"#,
    );
    p.write("App.rv",r#"<template><window><section dir="rtl"><Part/><Part dir="ltr"/><Part :dir="current"/></section></window></template>
<script lang="rust">use crate::views::Part;
#[derive(Default)] struct State {current:String}</script>"#);
    let program = ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
    let bytes = program.binary_view("software", "desktop").unwrap();
    let view = ruvue_view::binary::decode(&bytes).unwrap();
    let dirs: Vec<_> = view
        .nodes
        .iter()
        .filter(|n| n.source_tag == "button")
        .map(|n| {
            let owner = n.style_owner.map_or(n, |i| &view.nodes[i]);
            owner
                .styles
                .iter()
                .map(|&i| view.styles[i].html_rtl)
                .collect::<std::collections::BTreeSet<_>>()
        })
        .collect();
    assert_eq!(
        dirs,
        vec![[true].into(), [false].into(), [false, true].into()]
    );
}

#[test]
fn selector_projection_respects_the_compound_and_component_scope() {
    let p = Project::new("tree-selector");
    p.write(
        "App.rv",
        r#"<template><window>
        <button class="info" :aria-expanded="open">Info</button>
        <div role="tree" aria-label="Files">
            <div role="treeitem" tabindex="0" :aria-expanded="expanded">Projects</div>
        </div>
    </window></template>
    <script lang="rust">
    #[derive(Default)]
    struct State { open: bool }
    impl State { fn expanded(&self) -> Option<bool> { None } }
    </script>
    <style scoped>.info[aria-expanded="true"] { color: red; }</style>"#,
    );
    ruvue_backend_ruvis::compile_program(&p.0.join("App.rv")).unwrap();
}
#[test]
fn tab_origin_end_is_opt_in_and_round_trips() {
    let p = Project::new("tab-origin-end");
    let path = p.0.join("App.rv");
    let modal = include_str!("../../../tools/events/DialogRestore.rv");
    let manual = include_str!("../../../tools/events/TrapFocus.rv");
    for fixture in [modal, manual] {
        let source = fixture.replacen("<dialog ", r#"<dialog tab-origin="end" "#, 1);
        p.write("App.rv", &source);
        let app = ruvue_backend_ruvis::compile_program(&path).unwrap();
        let bytes = app.binary_view("software", "desktop").unwrap();
        let mut view = ruvue_view::binary::decode(&bytes).unwrap();
        assert_eq!(
            view.nodes
                .iter()
                .filter(|n| n.bindings.tab_origin_end)
                .count(),
            1
        );
        view.nodes[0].bindings.tab_origin_end = true;
        assert!(view.validate_tables().is_err());
        for invalid in [
            "tab-origin=\"last\"",
            ":tab-origin=\"open\"",
            "tab-origin=\"end\" tab-origin=\"end\"",
        ] {
            p.write("App.rv", &source.replace("tab-origin=\"end\"", invalid));
            assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
        }
    }
    p.write(
        "App.rv",
        &manual.replace("trap-focus", "tab-origin=\"end\""),
    );
    assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
}

fn slot_values(plan: &ruvue_view::Plan, key: &serde_json::Value) -> [bool; 2] {
    use ruvue_view::Scalar;
    let i: usize = key
        .as_str()
        .unwrap()
        .strip_prefix("rvView")
        .unwrap()
        .parse()
        .unwrap();
    [false, true].map(|flag| {
        let Scalar::Bool(value) = plan.slots[i]
            .expr
            .evaluate(&mut |_| Ok(Scalar::Bool(flag)))
            .unwrap()
        else {
            panic!("expected bool")
        };
        value
    })
}
