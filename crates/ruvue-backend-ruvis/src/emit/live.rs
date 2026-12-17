//! Compile host data links separately from static UI and styling.
use super::*;
use ruvue_compiler::{Flow, StyleRule};

#[derive(Default, Serialize)]
struct Link {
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

fn read(path: &Path, root: bool) -> Result<(String, Component), Diagnostic> {
    let src = fs::read_to_string(path).map_err(|e| Diagnostic::new(path, "", 0, e.to_string()))?;
    let c = ruvue_compiler::compile(&src, path.parent().unwrap_or(Path::new(".")))
        .map_err(|e| Diagnostic::new(path, &src, e.offset, e.message))?;
    if !root && (!c.setup.code.trim().is_empty() || c.setup.external) {
        return Err(Diagnostic::new(
            path,
            &src,
            c.setup_byte,
            "Executable scripts require an engine host".into(),
        ));
    }
    Ok((src, c))
}

struct Pass<'a> {
    path: &'a Path,
    src: &'a str,
    imports: BTreeMap<String, PathBuf>,
    links: Vec<Link>,
    styles: Vec<StyleRule>,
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
        let field = n.tag == "LineEdit";
        if n.tag == "PopupWindow" {
            let invalid = || {
                error(
                    n.byte,
                    "PopupWindow requires ref, width and height in px".into(),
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
            let id = get("ref")?;
            if !name(id) || item.is_some() || link.condition.is_some() {
                return Err(invalid());
            }
            link.popup = Some((id.into(), px("width")?, px("height")?));
            n.attributes
                .retain(|a| !matches!(a.spelling.as_str(), "ref" | "width" | "height"));
            n.tag = "div".into();
        }
        if field {
            if item.is_some() || !n.children.is_empty() {
                return Err(error(
                    n.byte,
                    "LineEdit requires a scalar root binding and no children".into(),
                ));
            }
            n.tag = "div".into();
        }
        let imported = self.imports.get(&n.tag);
        let mut args = BTreeMap::new();
        let mut attrs = vec![];
        for a in std::mem::take(&mut n.attributes) {
            match a.role {
                Role::Condition | Role::Repeat => {}
                Role::Style => {
                    let bad = || {
                        error(
                            a.byte,
                            "Expected :style object with unique length keys and scalar fields"
                                .into(),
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
                        ) || link.inline.iter().any(|(k, _)| k == key)
                            || n.root && (key.contains("width") || key.contains("height"))
                        {
                            return Err(bad());
                        }
                        link.inline.push((key.into(), binding(value, a.byte)?));
                    }
                }
                _ if a.spelling == ":disabled" => link.disabled = Some(binding(&a.value, a.byte)?),
                _ if a.spelling == "disabled" && matches!(a.value.as_str(), "true" | "false") => {
                    link.disabled = Some(a.value)
                }
                Role::Model if field && a.name.is_empty() && name(&a.value) => {
                    link.editor = Some(a.value)
                }
                Role::Literal if a.name == "accessible-label" && !a.value.trim().is_empty() => {
                    link.label = Some(a.value)
                }
                Role::Event
                    if a.name == "click"
                        && !n.root
                        && !field
                        && (a.value.ends_with(".show()") || a.value.ends_with(".close()")) =>
                {
                    link.click = Some(a.value)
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
                Role::Binding if imported.is_some() => {
                    args.insert(a.name, binding(&a.value, a.byte)?);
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
        if field && (link.editor.is_none() || link.label.is_none()) {
            return Err(error(
                n.byte,
                "LineEdit requires v-model and accessible-label".into(),
            ));
        }
        if link.list.is_some() && link.key.is_none() {
            return Err(error(
                n.byte,
                "v-for requires :key bound to a row field".into(),
            ));
        }
        if let Some(path) = imported {
            if !attrs.is_empty() || !n.children.is_empty() {
                return Err(error(
                    n.byte,
                    "Expected bound component inputs without slots".into(),
                ));
            }
            let (src, mut child) = read(path, false)?;
            if !child.setup.component_imports.is_empty()
                || child.interface.properties.len() != args.len()
                || child.interface.properties.iter().any(|(k, p)| {
                    p.access != Access::Input
                        || !args.contains_key(k)
                        || !matches!(p.ty, ValueType::String | ValueType::Bool)
                })
            {
                return Err(error(
                    n.byte,
                    format!(
                        "Expected all string or boolean inputs for leaf component {}",
                        n.tag
                    ),
                ));
            }
            let mut pass = Pass {
                path,
                src: &src,
                imports: BTreeMap::new(),
                links: vec![],
                styles: vec![],
            };
            child.root.root = false;
            // Scope local selectors to the call site before combining template IR.
            let prefix = format!("live{}_", self.links.len());
            for rule in &mut child.styles {
                rule.class.insert_str(0, &prefix)
            }
            fn scope(node: &mut UiNode, prefix: &str) {
                for a in &mut node.attributes {
                    if a.role == Role::Literal && a.name == "class" {
                        a.value = a
                            .value
                            .split_whitespace()
                            .map(|s| format!("{prefix}{s}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                    }
                }
                for c in &mut node.children {
                    scope(c, prefix)
                }
            }
            scope(&mut child.root, &prefix);
            pass.visit(&mut child.root, item, &args, link)?;
            self.links.extend(pass.links);
            self.styles.extend(child.styles);
            *n = child.root;
            return Ok(());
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
    pub ui: StaticUi,
    links: Vec<Link>,
}

pub fn compile_program(path: &Path) -> Result<Program, Diagnostic> {
    compile_module(path, None)
}

fn compile_module(path: &Path, explicit: Option<&[&str]>) -> Result<Program, Diagnostic> {
    let (src, mut c) = read(path, true)?;
    let detected: Vec<String> = c
        .root
        .descendants()
        .into_iter()
        .filter(|n| n.tag != "PopupWindow")
        .flat_map(|n| &n.attributes)
        .filter(|a| a.role == Role::Reference)
        .map(|a| a.value.clone())
        .collect();
    let names: Vec<_> = detected.iter().map(String::as_str).collect();
    let switches = explicit.unwrap_or(&names);
    let mut pass = Pass {
        path,
        src: &src,
        imports: BTreeMap::new(),
        styles: vec![],
        links: vec![],
    };
    for site in &c.setup.component_imports {
        let bad = || {
            Diagnostic::new(
                path,
                &src,
                site.byte,
                "Expected a unique relative component import".into(),
            )
        };
        let alias = site.alias.clone().ok_or_else(bad)?;
        if profile().primitives.contains_key(&alias) {
            return Err(bad());
        }
        if !(site.source.starts_with("./") || site.source.starts_with("../"))
            || !(site.source.ends_with(".ruvue") || site.source.ends_with(".vue"))
            || pass
                .imports
                .insert(
                    alias,
                    path.parent().unwrap_or(Path::new(".")).join(&site.source),
                )
                .is_some()
        {
            return Err(bad());
        }
    }
    let mut timers = Vec::new();
    let mut children = vec![];
    let mut overlays = vec![];
    for child in std::mem::take(&mut c.root.children) {
        match child.tag.as_str() {
            "Timer" => {
                let bad = || {
                    Diagnostic::new(
                        path,
                        &src,
                        child.byte,
                        "Timer expects :running, a positive interval and @triggered".into(),
                    )
                };
                let value = |key: &str| {
                    child
                        .attributes
                        .iter()
                        .find(|a| a.spelling == key)
                        .map(|a| a.value.as_str())
                        .ok_or_else(bad)
                };
                let enabled = value(":running")?;
                let event = value("@triggered")?;
                let duration = value("interval")?;
                let interval = duration
                    .strip_suffix("ms")
                    .and_then(|s| s.parse::<u64>().ok())
                    .or_else(|| {
                        duration
                            .strip_suffix('s')?
                            .parse::<u64>()
                            .ok()?
                            .checked_mul(1000)
                    })
                    .filter(|n| *n > 0 && *n <= u32::MAX as u64)
                    .ok_or_else(bad)?;
                if child.attributes.len() != 3
                    || !child.children.is_empty()
                    || !c.setup.functions.contains_key(event)
                    || c.setup
                        .interface
                        .properties
                        .get(enabled)
                        .is_none_or(|p| p.ty != ValueType::Bool)
                {
                    return Err(bad());
                }
                timers.push((enabled.to_owned(), interval, event.to_owned()));
            }
            "PopupWindow" => overlays.push(child),
            _ => children.push(child),
        }
    }
    children.extend(overlays);
    c.root.children = children;
    pass.visit(&mut c.root, None, &BTreeMap::new(), Link::default())?;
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
                && !c.setup.interface.properties.get(field).is_some_and(|p| {
                    matches!(p.ty, ValueType::Int | ValueType::Float | ValueType::String)
                })
            {
                return Err(Diagnostic::new(
                    path,
                    &src,
                    link.byte,
                    format!("Expected numeric or string field for {key}: {field}"),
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
        if let Some(event) = &link.click
            && let Some((id, op)) = event.split_once('.')
            && (!popups.contains(id) || !matches!(op, "show()" | "close()"))
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("Unknown popup {id}"),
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
                format!("LineEdit requires a writable string: {field}"),
            ));
        }
    }
    c.styles.extend(pass.styles);
    let ui = lower(path, &src, &c, switches)?;
    let mut out = generate(&ui, &pass.links);
    let mut sources = vec![path.to_owned()];
    sources.extend(pass.imports.values().cloned());
    sources.extend(c.setup.files.iter().cloned());
    let mut source = None;
    let count = pass.links.len();
    if !c.setup.code.trim().is_empty() {
        writeln!(out, "const TIMERS:&[(&str,u64,&str)]=&{timers:?};").unwrap();
        for (_, _, event) in timers {
            pass.links.push(Link {
                click: Some(event),
                ..Default::default()
            })
        }
        let (script, js) = script_module(&c, &pass.links, switches)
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
    out.push_str("fn templates()->Vec<Template>{vec![\n");
    for (node, link) in ui.nodes.iter().zip(links) {
        let switch = ui
            .controls
            .iter()
            .find_map(|(&index, &id)| (node.id == id).then(|| (index, &ui.switches[index])));
        writeln!(out,"Template{{parent:{:?},list:{:?},key:{:?},condition:{:?},text:{:?},event:{:?},switch:{switch:?},",node.parent,link.list,link.key,link.condition,link.text,link.click).unwrap();
        writeln!(
            out,
            "editor:{:?},label:{:?},popup:{:?},",
            link.editor, link.label, link.popup
        )
        .unwrap();
        writeln!(
            out,
            "inline:&{:?},disabled:{:?},",
            link.inline, link.disabled
        )
        .unwrap();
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
        out.push_str("_=>unreachable!()},style:|variant|match variant{");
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
) -> Result<(String, String), String> {
    let props = &c.setup.interface.properties;
    let lists: BTreeSet<_> = links.iter().filter_map(|l| l.list.as_deref()).collect();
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
        for field in [&l.list, &l.condition, &l.text].into_iter().flatten() {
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
    let source = format!(
        "{}\n((__rv)=>{{\n{}\n{}\n}})(__scope({{{}}},{arrays:?},[]));",
        ruvue_compiler::SETUP_RUNTIME,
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
