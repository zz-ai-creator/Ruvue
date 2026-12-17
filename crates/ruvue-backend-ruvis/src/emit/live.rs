//! Compile host data links separately from static UI and styling.
use super::*;
#[path = "components.rs"]
mod components;
use ruvue_compiler::Flow;

#[derive(Default, Serialize)]
struct Link {
    model_owner: Option<(usize, String)>,
    generation: Option<String>,
    label_field: Option<String>,
    inline: Vec<(String, String)>,
    disabled: Option<String>,
    byte: usize,
    list: Option<String>,
    key: Option<String>,
    condition: Option<String>,
    text: Option<String>,
    click: Option<String>,
    label: Option<String>,
    editor: Option<String>,
    popup: Option<(String, u32, u32)>,
}

fn name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with(|c: char| c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn read(path: &Path) -> Result<(String, Component), Diagnostic> {
    let src = fs::read_to_string(path).map_err(|e| Diagnostic::new(path, "", 0, e.to_string()))?;
    let mut c = ruvue_compiler::compile(&src, path.parent().unwrap_or(Path::new(".")))
        .map_err(|e| Diagnostic::new(path, &src, e.offset, e.message))?;
    let imports = c.setup.imports.clone();
    let mut contracts = BTreeMap::new();
    ruvue_compiler::lower_bindings(&mut c, |tag, name| {
        let source = imports.get(tag)?;
        if !source.starts_with("./") && !source.starts_with("../") {
            return None;
        }
        if !contracts.contains_key(tag) {
            let file = path.parent()?.join(source);
            let contents = fs::read_to_string(&file).ok()?;
            let api = ruvue_compiler::compile(&contents, file.parent()?)
                .ok()?
                .public_api();
            contracts.insert(tag.to_string(), api);
        }
        contracts.get(tag)?.props.get(name).map(|p| p.ty.clone())
    })
    .map_err(|e| Diagnostic::new(path, &src, e.offset, e.message))?;
    fn normalize(n: &mut UiNode) -> Result<(), usize> {
        if n.tag == "switch" {
            let a = n
                .attributes
                .iter_mut()
                .find(|a| a.role == Role::Model)
                .ok_or(n.byte)?;
            a.role = Role::Reference;
            a.name = "ref".into();
            a.spelling = "ref".into();
            n.tag = "div".into();
        } else if n.tag == "div" && n.attributes.iter().any(|a| a.role == Role::Reference) {
            return Err(n.byte);
        }
        for child in &mut n.children {
            normalize(child)?;
        }
        Ok(())
    }
    normalize(&mut c.root).map_err(|at| {
        Diagnostic::new(
            path,
            &src,
            at,
            "Use <switch v-model> for boolean state. Reserve ref for component instances.".into(),
        )
    })?;
    Ok((src, c))
}

struct Pass<'a> {
    path: &'a Path,
    src: &'a str,

    links: Vec<Link>,
}

