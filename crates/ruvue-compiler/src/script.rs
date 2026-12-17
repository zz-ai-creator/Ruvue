//! Parse setup exactly once. Only declarations cross into the UI type checker.
use super::*;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, SourceType, Span};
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

#[derive(Default)]
struct Types(Vec<Span>);
impl<'a> Visit<'a> for Types {
    fn visit_ts_type_annotation(&mut self, t: &TSTypeAnnotation<'a>) {
        self.0.push(t.span)
    }
    fn visit_ts_type_parameter_instantiation(&mut self, t: &TSTypeParameterInstantiation<'a>) {
        self.0.push(t.span)
    }
}
fn blank(buf: &mut [u8], span: Span) {
    for v in &mut buf[span.start as usize..span.end as usize] {
        if !matches!(*v, b'\n' | b'\r') {
            *v = b' '
        }
    }
}
fn params(p: &FormalParameters<'_>, src: &str) -> Vec<String> {
    p.items
        .iter()
        .map(|x| {
            x.type_annotation.as_ref().map_or("_".into(), |t| {
                let ty = t.type_annotation.span().source_text(src);
                crate::reactive::primitive(ty).unwrap_or(ty).into()
            })
        })
        .collect()
}

impl Script {
    pub fn parse(body: &str, base: usize, dir: &Path) -> Result<(Self, String)> {
        let storage = Allocator::default();
        let parsed = oxc_parser::Parser::new(&storage, body, SourceType::ts()).parse();
        if let Some(e) = parsed.diagnostics.first() {
            let off = e.labels.first().map_or(0, |l| l.offset());
            return Err(Error::new(
                base + off as usize,
                format!("Invalid setup syntax: {e}"),
            ));
        }
        let mut script = Self::default();
        let mut js = body.as_bytes().to_vec();
        let mut types = Types::default();
        types.visit_program(&parsed.program);
        for span in types.0 {
            blank(&mut js, span)
        }
        let mut contract = body.as_bytes().to_vec();
        blank(&mut contract, Span::new(0, body.len() as u32));
        let mut replacements = vec![];
        for stmt in &parsed.program.body {
            let span = stmt.span();
            let pos = span.start as usize;
            let at = base + pos;
            let text = span.source_text(body);
            let keep = |contract: &mut [u8]| {
                contract[pos..span.end as usize].copy_from_slice(text.as_bytes())
            };
            match stmt {
                Statement::ImportDeclaration(import) => {
                    blank(&mut js, span);
                    if import.specifiers.is_none() {
                        let file = import
                            .source
                            .value
                            .as_str()
                            .ok_or_else(|| Error::new(at, "Invalid JS import"))?;
                        if !file.starts_with("./") || !file.ends_with(".js") || script.external {
                            return Err(Error::new(
                                at,
                                "Expected one relative side-effect .js import",
                            ));
                        }
                        let path = dir.join(file);
                        script.external = true;
                        script.files.push(path.clone());
                        script.code = std::fs::read_to_string(&path)
                            .map_err(|e| Error::new(at, format!("{}: {e}", path.display())))?;
                    } else {
                        keep(&mut contract)
                    }
                }
                Statement::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        script
                            .functions
                            .insert(id.name.to_string(), params(&f.params, body));
                    }
                }
                Statement::ExpressionStatement(_) if text.starts_with("defineProps") => {
                    keep(&mut contract);
                    blank(&mut js, span);
                }
                Statement::VariableDeclaration(decl) => {
                    for d in &decl.declarations {
                        let BindingPattern::BindingIdentifier(id) = &d.id else {
                            continue;
                        };
                        let key = id.name.as_str();
                        let Some(expr) = &d.init else { continue };
                        match expr {
                            Expression::ArrowFunctionExpression(f) => {
                                script.functions.insert(key.into(), params(&f.params, body));
                                continue;
                            }
                            Expression::FunctionExpression(f) => {
                                script.functions.insert(key.into(), params(&f.params, body));
                                continue;
                            }
                            _ => {}
                        }
                        let Expression::CallExpression(call) = expr else {
                            continue;
                        };
                        let Expression::Identifier(name) = &call.callee else {
                            continue;
                        };
                        let mode = name.name.as_str();
                        if !matches!(
                            mode,
                            "defineProps"
                                | "event"
                                | "input"
                                | "output"
                                | "model"
                                | "ref"
                                | "computed"
                        ) {
                            continue;
                        }
                        if decl.declarations.len() != 1 || !text.starts_with("const ") {
                            return Err(Error::new(
                                at,
                                "Declare each UI binding with a separate const",
                            ));
                        }
                        if mode == "defineProps" || mode == "event" {
                            script.props_object |= mode == "defineProps";
                            keep(&mut contract);
                            blank(&mut js, span);
                            continue;
                        }
                        if call.arguments.len() != 1 {
                            return Err(Error::new(at, "Expected one initializer"));
                        }
                        if mode == "computed" {
                            script.derived.insert(key.into());
                        }
                        if let Some(t) = &call.type_arguments
                            && !(mode != "computed"
                                && matches!(
                                    call.arguments[0],
                                    Argument::NumericLiteral(_)
                                        | Argument::BooleanLiteral(_)
                                        | Argument::StringLiteral(_)
                                        | Argument::UnaryExpression(_)
                                ))
                        {
                            let ty = t.span.source_text(body).trim_matches(['<', '>']).trim();
                            let zero = match crate::reactive::primitive(ty) {
                                Some("bool") => "false",
                                Some("string") => "''",
                                Some(_) => "0",
                                _ => return Err(Error::new(at, "Use a scalar UI type")),
                            };
                            let kind = if mode == "computed" { "ref" } else { mode };
                            let stub = format!("const {key}={kind}<{ty}>({zero})");
                            // Normalize typed declarations independently of multiline JS initializers.
                            if stub.len() > text.len() {
                                return Err(Error::new(at, "Use a complete typed initializer"));
                            }
                            contract[pos..pos + stub.len()].copy_from_slice(stub.as_bytes());
                            if text.ends_with(';') {
                                contract[span.end as usize - 1] = b';';
                            }
                        } else {
                            keep(&mut contract)
                        }
                        let arg = call.arguments[0].span();
                        replacements.push((
                            call.span,
                            format!(
                                "__rv.{}(\"{key}\",{})",
                                if mode == "computed" {
                                    "computed"
                                } else if mode == "input" {
                                    "input"
                                } else {
                                    "ref"
                                },
                                std::str::from_utf8(&js[arg.start as usize..arg.end as usize])
                                    .unwrap()
                            ),
                        ));
                    }
                }
                _ => {}
            }
        }
        let mut code = String::from_utf8(js).unwrap();
        for (span, replacement) in replacements.into_iter().rev() {
            code.replace_range(span.start as usize..span.end as usize, &replacement);
        }
        if script.external {
            code.push_str("\n;\n");
            code.push_str(&std::mem::take(&mut script.code));
        }
        if !code.trim().is_empty() {
            script.code.push('\n');
            script.code.push_str(&code);
        }
        Ok((script, String::from_utf8(contract).unwrap()))
    }

    pub fn active(&self) -> bool {
        !self.code.is_empty() || !self.children.is_empty()
    }
    pub fn connect(&mut self, key: &str, sig: &[String], at: usize) -> Result<bool> {
        let Some(args) = self.functions.get(key) else {
            return Ok(false);
        };
        if !args.is_empty()
            && (args.len() != sig.len() || args.iter().zip(sig).any(|(a, b)| a != "_" && a != b))
        {
            return Err(Error::new(
                at,
                format!("Event argument type mismatch for {key}"),
            ));
        }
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

pub(crate) fn link(
    m: &mut Module,
    child: &Module,
    el: &mut Element,
    node: Node,
    xml: &str,
) -> Result<()> {
    let prefix = format!("instance{}x", m.script.children.len());
    let id = node.attribute("ref").unwrap_or(&prefix);
    if node.attribute("ref").is_none() {
        el.kind = format!("rv-child-{id} := {}", el.kind);
    }
    let mut aliases = Props::new();
    let mut listeners = Props::new();
    let mut supplied = BTreeSet::new();
    for attr in node.attributes() {
        if let Some(ev) = xml[attr.range_qname()].strip_prefix('@') {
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
        include_str!("setup.js")
    ))
}
impl Script {
    fn has_derived(&self) -> bool {
        !self.derived.is_empty() || self.children.iter().any(|c| c.child.script.has_derived())
    }
}
