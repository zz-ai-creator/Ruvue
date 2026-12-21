//! Rust scripts are ordinary modules. The catalog depends only on declarations.
use super::*;
pub use ruvue_view::Type;
use ruvue_view::{Each, Event, Expr, ListSource, Plan, Scalar, Site, Slot};
mod adapter;
mod composition;
mod projection;
pub use adapter::{adapt_parent, adapt_watch_root};
pub use composition::{load_children, load_library};
pub fn has_views_module(source: &str) -> bool {
    syn::parse_file(source).is_ok_and(|file| {
        file.items
            .iter()
            .any(|item| matches!(item,Item::Mod(m) if m.ident=="views"))
    })
}
pub fn valid_marker(name: &str) -> bool {
    syn::parse_str::<syn::Ident>(name).is_ok() && !name.starts_with("r#")
}
pub(crate) use composition::value_type;
use syn::Type as SynType;
/// Trailing native snapshot fields. The authored parameter slot carries
/// the same path as EventPath, including target and current target IDs.
pub const SNAPSHOT_FIELDS: &[(&str, &str, Type)] = &[
    ("$event.type", "event_type", Type::String),
    ("$event.eventPhase", "event_phase", Type::F64),
    ("$event.timeStamp", "event_time", Type::F64),
    ("$event.bubbles", "event_bubbles", Type::Bool),
    ("$event.cancelable", "event_cancelable", Type::Bool),
    ("$event.defaultPrevented", "event_prevented", Type::Bool),
    ("$event.isTrusted", "event_trusted", Type::Bool),
    ("$event.composed", "event_composed", Type::Bool),
];
#[derive(Clone, Debug)]
pub struct Action {
    pub form_data: Option<usize>,
    pub drag_data: Option<usize>,
    pub event_path: Option<usize>,
    pub event_snapshot: Option<usize>,
    pub tasks: bool,
    pub args: Vec<Type>,
    pub code: String,
    pub emits: Option<Emission>,
}
#[derive(Clone, Copy, Debug)]
pub enum Emission {
    One,
    Many,
}
impl Emission {
    fn parse(ty: &SynType) -> Option<Self> {
        let SynType::Path(path) = ty else { return None };
        if path.path.is_ident("Emit") {
            return Some(Self::One);
        }
        let vec = path.path.segments.last().filter(|s| s.ident == "Vec")?;
        let syn::PathArguments::AngleBracketed(args) = &vec.arguments else {
            return None;
        };
        let syn::GenericArgument::Type(SynType::Path(item)) = args.args.first()? else {
            return None;
        };
        (args.args.len() == 1 && item.path.is_ident("Emit")).then_some(Self::Many)
    }
}
#[derive(Clone, Debug)]
pub struct Column {
    pub projected: Option<String>,
    pub children: Vec<Column>,
    pub name: String,
    pub ty: Type,
}
#[derive(Clone, Debug)]
pub(crate) struct Loop {
    pub offset: usize,
    pub alias: String,
    pub index: Option<String>,
    pub fields: Vec<Column>,
    pub slot: usize,
    pub site: usize,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Scope {
    pub hosts: Vec<usize>,
    pub site: usize,
    pub rows: Vec<Loop>,
    pub guard: Option<usize>,
    pub payload: Option<Type>,
    pub checkbox_event: bool,
    pub common_event: bool,
    pub native_fields: Option<&'static [(&'static str, Type)]>,
}

use std::path::PathBuf;
use syn::{FnArg, Item, ReturnType, Signature};

#[derive(Clone, Debug, Default)]
pub struct Module {
    pub adapter: Option<String>,
    pub script_native: crate::native::Imports,
    pub script_props: Option<String>,
    pub script_defaults: BTreeMap<String, String>,
    /// Static provide(key, ref) declarations. None shadows a non-scalar provider.
    pub script_providers: BTreeMap<String, Option<String>>,
    pub script_ports: BTreeMap<String, String>,
    pub script_exposed: BTreeMap<String, String>,
    pub script_refs: BTreeSet<String>,
    pub script_timers: BTreeSet<String>,
    pub script_untyped_events: BTreeSet<String>,
    pub script_args: BTreeMap<String, Vec<String>>,
    pub exposed: BTreeMap<String, Type>,
    pub expose: Option<String>,
    pub refs: BTreeMap<String, (String, BTreeMap<String, Type>)>,
    pub source: String,
    pub external: Option<PathBuf>,
    pub offset: usize,
    pub init: bool,
    pub reads: BTreeMap<String, (Type, String)>,
    pub getters: BTreeSet<String>,
    pub actions: BTreeMap<String, Action>,
    pub hooks: BTreeMap<String, Action>,
    pub writes: BTreeSet<String>,
    pub lists: BTreeMap<String, Vec<Column>>,
    pub projections: BTreeMap<String, Vec<Column>>,
    pub unresolved_rows: BTreeMap<String, String>,
    pub props: BTreeMap<String, Type>,
    pub inject: BTreeMap<String, Type>,
    pub optional: BTreeSet<String>,
    pub models: BTreeSet<String>,
    pub emits: BTreeMap<String, (String, Vec<Type>)>,
    pub init_props: bool,
    pub has_state: bool,
    pub imports: BTreeMap<String, String>,
    pub modules: Vec<Module>,
    pub module_ids: BTreeMap<String, usize>,
    /// Rust path to the declaring library, empty for modules compiled here.
    pub library: String,
    pub factory: String,
    pub view_identity: String,
    pub template: Option<UiNode>,
    pub path: PathBuf,
    pub plan: Plan,
    pub(crate) scope: Scope,
    pub(crate) supplied: BTreeMap<usize, BTreeSet<String>>,
}
fn scalar(t: &syn::Type) -> Option<Type> {
    match t {
        syn::Type::Reference(r) => scalar(&r.elem).filter(|t| *t == Type::String),
        syn::Type::Path(p) => match p.path.segments.last()?.ident.to_string().as_str() {
            "bool" => Some(Type::Bool),
            "i32" => Some(Type::Int),
            "f32" => Some(Type::F32),
            "f64" => Some(Type::F64),
            "String" | "str" => Some(Type::String),
            _ => None,
        },
        _ => None,
    }
}
fn state(t: &syn::Type) -> bool {
    matches!(t, syn::Type::Path(p) if p.path.is_ident("State"))
}
fn conditional(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
}
/// Resolve a script with the compiler's path rules, including incomplete editor buffers.
pub fn script_source(
    attributes: &str,
    body: &str,
    at: usize,
    dir: &Path,
    resolver: &Resolver,
) -> Result<(Option<PathBuf>, String)> {
    let err = |msg: &str| Error::new(at, msg);
    let header = format!("<script {attributes}/>");
    let doc = roxmltree::Document::parse(&header)
        .map_err(|_| err("Expected <script lang=\"rust\"> with optional src"))?;
    let tag = doc.root_element();
    if tag.attribute("lang") != Some("rust")
        || tag
            .attributes()
            .any(|a| !matches!(a.name(), "src" | "lang"))
    {
        return Err(err("Expected <script lang=\"rust\"> with optional src"));
    }
    let external = tag
        .attribute("src")
        .map(|name| resolver.resolve(dir, ResourceKind::Native, name))
        .transpose()
        .map_err(|e| err(&e))?;
    let source = if let Some(path) = &external {
        if !body.trim().is_empty() {
            return Err(err("Rust src and inline code are mutually exclusive"));
        }
        std::fs::read_to_string(path).map_err(|e| err(&e.to_string()))?
    } else {
        body.to_owned()
    };
    Ok((external, source))
}

