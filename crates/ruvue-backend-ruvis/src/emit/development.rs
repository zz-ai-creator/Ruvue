//! Versioned data sent to one-shot development hosts.
use super::*;
use serde_json::{Value as Json, json};

const VERSION: u32 = 19;
impl Program {
    pub fn native_source(&self) -> std::borrow::Cow<'_, str> {
        if !self.deferred {
            return std::borrow::Cow::Borrowed(&self.rust);
        }
        let mut source = generate(&self.ui, &self.links);
        source.push_str(&self.rust);
        std::borrow::Cow::Owned(source)
    }
    pub fn development_ir(&self, engine: &str, renderer: &str, mode: &str) -> Result<Json, String> {
        let ui = &self.ui;
        let root = &ui.nodes[0];
        let mut nodes = Vec::new();
        let mut dictionary = BTreeMap::new();
        let mut pool = Vec::new();
        for (node, link) in ui.nodes.iter().zip(&self.links) {
            // Reuse only immutable tables. Literals and script bindings remain
            // instance-local. Images can override dimensions during encoding.
            let owner = node.style_owner;
            let shared = owner != node.id
                && node.primitive != "img"
                && link.vector == self.links[owner].vector;
            let mut styles = Vec::new();
            let variants = if shared {
                &[][..]
            } else {
                &node.live_styles[..]
            };
            for s in variants {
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
                        && (v.contains("Named")
                            || v.contains("GridTemplateArea")
                            || v.contains(".into()"))
                    {
                        return Err("Named grid lines and areas require native lowering".into());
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
                    style["svg"] = json!(svg.replace("currentColor", &s.svg_color()));
                }
                let bytes = serde_json::to_vec(&style).map_err(|e| e.to_string())?;
                let index = *dictionary.entry(bytes).or_insert_with(|| {
                    let index = pool.len();
                    pool.push(style);
                    index
                });
                styles.push(index);
            }
            let switch = ui
                .controls
                .iter()
                .find_map(|(&index, &id)| (node.id == id).then(|| (index, &ui.switches[index])));
            let mut data = serde_json::to_value(link).unwrap();
            if let Some(image) = &link.image {
                data["image"]["paths"] = json!(image.paths);
            }
            let mut record = json!({
                "source_tag":node.source_tag,"tag":node.primitive,"parent":node.parent,"literal":node.resource("text"),
                "classes":node.class_fields,"mask":node.state_mask,"switch":switch,
                "bindings":data
            });
            if shared {
                record["styleOwner"] = json!(owner);
            } else {
                record["inherited"] = json!(node.inherited_ids);
                record["lookup"] = json!(node.lookup.iter().collect::<Vec<_>>());
                record["styles"] = json!(styles);
            }
            nodes.push(record);
        }
        drop(dictionary);
        let mut document = json!({
            "version":VERSION,"contract":1,"engine":engine,"renderer":renderer,"mode":mode,
            "title":root.resource("title").map_or("Ruvue",|i|&ui.resources[i]),
            "size":[root.px("width",480.) as u32,root.px("height",240.) as u32],
            "strings":ui.resources,"motionMedia":ui.motion_media,"breakpoints":ui.breakpoints,"switches":ui.switches.len(),
            "script":self.script,"bridge":self.script_data
        });
        // Move the two largest tables instead of serializing their JSON trees again.
        document["styles"] = Json::Array(pool);
        document["nodes"] = Json::Array(nodes);
        Ok(document)
    }

    pub fn development_host(&self, engine: &str, renderer: &str, mode: &str, tail: &str) -> String {
        self.view_host(engine, renderer, mode, tail, false)
    }

    /// Cargo includes this module from a prepared source tree. Only the
    /// generated host is specialized, never the user's module text.
    pub fn prepared_host(&self, renderer: &str, tail: &str) -> String {
        self.view_host("native", renderer, "desktop", tail, true)
    }

    fn view_host(
        &self,
        engine: &str,
        renderer: &str,
        mode: &str,
        tail: &str,
        prepared: bool,
    ) -> String {
        let mut code = runtime(&self.ui, &self.links, true);
        let rust = self.behavior.is_some();
        if self.script.is_some() || rust {
            code.push_str(&worker_source(rust));
        }
        if rust {
            code.push_str(&tail.replace("Bridge::start(SCRIPT, ", "Bridge::start("));
        } else {
            code.push_str(tail);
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
                writeln!(host, "{key}: Box<dyn Fn({}>,", ty.trim_end_matches(',')).unwrap();
            } else {
                writeln!(host, "{line}").unwrap();
            }
        }
        host = host
            .replace("enum Extras {", "#[derive(Clone)]\nenum Extras {")
            .replace(
                "fn() -> ImageBytes",
                "&'static (dyn Fn() -> ImageBytes + Send + Sync)",
            )
            .replace("fn main() {", "fn run_document() {");
        for (name, expr) in [
            ("SIZE.", "document().size."),
            ("TITLE,", "document().title,"),
            ("TAGS[", "document().tags["),
            ("STRINGS[", "document().strings["),
            ("MOTION_MEDIA", "document().motion_media"),
            ("BREAKPOINTS.", "document().breakpoints."),
            ("SWITCH_COUNT", "document().switches"),
            ("SCRIPT,", "document().script,"),
            ("KINDS", "document().kinds"),
            ("ARRAYS.", "document().arrays."),
            ("SLOTS", "document().slots"),
            ("FLAGS.", "document().flags."),
        ] {
            host = host.replace(name, expr);
        }
        writeln!(
            host,
            "const HOST:(u32,&str,&str,&str)=({VERSION},{engine:?},{renderer:?},{mode:?});"
        )
        .unwrap();
        host.push_str(&loader(rust, prepared));
        host.push_str(include_str!("development_style.inc"));
        if prepared {
            for (name, enabled) in [
                ("script", true),
                ("gles", renderer == "gles"),
                ("texture-d3d11", false),
                ("texture-tree", false),
            ] {
                host = host.replace(
                    &format!("feature = {name:?}"),
                    if enabled { "all()" } else { "any()" },
                );
            }
        }
        if let Some(module) = &self.behavior {
            host.push_str(&rust_module(module));
        }
        host
    }
}

