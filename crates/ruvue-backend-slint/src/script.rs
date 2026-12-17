//! Parse setup exactly once. Only declarations cross into the UI type checker.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub(crate) struct Script {
    code: String,
    pub init: Option<String>,
    pub functions: BTreeMap<String, Vec<String>>,
    pub files: Vec<std::path::PathBuf>,
    derived: BTreeSet<String>,
    props_object: bool,
    pub external: bool,
    pub children: Vec<Instance>,
    pub ports: BTreeMap<String, Vec<String>>,
    pub fields: Props,
}
#[derive(Clone)]
pub(crate) struct Instance {
    child: Module,
    prefix: String,
    aliases: Props,
    listeners: Props,
    supplied: BTreeSet<String>,
}

impl From<ruvue_compiler::Setup> for Script {
    fn from(s: ruvue_compiler::Setup) -> Self {
        Self {
            code: s.code,
            functions: s.functions,
            files: s.files,
            derived: s.derived,
            props_object: s.props_object,
            external: s.external,
            ..Default::default()
        }
    }
}
impl Script {
    pub fn active(&self) -> bool {
        !self.code.is_empty() || !self.children.is_empty()
    }
    pub fn connect(&mut self, key: &str, sig: &[String], at: usize) -> Result<bool> {
        let Some(args) = self.functions.get(key) else {
            return Ok(false);
        };
        ruvue_compiler::check_handler(key, args, sig, at)?;
        if !modules::ident(key) {
            return Err(Error::new(at, "Use an alphanumeric handler name"));
        }
        let types = if args.is_empty() {
            vec![]
        } else {
            sig.to_vec()
        };
        if let Some(old) = self.ports.insert(key.into(), types.clone())
            && old != types
        {
            return Err(Error::new(at, "Conflicting callback types"));
        }
        Ok(true)
    }
}

pub(crate) fn prepare(m: &mut Module) {
    for k in &m.script.derived {
        m.state.modes.insert(k.clone(), "computed".into());
    }
    for (key, ty) in &m.state.types {
        let mode = &m.state.modes[key];
        let visibility = match mode.as_str() {
            "input" => "in",
            "output" => "out",
            "model" => "in-out",
            _ => "private",
        };
        let name = format!("{visibility} property <{ty}> rv-{key}");
        {
            let value = m.state.declarations.remove(&name).unwrap_or_default();
            let initial = if mode == "computed" {
                match ty.as_str() {
                    "string" => "\"\"".into(),
                    "bool" => "false".into(),
                    t if t.starts_with('[') => "[]".into(),
                    _ => "0".into(),
                }
            } else {
                value
            };
            m.state
                .declarations
                .insert(format!("in-out property <{ty}> rv-{key}"), initial);
        }
        m.script.fields.insert(key.clone(), ty.clone());
    }
    if m.script.external && m.name.is_empty() {
        m.script.ports.extend(m.state.events.clone());
    }
}

