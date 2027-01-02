//! Versioned data sent to one-shot development hosts.
use super::*;
#[path = "offline.rs"]
mod offline;
#[path = "static_view.rs"]
mod static_view;
use serde_json::{Value as Json, json};

use ruvue_view::binary::IR_VERSION as VERSION;
enum HostKind {
    Development,
    Release,
    Static,
    StaticCargo,
    Prepared,
    Cargo,
}
use std::borrow::Cow;
type LookupRow = ((usize, usize, usize), usize);
// One borrowed projection for both complete RVUI and watch equivalence.
// Bindings are retained by move and compared directly by the watch session.
#[derive(Serialize, PartialEq, Eq)]
pub(super) struct NodeFields<'a> {
    #[cfg_attr(test, serde(serialize_with = "count_node_encoding"))]
    source_tag: Cow<'a, str>,
    tag: Cow<'a, str>,
    parent: Option<usize>,
    literal: Option<usize>,
    classes: Cow<'a, [String]>,
    query_classes: Cow<'a, [(String, usize, usize)]>,
    mask: usize,
    relations: Cow<'a, [[usize; 4]]>,
    switch: Option<(usize, Cow<'a, str>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_case: Option<Vec<u8>>,
    #[serde(rename = "styleOwner", skip_serializing_if = "Option::is_none")]
    style_owner: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inherited: Option<Cow<'a, [usize]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lookup: Option<Vec<LookupRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    styles: Option<Vec<usize>>,
}

#[cfg(test)]
thread_local! {
    pub(super) static NODE_ENCODINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn count_node_encoding<S: serde::Serializer>(tag: &str, serializer: S) -> Result<S::Ok, S::Error> {
    NODE_ENCODINGS.with(|n| n.set(n.get() + 1));
    serializer.serialize_str(tag)
}

impl NodeFields<'_> {
    // Persist only a new run. Paint indices and lookup rows move without a second allocation.
    pub(super) fn retain(self) -> NodeFields<'static> {
        NodeFields {
            source_tag: Cow::Owned(self.source_tag.into_owned()),
            tag: Cow::Owned(self.tag.into_owned()),
            parent: self.parent,
            literal: self.literal,
            classes: Cow::Owned(self.classes.into_owned()),
            query_classes: Cow::Owned(self.query_classes.into_owned()),
            mask: self.mask,
            relations: Cow::Owned(self.relations.into_owned()),
            switch: self
                .switch
                .map(|(id, name)| (id, Cow::Owned(name.into_owned()))),
            text_case: self.text_case,
            style_owner: self.style_owner,
            inherited: self.inherited.map(|ids| Cow::Owned(ids.into_owned())),
            lookup: self.lookup,
            styles: self.styles,
        }
    }
}
impl Program {
    pub const DEVELOPMENT_IR_VERSION: u32 = VERSION;