impl Pass<'_> {
    fn visit(
        &mut self,
        n: &mut UiNode,
        outer: Option<&str>,
        props: &BTreeMap<String, String>,
        mut link: Link,
    ) -> Result<(), Diagnostic> {
        let error = |at, msg: String| Diagnostic::new(self.path, self.src, at, msg);
        link.byte = n.byte;
        let mut item = outer;
        match &n.flow {
            Flow::Always => {}
            Flow::If(v) => link.condition = Some(v.trim().into()),
            Flow::For {
                item: alias,
                index,
                source,
            } => {
                if outer.is_some() || index.is_some() || !name(alias) || !name(source) {
                    return Err(error(
                        n.byte,
                        "Expected one keyed list: item in items".into(),
                    ));
                }
                item = Some(alias);
                link.list = Some(source.clone());
            }
        }
        let binding = |v: &str, at| -> Result<String, Diagnostic> {
            let v = v.trim();
            if let Some(value) = props.get(v) {
                return Ok(value.clone());
            }
            if let Some((a, b)) = v.split_once('.')
                && Some(a) == item
                && name(b)
            {
                return Ok(format!(".{b}"));
            }
            if name(v) && props.is_empty() {
                return Ok(v.to_owned());
            }
            Err(error(at, format!("Invalid host binding {v}")))
        };
        if matches!(n.flow, Flow::If(_))
            && let Some(v) = link.condition.take()
        {
            link.condition = Some(binding(&v, n.byte)?)
        }
        if n.tag == "Timer" {
            return Err(error(
                n.byte,
                "Import setInterval or setTimeout from ruvue/timers in script setup".into(),
            ));
        }
        if let Some(i) = n
            .attributes
            .iter()
            .position(|a| a.spelling.is_empty() && a.role == Role::Event)
        {
            let a = n.attributes.remove(i);
            link.model_owner = Some((a.value.parse().expect("generated site id"), a.name));
        }
        let field = n.tag == "input";
        if n.tag == "dialog" {
            let invalid = || {
                error(
                    n.byte,
                    "dialog requires v-model, width and height in px".into(),
                )
            };
            let get = |key: &str| {
                n.attributes
                    .iter()
                    .find(|a| a.spelling == key)
                    .map(|a| a.value.as_str())
                    .ok_or_else(invalid)
            };
            let px = |key: &str| {
                get(key)?
                    .strip_suffix("px")
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|x| *x > 0)
                    .ok_or_else(invalid)
            };
            let id = get("v-model")?;
            if !name(id) || item.is_some() || link.condition.is_some() {
                return Err(invalid());
            }
            link.popup = Some((id.into(), px("width")?, px("height")?));
            n.attributes
                .retain(|a| !matches!(a.spelling.as_str(), "v-model" | "width" | "height"));
            n.tag = "div".into();
        }
        if field {
            if item.is_some() || !n.children.is_empty() {
                return Err(error(
                    n.byte,
                    "input requires a scalar root binding and no children".into(),
                ));
            }
            n.tag = "div".into();
        }

        if n.attributes
            .iter()
            .filter(|a| a.name == "accessible-label")
            .count()
            > 1
        {
            return Err(error(
                n.byte,
                "Conflicting accessible names on the same native element".into(),
            ));
        }
        let mut attrs = vec![];
        for a in std::mem::take(&mut n.attributes) {
            match a.role {
                Role::Condition | Role::Repeat => {}
                Role::Class => {
                    let mut a = a;
                    let bad = || error(a.byte, "Expected a class object".into());
                    let body = a
                        .value
                        .trim()
                        .strip_prefix('{')
                        .and_then(|v| v.strip_suffix('}'))
                        .ok_or_else(bad)?;
                    let pairs = body
                        .split(',')
                        .map(|pair| {
                            let (k, v) = pair.split_once(':').ok_or_else(bad)?;
                            Ok(format!("{}:{}", k.trim(), binding(v, a.byte)?))
                        })
                        .collect::<Result<Vec<_>, Diagnostic>>()?;
                    a.value = format!("{{{}}}", pairs.join(","));
                    attrs.push(a);
                }
                Role::Style => {
                    let bad = || {
                        error(
                            a.byte,
                            "Expected supported :style keys and scalar bindings".into(),
                        )
                    };
                    let body = a
                        .value
                        .trim()
                        .strip_prefix('{')
                        .and_then(|s| s.strip_suffix('}'))
                        .ok_or_else(bad)?;
                    for pair in body.split(',') {
                        let (key, value) = pair.split_once(':').ok_or_else(bad)?;
                        let key = key.trim().trim_matches(char::from(39));
                        if !matches!(
                            key,
                            "width"
                                | "height"
                                | "min-width"
                                | "max-width"
                                | "min-height"
                                | "max-height"
                                | "left"
                                | "top"
                                | "right"
                                | "bottom"
                                | "gap"
                                | "padding"
                                | "margin"
                                | "flex-basis"
                                | "flex-grow"
                                | "flex-shrink"
                                | "background"
                                | "color"
                        ) || link.inline.iter().any(|(k, _)| k == key)
                            || n.root && (key.contains("width") || key.contains("height"))
                        {
                            return Err(bad());
                        }
                        if key == "background" && n.tag == "Text" {
                            return Err(error(a.byte, "Use background on a panel".into()));
                        }
                        link.inline.push((key.into(), binding(value, a.byte)?));
                    }
                }
                Role::Binding if a.name == "v-show" => link
                    .inline
                    .push(("v-show".into(), binding(&a.value, a.byte)?)),
                _ if a.spelling == ":disabled" => link.disabled = Some(binding(&a.value, a.byte)?),
                _ if a.spelling == "disabled" => {
                    if !matches!(a.value.as_str(), "" | "disabled") {
                        return Err(error(
                            a.byte,
                            "Use bare disabled or :disabled for a boolean expression".into(),
                        ));
                    }
                    link.disabled = Some("true".into())
                }
                Role::Model if field && a.name.is_empty() && name(&a.value) => {
                    link.editor = Some(a.value)
                }
                Role::Binding if a.name == "accessible-label" => {
                    link.label_field = Some(binding(&a.value, a.byte)?)
                }
                Role::Literal if a.name == "accessible-label" && !a.value.trim().is_empty() => {
                    link.label = Some(a.value)
                }
                Role::Binding if a.name == "key" && link.list.is_some() => {
                    let key = binding(&a.value, a.byte)?;
                    link.key = Some(
                        key.strip_prefix('.')
                            .ok_or_else(|| error(a.byte, "Key must reference a row field".into()))?
                            .to_owned(),
                    );
                }
                Role::Event if a.name == "click" && name(&a.value) && !n.root && !field => {
                    if link.click.replace(a.value).is_some() {
                        return Err(error(a.byte, "Duplicate click listener".into()));
                    }
                }
                Role::Binding if n.tag == "Text" && a.name == "text" => {
                    link.text = Some(binding(&a.value, a.byte)?);
                    let mut a = a;
                    a.role = Role::Literal;
                    a.value = String::new();
                    attrs.push(a);
                }
                Role::Reference if link.click.is_some() || item.is_some() => {
                    return Err(error(
                        a.byte,
                        "Use a click listener on repeated nodes".into(),
                    ));
                }
                _ => attrs.push(a),
            }
        }
        if field && (link.editor.is_none() || (link.label.is_none() && link.label_field.is_none()))
        {
            return Err(error(
                n.byte,
                "input requires v-model and accessible-label".into(),
            ));
        }
        if link.list.is_some() && link.key.is_none() {
            return Err(error(
                n.byte,
                "v-for requires :key bound to a row field".into(),
            ));
        }
        if link.click.is_some() && attrs.iter().any(|a| a.role == Role::Reference) {
            return Err(error(
                n.byte,
                "A host switch cannot also own a click listener".into(),
            ));
        }
        n.attributes = attrs;
        for child in &mut n.children {
            if let Some(Content::Interpolation(v)) = &child.content {
                if link.text.is_some() {
                    return Err(error(child.byte, "Duplicate text binding".into()));
                }
                link.text = Some(binding(v, child.byte)?);
                child.content = Some(Content::Literal("_".into()));
            }
        }
        self.links.push(link);
        let owned = item.map(str::to_owned);
        n.flow = Flow::Always;
        for child in n.children.iter_mut().filter(|c| c.content.is_none()) {
            self.visit(child, owned.as_deref(), props, Link::default())?;
        }
        Ok(())
    }
}