pub(crate) fn handler(key: &str, types: &[String], callback: &str) -> (String, String) {
    let args = (0..types.len())
        .map(|i| {
            if i == 0 {
                "rv-arg".into()
            } else {
                format!("rv-arg{i}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let head = if args.is_empty() {
        callback.into()
    } else {
        format!("{callback}({args})")
    };
    (head, format!("=> root.rv-event-{key}({args});"))
}

pub(crate) fn link(m: &mut Module, child: &Module, el: &mut Element, node: Node) -> Result<()> {
    let prefix = format!("instance{}x", m.script.children.len());
    let id = node.attribute("ref").unwrap_or(&prefix);
    if node.attribute("ref").is_none() {
        el.kind = format!("rv-child-{id} := {}", el.kind);
    }
    let mut aliases = Props::new();
    let mut listeners = Props::new();
    let mut supplied = BTreeSet::new();
    for attr in node.attributes() {
        if attr.role == Role::Event {
            let ev = attr.name();
            listeners.insert(ev.into(), attr.value().trim().into());
        }
    }
    let mut fields = child.script.fields.clone();
    fields.extend(child.inputs.clone());
    for (name, ty) in fields {
        let key = format!("{prefix}{name}");
        let field = format!("rv-{name}");
        let target = el.props.get(&field);
        if target.is_some() {
            supplied.insert(name.clone());
        }
        if let Some(alias) = target.and_then(|v| v.strip_prefix("<=> root.rv-")) {
            aliases.insert(name, alias.into());
            continue;
        }
        if m.ty(&key).is_some() || m.script.fields.contains_key(&key) {
            return Err(Error::new(el.at, "Reserved instance field"));
        }
        let binding = if target.is_some() || !child.script.fields.contains_key(&name) {
            ""
        } else {
            "<=> "
        };
        m.state.declarations.insert(
            format!("in-out property <{ty}> rv-{key}"),
            format!("{binding}rv-child-{id}.{field}"),
        );
        m.script.fields.insert(key.clone(), ty);
        aliases.insert(name, key);
    }
    for (key, types) in &child.script.ports {
        let port = format!("{prefix}{key}");
        let (head, body) = handler(&port, types, &format!("rv-event-{key}"));
        el.props.insert(head, body);
        m.script.ports.insert(port, types.clone());
    }
    m.script.files.extend(child.script.files.clone());
    m.script.children.push(Instance {
        child: child.clone(),
        prefix,
        aliases,
        listeners,
        supplied,
    });
    Ok(())
}

fn instance(
    m: &Module,
    ids: &BTreeMap<String, usize>,
    prefix: &str,
    events: &Props,
    supplied: &BTreeSet<String>,
) -> String {
    let s = &m.script;
    let mut js = String::new();
    let mut links = vec![];
    if !s.external {
        for k in m.state.events.keys() {
            if let Some(handler) = events.get(k) {
                links.push(format!("{k}:{handler}"))
            }
            let types = serde_json::to_string(&m.state.events[k]).unwrap();
            writeln!(js, "const {k}=__rv.event({types},__emit.{k});").unwrap();
        }
    }
    let mut inputs = vec![];
    for key in m.inputs.keys().filter(|k| !m.state.modes.contains_key(*k)) {
        writeln!(js, "const {key}=__rv.input('{key}');").unwrap();
        inputs.push(key.as_str());
    }
    if s.props_object {
        writeln!(js, "const props=Object.freeze({{{}}});", inputs.join(",")).unwrap();
    }
    writeln!(js, "{}\n;", s.code).unwrap();
    if s.external {
        for key in m.state.events.keys() {
            writeln!(
                js,
                "if(typeof {key} !== 'function') throw Error('Missing handler {key}');"
            )
            .unwrap();
        }
    }
    for key in s
        .ports
        .keys()
        .filter(|k| s.functions.contains_key(*k) || s.external && m.state.events.contains_key(*k))
    {
        writeln!(
            js,
            "globalThis.__rvEvent_{prefix}{key}=(...a)=>{{{key}(...a)}};"
        )
        .unwrap();
    }
    for c in &s.children {
        let slots = c.aliases.iter().map(|(k, v)| (k.clone(), ids[v])).collect();
        js.push_str(&instance(
            &c.child,
            &slots,
            &format!("{prefix}{}", c.prefix),
            &c.listeners,
            &c.supplied,
        ));
    }
    if let Some(init) = &s.init {
        writeln!(js, "{init}();").unwrap();
    }
    let slots = serde_json::to_string(ids).unwrap();
    let arrays = s
        .fields
        .iter()
        .filter(|(_, ty)| ty.starts_with('['))
        .map(|(k, _)| k)
        .collect::<Vec<_>>();
    let arrays = serde_json::to_string(&arrays).unwrap();
    let supplied = serde_json::to_string(supplied).unwrap();
    format!(
        "((__rv,__emit)=>{{\n{js}\n}})(__scope({slots},{arrays},{supplied}),{{{}}});\n",
        links.join(",")
    )
}

pub(crate) fn bundle(m: &Module, root: &mut Element, g: &mut Generated) -> Result<String> {
    let ids = g
        .models
        .keys()
        .enumerate()
        .map(|(i, k)| (k.clone(), i))
        .collect();
    let js = instance(m, &ids, "", &Props::new(), &BTreeSet::new());
    if m.script.has_derived() {
        let key = "refreshBindings";
        if g.events.contains_key(key) {
            return Err(Error::new(0, "Reserved refresh handler name"));
        }
        root.props
            .insert(format!("callback rv-event-{key}()"), String::new());
        g.events.insert(key.into(), vec![]);
        for name in g.models.keys() {
            let v = root
                .props
                .entry(format!("changed rv-{name}"))
                .or_insert("=> ".into());
            write!(v, " root.rv-event-{key}();").unwrap();
        }
    }
    Ok(format!(
        "(()=>{{'use strict';\n{}\n{js}}})();",
        ruvue_compiler::SETUP_RUNTIME
    ))
}
impl Script {
    fn has_derived(&self) -> bool {
        !self.derived.is_empty() || self.children.iter().any(|c| c.child.script.has_derived())
    }
}