    pub fn native_source(&self) -> std::borrow::Cow<'_, str> {
        if !self.deferred {
            return std::borrow::Cow::Borrowed(&self.rust);
        }
        let mut source = generate(&self.ui, &self.links);
        source.push_str(&self.rust);
        std::borrow::Cow::Owned(source)
    }
    /// Keep the debug IR exporter independent of the packaged wire format.
    pub fn binary_view(&self, renderer: &str, mode: &str) -> Result<Vec<u8>, String> {
        let data = self.development_ir(renderer, mode)?;
        let view: ruvue_view::binary::View =
            serde_json::from_value(data).map_err(|e| format!("RVUI lowering: {e}"))?;
        view.validate_tables()?;
        ruvue_view::binary::encode(view)
    }
    pub fn development_ir(&self, renderer: &str, mode: &str) -> Result<Json, String> {
        self.encode_document(renderer, mode, 8 * 1024 * 1024)
    }
    pub(super) fn node_record(row: &NodeFields<'_>, link: &Link) -> Result<Json, String> {
        let mut record = serde_json::to_value(row).map_err(|e| e.to_string())?;
        let mut data = serde_json::to_value(link).map_err(|e| e.to_string())?;
        if let Some(image) = &link.image {
            data["image"]["paths"] = json!(image.paths);
        }
        if let Some(image) = &link.background_image {
            data["background_image"]["paths"] = json!(image.paths);
        }
        record["bindings"] = data;
        Ok(record)
    }
    fn encode_document(
        &self,
        renderer: &str,
        mode: &str,
        key_budget: usize,
    ) -> Result<Json, String> {
        let ui = &self.ui;
        let mut nodes = Vec::with_capacity(ui.nodes.len());
        let pool = self.walk_paints(key_budget, None, |row, link| {
            nodes.push(Self::node_record(&row, link)?);
            Ok(())
        })?;
        let mut document = self.document_header(renderer, mode, &self.ui.resources);
        document["styles"] = Json::Array(pool);
        document["nodes"] = Json::Array(nodes);
        Ok(document)
    }
    pub(super) fn document_header(&self, renderer: &str, mode: &str, strings: &[String]) -> Json {
        let ui = &self.ui;
        let root = &ui.nodes[0];
        let document = json!({
            "version":VERSION,"contract":1,"engine":"native","renderer":renderer,"mode":mode,
            "tabBoundary":ui.tab_boundary(),
            "title":root.resource("title").map_or("Ruvue",|i|&ui.resources[i]),
            "size":[root.px("width",480.) as u32,root.px("height",240.) as u32],
            "strings":strings,"motionMedia":ui.motion_media,"orientationMedia":ui.orientation_media,"extraAxes":&ui.extra_axes[..2],"resolution":ui.extra_axes[2],"breakpoints":ui.breakpoints,"switches":ui.switches.len(),
            "bridge":self.bridge_data
        });
        document
    }

    pub(super) fn walk_paints(
        &self,
        mut key_budget: usize,
        mut watch: Option<(&mut WatchRevision, &mut Vec<Arc<str>>)>,
        mut visit: impl FnMut(NodeFields<'_>, &Link) -> Result<(), String>,
    ) -> Result<Vec<Json>, String> {
        let ui = &self.ui;
        // Pointers are only used inside this immutable walk. Distinct owners
        // may have shared live tables even when their bindings differ.
        let mut shared_paints = BTreeMap::new();
        let mut dictionary = BTreeMap::new();
        // Reuse the dictionary index before constructing another JSON tree.
        // Bound extra keys per document, independently of the wire budget.
        let mut encoded = BTreeMap::new();
        // A matching input selector is sufficient, but not necessary, for
        // sharing. After CSS resolution different selectors can converge.
        // Canonical owners must always point directly to an earlier full row.
        let mut owners = Vec::new();
        let mut tables = BTreeMap::new();
        let mut pool = Vec::new();
        for (node, link) in ui.nodes.iter().zip(self.links.iter()) {
            // Reuse only immutable tables. Literals and script bindings remain
            // instance-local. Images can override dimensions during encoding.
            let owner = node.style_owner;
            let shared = owner != node.id
                && node.primitive != "img"
                && link.vector == self.links[owner].vector;
            let mut styles = Vec::new();
            let reusable =
                !shared && node.id != 0 && node.primitive != "img" && link.vector.is_none();
            let cached = watch
                .as_mut()
                .and_then(|(revision, _)| revision.take_encoded(node))
                .or_else(|| shared_paints.get(&Arc::as_ptr(&node.live_styles)).cloned())
                .filter(|_| reusable);
            if let Some(rows) = cached.as_ref()
                && let Some((revision, paints)) = watch.as_mut()
            {
                revision.timings.reused_paints += rows.len();
                for row in rows.iter() {
                    let index = *dictionary.entry(row.clone()).or_insert_with(|| {
                        let index = paints.len();
                        paints.push(row.clone());
                        index
                    });
                    styles.push(index);
                }
            }
            let variants = if shared || cached.is_some() {
                &[][..]
            } else {
                &node.live_styles[..]
            };
            for s in variants {
                let key = if reusable && key_budget > 0 {
                    let key = s.development_key().map_err(|e| e.to_string())?;
                    if let Some(&index) = encoded.get(&key) {
                        styles.push(index);
                        continue;
                    }
                    Some(key)
                } else {
                    None
                };
                let mut style = s
                    .development_style()
                    .ok_or("Unsupported development effect or viewport formula")?;
                let layout = style["layout"].as_object_mut().unwrap();
                if node.id == 0 && !s.explicit_flex() {
                    layout
                        .entry("flex_direction")
                        .or_insert(json!("FlexDirection::Column"));
                }
                if node.primitive == "img" {
                    for key in ["width", "height"] {
                        if let Some(StaticProperty::Pixels(v)) = node.properties.get(key) {
                            layout
                                .entry(format!("size.{key}"))
                                .or_insert(json!(format!("length({v:?})")));
                        }
                    }
                }
                for (key, value) in layout.iter_mut() {
                    let Some(v) = value.as_str() else { continue };
                    if key.starts_with("grid_")
                        && let Some(raw) = v.strip_prefix('@')
                    {
                        *value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
                        continue;
                    }
                    *value = json!(
                        v.strip_prefix("Some(")
                            .and_then(|v| v.strip_suffix(')'))
                            .unwrap_or(v)
                            .rsplit("::")
                            .next()
                            .unwrap()
                    );
                }
                if let Some(svg) = &link.vector {
                    style["svg"] = json!(s.paint_svg(svg));
                }
                let bytes: Arc<str> = serde_json::to_string(&style)
                    .map_err(|e| e.to_string())?
                    .into();
                let index = *dictionary.entry(bytes.clone()).or_insert_with(|| {
                    if let Some((_, paints)) = watch.as_mut() {
                        let index = paints.len();
                        paints.push(bytes);
                        index
                    } else {
                        let index = pool.len();
                        pool.push(style);
                        index
                    }
                });
                if let Some(key) = key {
                    key_budget = key_budget.saturating_sub(key.capacity());
                    if key_budget > 0 {
                        encoded.insert(key, index);
                    }
                }
                styles.push(index);
            }
            if reusable && let Some((revision, paints)) = watch.as_mut() {
                revision.remember(node, cached, &styles, paints);
                if Arc::strong_count(&node.live_styles) > 2
                    && let Some(rows) = revision.encoded(node.id)
                {
                    shared_paints.insert(Arc::as_ptr(&node.live_styles), rows);
                }
            }
            let switch = ui.controls.iter().find_map(|(&index, &id)| {
                (node.id == id).then(|| (index, Cow::Borrowed(ui.switches[index].as_str())))
            });
            let canonical = if shared {
                owners[owner]
            } else {
                *tables
                    .entry((styles.clone(), &node.inherited_ids, &node.lookup))
                    .or_insert(node.id)
            };
            owners.push(canonical);
            let own = canonical == node.id;
            visit(
                NodeFields {
                    source_tag: Cow::Borrowed(&node.source_tag),
                    tag: Cow::Borrowed(&node.primitive),
                    parent: node.parent,
                    literal: node.resource("text"),
                    classes: Cow::Borrowed(&node.class_fields),
                    query_classes: Cow::Borrowed(&node.query_classes),
                    mask: node.state_mask,
                    relations: Cow::Borrowed(&node.relations),
                    switch,
                    text_case: node
                        .live_styles
                        .iter()
                        .any(|s| s.text_case != 0 || s.preserve_spaces)
                        .then(|| {
                            node.live_styles
                                .iter()
                                .map(|s| s.text_case | (u8::from(s.preserve_spaces) << 2))
                                .collect()
                        }),
                    style_owner: (!own).then_some(canonical),
                    inherited: own.then_some(Cow::Borrowed(&node.inherited_ids)),
                    lookup: own.then(|| {
                        node.lookup
                            .iter()
                            .map(|(&key, &value)| (key, value))
                            .collect()
                    }),
                    styles: own.then_some(styles),
                },
                link,
            )?;
        }
        Ok(pool)
    }
    /// For a shared desktop host only the marker and behavior depend on the
    /// application. Native bindings and surface arms require the complete check.
    pub fn watch_behavior(&self) -> Option<(String, String)> {
        let module = self.behavior.as_ref()?;
        if !self.native.is_empty() || self.links.iter().any(|l| l.surface.is_some()) {
            return None;
        }
        let mut behavior = String::new();
        append_behavior(&mut behavior, module);
        Some((module.marker(self.sources.first()?), behavior))
    }
    pub fn development_host(&self, renderer: &str, mode: &str, tail: &str) -> String {
        self.view_host(renderer, mode, tail, HostKind::Development)
    }
    pub fn release_host(&self, renderer: &str, mode: &str, tail: &str) -> String {
        self.view_host(renderer, mode, tail, HostKind::Release)
    }

    /// Cargo includes this module from a prepared source tree. Only the
    /// generated host is specialized, never the user's module text.
    pub fn prepared_host(&self, renderer: &str, tail: &str) -> String {
        self.view_host(renderer, "desktop", tail, HostKind::Prepared)
    }

    /// Standalone Cargo build with the view stored in the build script output.
    pub fn cargo_host(&self, renderer: &str, tail: &str) -> String {
        self.view_host(renderer, "desktop", tail, HostKind::Cargo)
    }

    pub fn static_host(&self, renderer: &str, mode: &str, tail: &str) -> String {
        self.view_host(renderer, mode, tail, HostKind::Static)
    }
    pub fn static_cargo_host(&self, renderer: &str, tail: &str) -> String {
        self.view_host(renderer, "desktop", tail, HostKind::StaticCargo)
    }
    fn view_host(&self, renderer: &str, mode: &str, tail: &str, kind: HostKind) -> String {
        let prepared = matches!(kind, HostKind::Prepared | HostKind::Cargo);
        let compiled = matches!(kind, HostKind::Static | HostKind::StaticCargo);
        let pooled = !compiled
            && self.behavior.is_some()
            && mode == "desktop"
            && !matches!(kind, HostKind::Development);
        let mut code = runtime(&self.ui, &self.links, !compiled, pooled);
        let rust = self.behavior.is_some();
        if rust {
            code.push_str(&worker_source_for(pooled));
            if self.links.iter().any(|l| l.surface.is_some()) {
                code = code.replace(
                    "// @surface_publish",
                    "self.model.surface_port=Some(self.native.port());",
                );
            }
        }
        if rust {
            code.push_str(include_str!("graphics.inc"));
            code = code.replace("type ListRows = Vec<Row>;", "use ruvue_runtime::native_view::lists::ListRows;").replace("// @native_drafts","drafts: HashMap<Handle,String>, graphics:ruvue_runtime::graphics::GraphicsPort,")
                .replace("false /* @host_drawing */","live.graphics.get(key).is_some_and(|g|g.world.is_some())")
                .replace("// @host_pick",r#"
                    if let Some(world)=live.graphics.get(_key).and_then(|g|g.world.as_ref())
                        && let Some(point)=world.viewport_point(scene,_position) {
                        return Some(R::Pick(ruvue_runtime::app::Pick{point,shape:world.hit(point).map(|id|id.to_string())}));
                    }
                "#)
                .replace("// @graphics_state","graphics:BTreeMap<Key,NativeGraphic>,")
                .replace("// @graphics_init","graphics:BTreeMap::new(),")
                .replace("// @graphics_present","self.sync_graphics(_scene)?;")
                .replace("// @graphics_sync","self.sync_graphics(scene)?;")
                .replace("// @graphics_remove","self.remove_graphics(scene, |k| positions.contains_key(k) && !keep.contains(k))?;")
                .replace("// @graphics_bind","if let Some((drawing,token))=&d.graphics { self.bind_graphic(scene, model, &d.key, h, *drawing, token)?; }")
                .replace("// @graphics_reuse","if let Some((drawing,token))=&d.graphics { self.bind_graphic(scene, model, &d.key, p.handle, *drawing, token)?; }")
                .replace("// @debug_epoch", "tuple.field(&self.epoch());")
                .replace("0u64 /* @native_epoch */", r#"row.and_then(|r| r.get("rvEpoch"))
                    .map(|epoch| epoch.parse::<u64>().map_err(|_| "Invalid row epoch"))
                    .transpose()?.unwrap_or_default()"#)
                .replace("// @native_control",r#"scene.set_editor_controlled(h,true).map_err(|e| format!("Controlled field: {e:?}"))?;
                    if let Some(editor)=scene.editor(h) {
                        t.project_editor_text(&mut self.editor_sources,h,&mut d.text,editor.text(),editor.is_password());
                    }"#)
                .replace("// @native_reconcile",r#"
                if !keep_draft && t.editor.is_some() && retained && let Some(p)=&prev {
                    if let Some(draft)=model.drafts.get(&p.handle) {
                        t.project_editor_text(&mut self.editor_sources,p.handle,&mut d.text,draft,scene.editor(p.handle).is_none_or(|e|e.is_password()));
                    } else if let Some(value)=&d.text {
                        // Explicit property bindings assign after listener dispatch.
                        // Acknowledging an echo still consumes the pending native batch.
                        let assign=t.value_property && scene.editor(p.handle)
                            .is_some_and(|e|!e.composing() && e.text()!=value);
                        let corrected=if assign {
                            scene.set_editor_value(p.handle,value)
                        } else {
                            scene.reconcile_editor(p.handle,value)
                        }.map_err(|e|format!("Reconcile editor: {e:?}"))?;
                        if corrected && let Some(profile)=&mut self.profile {profile.corrections+=1;}
                        // A single-line field can share a model with a multiline editor.
                        // Its normalized display must not echo as another input.
                        if let Some(editor)=scene.editor(p.handle) {
                            t.project_editor_text(&mut self.editor_sources,p.handle,&mut d.text,editor.text(),editor.is_password());
                        }
                    }
                }"#)
                .replace("// @routed_draft",r#"if self.session.worker.busy() || self.session.worker.queued()!=0 {
                    self.model.drafts.insert(node.handle,text.to_string());
                    continue;
                }"#)
                .replace("// @native_input",r#"if let Some(previous)=self.model.drafts.get(&node.handle) {
                    if previous==text {continue;}
                } else"#)
                .replace("// @discard_reset_draft","self.model.drafts.remove(&node.handle);")
                .replace("// @native_draft","self.model.drafts.insert(node.handle,text.to_string());")
                .replace("// @native_ack",r#"if !self.session.worker.busy() && self.session.worker.queued()==0 && !self.model.drafts.is_empty(){
                    self.model.drafts.clear();
                    if patch.is_empty() {return Ok(true);}
                }"#);
            code.push_str(
                &tail
                    .replace("None::<u64> /* @probe_epoch */", "Some(k.epoch())")
                    .replace(
                        "// @await_tasks",
                        r#"
            if op == "awaitTasks" {
                if arg.as_bool()!=Some(true) {return Err("Expected awaitTasks: true".into());}
                let end = std::time::Instant::now() + Duration::from_secs(5);
                while self.bridge.next_task(Some(end)).map_err(|e|e.to_string())? {
                    self.flush()?;
                }
                return Ok(json!({"action":op,"ok":true}));
            }"#,
                    ),
            );
        } else {
            code.push_str(tail);
        }
        if rust && mode == "desktop" {
            code.push_str(include_str!("startup.inc"));
            code = code
                .replace(
                    "// @startup_scene",
                    r#"if startup::mark("scene_ready"){scene.set_render_timing(true);}"#,
                )
                .replace("// @startup_state", r#"startup::mark("worker_started");"#)
                .replace("self.mounted = true;",r#"if !self.mounted {startup::mark("state_ready");} self.mounted = true;"#)
                .replace("// @startup_window", r#"startup::mark("window_begin");"#)
                .replace("// @startup_prepare", r#"startup::mark("before_render");"#)
                .replace(
                    "// @startup_present",
                    r#"startup::mark("first_callback");if presented.borrow().bridge.mounted {startup::finish(stats.compute_time);}"#,
                )
                .replace("fn main() {", r#"fn main() { startup::mark("main");"#);
        }
        if compiled {
            let module = self.behavior.as_ref().expect("Rust view");
            code = code
                .replace(
                    "document().nodes.iter().any(|n|n.bindings.password)",
                    "templates().iter().any(|n|n.password)",
                )
                .replace("&document().plan", "binding_plan()")
                .replace(
                    "document().nodes.iter().any(|n|n.bindings.windowed)",
                    "templates().iter().any(|n|n.windowed)",
                );
            if matches!(kind, HostKind::StaticCargo) {
                for (name, enabled) in [("native-view", true), ("gpu", renderer == "gpu")] {
                    code = code.replace(
                        &format!("feature = {name:?}"),
                        if enabled { "all()" } else { "any()" },
                    );
                }
            }
            append_templates(&mut code, &self.ui, &self.links);
            code.push_str(&static_view::bindings(&module.plan));
            append_behavior(&mut code, module);
            return code;
        }
        // Generated applications have static function tables. A development
        // host binds the same operations to the current document instead.
        let mut host = String::new();
        for line in code.lines() {
            if let Some((key, ty)) = line.split_once(": fn(")
                && matches!(
                    key.trim(),
                    "select" | "effects" | "style" | "editor_style" | "lookup"
                )
            {
                let bounds = if pooled { " + Send + Sync" } else { "" };
                writeln!(
                    host,
                    "{key}: Box<dyn Fn({}{bounds}>,",
                    ty.trim_end_matches(',')
                )
                .unwrap();
            } else {
                writeln!(host, "{line}").unwrap();
            }
        }
        host = host
            .replace("enum Extras {", "#[derive(Clone)]\nenum Extras {")
            .replace(
                "fn(&ruvue_runtime::resources::Cancellation) -> ResourceBytes",
                "std::sync::Arc<dyn Fn(&ruvue_runtime::resources::Cancellation) -> ResourceBytes + Send + Sync>",
            )
            .replace(
                "type ViewTable<T> = &'static [T];",
                "type ViewTable<T> = std::sync::Arc<[T]>;",
            )
            .replace(
                "image: Option<ImageSpec>",
                "image: Option<std::rc::Rc<ImageSpec>>",
            )
            .replace("specs: &'static [Template]", "specs: &[Template]")
            .replace(
                "styles: &'static [(ui::ImageFit, [f32; 2], f32, bool, Option<ui::Ink>)]",
                "styles: ViewTable<(ui::ImageFit, [f32; 2], f32, bool, Option<ui::Ink>)>",
            )
            .replace("struct FontSpec {family:&'static str,alias:&'static str,", "struct FontSpec {family:String,alias:String,")
            .replace(
                "type ResourceFile = (&'static str,",
                "type ResourceFile = (String,",
            )
            .replace(
                "&self.mounted, self.specs)?",
                "&self.mounted, &self.specs)?",
            )
            .replace("h, _layers)", "h, &_layers)")
            .replace("// @name_strings", "let strings_doc=document();")
            .replace("STRINGS[i].to_owned()", "document().strings[i].to_string()")
            .replace("STRINGS[i]", "strings_doc.strings[i].as_str()")
            .replace("fn main() {", "fn run_document() {");
        for (name, expr) in [
            ("SIZE.", "document().size."),
            ("TAB_BOUNDARY", "document().tab_boundary"),
            ("TITLE,", "development_title(),"),
            ("TAGS[", "document().tags["),
            ("STRINGS[", "document().strings["),
            ("ORIENTATION_MEDIA", "document().orientation_media"),
            ("MOTION_MEDIA", "document().motion_media"),
            ("EXTRA_AXES[", "document().extra_axes["),
            ("BREAKPOINTS.", "document().breakpoints."),
            ("SWITCH_COUNT", "document().switches"),
            ("KINDS", "document().kinds.as_ref()"),
            ("ARRAYS.", "document().arrays."),
            ("SLOTS", "document().slots"),
            ("FLAGS.", "document().flags."),
        ] {
            host = host.replace(name, expr);
        }
        writeln!(
            host,
            "const HOST:(u32,&str,&str,&str)=({VERSION},\"native\",{renderer:?},{mode:?});"
        )
        .unwrap();
        let can_watch = rust && mode == "desktop" && matches!(kind, HostKind::Development);
        let mut load = loader(
            rust,
            prepared,
            can_watch,
            rust && matches!(kind, HostKind::Development),
            matches!(kind, HostKind::Cargo),
        );
        if rust && mode == "desktop" {
            load = load
                .replace("fn main() {", r#"fn main() { startup::mark("main");"#)
                .replace(
                    "rvui::decode(&bytes)?",
                    "rvui::decode_measured(&bytes,|stage|{startup::mark(stage);})?",
                )
                .replace("// @startup_read", r#"startup::mark("rvui_read");"#)
                .replace("// @startup_parse", r#"startup::mark("rvui_parse");"#)
                .replace("// @startup_decode", r#"startup::mark("rvui_decode");"#);
        }
        if pooled {
            // Only immutable RVUI rows share options. Watch and inspection
            // sessions deserialize owned JSON with their existing lifetimes.
            host = host
                .replace(
                    "Scene::new(size.0, size.1, 1.).unwrap()",
                    "scene_for_template(size)",
                )
                .replace("std::rc::Rc<ImageSpec>", "std::sync::Arc<ImageSpec>")
                .replace("std::rc::Rc<Template", "std::sync::Arc<Template")
                .replace(
                    "document().nodes.iter().any(|n|n.bindings.password)",
                    "document().tree.password",
                )
                .replace(
                    "document().nodes.iter().any(|n|n.bindings.windowed)",
                    "document().tree.windowed",
                );
            for (first, next, replacement) in [
                ("let mut paints=HashMap::new();", "let blocks:Vec<_>=", ""),
                (
                    "let styles=table(ids.iter()",
                    "let viewport:Vec<bool>",
                    // Preserve decoding of hidden variants during initial projection.
                    "for &id in &ids { with_paint(id,literal,|_,_|()); }\n        let effects=ids.clone(); let layouts=ids.clone();\n        ",
                ),
                (
                    "effects: Box::new(move |i| effects[i].3",
                    "editor_style: Box::new",
                    r#"effects: Box::new(move |i| with_paint(effects[i],literal,|p,_|p.3.clone())),
        style: Box::new(move |i,vp| with_paint(layouts[i],literal,|p,base|{
            let layout=if viewport[i] {
                decode_layout(&layout_doc.styles[layouts[i]].layout,vp,base)
            } else { p.0.clone() };
            (layout,p.1.clone(),p.2.clone())
        })),
        "#,
                ),
            ] {
                let start = load.find(first).unwrap();
                let end = start + load[start..].find(next).unwrap();
                load.replace_range(start..end, replacement);
            }
            load = load
                .replace("nodes: Vec<rvui::Node>,", "tree: TemplateTree,")
                .replace("    tags: ViewTable<&'static str>,", "")
                .replace("        tags:table(data.nodes.iter().map(|n|symbol(&n.tag))),", "")
                .replace("nodes:data.nodes,", "tree:TemplateTree::new(data.nodes),")
                .replace("fn templates() -> ViewTable<Template> {", "fn project_templates(nodes:&[rvui::Node]) -> ViewTable<Template> {")
                .replace("doc.nodes", "nodes")
                .replace("rvui::Node", "rvui::SharedNode")
                .replace("rvui::decode_measured(", "rvui::decode_shared_measured(")
                .replace("// @binding_cache", "let mut options=HashMap::new(); let mut last=vec![None;blocks.len()]; let mut queries=QueryBuilder::default(); queries.store.entries.reserve_exact(nodes.iter().map(|n|n.query_classes.len()).sum());")
                .replace("    table(nodes.iter().zip(slots)", "    let projected=table(nodes.iter().zip(slots)")
                .replace("/* @options_arg */)))", "/* @options_arg */)));\n    doc.tree.classes.set(queries.store).ok().expect(\"duplicate class projection\");\n    projected")
                .replace("template(node,blocks[id].clone() /* @options_arg */)", r#"{
        // One entry per style block. No occurrence owns another row's parent,
        // literal, text path or reflected classes. All shared inputs are checked.
        let slot: &mut Option<(&rvui::SharedNode, std::rc::Rc<TemplateAttrs>)>=&mut last[id];
        let attrs=match slot {
            Some((n,attrs)) if std::ptr::eq(&*n.bindings,&*node.bindings)
                && n.tag==node.tag && n.source_tag==node.source_tag
                && n.switch==node.switch && n.classes==node.classes
                && n.relations==node.relations && n.text_case==node.text_case => attrs.clone(),
            _=>{
                let attrs=std::rc::Rc::new(template(node,blocks[id].clone(),nodes,&mut options));
                *slot=Some((node,attrs.clone()));
                attrs
            }
        };
        Template {
            parent:node.parent, text:node.bindings.text.bind(), literal_text:node.literal,
            query_classes:queries.append(&node.query_classes),
            attrs,
        }
    }"#)
                .replace("    Template {\n        contents:", "    TemplateAttrs {\n        contents:")
                .replace("        parent: node.parent.bind(),", "")
                .replace("    let literal=node.literal;", "")
                .replace("        literal_text: literal,", "")
                .replace("        query_classes: table(node.query_classes.iter().map(|(name,g,l)|(name.bind(),*g,*l))),", "")
                .replace("        text: b.text.bind(),", "")
                .replace("block:std::rc::Rc<TemplateBlock>)->Template{", r#"block:std::rc::Rc<TemplateBlock>,
    nodes:&[rvui::SharedNode],options:&mut HashMap<(*const rvui::Bindings,*const TemplateBlock,bool),std::rc::Rc<TemplateOptions>>)->TemplateAttrs{"#)
                .replace("// @binding_start", r#"options: options.entry((
            std::ptr::from_ref(&**b),std::rc::Rc::as_ptr(&block),native_choice
        )).or_insert_with(|| std::rc::Rc::new(TemplateOptions {"#)
                .replace("// @binding_end", "})).clone(),")
                .replace("std::rc::Rc", "std::sync::Arc")
                .replace("type Wire=rvui::View;", include_str!("immutable_view.inc"));
        }
        if mode == "inspect"
            && renderer == "software"
            && matches!(kind, HostKind::Development)
            && host.contains("fn execute() -> Check<Json>")
        {
            host = offline::specialize(host, &mut load);
        }
        host.push_str(&load.replace("// @symbols", include_str!("symbols.inc")));
        host.push_str(include_str!("development_style.inc"));
        if prepared {
            for (name, enabled) in [("native-view", true), ("gpu", renderer == "gpu")] {
                host = host.replace(
                    &format!("feature = {name:?}"),
                    if enabled { "all()" } else { "any()" },
                );
            }
        }
        if let Some(module) = &self.behavior {
            if can_watch {
                // Template closures retain only the immutable paint pool.
                // This lets a binding-only revision exclusively update Document.
                host=host
                    .replace("type ViewPaint=rvui::Paint;", "type ViewPaint=std::sync::Arc<rvui::Paint>;")
                    .replace("type Wire=rvui::View;", "type Wire=rvui::View<rvui::Bindings,ViewPaint>;")
                    .replace("struct Template {","#[derive(Clone)] struct Template {")
                    .replace("struct Document {","#[derive(Clone)] struct Document {")
                    .replace("nodes: Vec<rvui::Node>,","nodes: std::sync::Arc<Vec<std::sync::Arc<rvui::Node>>>,")
                    .replace("nodes:data.nodes,","nodes:std::sync::Arc::new(data.nodes.into_iter().map(std::sync::Arc::new).collect()),")
                    .replace("plan: ruvue_runtime::view::Plan,", "plan: std::sync::Arc<ruvue_runtime::view::Plan>,")
                    .replace("plan:bridge.plan.ok_or(\"Missing binding plan\")?,","plan:std::sync::Arc::new(bridge.plan.ok_or(\"Missing binding plan\")?),")
                    .replace("styles: Vec<ViewPaint>,","styles: std::sync::Arc<Vec<ViewPaint>>,")
                    .replace("styles:data.styles,","styles:std::sync::Arc::new(data.styles),")
                    .replace("let layout_doc=document();","let layout_doc=doc.styles.clone();")
                    .replace("let editor_doc=document();","let editor_doc=doc.styles.clone();")
                    .replace("layout_doc.styles[","layout_doc[")
                    .replace("editor_doc.styles[","editor_doc[")
                    .replace("/* @ink_overlays */","|| !live.style_edits.is_empty() || !live.prior.is_empty()")
                    .replace("// @trial_overlays", "std::mem::swap(&mut trial.style_edits,&mut live.style_edits);")
                    .replace("// @revision_state","prior:HashMap<Handle,(Effects,bool)>,style_edits:BTreeMap<usize,StyleOverride>,paint_users:PaintUsers,")
                    .replace("// @revision_init","prior:Default::default(),style_edits:Default::default(),paint_users:Default::default(),")
                    .replace("/* @fixed_watch */","&& self.style_edits.is_empty() && self.prior.is_empty()")
                    .replace("// @watch_style","if !self.style_edits.is_empty() { self.override_style(d.key.0,variant,&mut layout,&mut visual); }")
                    .replace("/* @revision_effects */ (t.effects)(m.variant)","self.prior.get(&m.handle).map_or_else(|| (t.effects)(m.variant), |p| p.0.clone())")
                    .replace("/* @revision_shadow */ !t.inset_shadows[m.variant].is_empty()","self.prior.get(&m.handle).map_or_else(|| !t.inset_shadows[m.variant].is_empty(),|p|p.1)")
                    .replace("// @watch_state","watch:Option<ViewUpdates>,")
                    .replace("// @watch_present","if let Some(watch)=view.watch.as_mut(){watch.presented(stats);}")
                    .replace("// @watch_init","watch:ViewUpdates::new(wake.clone()),")
                    .replace("// @watch_update",r#"if let Err(e)=view.reload(scene){eprintln!("Ruvue view rejected: {e}");if view.failure.is_some(){return}}"#);
                host.push_str("mod watch_wire {\n");
                host.push_str(include_str!("../watch_wire.rs"));
                host.push_str("}\n");
                if self.links.iter().any(|l| l.surface.is_some()) {
                    host.push_str(&include_str!("watch.inc").replace(
                        "// @surface_commit",
                        "model.surface_port=Some(self.bridge.native.port());",
                    ));
                } else {
                    host.push_str(include_str!("watch.inc"));
                }
                host.push_str(include_str!("style_update.inc"));
            }
            append_behavior(&mut host, module);
        }
        host
    }
}

fn append_behavior(host: &mut String, module: &ruvue_compiler::rust::Module) {
    host.push_str(r#"fn native_full()->bool {std::env::var_os("RUVUE_NATIVE_FULL").as_deref()==Some(std::ffi::OsStr::new("1"))}"#);
    host.push_str(&rust_module(module));
}

fn worker_source_for(installed: bool) -> String {
    let shared = concat!(
        include_str!("reply_gate.inc"),
        "\n",
        include_str!("worker.inc"),
        "\n",
        include_str!("worker_host.inc"),
        include_str!("web_effects.inc"),
        include_str!("web.inc"),
        "\nmod worker_tools {\n",
        include_str!("listeners_native.inc"),
        include_str!("worker_tools.inc"),
        include_str!("worker_collections.inc"),
        include_str!("worker_art.inc"),
        include_str!("worker_motion.inc"),
        "\n}\n"
    )
    .replace("\r\n", "\n");
    {
        shared.replace("// @dom_route_dispatch","// @standard_rust").replace("// @refresh",r#"self.session.worker.push("__rvEdited", vec![], Policy::Latest)?;"#).replace("// @engine\n","")
        .replace("// @start\n","fn start(trace: bool, bind:impl FnOnce(&ruvue_runtime::app::Host), wake: impl Fn() + Send + 'static) -> WorkerResult<Self> {\n")
        .replace("event.starts_with(\"__rvRowExpr\")","event.starts_with(\"rvOn\")")
        .replace("// @request_rows",r#"
        if let Some(parent)=live.window_parent {
            let w=live.fixed_window(scene,&self.model,parent)?;
            let name=live.specs[w.root].list.ok_or("Missing row list")?;
            if !self.model.rows(name,None)?.covers(w.first,w.end) {
                self.session.worker.push("__rvWindow",vec![Value::Number(w.first as f64),Value::Number(w.end as f64)],Policy::Latest).map_err(|e|e.to_string())?;
                return Ok(true)
            }
        }"#)
        .replace("// @native_delta",r#"
                if let Some(raw)=raw.strip_prefix('~'){
                    model.lists.insert(name.into(),ListRows::page(raw)?);
                    model.revisions.insert(name.into(),0);
                    model.changes.get_mut().structural=true;
                    continue;
                }
                if raw.starts_with('!') {
                    let rows=ListRows::packed(raw)?;
                    model.nested_lists.remove(name);
                    model.lists.insert(name.into(),rows);
                    model.revisions.insert(name.into(),0);
                    model.changes.get_mut().structural=true;
                    continue;
                }
                if raw.starts_with('{') {
                    let revision=model.revisions.get_mut(name).ok_or(WorkerError::Closed)?;
                    let rows=model.lists.get_mut(name).ok_or(WorkerError::Closed)?;
                    let indices=rows.patch(&raw,revision)?;
                    let changes=model.changes.get_mut();
                    if let Some(indices)=indices {
                        changes.indices.entry(name.into()).or_default().extend(indices);
                    }else{
                        changes.structural=true;
                    }
                    continue;
                }
                if !native_full() {
                    model.revisions.insert(name.into(),0);
                    model.changes.get_mut().structural=true;
                }"#)
        .replace("// @nested_lists",r#"
                model.nested_lists.remove(name);
                if list.first().is_some_and(|row|row.contains_key("rvParent")) {
                    let groups = model.nested_lists.entry(name.into()).or_default();
                    for mut row in list {
                        let parent = row.remove("rvParent").ok_or_else(||WorkerError::Type("Missing parent key".into()))?;
                        groups.entry(parent).or_default().push(row);
                    }
                    continue;
                }"#)
        .replace("// @frame_batch", r#"
        let frames=self.tasks.frame_batch();
        if !frames.is_empty(){
            let args=frames.iter().map(|&id|Value::Number(id as f64)).collect();
            match self.session.worker.push("__rvFrameReady",args,Policy::Ordered){
                Ok(())=>sent=true,
                Err(WorkerError::Busy)=>{self.tasks.retry_frames(frames);sent=true;}
                Err(e)=>return Err(e),
            }
        }"#)
        .replace("// @task_field","tasks:ruvue_runtime::tasks::TaskPort,")
        .replace("model: Model::default(),","model: Model { graphics: tasks.graphics().clone(), ..Default::default() },")
        .replace("// @task_init","tasks:tasks.clone(),")
        .replace("// @task_clocks","self.tasks.update_routes(&mut self.routes);")
        .replace("// @task_ready",r#"
        // Offline hosts only consume completions at an explicit checkpoint.
        if wait.is_none() && !self.session.worker.busy() {
            self.tasks.update_routes(&mut self.routes);
            if self.next_task(None)? {return Ok(true);}
        }"#)
        .replace("// @mount\n",r#"
        let signal=native.port();
        let tasks=ruvue_runtime::tasks::TaskPort::new(move || signal.notify());
        if trace { tasks.enable_emission_trace(document().nodes.iter().any(|n|n.bindings.password)); }
        let app=tasks.host().clone();
        bind(&app);
        // @enable_boxes
        // @ix_enable_boxes
        let port=tasks.clone();
        let demand=DEMAND_SAFE && std::env::var_os("RUVUE_WATCH_SESSION").is_none() && document().nodes.iter().any(|n|n.bindings.windowed);
        let worker=Worker::mount(move |inputs|ruvue_runtime::native_view::NativeView::@constructor(&document().plan,FACTORIES,native_full(),port,inputs@extra),KINDS, Host.snapshot(&slots)?, notify_reply)?;
"#)
        .replace("@constructor",if installed {"mount_installed"}else{"mount_window_worker"})
        .replace("@extra",",demand")
        + r#"
impl Bridge {
    fn next_task(&mut self, until:Option<std::time::Instant>)->WorkerResult<bool> {
        if let Some(id)=self.tasks.next(until)? {
            self.session.worker.push("__rvTaskReady",vec![Value::Number(id as f64)],Policy::Ordered)?;
            Ok(true)
        } else { Ok(false) }
    }
}
"#
    }
}

fn loader(
    rust: bool,
    prepared: bool,
    can_watch: bool,
    framed_input: bool,
    embedded: bool,
) -> String {
    let loader = include_str!("development.inc").replace("\r\n", "\n");
    let loader = if rust {
        loader.replace("// @behavior_field","plan: ruvue_runtime::view::Plan,")
        .replace("// @behavior_init","plan:bridge.plan.ok_or(\"Missing binding plan\")?,")
        .replace("/* @behavior_check */","data.bridge.as_ref().and_then(|b|b.catalog.as_deref())!=Some(CATALOG)")
        .replace("/* @event_name */",r#"{if !bridge.plan.as_ref().is_some_and(|p|p.events.contains_key(s)){return Err(format!("Unknown Rust action {s}"))} s.to_string()}"#)
        .replace("// @check_engine\n","")
        .replace("// @validate_plan",r#"
        doc.plan.validate(FIELDS,doc.kinds.len())?;
        "#)
    } else {
        loader
            .replace("// @validate_plan", "")
            .replace("/* @behavior_check */", "data.bridge.is_some()")
            .replace("/* @event_name */", "s.to_string()")
            .replace("// @check_engine\n", "")
    };
    // Desktop watch and offline measurement share the one-line startup frame.
    // Leave the following scenario lines unread. Only desktop watch can swap documents.
    let watch_input = if framed_input {
        r#"if std::env::var_os("RUVUE_VIEW_WATCH").is_some(){
            let mut line=String::new();
            std::io::stdin().read_line(&mut line).map_err(|e|e.to_string())?;
            Box::new(std::io::Cursor::new(line.into_bytes()))
        }else "#
    } else {
        ""
    };
    let reader = if embedded {
        r#"std::io::Cursor::new(include_bytes!(concat!(env!("OUT_DIR"), "/app.rvui")).as_slice()).take((128 << 20)+1)"#
    } else if rust {
        r#"{
        let input: Box<dyn Read>=/* @watch_input */if std::env::var_os("RUVUE_VIEW_STDIN").is_some(){
            Box::new(std::io::stdin())
        }else{
            let path=/* @view_path */;
            Box::new(std::fs::File::open(&path).map_err(|e|format!("Cannot load {}: {e}",path.display()))?)
        };
        input.take((128 << 20)+1)
    }"#
    } else {
        "std::io::stdin().lock().take((128 << 20)+1)"
    };
    let path = if prepared {
        r#"std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"),"/target/ruvue/app.rvui"))"#
    } else {
        r#"std::env::current_exe().map_err(|e|e.to_string())?.with_extension("rvui")"#
    };
    // Non-watching hosts only install once and keep lock-free document reads.
    let store = if can_watch {
        ""
    } else {
        r#"static DOCUMENT: std::sync::OnceLock<Document> = std::sync::OnceLock::new();
fn document() -> &'static Document { DOCUMENT.get().unwrap() }

fn store_document(doc: Document) -> Result<(), Document> { DOCUMENT.set(doc) }"#
    };
    loader
        .replace("drop(bytes);", if can_watch { "let _ = INITIAL_BYTES.set(bytes.len()); drop(bytes);" } else { "drop(bytes);" })
        .replace(
            "/* @read_view */",
            if rust && !framed_input {
                "rvui::decode(&bytes)?"
            } else {
                r#"serde_json::from_slice(&bytes).map_err(|e| {
                    // Old protocols can lack required fields. Diagnose the version before
                    // a schema error, without re-parsing a valid frame.
                    #[derive(serde::Deserialize)]
                    struct Header { version: u64 }
                    match serde_json::from_slice::<Header>(&bytes) {
                        Ok(h) if h.version != u64::from(HOST.0) =>
                            format!("Incompatible development IR version {} (expected {})",h.version,HOST.0),
                        _ => format!("Development IR: {e}"),
                    }
                })?"#
            },
        )
        .replace("// @document_store", store)
        .replace("/* @document_reader */", reader)
        .replace("/* @watch_input */", watch_input)
        .replace("/* @view_path */", path)
}

fn rust_module(root: &ruvue_compiler::rust::Module) -> String {
    let mut code = String::new();
    let mut factories = vec![];
    let mut fields = vec![];
    for (i, m) in root.declarations().enumerate() {
        let name = if i == 0 {
            "rv_component".to_owned()
        } else {
            format!("rv_component_{i}")
        };
        let types = m
            .reads
            .values()
            .map(|(ty, _)| format!("ruvue_runtime::view::Type::{ty:?}"))
            .collect::<Vec<_>>()
            .join(",");
        fields.push(format!("&[{types}]"));
        if !m.library.is_empty() {
            factories.push(format!("{}::views::{}", m.library, m.factory));
            continue;
        }
        factories.push(format!("{name}::binding::create"));
        emit_factory(&mut code, &name, m);
    }
    writeln!(code,"const CATALOG:&str={:?};\nconst FIELDS:&[&[ruvue_runtime::view::Type]]=&[{}];\nconst FACTORIES:&[ruvue_runtime::native_view::Factory]=&[{}];",root.catalog(),fields.join(","),factories.join(",")).unwrap();
    let demand = root.declarations().enumerate().all(|(i, m)| {
        m.library.is_empty()
            && m.hooks.is_empty()
            && m.refs.is_empty()
            && m.getters.is_empty()
            && !m.actions.values().any(|a| a.tasks)
            && if i == 0 {
                m.actions.is_empty() && m.writes.is_empty()
            } else {
                !m.init && !m.init_props
            }
    });
    writeln!(code, "const DEMAND_SAFE:bool={demand};").unwrap();
    code
}

fn emit_factory(code: &mut String, name: &str, m: &ruvue_compiler::rust::Module) {
    let (source, emitting) = m.listener_source();
    let glue = component_binding(m, &emitting);
    let schema = if m.projections.is_empty() {
        ""
    } else {
        r#"macro_rules! view_columns {
            ($row:path { $($field:ident $(as $alias:ident)? : $ty:ty),+ $(,)? })=>{
                const _:fn(&$row)=|row|{ $(let _: &$ty=&row.$field;)+ };
            };
        }"#
    };
    let form_import = if m.actions.values().any(|a| a.form_data.is_some()) {
        "use super::ruvue_runtime::events::FormData;"
    } else {
        ""
    };
    let form_import = if m.actions.values().any(|a| a.event_path.is_some()) {
        format!("{form_import} use super::ruvue_runtime::events::EventPath;")
    } else {
        form_import.to_owned()
    };
    let mut form_import = form_import;
    for ty in m
        .actions
        .values()
        .filter_map(|a| a.live_event.as_deref())
        .chain(m.forwarded.values().map(|(_, ty)| ty.as_str()))
        .collect::<std::collections::BTreeSet<_>>()
    {
        write!(form_import, " use super::ruvue_runtime::events::dom::{ty};").unwrap();
    }
    let form_import = if m.actions.values().any(|a| a.drag_data.is_some()) {
        format!("{form_import} use super::ruvue_runtime::events::DataTransfer;")
    } else {
        form_import.to_owned()
    };
    let imports = if m.actions.values().chain(m.hooks.values()).any(|a| a.tasks) {
        "#[allow(unused_imports)] use super::ruvue_runtime::{tasks::{Tasks,TaskError,Cancellation,Notifier},app,web,electron,events::dom::prelude::*};"
    } else if !emitting.is_empty() || m.init_host || !m.getters.is_empty() {
        "#[allow(unused_imports)] use super::ruvue_runtime::{app,web,electron,events::dom::prelude::*};"
    } else {
        ""
    };
    writeln!(
        code,
        "\nmod {name} {{\n{schema}\n{}\n{imports}{form_import}\npub(super) mod binding {{\n{glue}\n}}\n}}",
        source.replace("\r\n", "\n")
    )
    .unwrap();
}

/// Reusable Rust emission for one resolved export.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct LibraryPart {
    local: BTreeMap<String, String>,
    private: BTreeSet<String>,
    forwarded: BTreeMap<String, String>,
}

impl LibraryPart {
    pub fn new(root: &ruvue_compiler::rust::Module) -> Self {
        let mut local = BTreeMap::new();
        let mut private = BTreeSet::new();
        let mut forwarded = BTreeMap::new();
        for m in root.declarations() {
            if !m.library.is_empty() {
                forwarded.insert(m.factory.clone(), m.library.clone());
                continue;
            }
            for n in m.imports.values() {
                if !n.contains("::") {
                    private.insert(n.clone());
                }
            }
            let factory = &m.factory;
            // A sibling edit must not renumber unrelated Rust modules.
            let name = format!("rv_component_{}", factory.trim_start_matches('_'));
            let mut code = String::new();
            emit_factory(&mut code, &name, m);
            writeln!(code,"#[doc(hidden)] #[allow(non_upper_case_globals)] pub const {factory}:ruvue_runtime::native_view::Factory={name}::binding::create;").unwrap();
            local.insert(factory.clone(), code);
        }
        Self {
            local,
            private,
            forwarded,
        }
    }

    pub fn assemble(exports: &BTreeMap<String, Self>) -> String {
        Self::indexed(exports).0
    }

    pub fn indexed(exports: &BTreeMap<String, Self>) -> (String, BTreeMap<String, (usize, usize)>) {
        let mut code = String::from(
            "// Generated by ruvue prepare. Do not edit.\n#[allow(dead_code,unused_imports,clippy::all,non_camel_case_types)]\npub mod views {\nuse ::ruvue_runtime;\n",
        );
        let mut locals = BTreeMap::new();
        let mut private = BTreeSet::new();
        let mut forwarded = BTreeMap::new();
        for (name, part) in exports {
            writeln!(code, "pub struct {name};").unwrap();
            locals.extend(&part.local);
            private.extend(part.private.iter());
            forwarded.extend(&part.forwarded);
        }
        for n in private {
            if !exports.contains_key(n) {
                writeln!(code, "pub(crate) struct {n};").unwrap();
            }
        }
        for (factory, dep) in forwarded {
            writeln!(code, "#[doc(hidden)] pub use {dep}::views::{factory};").unwrap();
        }
        let mut ranges = BTreeMap::new();
        for (factory, body) in locals {
            let start = code.len();
            code.push_str(body);
            ranges.insert(factory.clone(), (start, code.len()));
        }
        code.push_str("}\n");
        (code, ranges)
    }
}

impl Program {
    pub fn library_source(exports: &BTreeMap<String, ruvue_compiler::rust::Module>) -> String {
        LibraryPart::assemble(
            &exports
                .iter()
                .map(|(n, m)| (n.clone(), LibraryPart::new(m)))
                .collect(),
        )
    }
}
// Generate one read/write bridge per declared vector, independent of how
// often (or at what nesting depth) the template iterates over it.
fn row_bindings(
    columns: &[ruvue_compiler::rust::Column],
    source: usize,
    read: &str,
    write: &str,
    path: &str,
    depth: usize,
    arms: &mut String,
) -> String {
    let mut values = Vec::new();
    for (column, field) in columns.iter().enumerate() {
        let suffix = if field.name.is_empty() {
            String::new()
        } else {
            format!(".{}", field.projected.as_ref().unwrap_or(&field.name))
        };
        let access = if suffix.is_empty() {
            "(*item)".to_string()
        } else {
            format!("item{suffix}")
        };
        let next = format!("{write}.get_mut(*i{depth}).ok_or_else(invalid)?{suffix}");
        let route = format!("{path}(i{depth},{column})");
        let value = if !field.children.is_empty() {
            row_bindings(
                &field.children,
                source,
                &access,
                &next,
                &format!("{route},"),
                depth + 1,
                arms,
            )
        } else {
            if !suffix.is_empty() && field.projected.is_none() {
                writeln!(
                    arms,
                    "({source},[{route}],Scalar::{:?}(v))=>{{{next}=v;Ok(())}},",
                    field.ty
                )
                .unwrap();
            }
            format!("{access}.clone()")
        };
        values.push(format!("Scalar::{:?}({value})", field.ty));
    }
    format!(
        "{read}.iter().map(|item|vec![{}]).collect()",
        values.join(",")
    )
}
fn component_binding(m: &ruvue_compiler::rust::Module, emitting: &BTreeSet<String>) -> String {
    let mut helpers = String::new();
    if !emitting.is_empty() {
        helpers.push_str("pub(super) type Returned = Result<Emissions>;\n");
    }
    let mut optional_model = String::new();
    let mut getters = String::new();
    let mut read = String::new();
    let mut windows = String::new();
    let mut comparisons = String::new();
    let mut write = String::new();
    let mut rows = String::new();
    let mut actions = String::new();
    let mut fields = String::new();
    let mut params = String::new();
    for (i, (name, (ty, code))) in m.reads.iter().enumerate() {
        if m.getters.contains(name) {
            writeln!(getters, "{i},").unwrap();
        }
        let ty = format!("{ty:?}");
        let value = match ty.as_str() {
            _ if m.optional.contains(name) => {
                if m.models.contains(name) {
                    writeln!(optional_model,"if index=={i} && {code}.is_none() {{ return Ok(Scalar::Absent(super::super::ruvue_runtime::view::Type::{ty})); }}").unwrap();
                }
                format!("{code}.clone().unwrap_or_default()")
            }
            "String" if name.starts_with("@surface.") => format!(
                "super::super::ruvue_runtime::surface::SurfaceSource::publish(&{code}, self.2.as_ref().ok_or_else(invalid)?.graphics())"
            ),
            "String" if name.starts_with('@') => {
                let ty = if name.starts_with("@drawing.") {
                    "DrawingSource"
                } else {
                    "CanvasSource"
                };
                format!(
                    "super::super::ruvue_runtime::graphics::{ty}::publish(&{code}, self.2.as_ref().ok_or_else(invalid)?.graphics())"
                )
            }
            "String" => format!("({code}).to_string()"),
            "Strings" | "StringPairs" if !m.getters.contains(name) => format!("({code}).clone()"),
            "Rows" => row_bindings(&m.lists[name], i, code, code, "", 0, &mut rows),
            _ => code.to_owned(),
        };
        if ty == "Rows"
            && !m.getters.contains(name)
            && !m.optional.contains(name)
            && m.lists[name].iter().all(|c| {
                c.children.is_empty()
                    && c.projected.is_none()
                    && matches!(format!("{:?}", c.ty).as_str(), "String" | "Int" | "Bool")
            })
        {
            let fields = &m.lists[name];
            let checks = fields.iter().enumerate().map(|(j, col)| {
                let access = if col.name.is_empty() {
                    "item".to_owned()
                } else {
                    format!("&item.{}", col.name)
                };
                format!("if !matches!(prev.get({j}),Some(Scalar::{:?}(v)) if v=={access}) {{ if key=={j} {{return None}} differs=true; }}", col.ty)
            }).collect::<String>();
            writeln!(
                comparisons,
                r#"{i}=>{{
                let items=&{code};
                if items.len()!=previous.len() || key>={} {{ return None }}
                let mut edits=Vec::new();
                for (index,(item,prev)) in items.iter().zip(previous).enumerate(){{
                    let mut differs=false;
                    {checks}
                    if differs {{
                        if edits.len()>=items.len()/8 {{return None}}
                        edits.push(index);
                    }}
                }}
                Some(edits)
            }},"#,
                fields.len()
            )
            .unwrap();
            let slice = value.replacen(&format!("{code}.iter()"), "items[start..end].iter()", 1);
            for (k, col) in m.lists[name].iter().enumerate() {
                let access = if col.name.is_empty() {
                    "item".to_string()
                } else {
                    format!("&item.{}", col.name)
                };
                let empty = if format!("{:?}", col.ty) == "String" {
                    "id.is_empty() || "
                } else {
                    ""
                };
                writeln!(windows,r#"({i},{k})=>{{
                    let items=&{code};
                    if validate {{
                        let mut keys=std::collections::HashSet::with_capacity(items.len());
                        for item in items.iter(){{let id={access};if {empty}!keys.insert(id){{return Err(Error::Type("Missing or duplicate key".into()))}}}}
                    }}
                    let start=range.start.min(items.len());let end=range.end.min(items.len());
                    Ok(Some((items.len(),Scalar::Rows({slice}))))
                }},"#).unwrap();
            }
        }
        if name.starts_with("$optional.")
            || (matches!(ty.as_str(), "Strings" | "StringPairs")
                && m.optional.contains(name)
                && !m.getters.contains(name))
        {
            writeln!(read,"{i}=>Ok({code}.clone().map_or(Scalar::Absent(super::super::ruvue_runtime::view::Type::{ty}),Scalar::{ty})),").unwrap();
        } else if m.getters.contains(name) && m.optional.contains(name) {
            writeln!(read,"{i}=>Ok({code}.map_or(Scalar::Absent(super::super::ruvue_runtime::view::Type::{ty}),Scalar::{ty})),").unwrap();
        } else {
            writeln!(read, "{i}=>Ok(Scalar::{ty}({value})),").unwrap();
        }
        if m.writes.contains(name) {
            let rhs = if m.optional.contains(name) {
                "Some(v)"
            } else {
                "v"
            };
            writeln!(write, "({i},Scalar::{ty}(v))=>{{{code}={rhs};Ok(())}},").unwrap();
        }
    }
    if !m.inject.is_empty() {
        let mut init = String::new();
        for (j, (name, ty)) in m.inject.iter().enumerate() {
            let i = m.props.len() + j;
            if m.optional.contains(name) {
                writeln!(init,"{name}:match _values.get({i}){{Some(Scalar::{ty:?}(v))=>Some(v.clone()),Some(Scalar::Absent(super::super::ruvue_runtime::view::Type::{ty:?}))=>None,_=>return Err(invalid())}},").unwrap();
                continue;
            }
            writeln!(init,"{name}:match _values.get({i}){{Some(Scalar::{ty:?}(v))=>v.clone(),_=>return Err(invalid())}},").unwrap();
        }
        writeln!(fields, "inject:super::Inject,").unwrap();
        writeln!(params, "inject:super::Inject{{{init}}},").unwrap();
    }
    for (model, key, tag) in [(false, "props", "Props"), (true, "models", "Models")] {
        let mut init = String::new();
        for (i, (name, ty)) in m.props.iter().enumerate() {
            if m.models.contains(name) == model {
                if m.optional.contains(name) {
                    writeln!(init,"r#{name}:match _values.get({i}){{Some(Scalar::{ty:?}(v))=>Some(v.clone()),Some(Scalar::Absent(super::super::ruvue_runtime::view::Type::{ty:?}))=>None,_=>return Err(invalid())}},").unwrap();
                } else {
                    writeln!(init,"r#{name}:match _values.get({i}){{Some(Scalar::{ty:?}(v))=>v.clone(),_=>return Err(invalid())}},").unwrap();
                }
            }
        }
        if !init.is_empty() {
            writeln!(fields, "{key}:super::{tag},").unwrap();
            writeln!(params, "{key}:super::{tag}{{{init}}},").unwrap();
        }
    }
    for (name, a) in &m.actions {
        let patterns = a
            .args
            .iter()
            .enumerate()
            .map(|(i, t)| {
                if a.event_index == Some(i) {
                    format!("Scalar::{t:?}(_)")
                } else {
                    format!("Scalar::{t:?}(arg{i})")
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let locals = (0..a.args.len())
            .filter(|i| Some(*i) != a.event_index)
            .map(|i| format!("let arg{i}=arg{i}.clone();"))
            .collect::<String>();
        let entry = emitting.contains(name).then(|| {
            let slot = if a.tasks { "" } else { "&mut self.2," };
            a.code
                .replacen(
                    &format!("self.0.{name}("),
                    &format!("super::State::__rv_live_{name}(&mut self.0,{slot}"),
                    1,
                )
                .replace("self.2.as_mut().ok_or_else(invalid)?", "&mut self.2")
        });
        let call = &a.code;
        if let Some(emission) = a.emits {
            let mut arms = String::new();
            for (event, (variant, types)) in &m.emits {
                let mut pat = String::new();
                if !types.is_empty() {
                    let args = (0..if m.event_records.contains_key(event) {
                        2
                    } else {
                        types.len()
                    })
                        .map(|i| format!("x{i}"))
                        .collect::<Vec<_>>()
                        .join(",");
                    pat = format!("({args})");
                }
                let values = types
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        if m.forwarded.get(event).is_some_and(|(n, _)| *n == i) {
                            format!("Scalar::String(x{i}.forward()?)")
                        } else {
                            if let Some(fields) = m.event_records.get(event) {
                                format!("Scalar::{t:?}(x1.{})", fields[i - 1])
                            } else {
                                format!("Scalar::{t:?}(x{i})")
                            }
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                writeln!(
                    arms,
                    "super::Emit::{variant}{pat}=>({event:?}.into(),vec![{values}]),"
                )
                .unwrap();
            }
            let suspended = emitting.contains(name);
            let call = if suspended { "value" } else { call.as_str() };
            let result = match emission {
                ruvue_compiler::rust::Emission::One => format!("vec![match {call}{{{arms}}}]"),
                ruvue_compiler::rust::Emission::Many => {
                    format!(
                        "({call}).into_iter().map(|event|Ok(match event{{{arms}}})).collect::<Result<Emissions>>()?"
                    )
                }
            };
            if suspended {
                let ty = match emission {
                    ruvue_compiler::rust::Emission::One => "super::Emit",
                    ruvue_compiler::rust::Emission::Many => "Vec<super::Emit>",
                };
                writeln!(
                    helpers,
                    "pub(super) fn __rv_finish_{name}(value:{ty})->Returned{{Ok({result})}}"
                )
                .unwrap();
                let entry = entry.expect("suspended listener");
                writeln!(actions, "({name:?},[{patterns}])=>{{{locals}{entry}}},").unwrap();
                continue;
            }
            writeln!(
                actions,
                "({name:?},[{patterns}])=>{{{locals}Ok({result})}},"
            )
            .unwrap();
        } else if let Some(entry) = entry {
            writeln!(actions, "({name:?},[{patterns}])=>{{{locals}{entry}}},").unwrap();
        } else {
            writeln!(
                actions,
                "({name:?},[{patterns}])=>{{{locals}{call};Ok(vec![])}},"
            )
            .unwrap();
        }
    }
    let tasks = !emitting.is_empty()
        || m.reads.keys().any(|name| name.starts_with('@'))
        || m.actions.values().chain(m.hooks.values()).any(|a| a.tasks);
    let mut lifecycle = String::new();
    if let Some(call) = &m.expose {
        let values = m
            .exposed
            .iter()
            .map(|(name, ty)| format!("Scalar::{ty:?}(snapshot.{name})"))
            .collect::<Vec<_>>()
            .join(",");
        writeln!(
            lifecycle,
            "fn expose(&self)->Result<Vec<Scalar>>{{let snapshot={call};Ok(vec![{values}])}}"
        )
        .unwrap();
    }
    if !m.refs.is_empty() {
        fields.push_str("refs:super::Refs,");
        params.push_str("refs:super::Refs{");
        lifecycle.push_str("fn set_reference(&mut self,name:&str,values:Option<&[Scalar]>)->Result<()>{match name{");
        for (name, (record, members)) in &m.refs {
            write!(params, "{name}:None,").unwrap();
            let mut init = String::new();
            for (i, (member, ty)) in members.iter().enumerate() {
                write!(init,"{member}:match values.get({i}){{Some(Scalar::{ty:?}(v))=>v.clone(),_=>return Err(invalid())}},").unwrap();
            }
            writeln!(lifecycle,"{name:?}=>self.1.refs.{name}=match values{{None=>None,Some(values)=>Some(super::{record}{{{init}}})}},").unwrap();
        }
        params.push_str("},");
        lifecycle.push_str("_=>return Err(invalid())}Ok(())}");
    }
    if !m.hooks.is_empty() {
        lifecycle.push_str("fn has_hooks(&self)->bool{true}\n");
        for (name, hook) in &m.hooks {
            writeln!(
                lifecycle,
                "fn {name}(&mut self)->Result<()>{{{};Ok(())}}",
                hook.code
            )
            .unwrap();
        }
    }
    let listener_actions = m
        .actions
        .iter()
        .filter(|(_, a)| a.args.len() == 1 && a.event_index == Some(0))
        .filter_map(|(name, a)| Some((name, a.live_event.as_deref()?)))
        .collect::<Vec<_>>();
    let timer_actions = m
        .actions
        .iter()
        .filter(|(_, a)| {
            a.args.is_empty()
                && a.live_event.is_none()
                && a.event_index.is_none()
                && a.event_path.is_none()
                && a.event_record.is_none()
                && a.drag_data.is_none()
                && a.form_data.is_none()
        })
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
    helpers + &include_str!("rust_behavior.inc")
        .replace("// @lifecycle",&lifecycle)
        .replace("// @preserve_refs",if m.refs.is_empty(){""}else{"let mut next=next;std::mem::swap(&mut next.refs,&mut self.1.refs);"})
        .replace("/* @task_field */", if tasks {",Option<super::super::ruvue_runtime::tasks::Tasks<super::State>>"} else {""})
        .replace("/* @task_init */", if tasks {",None"} else {""})
        .replace("// @task_impl", if tasks {r#"
    fn attach_tasks(&mut self, port:&super::super::ruvue_runtime::tasks::TaskPort, owner:&(String,String)) {
        self.2=Some(super::super::ruvue_runtime::tasks::Tasks::attach(port,owner).with_actions(&/* @action_names */).with_listener_actions(&/* @listener_names */));
    }
    fn listener_state(&mut self,owner:&std::sync::Arc<(String,String)>)->Option<super::super::ruvue_runtime::native_view::ListenerState<'_>>{
        let tasks=self.2.as_mut()?;
        if tasks.owns_listener(owner){Some((&mut self.0,&mut self.2))}else{None}
    }
    fn detach_tasks(&mut self){self.2.take();}
    fn take_task_action(&mut self,id:usize)->Option<&'static str>{self.2.as_mut()?.take_action(id)}
    fn deliver_task(&mut self,id:usize,clock:bool)->bool {
        self.2.as_mut().is_some_and(|tasks| tasks.deliver(&mut self.0,id,clock))
    }"#} else {""})
        .replace("/* @listener_names */",&format!("{listener_actions:?}"))
        .replace("/* @action_names */",&format!("{timer_actions:?}"))
        .replace("/* @has_getters */",if getters.is_empty(){"false"}else{"true"})
        .replace("/* @getters */", &getters)
        .replace("// @read", &read)
        .replace("// @sparse_rows",&comparisons)
        .replace("// @window_rows",&windows)
        .replace("// @optional_model", &optional_model)
        .replace("// @write", &write)
        .replace("// @rows", &rows)
        .replace("// @actions", &actions)
        .replace("/* @fields */", &fields)
        .replace("/* @params */", &params)
        .replace(
            "/* @state */",
            if tasks { "super::super::ruvue_runtime::tasks::listener::Slot<super::State>" } else if m.has_state { "super::State" } else { "()" },
        )
        .replace("/* @slot */",if tasks {"super::super::ruvue_runtime::tasks::listener::Slot::new(state)"} else {"state"})
        .replace(
            "/* @init */",
            if m.init_host {"super::init(_host)"} else if m.init_props {
                "super::init(&params.props)"
            } else if m.init {
                "super::init()"
            } else {
                "Default::default()"
            },
        )
}

#[test]
fn only_installed_workers_borrow_the_binding_plan() {
    assert!(worker_source_for(true).contains("NativeView::mount_installed(&document().plan,"));
    assert!(worker_source_for(false).contains("NativeView::mount_window_worker(&document().plan,"));
}

#[test]
fn watch_budget_falls_back_to_exact_document() {
    let path = std::env::temp_dir().join(format!("rv-budget-{}.rv", std::process::id()));
    std::fs::write(
        &path,
        r#"<template><div class="a"/><div class="b"/><button>OK</button></template>
<script lang="rust">type State=i32; fn init()->State{1}</script>
<style>.a{opacity:0}.b{opacity:-0} button {margin-left:2vw}</style>"#,
    )
    .unwrap();
    let previous = WatchRevision::default();
    let mut pass = revision::Pass::new(&previous);
    pass.remaining = 1;
    let program = compile_inner(
        &path,
        None,
        false,
        None,
        true,
        true,
        Default::default(),
        Some(&mut pass),
    )
    .unwrap();
    assert!(pass.next.timings.budget_exceeded);
    let full = compile_watch(&path, None).unwrap();
    let expected =
        serde_json::to_vec(&full.encode_document("software", "desktop", 0).unwrap()).unwrap();
    let actual =
        serde_json::to_vec(&program.development_ir("software", "desktop").unwrap()).unwrap();
    assert!(expected == actual);
    let (_, next) = pass.next.compile(&path, None, Default::default()).unwrap();
    assert_eq!(next.timings.reused, 0);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn library_live_clicks_use_the_mounted_slot_with_and_without_tasks() {
    // The compiler and backend must agree on argument order even when
    // the source has no Tasks parameter anywhere in the component.
    for (name, parameter, lookup, args) in [
        (
            "ActiveClick",
            ",tasks:&mut Tasks<Self>",
            "tasks.host().document().active_element()",
            "super::KeyboardEvent::current()?,&mutself.2",
        ),
        (
            "TargetClick",
            "",
            "e.target().as_element()",
            "&mutself.2,super::KeyboardEvent::current()?",
        ),
    ] {
        let body = format!(
            r#"
            #[derive(Default)]
            struct State {{ seen:bool }}
            impl State {{
                fn key(&mut self,e:KeyboardEvent{parameter}) {{
                    let Some(item)={lookup} else {{ return }};
                    item.click();
                    assert!(self.seen);
                }}
                fn clicked(&mut self,e:PointerEvent) {{
                    self.seen=true;
                    e.target().as_element().unwrap().click();
                }}
            }}"#
        );
        let mut module = ruvue_compiler::rust::Module::parse(
            "lang=\"rust\"",
            &body,
            0,
            std::path::Path::new("."),
            &ruvue_compiler::Resolver::default(),
        )
        .unwrap();
        module.factory = format!("factory_{name}");
        let output = Program::library_source(&BTreeMap::from([(name.to_owned(), module)]));
        let compact = output.split_whitespace().collect::<String>();
        assert!(compact.contains("fnattach_tasks("), "{name}");
        assert!(
            compact.contains("super::State::__rv_live_clicked(&mutself.0,&mutself.2,"),
            "{name}"
        );
        assert!(
            compact.contains(&format!("super::State::__rv_live_key(&mutself.0,{args})")),
            "{name}"
        );
        assert_eq!(compact.matches("__rv_frame.click(").count(), 2, "{name}");
    }
}

#[test]
fn library_nested_dispatch_releases_and_resumes_the_same_slot() {
    let view = include_str!("../../../../tools/events/SyncDispatch.rv");
    let body = view
        .split_once(r#"<script lang="rust">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    let mut module = ruvue_compiler::rust::Module::parse(
        "lang=\"rust\"",
        body,
        0,
        std::path::Path::new("."),
        &ruvue_compiler::Resolver::default(),
    )
    .unwrap();
    module.factory = "factory_SyncDispatch".into();
    let output = Program::library_source(&BTreeMap::from([("SyncDispatch".to_owned(), module)]));
    let compact = output.split_whitespace().collect::<String>();
    for (method, args) in [
        ("send", "super::Event::current()?,&mutself.2"),
        ("receive", "&mutself.2,super::Event::current()?"),
    ] {
        let entry = format!("super::State::__rv_live_{method}(&mutself.0,{args}");
        assert!(compact.contains(&entry), "{entry}");
        assert!(!compact.contains(&format!("fn{method}(&mutself,")));
    }
    assert_eq!(compact.matches(".dispatch_event(").count(), 2);
    assert_eq!(compact.matches("__rv_frame.dispatch_event(").count(), 2);
    for tail in compact.split("__rv_frame.dispatch_event(").skip(1) {
        let resume = tail.split_once(".await;").unwrap().1;
        let assignment = resume.split_once(';').unwrap().0;
        assert!(assignment.starts_with("(__rv_state,"));
        assert!(assignment.ends_with(")=__rv_frame.parts()"));
    }
    assert!(compact.contains("fnprobe(&mutself,"));
    assert!(compact.contains("fnbubble(&mutself,"));
}

#[test]
fn custom_event_prelude_does_not_require_a_tasks_parameter() {
    let body = include_str!("../../../../tools/events/SyncImplicit.rv")
        .split_once(r#"<script lang="rust">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    let mut module = ruvue_compiler::rust::Module::parse(
        "lang=\"rust\"",
        body,
        0,
        std::path::Path::new("."),
        &ruvue_compiler::Resolver::default(),
    )
    .unwrap();
    module.factory = "factory_Implicit".into();
    let output = Program::library_source(&BTreeMap::from([("Implicit".to_owned(), module)]));
    let compact = output.split_whitespace().collect::<String>();
    assert!(compact.contains("events::dom::prelude::*"));
    assert!(compact.contains("super::State::__rv_live_send(&mutself.0,&mutself.2,"));
    assert_eq!(compact.matches("__rv_frame.dispatch_event(").count(), 1);
}

#[cfg(test)]
mod reply_gate_tests {
    include!("reply_gate.inc");

    #[test]
    fn outside_or_after_sampling_the_worker_must_wake_the_window() {
        let gate = ReplyGate::default();
        assert!(!gate.claim_poll());
        assert_eq!(gate.sample(|| false), (false, false));
        assert!(!gate.claim_poll());
    }

    #[test]
    fn even_an_unchanged_sample_must_drain_a_claimed_reply() {
        let gate = ReplyGate::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let result = gate.sample(|| {
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    tx.send(42).unwrap();
                    assert!(gate.claim_poll());
                    // Only one notification may use this polling opportunity.
                    assert!(!gate.claim_poll());
                });
            });
            false
        });
        assert_eq!(result, (false, true));
        assert_eq!(rx.try_recv(), Ok(42));
        assert!(!gate.claim_poll());
    }

    #[test]
    fn a_race_always_delivers_exactly_one_poll_or_wake() {
        let gate = ReplyGate::default();
        for _ in 0..16 {
            std::thread::scope(|scope| {
                let worker = scope.spawn(|| !gate.claim_poll());
                let (refresh, poll) = gate.sample(|| true);
                assert!(refresh);
                assert_ne!(worker.join().unwrap(), poll);
            });
        }
    }
}