/// Generate a Rust module consumed by a native data host.
pub fn compile_live(path: &Path, switches: &[&str]) -> Result<String, Diagnostic> {
    Ok(compile_module(path, Some(switches))?.rust)
}

#[derive(Serialize)]
pub struct Program {
    #[serde(skip)]
    pub rust: String,
    #[serde(skip)]
    pub script: Option<String>,
    pub sources: Vec<PathBuf>,
    pub contracts: BTreeMap<PathBuf, ruvue_compiler::ComponentApi>,
    pub ui: StaticUi,
    links: Vec<Link>,
}

pub fn compile_program(path: &Path) -> Result<Program, Diagnostic> {
    compile_module(path, None)
}

fn compile_module(path: &Path, explicit: Option<&[&str]>) -> Result<Program, Diagnostic> {
    let (src, mut c) = read(path)?;
    let graph = components::Graph::expand(path, &src, &mut c)?;
    let detected: Vec<String> = c
        .root
        .descendants()
        .into_iter()
        .filter(|n| n.tag != "dialog")
        .flat_map(|n| &n.attributes)
        .filter(|a| a.role == Role::Reference)
        .map(|a| a.value.clone())
        .collect();
    let names: Vec<_> = detected.iter().map(String::as_str).collect();
    let switches = explicit.unwrap_or(&names);
    let mut pass = Pass {
        path,
        src: &src,
        links: vec![],
    };
    c.root.children.sort_by_key(|n| n.tag == "dialog");
    pass.visit(&mut c.root, None, &BTreeMap::new(), Link::default())?;
    for link in &mut pass.links {
        if let Some((site, _)) = &link.model_owner {
            link.generation = graph.generations.get(site).cloned();
        }
        if let Some((site, _)) = link.click.as_ref().and_then(|e| graph.handlers.get(e)) {
            link.generation = graph.generations.get(site).cloned();
        }
    }
    let mut popups = BTreeSet::new();
    for link in &pass.links {
        if let Some((id, ..)) = &link.popup
            && !popups.insert(id.as_str())
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("Duplicate popup {id}"),
            ));
        }
    }
    for link in &pass.links {
        for (key, field) in &link.inline {
            if !field.starts_with('.')
                && !c
                    .setup
                    .interface
                    .properties
                    .get(field)
                    .is_some_and(|p| match key.as_str() {
                        "v-show" => p.ty == ValueType::Bool,
                        "background" | "color" => p.ty == ValueType::String,
                        _ => matches!(p.ty, ValueType::Int | ValueType::Float | ValueType::String),
                    })
            {
                return Err(Diagnostic::new(
                    path,
                    &src,
                    link.byte,
                    format!("Invalid binding type for {key}: {field}"),
                ));
            }
        }
        if let Some(field) = &link.disabled
            && !matches!(field.as_str(), "true" | "false")
            && !field.starts_with('.')
            && !c
                .setup
                .interface
                .properties
                .get(field)
                .is_some_and(|p| p.ty == ValueType::Bool)
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("Expected boolean disabled field {field}"),
            ));
        }
        if let Some((id, ..)) = &link.popup
            && !c.setup.interface.properties.get(id).is_some_and(|p| {
                p.ty == ValueType::Bool && matches!(p.access, Access::Private | Access::Model)
            })
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("dialog requires a writable boolean: {id}"),
            ));
        }
        if let Some(field) = &link.editor
            && !c.setup.interface.properties.get(field).is_some_and(|p| {
                p.ty == ValueType::String
                    && matches!(p.access, Access::Private | Access::Model | Access::Output)
            })
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("input requires a writable string: {field}"),
            ));
        }
    }

    let ui = lower(path, &src, &c, switches)?;
    let mut out = generate(&ui, &pass.links);
    let mut sources = vec![path.to_owned()];
    sources.extend(graph.sources.iter().cloned());
    sources.extend(c.setup.files.iter().cloned());
    let mut source = None;
    let count = pass.links.len();
    if !c.setup.code.trim().is_empty() {
        let (script, js) = script_module(&c, &pass.links, switches, &graph)
            .map_err(|message| Diagnostic::new(path, &src, c.setup_byte, message))?;
        source = Some(js);
        out.push_str(&script);
        out.push_str(include_str!("script.inc"));
    }
    pass.links.truncate(count);
    if explicit.is_none()
        && source.is_none()
        && let Some(link) = pass.links.iter().find(|l| {
            !l.inline.is_empty()
                || l.list.is_some()
                || l.text.is_some()
                || l.condition.is_some()
                || l.click.as_ref().is_some_and(|e| !e.contains('.'))
        })
    {
        return Err(Diagnostic::new(
            path,
            &src,
            link.byte,
            "State bindings and script handlers require a root script".into(),
        ));
    }
    Ok(Program {
        rust: out,
        ui,
        sources,
        contracts: graph.contracts,
        links: pass.links,
        script: source,
    })
}

