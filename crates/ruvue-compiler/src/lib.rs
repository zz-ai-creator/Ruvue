//! M1 static Ruvue compiler. Parses a strict XML-compatible template into a
//! validated tree before writing Slint. No script execution or runtime CSS.
mod diagnostics;
pub use diagnostics::Generated;
type Offsets = std::collections::BTreeMap<String, usize>;
mod directives;
mod effects;
mod expression;
mod modules;
mod native;
mod reactive;
mod rows;
mod script;
mod style;
use modules::{Graph, Module};
use roxmltree::{Document, Node};
use std::{collections::BTreeSet, fmt::Write, path::Path};
use style::Props;

#[derive(Debug)]
pub struct Error {
    pub offset: usize,
    pub message: String,
    child_report: Option<String>,
    child_detail: Option<Box<serde_json::Value>>,
}
type Result<T> = std::result::Result<T, Error>;
impl Error {
    fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
            child_report: None,
            child_detail: None,
        }
    }
    pub fn diagnostic(&self, src: &str) -> String {
        let prefix = &src[..src.floor_char_boundary(self.offset.min(src.len()))];
        let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
        let col = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
        format!("{line}:{col}  {}", self.message)
    }
}

fn literal(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => write!(out, "\\u{{{:x}}}", c as u32).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Element {
    at: usize,
    origins: Offsets,
    kind: String,
    props: Props,
    children: Vec<Element>,
}
impl Element {
    fn structure(&self) -> serde_json::Value {
        serde_json::json!({"element":self.kind,"byte":self.at,"children":self.children.iter().map(Element::structure).collect::<Vec<_>>()})
    }
    fn write(&self, out: &mut Generated, file: usize, depth: usize) {
        out.mark(file, self.at);
        let indent = "    ".repeat(depth);
        if self.kind == "@children" {
            writeln!(out.slint, "{indent}@children").unwrap();
            return;
        }
        writeln!(out.slint, "{indent}{} {{", self.kind).unwrap();
        for (k, v) in &self.props {
            if k == "color-scheme" && v == "system" {
                continue;
            }
            out.mark(file, self.origins.get(k).copied().unwrap_or(self.at));
            if k.starts_with("animate ") {
                writeln!(out.slint, "{indent}    {k} {{ {v} }}").unwrap();
                continue;
            }
            if k.starts_with("callback ") {
                writeln!(out.slint, "{indent}    {k};").unwrap();
                continue;
            }
            if let Some(target) = v.strip_prefix("<=> ") {
                writeln!(out.slint, "{indent}    {k} <=> {target};").unwrap();
                continue;
            }
            if let Some(body) = v.strip_prefix("=> ") {
                writeln!(out.slint, "{indent}    {k} => {{ {body} }}").unwrap();
                continue;
            }
            if k == "color-scheme" {
                if v != "system" {
                    writeln!(
                        out.slint,
                        "{indent}    init => {{ Palette.color-scheme = ColorScheme.{v}; }}"
                    )
                    .unwrap();
                }
                continue;
            }
            writeln!(out.slint, "{indent}    {k}: {v};").unwrap();
        }
        for child in &self.children {
            child.write(out, file, depth + 1)
        }
        out.mark(file, self.at);
        writeln!(out.slint, "{indent}}}").unwrap();
    }
}

struct Context<'a> {
    xml: &'a str,
    scope: Props,
    refs: Props,
    registry: &'a Registry,
    source_dir: &'a Path,
    base: usize,
    rules: Vec<style::Rule>,
    imports: &'a mut BTreeSet<(String, std::path::PathBuf)>,
    locals: std::collections::BTreeMap<String, Module>,
    module: Module,
}

