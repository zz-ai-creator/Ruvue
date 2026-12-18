//! Versioned data sent to one-shot development hosts.
use super::*;
use serde_json::{Value as Json, json};

const VERSION: u32 = 18;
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
        let mut code = runtime(&self.ui, &self.links, true);
        if self.script.is_some() {
            code.push_str(include_str!("script.inc"));
        }
        code.push_str(tail);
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
        host.push_str(include_str!("development.inc"));
        host.push_str(include_str!("development_style.inc"));
        host
    }
}