pub(super) fn standalone(ui: &StaticUi) -> String {
    let links: Vec<_> = ui.nodes.iter().map(|_| Link::default()).collect();
    let mut code = generate(ui, &links);
    code.push_str(include_str!("native.inc"));
    code.push_str(r#"fn main(){native_desktop(SIZE,std::env::args_os().any(|a|a=="--smoke"));}"#);
    code
}
fn generate(ui: &StaticUi, links: &[Link]) -> String {
    let root = &ui.nodes[0];
    let mut out = include_str!("runtime.inc").to_owned();
    let title = root.resource("title").map_or("Ruvue", |i| &ui.resources[i]);
    writeln!(
        out,
        "const TITLE:&str={title:?};\nconst SIZE:(u32,u32)=({},{});\nconst STRINGS:&[&str]=&{:?};",
        root.px("width", 480.) as u32,
        root.px("height", 240.) as u32,
        ui.resources
    )
    .unwrap();
    writeln!(out, "const SWITCH_COUNT:usize={};", ui.switches.len()).unwrap();
    writeln!(out, "const BREAKPOINTS:&[u32]=&{:?};", ui.breakpoints).unwrap();
    out.push_str("fn templates()->Vec<Template>{vec![\n");
    for (node, link) in ui.nodes.iter().zip(links) {
        let switch = ui
            .controls
            .iter()
            .find_map(|(&index, &id)| (node.id == id).then(|| (index, &ui.switches[index])));
        writeln!(out,"Template{{parent:{:?},list:{:?},key:{:?},condition:{:?},text:{:?},event:{:?},switch:{switch:?},",node.parent,link.list,link.key,link.condition,link.text,link.click).unwrap();
        writeln!(
            out,
            "model_owner:{:?},editor:{:?},label:{:?},popup:{:?},",
            link.model_owner, link.editor, link.label, link.popup
        )
        .unwrap();
        writeln!(
            out,
            "inline:&{:?},disabled:{:?},",
            link.inline, link.disabled
        )
        .unwrap();
        writeln!(out, "class_fields:&{:?},", node.class_fields).unwrap();
        writeln!(
            out,
            "generation:{:?},label_field:{:?},",
            link.generation, link.label_field
        )
        .unwrap();
        writeln!(out, "language:{:?},", node.styles[0].language).unwrap();
        let local_colors = node
            .live_styles
            .iter()
            .map(|s| s.local_color)
            .collect::<Vec<_>>();
        writeln!(out, "local_colors:&{local_colors:?},").unwrap();
        out.push_str("effects:|id|match id{");
        for (i, s) in node.live_styles.iter().enumerate() {
            writeln!(out, "{i}=>{},", s.effects()).unwrap();
        }
        out.push_str("_=>unreachable!()},");
        let times = node
            .live_styles
            .iter()
            .map(|s| s.transition)
            .collect::<Vec<_>>();
        let system = node.lookup.keys().any(|(g, _, _)| g % 2 == 1);
        let mask = node.state_mask;
        writeln!(out,"transition:&{times:?},mask:{mask},system:{system},select:|group,parent,flags|match (group,parent,flags){{").unwrap();
        for (key, id) in &node.lookup {
            writeln!(out, "{key:?}=>{id},").unwrap();
        }
        out.push_str("_=>unreachable!()},style:|variant,_vp|match variant{");
        for (id, style) in node.live_styles.iter().enumerate() {
            let (layout, visual) = node.styled(style);
            let extra = style.extra(node.primitive == "Text");
            writeln!(out, "{id}=>({layout},{visual},{extra}),").unwrap();
        }
        out.push_str("_=>unreachable!(),}},\n");
    }
    out.push_str("]}\n");
    out
}

fn script_module(
    c: &Component,
    links: &[Link],
    switches: &[&str],
    graph: &components::Graph,
) -> Result<(String, String), String> {
    let props = &c.setup.interface.properties;
    let lists: BTreeSet<_> = links
        .iter()
        .filter_map(|l| l.list.as_deref())
        .chain(graph.lists.values().map(String::as_str))
        .collect();
    let mut kinds = vec![];
    let mut ids = vec![];
    for (index, (key, p)) in props.iter().enumerate() {
        if !name(key) {
            return Err(format!("Invalid binding name {key}"));
        }
        ids.push(format!("{key:?}:{index}"));
        let kind = match p.ty {
            ValueType::Int => "Int",
            ValueType::Float => "Float",
            ValueType::Bool => "Bool",
            ValueType::String => "String",
            _ if lists.contains(key.as_str()) => "String",
            _ => return Err(format!("Declare a scalar type for {key}")),
        };
        kinds.push(format!("Kind::{kind}"));
    }
    let mut exports = String::new();
    for l in links {
        for field in [&l.list, &l.condition, &l.text, &l.label_field]
            .into_iter()
            .flatten()
        {
            if !field.starts_with('.') && !props.contains_key(field) {
                return Err(format!("Unknown script field {field}"));
            }
        }
        if let Some(event) = &l.click
            && !event.contains('.')
        {
            if !c.setup.functions.contains_key(event) {
                return Err(format!("Missing handler {event}"));
            }
            writeln!(exports, "globalThis.__rvEvent_{event} = {event};").unwrap();
        }
    }
    let slots: Vec<_> = props.keys().collect();
    let flags = switches
        .iter()
        .map(|s| {
            slots
                .iter()
                .position(|k| k.as_str() == *s && props[*s].ty == ValueType::Bool)
                .ok_or_else(|| format!("Expected boolean switch {s}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let arrays: Vec<_> = lists.into_iter().collect();
    let sites = graph.sites.join(",\n");
    let mut bootstrap = format!("function __componentSites(__clock){{return [{sites}]}}\n");
    let mut init = String::from("const __clock=null;");
    if graph.timers {
        bootstrap.push_str(include_str!("timers.js"));
        let imports = c.setup.timers.iter().cloned().collect::<Vec<_>>().join(",");
        init = format!(
            "const __clock=__newTimers(),__plan=__rv.ref('__rvTimers','[]');const {{{imports}}}=__clock.scope();"
        );
        exports.push_str("\n;__derivations.push(()=>{__plan.value=__clock.snapshot()});");
    }
    let source = format!(
        "{}\n{bootstrap}\n((__rv)=>{{\nconst __refs=__references();\n{init}\n{}\n{}\n}})(__scope({{{}}},{arrays:?},[]));",
        format_args!(
            "{}\n{}",
            ruvue_compiler::SETUP_RUNTIME,
            include_str!("components.js")
        ),
        c.setup.code,
        exports,
        ids.join(",")
    );
    let mut events = String::new();
    for e in links
        .iter()
        .filter_map(|l| l.click.as_deref())
        .filter(|e| !e.contains('.'))
        .collect::<BTreeSet<_>>()
    {
        writeln!(events, "{e:?}=>\"__rvEvent_{e}\",").unwrap();
    }
    Ok((
        format!(
            r#"
const SCRIPT:&str={source:?};
const KINDS:&[Kind]=&[{}];
const SLOTS:&[&str]=&{slots:?};
const ARRAYS:&[&str]=&{arrays:?};
const FLAGS:&[usize]=&{flags:?};
fn handler(name:&str)->&'static str{{match name{{{events}_=>unreachable!()}}}}
"#,
            kinds.join(",")
        ),
        source,
    ))
}