#[test]
fn revision_keeps_line_breaks_and_literal_spaces() {
    assert_eq!(
        script_revision("f(1)"),
        script_revision("f(  /* type */ 1 )")
    );
    assert_ne!(script_revision("f('a b')"), script_revision("f('a  b')"));
    assert_ne!(
        script_revision("function f(){return 1}"),
        script_revision("function f(){return\n1}")
    );
}

/// Identify executable tokens after TS lowering. Keep line breaks relevant to
/// automatic semicolon insertion and exact literal contents, including templates.
pub fn script_revision(source: &str) -> String {
    use sha2::{Digest, Sha256};
    let arena = oxc_allocator::Allocator::default();
    let output = oxc_parser::Parser::new(&arena, source, oxc_span::SourceType::mjs())
        .with_config(oxc_parser::config::TokensParserConfig)
        .parse();
    let mut hash = Sha256::new();
    if output.diagnostics.is_empty() {
        for token in output.tokens {
            let bytes = &source.as_bytes()[token.start() as usize..token.end() as usize];
            hash.update([token.is_on_new_line() as u8]);
            hash.update((bytes.len() as u64).to_le_bytes());
            hash.update(bytes);
        }
    } else {
        hash.update(source);
    }
    format!("{:x}", hash.finalize())
}
impl Module {
    fn root_site(&mut self) {
        self.plan.sites.push(Site {
            module: 0,
            parent: 0,
            identity: "root".into(),
            keyed: true,
            props: vec![],
            context: vec![],
            script_context: vec![],
            script_payloads: Default::default(),
            script_parent: None,
            reference: None,
            listeners: Default::default(),
            models: Default::default(),
            model_events: Default::default(),
            local_models: Default::default(),
            depth: 0,
        });
    }
    pub fn parse(
        attributes: &str,
        body: &str,
        at: usize,
        dir: &Path,
        resolver: &Resolver,
    ) -> Result<Self> {
        let err = |msg: &str| Error::new(at, msg);
        let (external, source) = script_source(attributes, body, at, dir, resolver)?;
        let file = syn::parse_file(&source).map_err(|e| {
            let pos = e.span().start();
            let start = source
                .split_inclusive('\n')
                .take(pos.line.saturating_sub(1))
                .map(str::len)
                .sum::<usize>();
            let byte = start
                + source[start..]
                    .chars()
                    .take(pos.column)
                    .map(char::len_utf8)
                    .sum::<usize>();
            if let Some(path) = &external {
                Error {
                    file: Some(path.clone()),
                    offset: byte,
                    message: e.to_string(),
                }
            } else {
                Error::new(at + byte, e.to_string())
            }
        })?;
        let mut m = Self {
            source,
            external,
            offset: at,
            init: false,
            reads: BTreeMap::new(),
            actions: BTreeMap::new(),
            ..Self::default()
        };
        m.root_site();
        m.projections = projection::schemas(&file, at)?;
        let records: BTreeMap<_, _> = file
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Struct(s) if !conditional(&s.attrs) => Some((s.ident.to_string(), s)),
                _ => None,
            })
            .collect();
        for tag in ["Exposed", "Refs"] {
            if let Some(s) = records.get(tag) {
                if s.fields.is_empty() {
                    return Err(err("Expected nonempty Rust reference record"));
                }
                for f in &s.fields {
                    let name = f
                        .ident
                        .as_ref()
                        .ok_or_else(|| err("Expected named reference fields"))?
                        .to_string();
                    if tag == "Exposed" {
                        m.exposed.insert(
                            name,
                            owned(&f.ty).ok_or_else(|| err("Expected scalar Exposed fields"))?,
                        );
                    } else {
                        let ty = option_inner(&f.ty)
                            .and_then(|t| {
                                if let SynType::Path(p) = t {
                                    p.path.get_ident()
                                } else {
                                    None
                                }
                            })
                            .ok_or_else(|| err("Use Option<Snapshot> for component refs"))?
                            .to_string();
                        let record = records.get(&ty).ok_or_else(|| {
                            err("Declare a local snapshot record for component refs")
                        })?;
                        let mut fields = BTreeMap::new();
                        for item in &record.fields {
                            let Some((id, kind)) = item.ident.as_ref().zip(owned(&item.ty)) else {
                                return Err(err("Expected named scalar snapshot fields"));
                            };
                            fields.insert(id.to_string(), kind);
                        }
                        if fields.is_empty() {
                            return Err(err("Empty snapshot record"));
                        }
                        m.refs.insert(name, (ty, fields));
                    }
                }
            }
        }
        let mut found = false;
        for item in &file.items {
            match item {
                Item::Use(u) if !conditional(&u.attrs) => m.import(&u.tree)?,
                Item::Struct(s) if s.ident == "State" && !conditional(&s.attrs) => {
                    found = true;
                    m.collect(s, "", "self.0", &records, 0)?;
                }
                Item::Struct(s) if s.ident == "Inject" && !conditional(&s.attrs) => {
                    for f in &s.fields {
                        let Some((id, ty)) = f.ident.as_ref().zip(owned(&f.ty)) else {
                            return Err(err("Expected named scalar Inject fields"));
                        };
                        m.inject.insert(id.to_string(), ty);
                        m.read(id.to_string(), ty, format!("self.1.inject.{id}"))?;
                    }
                }
                Item::Struct(s)
                    if (s.ident == "Props" || s.ident == "Models") && !conditional(&s.attrs) =>
                {
                    let model = s.ident == "Models";
                    for f in &s.fields {
                        let optional = optional_input(&f.ty);
                        let Some((id, ty)) =
                            f.ident.as_ref().zip(optional.or_else(|| owned(&f.ty)))
                        else {
                            return Err(err("Expected named scalar props and models"));
                        };
                        let key = id.to_string();
                        if optional.is_some() {
                            m.optional.insert(key.clone());
                        }
                        m.props.insert(key.clone(), ty);
                        if model {
                            m.models.insert(key.clone());
                            m.writes.insert(key.clone());
                        }
                        let owner = if model { "models" } else { "props" };
                        m.read(key, ty, format!("self.1.{owner}.{id}"))?;
                    }
                }
                Item::Enum(e) if e.ident == "Emit" => {
                    for variant in &e.variants {
                        if matches!(variant.fields, syn::Fields::Named(_)) {
                            return Err(err("Use unit or tuple Emit variants"));
                        }
                        let args = variant
                            .fields
                            .iter()
                            .map(|f| owned(&f.ty))
                            .collect::<Option<Vec<_>>>()
                            .ok_or_else(|| err("Expected scalar event parameters"))?;
                        let name = variant.ident.to_string();
                        let public = kebab(&name);
                        if m.emits.insert(public, (name, args)).is_some() {
                            return Err(err("Duplicate Emit name"));
                        }
                    }
                }
                Item::Type(t) if t.ident == "State" && !conditional(&t.attrs) => {
                    found = true;
                    if let Some(ty) = owned(&t.ty) {
                        m.writes.insert("state".into());
                        m.read("state".into(), ty, "self.0".into())?
                    }
                }
                Item::Enum(e) if e.ident == "State" => found = true,
                Item::Fn(f) if !conditional(&f.attrs) => m.function(&f.sig, false)?,
                Item::Impl(i)
                    if state(&i.self_ty) && i.trait_.is_none() && !conditional(&i.attrs) =>
                {
                    for member in &i.items {
                        if let syn::ImplItem::Fn(f) = member
                            && !conditional(&f.attrs)
                        {
                            m.function(&f.sig, true)?
                        }
                    }
                }
                _ => {}
            }
        }
        if !m.exposed.is_empty() && m.expose.is_none() {
            return Err(err("Expected fn expose returning Exposed"));
        }
        m.has_state = found;
        if !found && m.props.is_empty() && m.inject.is_empty() {
            return Err(err(
                "Declare type State, struct State or enum State in the Rust module",
            ));
        }
        Ok(m)
    }
    fn read(&mut self, name: String, ty: Type, code: String) -> Result<()> {
        if self.reads.insert(name.clone(), (ty, code)).is_some() {
            return Err(Error::new(
                self.offset,
                format!("Ambiguous Rust binding {name}"),
            ));
        }
        Ok(())
    }
    fn collect(
        &mut self,
        s: &syn::ItemStruct,
        prefix: &str,
        base: &str,
        records: &BTreeMap<String, &syn::ItemStruct>,
        depth: usize,
    ) -> Result<()> {
        if depth > 12 {
            return Err(Error::new(self.offset, "Excessive record nesting"));
        }
        for field in &s.fields {
            if conditional(&field.attrs) {
                continue;
            }
            let Some(name) = &field.ident else { continue };
            let path = format!("{prefix}{name}");
            let code = format!("{base}.{name}");
            if let SynType::Path(t) = &field.ty
                && let Some(segment) = t.path.segments.last()
                && let Some(tag) = match segment.ident.to_string().as_str() {
                    "DrawingSource" => Some("drawing"),
                    "CanvasSource" => Some("canvas"),
                    _ => None,
                }
            {
                // An opaque key is only projectable through the matching source binding.
                self.read(format!("@{tag}.{path}"), Type::String, code)?;
            } else if let Some(ty) = owned(&field.ty) {
                self.writes.insert(path.clone());
                self.read(path, ty, code)?;
            } else if let SynType::Path(t) = &field.ty {
                if let Some(ident) = t.path.get_ident().map(ToString::to_string)
                    && let Some(inner) = records.get(&ident)
                {
                    self.collect(inner, &format!("{path}."), &code, records, depth + 1)?;
                } else {
                    let item = projection::item_name(&field.ty);
                    let fields = item
                        .as_ref()
                        .and_then(|n| self.projections.get(n))
                        .cloned()
                        .unwrap_or_else(|| list_columns(&field.ty, records, &mut Vec::new()));
                    if fields.is_empty()
                        && let Some(item) = item
                    {
                        self.unresolved_rows.insert(path.clone(), item);
                    }
                    if !fields.is_empty() {
                        self.lists.insert(path.clone(), fields);
                        self.read(path, Type::Rows, code)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn function(&mut self, s: &Signature, method: bool) -> Result<()> {
        let name = s.ident.to_string();
        if !matches!(name.as_str(), "mounted" | "props_changed" | "unmounted") {
            return self.register_function(s, method);
        }
        self.register_function(s, method)?;
        let hook = self
            .actions
            .remove(&name)
            .filter(|a| a.args.is_empty() && a.emits.is_none() && !(a.tasks && name == "unmounted"))
            .ok_or_else(|| {
                Error::new(
                    self.offset,
                    format!(
                        "Invalid lifecycle hook {name}: use state and read-only inputs, return ()"
                    ),
                )
            })?;
        if self.hooks.insert(name.clone(), hook).is_some() {
            return Err(Error::new(
                self.offset,
                format!("Duplicate lifecycle hook {name}"),
            ));
        }
        Ok(())
    }
    fn register_function(&mut self, s: &Signature, method: bool) -> Result<()> {
        let name = s.ident.to_string();
        if !method && name == "init" {
            self.init = true;
            self.init_props = !s.inputs.is_empty();
            return Ok(());
        }
        if !s.generics.params.is_empty() || s.asyncness.is_some() || s.unsafety.is_some() {
            return Ok(());
        }
        let mut form_data = None;
        let mut drag_data = None;
        let mut event_path = None;
        let mut event_snapshot = None;
        let mut args = vec![];
        let mut params = vec![];
        let mut mutable = false;
        let mut tasks = false;
        for (i, param) in s.inputs.iter().enumerate() {
            match param {
                FnArg::Receiver(r) if method && r.reference.is_some() => {
                    mutable = r.mutability.is_some()
                }
                FnArg::Typed(p) => {
                    if let SynType::Reference(r) = &*p.ty {
                        if let SynType::Path(t) = &*r.elem
                            && let Some(segment) = t.path.segments.last()
                            && segment.ident == "Tasks"
                        {
                            let valid = matches!(&segment.arguments, syn::PathArguments::AngleBracketed(a)
                                if a.args.len() == 1 && matches!(a.args.first(),
                                    Some(syn::GenericArgument::Type(SynType::Path(p)))
                                    if p.path.is_ident("State") || (method && p.path.is_ident("Self"))));
                            if tasks || !valid || r.mutability.is_none() {
                                return Err(Error::new(
                                    self.offset,
                                    "Expected one &mut Tasks<State> parameter on a Rust action",
                                ));
                            }
                            tasks = true;
                            params.push("self.2.as_mut().ok_or_else(invalid)?".into());
                            continue;
                        }
                        if !method && i == 0 && state(&r.elem) {
                            mutable = r.mutability.is_some();
                            params.push(if mutable {
                                "&mut self.0".to_string()
                            } else {
                                "&self.0".into()
                            });
                            continue;
                        }
                        if r.mutability.is_none()
                            && let SynType::Path(t) = &*r.elem
                        {
                            if t.path.is_ident("Refs") && !self.refs.is_empty() {
                                params.push("&self.1.refs".into());
                                continue;
                            }
                            if t.path.is_ident("Inject") {
                                params.push("&self.1.inject".into());
                                continue;
                            }
                            if t.path.is_ident("Props") {
                                params.push("&self.1.props".into());
                                continue;
                            }
                            if t.path.is_ident("Models") {
                                params.push("&self.1.models".into());
                                continue;
                            }
                        }
                    }
                    if let SynType::Path(path) = &*p.ty
                        && path.path.is_ident("EventSnapshot")
                    {
                        if event_snapshot.replace(args.len()).is_some() {
                            return Err(Error::new(
                                self.offset,
                                "Expected one EventSnapshot parameter",
                            ));
                        }
                        params.push(format!("super::EventSnapshot::from_projection(event_type,*event_phase,*event_time,[*event_bubbles,*event_cancelable,*event_prevented,*event_trusted,*event_composed],&arg{})?",args.len()));
                        args.push(Type::String);
                        continue;
                    }
                    if let SynType::Path(path) = &*p.ty
                        && path.path.is_ident("EventPath")
                    {
                        if event_path.replace(args.len()).is_some() {
                            return Err(Error::new(
                                self.offset,
                                "Expected one EventPath parameter",
                            ));
                        }
                        params.push(format!(
                            "super::EventPath::from_event_json(&arg{})?",
                            args.len()
                        ));
                        args.push(Type::String);
                        continue;
                    }
                    if let SynType::Path(path) = &*p.ty
                        && path.path.is_ident("DataTransfer")
                    {
                        if drag_data.replace(args.len()).is_some() {
                            return Err(Error::new(
                                self.offset,
                                "Expected one DataTransfer parameter",
                            ));
                        }
                        params.push(format!(
                            "super::DataTransfer::from_event_json(&arg{})?",
                            args.len()
                        ));
                        args.push(Type::String);
                        continue;
                    }
                    if let SynType::Path(path) = &*p.ty
                        && path.path.is_ident("FormData")
                    {
                        if form_data.replace(args.len()).is_some() {
                            return Err(Error::new(self.offset, "Expected one FormData parameter"));
                        }
                        params.push(format!(
                            "super::FormData::from_event_json(&arg{})?",
                            args.len()
                        ));
                        args.push(Type::String);
                        continue;
                    }
                    let Some(ty) = owned(&p.ty) else {
                        return Ok(());
                    };
                    params.push(format!("arg{}", args.len()));
                    args.push(ty)
                }
                _ => return Ok(()),
            }
        }
        let prefix = if method { "self.0." } else { "super::" };
        let code = format!("{prefix}{name}({})", params.join(","));
        if name == "expose" && !self.exposed.is_empty() {
            if !args.is_empty()
                || mutable
                || tasks
                || !matches!(&s.output,ReturnType::Type(_,ty) if matches!(ty.as_ref(),SynType::Path(p) if p.path.is_ident("Exposed")))
                || self.expose.replace(code).is_some()
            {
                return Err(Error::new(
                    self.offset,
                    "Expected one read-only fn expose returning Exposed",
                ));
            }
            return Ok(());
        }
        match &s.output {
            ReturnType::Type(_, ty)
                if args.is_empty() && !mutable && !tasks && scalar(ty).is_some() =>
            {
                self.getters.insert(name.clone());
                self.read(name, scalar(ty).unwrap(), code)?;
            }
            out => {
                let emits = match out {
                    ReturnType::Type(_, ty) => Emission::parse(ty),
                    _ => None,
                };
                if emits.is_none()
                    && !matches!(out, ReturnType::Default)
                    && !matches!(out,ReturnType::Type(_,ty) if matches!(&**ty,SynType::Tuple(t) if t.elems.is_empty()))
                {
                    return Ok(());
                }
                if self
                    .actions
                    .insert(
                        name.clone(),
                        Action {
                            form_data,
                            drag_data,
                            event_path,
                            event_snapshot,
                            args,
                            code,
                            emits,
                            tasks,
                        },
                    )
                    .is_some()
                {
                    return Err(Error::new(
                        self.offset,
                        format!("Ambiguous Rust action {name}"),
                    ));
                }
            }
        }
        Ok(())
    }
}
fn kebab(name: &str) -> String {
    let mut out = String::new();
    let mut chars = name.chars().peekable();
    let mut previous = None;
    while let Some(ch) = chars.next() {
        if ch.is_ascii_uppercase()
            && previous.is_some_and(|c: char| {
                c.is_ascii_lowercase()
                    || c.is_ascii_digit()
                    || (c.is_ascii_uppercase()
                        && chars.peek().is_some_and(char::is_ascii_lowercase))
            })
        {
            out.push('-')
        }
        out.push(if ch == '_' {
            '-'
        } else {
            ch.to_ascii_lowercase()
        });
        previous = Some(ch);
    }
    out
}
fn camel(name: &str) -> String {
    let mut parts = name.split('-');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out
}
impl Module {
    pub(super) fn publish_names(&self, api: &mut ComponentApi) -> Result<()> {
        for (name, ty) in &self.exposed {
            let public = camel(&kebab(name));
            if !name.is_ascii()
                || kebab(&public).replace('-', "_") != *name
                || api.exposed.insert(public, value_type(*ty)).is_some()
            {
                return Err(Error::new(
                    self.offset,
                    format!("Ambiguous Exposed field {name}"),
                ));
            }
        }
        let mut names = RustNames::default();
        let mut abi = RustComponentAbi {
            version: 1,
            inputs: BTreeMap::new(),
            events: BTreeMap::new(),
        };
        for (ports, originals) in [
            (&mut api.props, &mut names.props),
            (&mut api.models, &mut names.models),
        ] {
            for (raw, property) in std::mem::take(ports) {
                let public = camel(&kebab(&raw));
                if !raw.is_ascii() || kebab(&public).replace('-', "_") != raw {
                    return Err(Error::new(
                        self.offset,
                        format!("Use an unambiguous ASCII snake_case input name for {raw}"),
                    ));
                }
                abi.inputs.insert(public.clone(), self.props[&raw]);
                originals.insert(public.clone(), raw);
                ports.insert(public, property);
            }
        }
        api.emits.clear();
        for (name, (variant, args)) in &self.emits {
            let public = camel(name);
            if !variant.is_ascii() || kebab(&public) != *name {
                return Err(Error::new(
                    self.offset,
                    format!("Ambiguous Rust event {variant}"),
                ));
            }
            names.emits.insert(public.clone(), variant.clone());
            abi.events.insert(public.clone(), args.clone());
            api.emits
                .insert(public, args.iter().copied().map(value_type).collect());
        }
        for (public, raw) in &names.models {
            let event = format!("update-{}", kebab(raw));
            let update = format!("update:{public}");
            if let Some((variant, args)) = self.emits.get(&event) {
                if args.as_slice() != [self.props[raw]] {
                    return Err(Error::new(
                        self.offset,
                        format!("{event} must carry one matching model value"),
                    ));
                }
                let alias = camel(&event);
                names.emits.remove(&alias);
                abi.events.remove(&alias);
                api.emits.remove(&alias);
                names.emits.insert(update.clone(), variant.clone());
            }
            abi.events.insert(update.clone(), vec![self.props[raw]]);
            api.emits.insert(update, vec![value_type(self.props[raw])]);
        }
        api.rust_names = Some(names);
        api.rust_abi = Some(Box::new(abi));
        Ok(())
    }
}
// Walk declaration types only. Recursive record edges are opaque, just like
// unsupported field types, so the binding catalog stays finite.
fn list_columns(
    ty: &SynType,
    records: &BTreeMap<String, &syn::ItemStruct>,
    stack: &mut Vec<String>,
) -> Vec<Column> {
    let SynType::Path(t) = ty else { return vec![] };
    let Some(seg) = t.path.segments.last().filter(|s| s.ident == "Vec") else {
        return vec![];
    };
    let syn::PathArguments::AngleBracketed(a) = &seg.arguments else {
        return vec![];
    };
    let Some(syn::GenericArgument::Type(item)) = a.args.first() else {
        return vec![];
    };
    fn column(
        name: String,
        t: &SynType,
        records: &BTreeMap<String, &syn::ItemStruct>,
        stack: &mut Vec<String>,
    ) -> Option<Column> {
        let children = list_columns(t, records, stack);
        let ty = if children.is_empty() {
            owned(t)?
        } else {
            Type::Rows
        };
        Some(Column {
            name,
            ty,
            children,
            projected: None,
        })
    }
    if let SynType::Path(p) = item
        && let Some(id) = p.path.get_ident().map(ToString::to_string)
        && let Some(st) = records.get(&id)
    {
        if stack.contains(&id) {
            return vec![];
        }
        stack.push(id);
        let fields = st
            .fields
            .iter()
            .filter(|f| !conditional(&f.attrs))
            .filter_map(|f| column(f.ident.as_ref()?.to_string(), &f.ty, records, stack))
            .collect();
        stack.pop();
        fields
    } else {
        column(String::new(), item, records, stack)
            .into_iter()
            .collect()
    }
}
fn optional_input(t: &SynType) -> Option<Type> {
    owned(option_inner(t)?)
}
fn option_inner(t: &SynType) -> Option<&SynType> {
    let SynType::Path(p) = t else { return None };
    let segment = p.path.segments.last()?;
    if segment.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    let syn::GenericArgument::Type(inner) = args.args.first()? else {
        return None;
    };
    (args.args.len() == 1).then_some(inner)
}
fn owned(t: &SynType) -> Option<Type> {
    match t {
        SynType::Path(p) if !p.path.is_ident("str") => scalar(t),
        _ => None,
    }
}
fn path(e: &oxc_ast::ast::Expression<'_>) -> Option<String> {
    use oxc_ast::ast::Expression as E;
    match e {
        E::Identifier(id) => Some(id.name.to_string()),
        E::StaticMemberExpression(m) if !m.optional => {
            Some(format!("{}.{}", path(&m.object)?, m.property.name))
        }
        _ => None,
    }
}
impl Module {
    fn port_field(&self, key: &str) -> usize {
        let local = self.script_ports.get(key).map_or(key, String::as_str);
        self.reads
            .keys()
            .position(|name| name == local)
            .expect("declared component input")
    }
    pub fn declarations(&self) -> impl Iterator<Item = &Module> {
        std::iter::once(self).chain(&self.modules)
    }
    pub(crate) fn current(&self) -> &Module {
        let i = self.plan.sites[self.scope.site].module;
        if i == 0 { self } else { &self.modules[i - 1] }
    }
    fn field(&self, name: &str, at: usize) -> Result<(usize, Type)> {
        self.current()
            .reads
            .iter()
            .enumerate()
            .find_map(|(i, (n, (t, _)))| (n == name).then_some((i, *t)))
            .ok_or_else(|| {
                if let Some(item) = self.current().unresolved_rows.get(name) {
                    return Error::new(at, format!("Cannot discover columns of {name}: Vec<{item}>. Declare view_columns!({item} {{ ... }}) or project into a local row type"));
                }
                Error::new(at, format!("Unknown Rust view field or getter {name}"))
            })
    }
    fn types(&self) -> Vec<Type> {
        self.current().reads.values().map(|x| x.0).collect()
    }
    fn local_count(&self) -> usize {
        self.scope
            .rows
            .last()
            .map_or(0, |r| r.offset + r.fields.len() + 1)
    }
    fn local(&self, name: &str) -> Option<Expr> {
        if let Some(fields) = self.scope.native_fields
            && let Some(field) = name.strip_prefix("$event.")
        {
            if self.scope.checkbox_event
                && let Some((index, (_, ty))) = ruvue_view::event_binding::CHOICE_FIELDS
                    .iter()
                    .enumerate()
                    .find(|(_, (key, _))| *key == field)
            {
                return Some(Expr::Local(self.local_count() + fields.len() + index, *ty));
            }
            if self.scope.common_event
                && let Some((i, (_, ty))) = ruvue_view::event_binding::COMMON
                    .iter()
                    .enumerate()
                    .find(|(_, (key, _))| *key == field)
            {
                let extra = if self.scope.checkbox_event {
                    ruvue_view::event_binding::CHOICE_FIELDS.len()
                } else {
                    0
                };
                return Some(Expr::Local(
                    self.local_count() + fields.len() + extra + i,
                    *ty,
                ));
            }
            let field = match field {
                "x" => "clientX",
                "y" => "clientY",
                other => other,
            };
            let (i, (_, ty)) = fields
                .iter()
                .enumerate()
                .find(|(_, (key, _))| *key == field)?;
            return Some(Expr::Local(self.local_count() + i, *ty));
        }
        if name == "$event" {
            return self
                .scope
                .payload
                .map(|ty| Expr::Local(self.local_count(), ty));
        }
        for row in self
            .scope
            .rows
            .iter()
            .rev()
            .filter(|r| r.site == self.scope.site)
        {
            if row.index.as_deref() == Some(name) {
                return Some(Expr::Local(row.offset + row.fields.len(), Type::Int));
            }
            let (alias, key) = name.split_once('.').unwrap_or((name, ""));
            if alias == row.alias {
                return row.fields.iter().enumerate().find_map(|(i, c)| {
                    (c.name == key).then_some(Expr::Local(row.offset + i, c.ty))
                });
            }
        }
        None
    }
    fn row_at(&self, index: usize) -> Option<&Loop> {
        self.scope.rows.iter().rev().find(|row| row.offset <= index)
    }
    fn list(&self, name: &str) -> Option<(ListSource, &[Column])> {
        if let Some(expr) = self.local(name) {
            let Expr::Local(i, Type::Rows) = expr else {
                return None;
            };
            let row = self.row_at(i)?;
            let column = i - row.offset;
            Some((
                ListSource::Column {
                    list: row.slot,
                    column,
                },
                &row.fields.get(column)?.children,
            ))
        } else {
            let name = unqualify(name);
            Some((
                ListSource::Field(self.field(name, 0).ok()?.0),
                self.current().lists.get(name)?,
            ))
        }
    }
    fn columns(&self, source: &Expr) -> Option<&[Column]> {
        match source {
            Expr::Read(i) => self
                .current()
                .lists
                .get(self.current().reads.keys().nth(*i)?)
                .map(Vec::as_slice),
            Expr::Local(i, Type::Rows) => {
                let row = self.row_at(*i)?;
                Some(&row.fields.get(*i - row.offset)?.children)
            }
            Expr::Index(list, _, column, Type::Rows) => {
                Some(&self.columns(list)?.get(*column)?.children)
            }
            _ => None,
        }
    }
    pub(crate) fn expression(
        &self,
        e: &oxc_ast::ast::Expression<'_>,
        at: usize,
        depth: u8,
    ) -> Result<Expr> {
        use oxc_ast::ast::Expression as E;
        use oxc_span::GetSpan;
        use ruvue_view::{Op, Scalar};
        let pos = at + e.span().start as usize;
        let unsupported = || {
            Error::new(
                pos,
                "Unsupported native view expression. Use a Rust getter or a named event handler",
            )
        };
        if depth > 36 {
            return Err(unsupported());
        }
        let sub = |x| self.expression(x, at, depth + 1).map(Box::new);
        if let Some(key) = path(e) {
            if let Some(slot) = key
                .strip_prefix("$slots.")
                .filter(|name| !name.contains('.'))
            {
                return Ok(Expr::Const(Scalar::Bool(
                    self.supplied
                        .get(&self.scope.site)
                        .is_some_and(|names| names.contains(slot)),
                )));
            }
            if let Some(local) = self.local(&key) {
                return Ok(local);
            }
            let name = unqualify(&key);
            if !name.ends_with(".length") || self.current().reads.contains_key(name) {
                return self.field(name, pos).map(|(i, _)| Expr::Read(i));
            }
        }
        if let E::StaticMemberExpression(m) = e
            && !m.optional
            && m.property.name == "length"
            && let Ok(source) = sub(&m.object)
        {
            return Ok(Expr::Length(source));
        }
        let indexed = match e {
            E::StaticMemberExpression(m) if !m.optional => match &m.object {
                E::ComputedMemberExpression(x) => Some((x, m.property.name.as_str())),
                _ => None,
            },
            E::ComputedMemberExpression(x) => Some((x, "")),
            _ => None,
        };
        if let Some((index, key)) = indexed {
            let source = sub(&index.object)?;
            let fields = self.columns(&source).ok_or_else(unsupported)?;
            let (col, field) = fields
                .iter()
                .enumerate()
                .find(|(_, c)| c.name == key)
                .ok_or_else(unsupported)?;
            return Ok(Expr::Index(source, sub(&index.expression)?, col, field.ty));
        }
        let op = |key: &str| {
            Ok(match key {
                "+" => Op::Add,
                "-" => Op::Sub,
                "*" => Op::Mul,
                "/" => Op::Div,
                "%" => Op::Rem,
                "<" => Op::Lt,
                ">" => Op::Gt,
                "<=" => Op::Le,
                ">=" => Op::Ge,
                "==" | "===" => Op::Eq,
                "!=" | "!==" => Op::Ne,
                "&&" => Op::And,
                "||" => Op::Or,
                _ => return Err(unsupported()),
            })
        };
        Ok(match e {
            E::ParenthesizedExpression(x) => *sub(&x.expression)?,
            E::BooleanLiteral(x) => Expr::Const(Scalar::Bool(x.value)),
            E::NumericLiteral(x) if (x.value as i32) as f64 == x.value => {
                Expr::Const(Scalar::Int(x.value as i32))
            }
            E::NumericLiteral(x) if x.value.is_finite() && x.value.fract() != 0.0 => {
                Expr::Const(Scalar::F64(x.value))
            }
            E::StringLiteral(x) => Expr::Const(Scalar::String(
                x.value.as_str().ok_or_else(unsupported)?.into(),
            )),
            E::TemplateLiteral(t) => {
                let mut parts = Vec::new();
                for (i, chunk) in t.quasis.iter().enumerate() {
                    let value = chunk
                        .value
                        .cooked
                        .as_ref()
                        .and_then(|s| s.as_str())
                        .ok_or_else(unsupported)?;
                    if !value.is_empty() {
                        parts.push(Expr::Const(Scalar::String(value.to_owned())))
                    }
                    if let Some(part) = t.expressions.get(i) {
                        parts.push(*sub(part)?)
                    }
                }
                Expr::Text(parts)
            }
            E::UnaryExpression(x) if x.operator.as_str() == "!" => Expr::Not(sub(&x.argument)?),
            E::UnaryExpression(x) if x.operator.as_str() == "-" => {
                let rhs = sub(&x.argument)?;
                let zero = match rhs.ty(&self.types()) {
                    Ok(Type::F32) => Scalar::F32(0.0),
                    Ok(Type::F64) => Scalar::F64(0.0),
                    _ => Scalar::Int(0),
                };
                Expr::Binary(Op::Sub, Box::new(Expr::Const(zero)), rhs)
            }
            E::BinaryExpression(x) => {
                Expr::Binary(op(x.operator.as_str())?, sub(&x.left)?, sub(&x.right)?)
            }
            E::LogicalExpression(x) => {
                Expr::Binary(op(x.operator.as_str())?, sub(&x.left)?, sub(&x.right)?)
            }
            E::ConditionalExpression(x) => {
                Expr::Choose(sub(&x.test)?, sub(&x.consequent)?, sub(&x.alternate)?)
            }
            _ => return Err(unsupported()),
        })
    }
    pub(crate) fn graphics_source(
        &self,
        tag: &str,
        e: &oxc_ast::ast::Expression<'_>,
        at: usize,
    ) -> Result<Expr> {
        if let oxc_ast::ast::Expression::ConditionalExpression(choice) = e {
            return Ok(Expr::Choose(
                Box::new(self.expression(&choice.test, at, 0)?),
                Box::new(self.graphics_source(tag, &choice.consequent, at)?),
                Box::new(self.graphics_source(tag, &choice.alternate, at)?),
            ));
        }
        if let Some(key) = path(e)
            && let Ok((index, _)) = self.field(&format!("@{tag}.{}", unqualify(&key)), at)
        {
            return Ok(Expr::Read(index));
        }
        let expected = if tag == "drawing" {
            "DrawingSource"
        } else {
            "CanvasSource"
        };
        Err(Error::new(
            at,
            format!("<{tag}> requires a Rust {expected} field"),
        ))
    }
    pub(crate) fn project(
        &mut self,
        setup: &mut Setup,
        mut expr: Expr,
        kind: ValueType,
        at: usize,
    ) -> Result<String> {
        let ty = expr.ty(&self.types()).map_err(|e| Error::new(at, e))?;
        let ty = match (&kind, ty) {
            (ValueType::String, Type::String)
            | (ValueType::Bool, Type::Bool)
            | (ValueType::Float, Type::F32 | Type::F64)
            | (ValueType::Int | ValueType::Float, Type::Int) => ty,
            (ValueType::String, Type::Int | Type::Bool | Type::F32 | Type::F64) => {
                expr = Expr::Text(vec![expr]);
                Type::String
            }
            _ => {
                return Err(Error::new(
                    at,
                    format!("Expected {kind:?} but found {ty:?}"),
                ));
            }
        };
        Ok(self.push(
            setup,
            Slot {
                site: self.scope.site,
                guard: self.scope.guard,
                expr,
                ty,
                write: None,
                mount: None,
                each: None,
            },
            kind,
        ))
    }
    fn push(&mut self, setup: &mut Setup, slot: Slot, kind: ValueType) -> String {
        if slot.each.is_none()
            && let Some(row) = self.scope.rows.last()
        {
            let columns = &mut self.plan.slots[row.slot].each.as_mut().unwrap().columns;
            let id = columns.len();
            columns.push(slot);
            return format!("{}.v{id}", row.alias);
        }
        let key = format!("rvView{}", self.plan.slots.len());
        setup.interface.properties.insert(
            key.clone(),
            Property {
                ty: kind,
                access: if slot.write.is_some() {
                    Access::Private
                } else {
                    Access::Computed
                },
                required: false,
            },
        );
        self.plan.slots.push(slot);
        key
    }
    pub(crate) fn cursor(&self) -> usize {
        self.scope.rows.last().map_or(self.plan.slots.len(), |row| {
            self.plan.slots[row.slot]
                .each
                .as_ref()
                .unwrap()
                .columns
                .len()
        })
    }
}
fn unqualify(key: &str) -> &str {
    key.strip_prefix("state.")
        .or_else(|| key.strip_prefix("props."))
        .or_else(|| key.strip_prefix("models."))
        .unwrap_or(key)
}

// Vue-style conditional siblings share a chain. Keep tests short-circuited
// and cache getter reads once per settlement.
pub(crate) fn branches(root: &mut UiNode) -> Result<()> {
    let mut previous = None;
    for node in &mut root.children {
        if node
            .raw_text
            .as_deref()
            .is_some_and(|s| s.trim().is_empty())
        {
            continue;
        }
        let alt = node
            .attributes
            .iter_mut()
            .find(|a| matches!(a.spelling.as_str(), "v-else" | "v-else-if"));
        if let Some(a) = alt {
            let Some(test) = previous.take() else {
                return Err(Error::new(
                    a.byte,
                    "Expected v-if or v-else-if immediately before this branch",
                ));
            };
            if !matches!(node.flow, Flow::Always)
                || node.root
                || a.spelling == "v-else" && !a.value.is_empty()
            {
                return Err(Error::new(a.byte, "Invalid conditional branch"));
            }
            let expr = if a.spelling == "v-else-if" {
                previous = Some(format!("({test}) || ({})", a.value));
                format!("!({test}) && ({})", a.value)
            } else {
                format!("!({test})")
            };
            a.name = "v-if".into();
            a.spelling = a.name.clone();
            a.role = Role::Condition;
            a.value = expr.clone();
            node.flow = Flow::If(expr);
            node.conditional = true;
        } else {
            previous = match &node.flow {
                Flow::If(e) => Some(e.clone()),
                _ => None,
            };
        }
        branches(node)?;
    }
    Ok(())
}

impl Module {
    pub fn marker(&self, path: &Path) -> String {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| syn::parse_str::<syn::Ident>(s).is_ok())
            .unwrap_or("Root");
        let mut names = self
            .declarations()
            .filter(|m| m.library.is_empty() && m.adapter.is_none())
            .flat_map(|m| m.imports.values())
            .filter(|n| !n.contains("::"))
            .cloned()
            .collect::<BTreeSet<_>>();
        names.insert(name.into());
        format!(
            "#[allow(non_camel_case_types)] pub mod views {{ {} }}\n",
            names
                .iter()
                .map(|n| format!("pub struct {n};"))
                .collect::<String>()
        )
    }
    pub fn catalog(&self) -> String {
        self.host_catalog(false)
    }
    pub fn host_catalog(&self, dynamic: bool) -> String {
        self.declarations()
            .map(|m| {
                if dynamic && m.adapter.is_some() {
                    return "script".into();
                }
                let fields = m
                    .reads
                    .iter()
                    .map(|(k, (ty, _))| (k, ty))
                    .collect::<Vec<_>>();
                let actions = m
                    .actions
                    .iter()
                    .map(|(k, a)| (k, &a.args))
                    .collect::<Vec<_>>();
                let adapter = m
                    .adapter
                    .as_ref()
                    .map(|_| {
                        format!(
                            "/script:{:?}/{:?}/{:?}",
                            m.script_args,
                            (&m.script_ports, &m.script_exposed),
                            m.script_untyped_events
                        )
                    })
                    .unwrap_or_default();
                format!(
                    "{identity}/{fields:?}/{actions:?}{adapter}/{:?}/{:?}/{:?}/{:?}/{:?}",
                    m.lists,
                    m.writes,
                    (&m.props, &m.inject, &m.exposed, &m.refs),
                    m.emits,
                    m.optional,
                    identity = if m.adapter.is_some() {
                        "adapter"
                    } else {
                        &m.view_identity
                    }
                )
            })
            .collect::<Vec<_>>()
            .join(";")
    }
}

pub struct SelectBindings {
    pub entry: Option<String>,
    pub validity: String,
    pub selection: Option<[String; 3]>,
    pub reset: String,
    pub open: String,
    pub shown: String,
    pub events: Vec<(&'static str, String)>,
    pub options: Vec<(String, String)>,
    pub close: String,
}