pub(super) fn worker_source(rust: bool) -> String {
    let shared = include_str!("script.inc").replace("\r\n", "\n");
    if rust {
        shared.replace("// @refresh","").replace("// @engine\n","")
        .replace("// @start\n","fn start(wake: impl Fn() + Send + 'static) -> ScriptResult<Self> {\n")
        .replace("// @mount\n","let worker=Worker::mount(rv_component::binding::mount,KINDS, Host.snapshot(&slots)?, move ||notifier.notify())?;\n")
    } else {
        shared
            .replace("// @refresh",r#"self.session.worker.push("__rvEvent_refreshBindings", vec![], Policy::Latest)?;"#)
            .replace("ScriptResult, UiHost", "ScriptResult, ScriptEngine, UiHost")
            .replace("// @engine\n", include_str!("engine.inc"))
            .replace("// @start\n", include_str!("engine_start.inc"))
            .replace("// @mount\n", include_str!("engine_mount.inc"))
    }
}

fn loader(rust: bool, prepared: bool) -> String {
    let loader = include_str!("development.inc").replace("\r\n", "\n");
    let loader = if rust {
        loader.replace("// @behavior_field","plan: Vec<ruvue_runtime::view::Projection>,")
        .replace("// @behavior_init","plan: serde_json::from_value(bridge[\"plan\"].clone()).map_err(|e|e.to_string())?,")
        .replace("/* @behavior_check */","!data[\"script\"].is_null() || data[\"bridge\"][\"catalog\"]!=rv_component::binding::CATALOG")
        .replace("/* @event_name */",r#"{if !rv_component::binding::ACTIONS.contains(&s){return Err(format!("Unknown Rust action {s}"))} s.to_string()}"#)
        .replace("// @check_engine\n","")
        .replace("// @validate_plan","rv_component::binding::validate(&doc)?;")
    } else {
        loader
            .replace("// @validate_plan", "")
            .replace("// @behavior_field", "script: &'static str,")
            .replace("// @behavior_init", "script: read_wire(&data[\"script\"]),")
            .replace(
                "/* @behavior_check */",
                "data[\"script\"].is_string() != cfg!(feature = \"script\")",
            )
            .replace("/* @event_name */", "format!(\"__rvEvent_{s}\")")
            .replace("// @check_engine\n", include_str!("engine_check.inc"))
    };
    let reader = if rust {
        r#"{
        let input: Box<dyn Read>=if std::env::var_os("RUVUE_VIEW_STDIN").is_some(){
            Box::new(std::io::stdin())
        }else{
            let path=/* @view_path */;
            Box::new(std::fs::File::open(&path).map_err(|e|format!("Cannot load {}: {e}",path.display()))?)
        };
        input.take(128 << 20)
    }"#
    } else {
        "std::io::stdin().lock().take(128 << 20)"
    };
    let path = if prepared {
        r#"std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"),"/target/ruvue/app.rvui"))"#
    } else {
        r#"std::env::current_exe().map_err(|e|e.to_string())?.with_extension("rvui")"#
    };
    loader
        .replace("/* @document_reader */", reader)
        .replace("/* @view_path */", path)
}

fn rust_module(m: &ruvue_compiler::rust::Module) -> String {
    let mut read = String::new();
    let mut actions = String::new();
    let mut fields = Vec::new();
    for (i, (ty, code)) in m.reads.values().enumerate() {
        let ty = format!("{ty:?}");
        let code = code.clone();
        let code = if code.starts_with("self.") {
            code
        } else {
            format!("super::{code}")
        };
        let code = if ty == "String" {
            format!("({code}).to_string()")
        } else {
            code
        };
        writeln!(read, "{i}=>Scalar::{ty}({code}),").unwrap();
        fields.push(format!("Type::{ty}"));
    }
    for (name, code) in &m.actions {
        let prefix = if code.starts_with("self.") {
            ""
        } else {
            "super::"
        };
        writeln!(actions, "{name:?}=>{{{prefix}{code};}},").unwrap();
    }
    let glue = include_str!("rust_behavior.inc")
        .replace("// @read", &read)
        .replace("// @actions", &actions)
        .replace(
            "/* @init */",
            if m.init {
                "super::init()"
            } else {
                "Default::default()"
            },
        );
    let types = fields.join(",");
    let names = m.actions.keys().collect::<Vec<_>>();
    let catalog = m.catalog();
    format!(
        "\nmod rv_component {{\n{}\npub(super) mod binding {{\npub(in super::super) const ACTIONS:&[&str]=&{names:?};\npub(in super::super) const FIELDS:&[Type]=&[{types}];\npub(in super::super) const CATALOG:&str={catalog:?};\n{glue}\n}}\n}}\n",
        m.source
    )
}