impl Context<'_> {
    fn lower_element(
        &mut self,
        node: Node,
        depth: usize,
        parent: Option<&registry::Entry>,
        parent_layout: &str,
    ) -> Result<Element> {
        let at = self.base + node.range().start;
        let tag = node.tag_name().name();
        let xml = self.xml;
        if xml[node.range()].starts_with("<:") {
            return Err(Error::new(at, "Dynamic tag names are unsupported"));
        }
        let fail = |s: &str| Error::new(at, format!("{tag} {s}"));
        if depth > 128 {
            return Err(fail("Nesting depth exceeds 128"));
        }
        if node.tag_name().namespace().is_some() || node.namespaces().len() > 0 {
            return Err(fail("XML namespaces are unsupported"));
        }
        if tag == "slot" {
            if self.module.name.is_empty()
                || self.module.slot
                || node.attributes().len() != 0
                || node.has_children()
                || node.parent_element().is_none()
            {
                return Err(fail("A component can declare a single empty default slot"));
            }
            self.module.slot = true;
            return Ok(Element {
                at,
                origins: Offsets::new(),
                kind: "@children".into(),
                props: Props::new(),
                children: vec![],
            });
        }
        let local = self.locals.get(tag).cloned();
        let reg = self.registry;
        let direct = reg.get(tag);
        let scoped = if direct.is_none() && tag != "div" {
            parent.and_then(|p| reg.contextual(p, tag))
        } else {
            None
        };
        let component = direct.or(scoped.as_ref());
        let kind = match tag {
            "Window" if depth == 0 => "export component App inherits Window".to_owned(),
            "Dialog" if depth == 0 => "export component App inherits Dialog".into(),
            _ if depth == 0 => return Err(fail("The application root must be Window or Dialog")),
            "Window" => return Err(fail("Only valid at the root")),
            _ if local.is_some() => local.as_ref().unwrap().name.clone(),
            "div" => "Rectangle".to_owned(),
            _ => {
                let comp = component.ok_or_else(|| fail("Unknown component. Check --lib"))?;
                let spec = if comp.local == comp.name {
                    comp.name.clone()
                } else {
                    format!("{} as {}", comp.name, comp.local)
                };
                if !comp.builtin() {
                    self.imports.insert((spec, comp.path.clone()));
                }
                comp.local.clone()
            }
        };
        let container = local
            .as_ref()
            .map_or(component.is_none() || depth == 0, |m| m.slot);
        let mut origins = Offsets::new();
        let class_at = node
            .attribute_node("class")
            .map_or(at, |a| self.base + a.range().start);
        let mut props = style::apply(
            &mut origins,
            &self.rules,
            node.attributes()
                .find(|a| &xml[a.range_qname()] == "class")
                .map_or("", |a| a.value()),
            tag,
            component,
            class_at,
        )?;
        let style_entry = if tag == "div" {
            reg.get("Rectangle")
        } else {
            component
        };
        self.dynamic_styles(node, tag, style_entry, &mut props, &mut origins)?;
        if props.values().any(|v| v.contains("Palette."))
            || props.get("color-scheme").is_some_and(|v| v != "system")
        {
            self.imports
                .insert(("Palette".into(), "std-widgets.slint".into()));
        }
        let axis = style::layout(tag, parent_layout, &mut props, &origins, at)?;
        let mut callbacks = BTreeSet::new();
        for attr in node.attributes() {
            let k = attr.name().replace('_', "-");
            let v = attr.value();
            let p = self.base + attr.range().start;
            let raw = &xml[attr.range_qname()];
            if matches!(raw, "ref" | "v-if" | "v-for" | ":class" | ":style") {
                continue;
            }
            if let Some(event) = raw.strip_prefix('@') {
                let mut returns = None;
                let (callback, signature) = if event == "init" && node.parent_element().is_none() {
                    ("init".to_string(), vec![])
                } else if let Some(key) = event.strip_prefix("changed-")
                    && node.parent_element().is_none()
                    && self.module.ty(key).is_some()
                {
                    (format!("changed rv-{key}"), vec![])
                } else if let Some(child) = &local {
                    let types = child.state.events.get(event).ok_or_else(|| {
                        Error::new(p, format!("Undeclared component event {event}"))
                    })?;
                    (format!("rv-event-{event}"), types.clone())
                } else {
                    let entry = component
                        .ok_or_else(|| Error::new(p, "This element has no event interface"))?;
                    let callback = match (tag, event) {
                        ("Button" | "TouchArea", "click") => "clicked".to_owned(),
                        _ => event.replace('_', "-"),
                    };
                    let (signature, result) = entry.callback(&callback, p)?;
                    returns = result;
                    (callback, signature)
                };
                if !callbacks.insert(callback.clone()) {
                    return Err(Error::new(p, format!("Duplicate event {callback}")));
                }
                if callback == "init"
                    && (self.module.script.functions.contains_key(v.trim())
                        || self.module.script.external
                            && self.module.state.events.contains_key(v.trim()))
                {
                    if !modules::ident(v.trim()) {
                        return Err(Error::new(p, "Expected a setup function"));
                    }
                    self.module.script.init = Some(v.trim().into());
                    continue;
                }
                let (key, body) = if self.module.script.connect(v.trim(), &signature, p)? {
                    if local.is_some()
                        && signature.len() != self.module.script.ports[v.trim()].len()
                    {
                        return Err(Error::new(p, "Component event argument type mismatch"));
                    }
                    if returns.is_some() {
                        return Err(Error::new(
                            p,
                            "JS handlers cannot supply a synchronous return value",
                        ));
                    }
                    script::handler(v.trim(), &self.module.script.ports[v.trim()], &callback)
                } else if v.ends_with("()") && v.contains('.') && returns.is_none() {
                    (callback, self.native_method(v, p)?)
                } else {
                    if returns.is_some() {
                        return Err(Error::new(
                            p,
                            format!(
                                "Event {event} requires a synchronous return value of type {}",
                                returns.unwrap_or("void")
                            ),
                        ));
                    }
                    self.module.state.connect(
                        &callback,
                        &signature,
                        v.trim(),
                        local.is_none(),
                        p,
                    )?
                };
                origins.insert(key.clone(), p);
                props.insert(key, body);
                continue;
            }
            if let Some(key) = raw.strip_prefix("v-tr-") {
                if component.and_then(|e| e.binding_type(key)) != Some("string")
                    || props.contains_key(key)
                {
                    return Err(Error::new(
                        p,
                        "Translation requires a unique writable string property",
                    ));
                }
                origins.insert(key.into(), p);
                props.insert(key.into(), self.translation(v, p)?);
                continue;
            }
            if raw == "v-model" || raw.starts_with("v-model:") {
                let arg = raw.strip_prefix("v-model:");
                let (target, ty) = if let Some(m) = &local {
                    let name = arg.unwrap_or("modelValue");
                    if !m.state.modes.get(name).is_some_and(|x| x == "model") {
                        return Err(Error::new(p, "Component has no matching model"));
                    }
                    (format!("rv-{name}"), m.ty(name).unwrap())
                } else {
                    let default = match tag {
                        "LineEdit" | "TextInput" => Some("text"),
                        "Switch" | "CheckBox" => Some("checked"),
                        "Slider" | "SpinBox" => Some("value"),
                        _ => None,
                    };
                    let key = arg
                        .or(default)
                        .ok_or_else(|| {
                            Error::new(
                                p,
                                format!(
                                    "Use v-model:property on {tag} to select a two-way binding"
                                ),
                            )
                        })?
                        .replace('_', "-");
                    let ty = component
                        .and_then(|entry| entry.model_type(&key))
                        .ok_or_else(|| {
                            Error::new(
                                p,
                                format!("{tag}.{key} requires a public scalar in-out property"),
                            )
                        })?;
                    (key, ty)
                };
                let v = v.trim();
                if !self.module.writable(v) {
                    return Err(Error::new(
                        p,
                        format!(
                            "v-model requires a writable reference. {v} is read-only or undeclared"
                        ),
                    ));
                }
                if self.module.ty(v) != Some(ty) {
                    return Err(Error::new(
                        p,
                        format!(
                            "v-model type mismatch, {tag}.{target} requires {ty}, found {} for {v}",
                            self.module.ty(v).unwrap_or("unknown")
                        ),
                    ));
                }
                origins.insert(target.clone(), p);
                if props.insert(target, format!("<=> root.rv-{v}")).is_some() {
                    return Err(Error::new(p, "Duplicate property"));
                }
                continue;
            }
            let bound = raw.starts_with(':');
            if k == "class" && !bound {
                continue;
            }
            if (!bound && xml[attr.range_qname()].contains(':'))
                || k.starts_with("v-")
                || v.contains("{{")
            {
                return Err(Error::new(p, "Unsupported dynamic attribute"));
            }
            if local
                .as_ref()
                .and_then(|m| m.state.modes.get(&k))
                .is_some_and(|mode| mode == "output")
            {
                return Err(Error::new(p, format!("{tag}.{k} is a read-only output")));
            }
            if tag == "Timer" && k == "interval" && !bound && v.starts_with('-') {
                return Err(Error::new(p, "A timer interval cannot be negative"));
            }
            let val = if bound {
                let expected = local
                    .as_ref()
                    .and_then(|m| m.inputs.get(&k).map(String::as_str))
                    .or_else(|| component.and_then(|c| c.binding_type(&k)));
                if let Some(c) = component {
                    self.native_binding(c, &k, v, p)?
                } else {
                    self.template_binding(v, expected, p)?
                }
            } else if let Some(m) = &local {
                m.value(&k, v, p)?
            } else {
                match component {
                    Some(c) => c.attr(&k, v, p, self.source_dir)?,
                    None if depth == 0 && k == "title" => literal(v),
                    _ => return Err(Error::new(p, format!("Unsupported property {k} on {tag}"))),
                }
            };
            let k = if local.is_some() {
                format!("rv-{k}")
            } else {
                k
            };
            origins.insert(k.clone(), p);
            if props.insert(k.clone(), val).is_some() {
                return Err(Error::new(p, format!("Duplicate property {k}")));
            }
        }
        if let Some(m) = &local {
            for key in m.inputs.keys() {
                if !m.state.modes.contains_key(key) && !props.contains_key(&format!("rv-{key}")) {
                    return Err(fail(&format!("Missing property {key}")));
                }
            }
        }
        style::constraints(&props, &origins, at)?;
        let mut children = vec![];
        let mut text = String::new();
        let mut text_at = at;
        for child in node.children() {
            if child.is_comment() {
                continue;
            }
            if child.is_element()
                && (container
                    || component.is_some_and(|c| {
                        c.slot
                            || (reg.get(child.tag_name().name()).is_none()
                                && reg.contextual(c, child.tag_name().name()).is_some())
                    }))
            {
                children.push(self.lower(child, depth + 1, component, axis)?);
            } else if child.is_text() {
                let s = child.text().unwrap_or("");
                if (container || local.is_some()) && !s.trim().is_empty() {
                    return Err(fail("Wrap text in a Text element"));
                }
                if text.trim().is_empty() && !s.trim().is_empty() {
                    let raw = &xml[child.range()];
                    text_at = self.base + child.range().start + raw.len() - raw.trim_start().len();
                }
                text.push_str(s);
            } else {
                return Err(fail("Invalid child node"));
            }
        }
        if let Some(c) = component
            && !text.trim().is_empty()
        {
            let key = c
                .content_key()
                .ok_or_else(|| fail("No writable text or label. Supply an explicit property"))?;
            let value = if text.contains("{{") {
                let expr = text
                    .trim()
                    .strip_prefix("{{")
                    .and_then(|t| t.strip_suffix("}}"))
                    .ok_or_else(|| fail("Only one complete interpolation is allowed"))?;
                let (ty, value) = self.read_binding(expr, text_at)?;
                match ty.as_str() {
                    "int" | "float" => format!("(\"\" + {value})"),
                    "bool" => format!("({value} ? \"true\" : \"false\")"),
                    "string" => value,
                    _ => return Err(fail("Interpolation requires a scalar type")),
                }
            } else {
                literal(text.trim())
            };
            origins.insert(key.into(), text_at);
            if props.insert(key.into(), value).is_some() {
                return Err(fail("Text content conflicts with an explicit property"));
            }
        }

        if tag == "div" && !axis.is_empty() {
            let decorated = props.keys().any(|k| {
                matches!(k.as_str(), "background" | "clip" | "visible" | "opacity")
                    || k.starts_with("drop-shadow-")
                    || k.starts_with("transform-")
                    || k.starts_with("border-")
            });
            if !decorated {
                return Ok(Element {
                    at,
                    origins,
                    kind: axis.into(),
                    props,
                    children,
                });
            }
            let mut inner = Props::new();
            props.retain(|k, v| {
                if style::internal(k) {
                    inner.insert(k.clone(), v.clone());
                    false
                } else {
                    true
                }
            });
            for (k, v) in [
                ("x", "0px"),
                ("y", "0px"),
                ("width", "parent.width"),
                ("height", "parent.height"),
            ] {
                inner.insert(k.into(), v.into());
            }
            children = vec![Element {
                at,
                origins: origins.clone(),
                kind: axis.into(),
                props: inner,
                children,
            }];
        }
        Ok(Element {
            at,
            origins,
            kind,
            props,
            children,
        })
    }
}

/// Compile using Slint built-ins and standard widgets only.
pub fn compile_static(src: &str) -> Result<String> {
    compile_with(src, &Registry::new()?)
}

pub use registry::Registry;

pub fn compile_with(src: &str, registry: &Registry) -> Result<String> {
    compile_in(src, registry, Path::new("."))
}

/// Resolve static image sources relative to the template directory.
pub fn compile_in(src: &str, registry: &Registry, source_dir: &Path) -> Result<String> {
    Ok(compile_mapped(src, registry, &source_dir.join("App.ruvue"))?.slint)
}

pub fn compile_mapped(src: &str, registry: &Registry, path: &Path) -> Result<Generated> {
    compile_for_target(src, registry, path, None)
}

/// Preview overrides affect only the generated window. Native builds keep the authored constraints.
#[derive(Default)]
pub struct Preview {
    pub resize_width: bool,
    pub resize_height: bool,
    pub theme: Option<String>,
}
pub fn compile_for_target(
    src: &str,
    registry: &Registry,
    path: &Path,
    preview: Option<Preview>,
) -> Result<Generated> {
    let source_dir = path.parent().unwrap_or(Path::new("."));
    let mut graph = Graph::default();
    graph
        .sources
        .push(diagnostics::Source::new(path, src, None));
    let (mut root, entry) = lower_file(src, registry, source_dir, &mut graph, String::new())?;
    if let Some(opts) = preview {
        for (axis, resize) in [("width", opts.resize_width), ("height", opts.resize_height)] {
            if resize {
                root.props.remove(axis);
            }
        }
        if let Some(theme) = opts.theme {
            if !matches!(theme.as_str(), "light" | "dark" | "system") {
                return Err(Error::new(0, "Unknown preview theme"));
            }
            if theme != "system" {
                graph
                    .imports
                    .insert(("Palette".into(), "std-widgets.slint".into()));
            }
            root.props.insert("color-scheme".into(), theme);
        }
    }
    merge_init(&mut root);

    let mut out = String::new();
    let standard: Vec<_> = graph
        .imports
        .iter()
        .filter(|(_, p)| p == Path::new("std-widgets.slint"))
        .map(|(name, _)| name.as_str())
        .collect();
    if !standard.is_empty() {
        writeln!(
            out,
            r#"import {{ {} }} from "std-widgets.slint";"#,
            standard.join(", ")
        )
        .unwrap();
    }
    for (name, path) in graph.imports {
        if path == Path::new("std-widgets.slint") {
            continue;
        }
        let path = path
            .to_str()
            .ok_or_else(|| Error::new(0, "Component path must be UTF-8"))?;
        let normal = path
            .strip_prefix(r"\\?\")
            .unwrap_or(path)
            .replace('\\', "/");
        writeln!(out, "import {{ {name} }} from {};", literal(&normal)).unwrap();
    }
    let structure = serde_json::json!({"root":root.structure(),"definitions":graph.definitions.iter().map(|(i,el)|serde_json::json!({"source":graph.sources[*i].path,"root":el.structure()})).collect::<Vec<_>>()});
    let mut out = Generated {
        javascript: None,
        scripts: entry.script.files.clone(),
        models: entry.script.fields.clone(),
        events: entry.script.ports.clone(),
        lines: vec![None; out.lines().count()],
        slint: out,
        sources: graph.sources,
        components: graph.components,
        structure,
    };
    if entry.script.active() {
        out.javascript = Some(script::bundle(&entry, &mut root, &mut out)?);
    }
    for (file, def) in graph.definitions {
        def.write(&mut out, file, 0)
    }
    root.write(&mut out, 0, 0);
    debug_assert_eq!(out.lines.len(), out.slint.lines().count());
    Ok(out)
}
pub mod registry;

fn lower_file(
    src: &str,
    registry: &Registry,
    source_dir: &Path,
    graph: &mut Graph,
    name: String,
) -> Result<(Element, Module)> {
    let file = ruvue_parser::parse(src).map_err(|e| Error::new(e.offset, e.message))?;
    let offset = |s: &str| s.as_ptr() as usize - src.as_ptr() as usize;

    let mut module = Module {
        name,
        ..Default::default()
    };
    let locals = if let Some(script) = file.script {
        if !matches!(
            script.attributes,
            "setup"
                | "setup lang=\"ts\""
                | "setup lang='ts'"
                | "setup lang=\"js\""
                | "setup lang='js'"
        ) || script.body.trim().is_empty()
        {
            return Err(Error::new(
                offset(script.body),
                "Expected a nonempty script setup block",
            ));
        }
        let (logic, contract) =
            script::Script::parse(script.body, offset(script.body), source_dir)?;
        module.script = logic;
        let locals = graph.setup(
            &contract,
            offset(script.body),
            source_dir,
            registry,
            &mut module,
        )?;
        script::prepare(&mut module);
        locals
    } else {
        Default::default()
    };
    if !file.template.attributes.is_empty() {
        return Err(Error::new(
            offset(file.template.attributes),
            "Template attributes are unsupported",
        ));
    }
    let rules = if let Some(s) = file.style {
        if s.attributes != "scoped" {
            return Err(Error::new(offset(s.body), "Use <style scoped>"));
        }
        style::parse(s.body, offset(s.body))?
    } else {
        vec![]
    };
    let xml = file.template.body;
    let base = offset(xml);
    let normalized = reactive::normalize(xml);
    let doc = Document::parse(&normalized).map_err(|e| {
        let pos = e.pos();
        let start = xml
            .split_inclusive('\n')
            .take(pos.row as usize - 1)
            .map(str::len)
            .sum::<usize>();
        let col = xml[start..]
            .chars()
            .take(pos.col as usize - 1)
            .map(char::len_utf8)
            .sum::<usize>();
        Error::new(base + start + col, format!("Invalid template syntax ({e})"))
    })?;
    if doc.descendants().any(|n| n.is_pi()) {
        return Err(Error::new(
            base,
            "XML processing instructions are unsupported",
        ));
    }
    let mut cx = Context {
        scope: Props::new(),
        refs: Props::new(),
        xml,
        registry,
        source_dir,
        base,
        rules,
        imports: &mut graph.imports,
        locals,
        module,
    };
    cx.collect_refs(&doc)?;
    let custom = !cx.module.name.is_empty();
    let mut root = cx.lower(doc.root_element(), usize::from(custom), None, "")?;
    if custom {
        root.kind = format!("component {} inherits {}", cx.module.name, root.kind);
        for (key, ty) in &cx.module.inputs {
            if cx.module.state.modes.contains_key(key) {
                continue;
            }
            root.props.insert(
                format!("in property <{ty}> rv-{key}"),
                match ty.as_str() {
                    "string" => literal(""),
                    "bool" => "false".into(),
                    _ => "0".into(),
                },
            );
        }
    }
    for (key, ty) in cx
        .module
        .state
        .events
        .iter()
        .chain(cx.module.script.ports.iter())
    {
        root.props.insert(
            format!("callback rv-event-{key}({})", ty.join(", ")),
            String::new(),
        );
    }
    if custom {
        merge_init(&mut root);
    }
    root.props.append(&mut cx.module.state.declarations);
    for key in root.props.keys() {
        let name = key
            .strip_prefix("callback rv-event-")
            .and_then(|s| s.split_once('(').map(|p| p.0))
            .or_else(|| key.split_once("> rv-").map(|p| p.1));
        if let Some(pos) = name.and_then(|s| cx.module.origins.get(s)) {
            root.origins.insert(key.clone(), *pos);
        }
    }
    Ok((root, cx.module))
}

pub fn capabilities() -> serde_json::Value {
    serde_json::json!({
        "compiler":env!("CARGO_PKG_VERSION"),"slint":"1.19.1","frozen":true,"staticContract":"1.0","frozenOn":"2026-12-17","coverage":{"total":99,"verified":80,"deferred":5,"native":12,"host":2},"runtime":"auto","scriptExecution":"worker","defaultScriptEngine":"quickjs","engines":["native","quickjs","v8"],"dynamic":{"entry":"inline setup or relative .js import","state":"model","handlers":"event","types":["bool","int","float","string"]},
        "defaultExtension":".ruvue","extensions":[".ruvue",".vue"],
        "roots":["Window","Dialog"],"template":["v-if","v-for","v-model","v-tr-*",":class",":style","ref","slot","@init","@changed-*"],
        "script":["ref","computed","input","model","output","event","defineProps","const","if","else","return"],
        "math":["abs","ceil","floor","round","min","max"],
        "constraints":["Use .value in script and bare bindings in templates","Declare one statement per line or use semicolons","Use <style scoped> with single-class selectors","Use native Timer elements for scheduling","Model rows are read-only in templates"],
        "unsupported":["Vue runtime","watch","named slots","DOM","runtime CSS"]
    })
}

fn merge_init(root: &mut Element) {
    if root.props.contains_key("init")
        && let Some(scheme) = root.props.remove("color-scheme")
        && scheme != "system"
    {
        let init = root.props.get_mut("init").unwrap();
        init.insert_str(3, &format!("Palette.color-scheme = ColorScheme.{scheme}; "));
    }
}
