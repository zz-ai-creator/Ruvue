//! Backend-independent component frontend. Offsets are UTF-8 bytes in the source file.
pub use ruvue_view::web;
pub use ruvue_web::events;
pub mod event_binding;

/// Names resolved by the JS/TS Web scope. Native host operations stay opt-in.
pub fn web_globals() -> &'static std::collections::BTreeSet<&'static str> {
    static NAMES: std::sync::LazyLock<std::collections::BTreeSet<&str>> =
        std::sync::LazyLock::new(|| {
            events::ALL
                .iter()
                .flat_map(|spec| spec.interface.split('|'))
                .chain([
                    "Event",
                    "CustomEvent",
                    "UIEvent",
                    "MediaQueryListEvent",
                    "Touch",
                    "TouchList",
                    "window",
                    "self",
                    "document",
                    "EventTarget",
                    "Path2D",
                    "DOMRect",
                    "DOMRectReadOnly",
                    "DOMPoint",
                    "DOMPointReadOnly",
                    "DOMMatrix",
                    "DOMMatrixReadOnly",
                    "DOMException",
                    "AbortController",
                    "AbortSignal",
                    "ResizeObserver",
                    "IntersectionObserver",
                    "PerformanceObserver",
                    "requestAnimationFrame",
                    "cancelAnimationFrame",
                    "performance",
                    "matchMedia",
                    "addEventListener",
                    "removeEventListener",
                    "dispatchEvent",
                    "getComputedStyle",
                    "setTimeout",
                    "clearTimeout",
                    "setInterval",
                    "clearInterval",
                ])
                .collect()
        });
    &NAMES
}
pub const HOST_EXPORTS: &[&str] = &[
    "platform",
    "arch",
    "family",
    "debug",
    "currentWindow",
    "windowInfo",
    "windowState",
    "queryWindow",
    "requestClose",
    "resolveClose",
    "guardClose",
    "openWindow",
    "takeWindowEvents",
    "postWindow",
    "viewport",
    "document",
    "getComputedStyle",
    "Event",
    "CustomEvent",
    "navigator",
    "takeWebError",
    "takeResult",
];
// Verify the standalone JS projection as part of every compiler build.
// Local dispatch must not synchronously cross a worker boundary per call.
const _: () = {
    use events::Control;
    let source = include_bytes!("event.js");
    let marker = b"const effects=\"";
    let mut offset = 0;
    let mut i = 0;
    while i < marker.len() {
        assert!(offset + i < source.len(), "missing VM event controls");
        if source[offset + i] == marker[i] {
            i += 1;
        } else {
            offset += 1;
            i = 0;
        }
    }
    assert!(Control::CANCELED == 1 && Control::STOPPED == 2 && Control::IMMEDIATE == 4);
    let actions = [
        Control::PreventDefault,
        Control::StopPropagation,
        Control::StopImmediatePropagation,
    ];
    let mut j = 0;
    while j < 12 {
        let effect = actions[j / 4].effects(j & 2 != 0, j & 1 != 0);
        assert!(source[offset + i + j] == b'0' + effect);
        j += 1;
    }
    assert!(source[offset + i + j] == b'"');
};

pub const SETUP_RUNTIME: &str = concat!(
    include_str!("setup.js"),
    "\n",
    include_str!("bridge.js"),
    "\n",
    include_str!("event.js"),
    "\n",
    include_str!("listener.js")
);
/// Public element vocabulary for native templates and tooling.
pub mod elements;
mod flow;
pub use flow::Flow;
use ruvue_css::{self as css, Keyframes, StyleRule};
impl From<css::Error> for Error {
    fn from(error: css::Error) -> Self {
        Self::new(error.offset, error.message)
    }
}
pub mod css_diagnostics;
pub mod native;
mod resolver;
mod sheets;
pub use resolver::{PackagePaths, Resolver, ResourceKind};
pub use sheets::dependencies as stylesheet_dependencies;
mod normalize;
mod primitive;
pub mod rust;
mod setup;
mod template;
pub use primitive::primitive;
use serde::Serialize;
pub use setup::{
    ComponentImport, Setup, public_exports, script_api, script_dependencies, validate_symbol,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
#[doc(hidden)]
pub use template::lower_delegated_bindings;
#[doc(hidden)]
pub use template::slot_condition;
#[doc(hidden)]
pub use template::web_event_adapter;
pub use template::{lower_bindings, lower_component_bindings};

#[derive(Debug)]
pub struct Error {
    pub file: Option<std::path::PathBuf>,
    pub offset: usize,
    pub message: String,
}
impl Error {
    fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            file: None,
            message: message.into(),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(serde::Deserialize, Debug, Clone, Serialize, PartialEq, Eq)]
pub enum ValueType {
    Inferred,
    Bool,
    Int,
    Float,
    String,
    Length,
    Duration,
    Color,
    List(Box<ValueType>),
    Record(BTreeMap<String, (ValueType, bool)>),
    Named(String),
}
impl From<&str> for ValueType {
    fn from(s: &str) -> Self {
        match s {
            "bool" | "boolean" => Self::Bool,
            "int" => Self::Int,
            "float" | "number" => Self::Float,
            "string" => Self::String,
            "length" | "logical-length" => Self::Length,
            "duration" => Self::Duration,
            "color" => Self::Color,
            _ if s.ends_with("[]") => Self::List(Box::new(s[..s.len() - 2].trim().into())),
            _ if s.starts_with("Array<") && s.ends_with('>') => {
                Self::List(Box::new(s[6..s.len() - 1].trim().into()))
            }
            _ if s.starts_with('[') && s.ends_with(']') => {
                Self::List(Box::new(s[1..s.len() - 1].into()))
            }
            _ => Self::Named(s.into()),
        }
    }
}
#[derive(serde::Deserialize, Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum Access {
    Input,
    Output,
    Model,
    Private,
    Computed,
}
#[derive(serde::Deserialize, Debug, Clone, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    pub ty: ValueType,
    pub access: Access,
    pub required: bool,
}
#[derive(serde::Deserialize, Debug, Clone, Default, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub slot: bool,
    pub properties: BTreeMap<String, Property>,
    pub events: BTreeMap<String, Vec<ValueType>>,
}
impl Contract {
    /// Check a local state reference before installing a two-way link.
    pub fn model_source(&self, name: &str, expected: &str, target: &str, at: usize) -> Result<()> {
        let prop = self
            .properties
            .get(name)
            .filter(|p| matches!(p.access, Access::Private | Access::Model | Access::Output))
            .ok_or_else(|| {
                Error::new(
                    at,
                    format!(
                        "v-model requires a writable reference. {name} is read-only or undeclared"
                    ),
                )
            })?;
        if prop.ty != ValueType::from(expected) && prop.ty != ValueType::Inferred {
            return Err(Error::new(
                at,
                format!(
                    "v-model type mismatch, {target} requires {expected}, found {:?} for {name}",
                    prop.ty
                ),
            ));
        }
        Ok(())
    }

    pub fn binding(&self, name: &str, twoway: bool, at: usize) -> Result<&ValueType> {
        let prop = self
            .properties
            .get(name)
            .ok_or_else(|| Error::new(at, format!("Unknown property {name}")))?;
        if prop.access != Access::Model && (twoway || prop.access != Access::Input) {
            return Err(Error::new(
                at,
                format!("Property {name} does not support this binding"),
            ));
        }
        Ok(&prop.ty)
    }
    pub fn event(&self, name: &str, at: usize) -> Result<&[ValueType]> {
        self.events
            .get(name)
            .map(Vec::as_slice)
            .ok_or_else(|| Error::new(at, format!("Undeclared component event {name}")))
    }
}
#[derive(Debug, Serialize, Clone, Copy, PartialEq)]
pub enum Role {
    Literal,
    Binding,
    Model,
    Event,
    /// Authored listener independent of the control activation action.
    NativeListener,
    /// Generated control behavior, never parsed from a template.
    DefaultAction,
    Condition,
    Repeat,
    Class,
    Style,
    Reference,
    Translation,
    /// A validated host literal retained only for CSS matching after lowering.
    Selector,
    /// A boolean host binding retained for selector projection only.
    SelectorBool,
}
#[derive(Debug, Serialize, Clone)]
pub struct Attribute {
    pub name: String,
    pub role: Role,
    pub value: String,
    pub byte: usize,
    #[serde(skip)]
    pub spelling: String,
}
impl Attribute {
    /// Name to look up in a component declaration. Keep the original name
    /// for native lowering and for independent regular and once listeners.
    pub fn emit_name(&self) -> &str {
        self.name.split('.').next().unwrap_or_default()
    }
    /// Parse only after matching a declared emit. Native event options are
    /// handled by the DOM listener compiler.
    pub fn emit_modifiers(
        &self,
        live: bool,
    ) -> std::result::Result<event_binding::EmitModifiers, &'static str> {
        let mut modifiers = event_binding::EmitModifiers::default();
        for modifier in self.name.split('.').skip(1) {
            match modifier {
                "once" => modifiers.once = true,
                "prevent" if live => modifiers.prevent = true,
                "stop" if live => modifiers.stop = true,
                "prevent" | "stop" => {
                    return Err(
                        ".prevent and .stop require a forwarded DOM event as the first argument",
                    );
                }
                _ => return Err("Unsupported component event modifier"),
            }
        }
        Ok(modifiers)
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}
#[derive(Debug, Serialize, Clone)]
pub enum Content {
    Literal(String),
    Interpolation(String),
}
#[derive(Debug, Serialize, Clone)]
pub struct UiNode {
    #[serde(skip)]
    pub scopes: Vec<usize>,
    /// Component sites sharing this concrete root, outermost first.
    #[serde(skip)]
    pub component_sites: Vec<usize>,
    /// Original tag before lowering native controls into layout primitives.
    #[serde(skip)]
    pub source_tag: String,
    /// Resolved in the declaring component, before built-in control lowering.
    #[serde(skip)]
    pub imported: bool,
    /// Text and span subtrees retained for shaping within one anonymous line box.
    #[serde(skip)]
    pub inline_children: Vec<UiNode>,
    pub flow: Flow,
    pub tag: String,
    pub byte: usize,
    pub attributes: Vec<Attribute>,
    pub children: Vec<UiNode>,
    pub content: Option<Content>,
    pub conditional: bool,
    pub root: bool,
    #[serde(skip)]
    pub raw_text: Option<String>,
    /// Declaring component for resources retained through slot expansion.
    #[serde(skip)]
    pub origin: Option<std::path::PathBuf>,
}
impl UiNode {
    pub fn attributes(&self) -> std::slice::Iter<'_, Attribute> {
        self.attributes.iter()
    }
    pub fn attribute_node(&self, name: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|a| a.spelling == name)
    }
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attribute_node(name).map(Attribute::value)
    }
    pub fn descendants(&self) -> Vec<&UiNode> {
        fn visit<'a>(n: &'a UiNode, v: &mut Vec<&'a UiNode>) {
            v.push(n);
            for child in &n.children {
                visit(child, v)
            }
        }
        let mut v = vec![];
        visit(self, &mut v);
        v
    }
    fn lower(
        n: roxmltree::Node,
        xml: &str,
        base: usize,
        depth: usize,
        parent_dynamic: bool,
    ) -> Result<Self> {
        let mut byte = base + n.range().start;
        let tag = n.tag_name().name().to_owned();
        if depth > 128 {
            return Err(Error::new(byte, "Nesting depth exceeds 128"));
        }
        if xml[n.range()].starts_with("<:") {
            return Err(Error::new(byte, "Dynamic tag names are unsupported"));
        }
        if n.tag_name().namespace().is_some() || n.namespaces().len() > 0 {
            return Err(Error::new(
                byte,
                format!("{tag} XML namespaces are unsupported"),
            ));
        }
        let mut attributes = vec![];
        for a in n.attributes() {
            let raw = &xml[a.range_qname()];
            let canonical;
            let key = if let Some(name) = raw.strip_prefix("v-bind:") {
                canonical = format!(":{name}");
                canonical.as_str()
            } else if let Some(name) = raw.strip_prefix("v-on:") {
                canonical = format!("@{name}");
                canonical.as_str()
            } else {
                raw
            };
            let (role, name) = match key {
                "v-if" => (Role::Condition, key),
                "v-for" => (Role::Repeat, key),
                "ref" => (Role::Reference, key),
                ":style" => (Role::Style, "style"),
                ":class" => (Role::Class, "class"),
                "v-model" | "v-model.lazy" => (Role::Model, ""),
                _ if key.starts_with("v-model:") => (Role::Model, &key[8..]),
                _ if key.starts_with("v-tr-") => (Role::Translation, &key[5..]),
                _ if key.starts_with('@') => (Role::Event, &key[1..]),
                _ if key.starts_with(':') => (Role::Binding, &key[1..]),
                _ => (Role::Literal, a.name()),
            };
            attributes.push(Attribute {
                name: name.into(),
                role,
                value: a.value().into(),
                byte: base + a.range().start,
                spelling: key.into(),
            });
        }
        let flow = Flow::parse(&attributes, &tag, depth == 0)?;
        let conditional = parent_dynamic
            || attributes
                .iter()
                .any(|a| matches!(a.role, Role::Condition | Role::Repeat));
        let children = n
            .children()
            .filter(|e| !e.is_comment())
            .map(|e| Self::lower(e, xml, base, depth + 1, conditional))
            .collect::<Result<_>>()?;
        let raw_text = n
            .is_text()
            .then(|| n.text().unwrap_or_default().to_string());
        let content = raw_text.as_deref().map(|v| {
            let raw = &xml[n.range()];
            byte += raw.len() - raw.trim_start().len();
            if let Some(expr) = v
                .trim()
                .strip_prefix("{{")
                .and_then(|s| s.strip_suffix("}}"))
            {
                Content::Interpolation(expr.trim().into())
            } else {
                Content::Literal(v.into())
            }
        });
        Ok(Self {
            component_sites: vec![],
            scopes: vec![0],
            source_tag: tag.clone(),
            imported: false,
            inline_children: Vec::new(),
            tag,
            flow,
            byte,
            attributes,
            children,
            conditional,
            root: depth == 0,
            content,
            raw_text,
            origin: None,
        })
    }
}
#[derive(Debug, Serialize, Clone)]
pub struct Link {
    pub byte: usize,
    pub role: Role,
    pub target: String,
    pub source: String,
    pub ty: Option<ValueType>,
    pub arguments: Option<Vec<ValueType>>,
}
#[derive(Serialize, Clone)]
pub struct Component {
    #[serde(skip)]
    api: ComponentApi,
    /// Public contracts captured before Rust composition consumes child templates.
    #[serde(skip)]
    pub imported_apis: BTreeMap<std::path::PathBuf, ComponentApi>,
    #[serde(skip)]
    pub rust: Option<rust::Module>,
    pub links: Vec<Link>,
    pub root: UiNode,
    pub styles: Vec<StyleRule>,
    pub setup_byte: usize,
    #[serde(skip)]
    pub setup: Setup,
    #[serde(skip)]
    pub declarations: String,
    pub interface: Contract,
    pub imports: BTreeMap<String, String>,
    pub handlers: BTreeMap<String, Vec<ValueType>>,
}
/// Public source contract. Compiler temporaries and private state are never exported.
#[derive(Debug, Clone, Serialize)]
pub struct ComponentApi {
    #[serde(rename = "rustAbi", skip_serializing_if = "Option::is_none")]
    pub rust_abi: Option<Box<RustComponentAbi>>,
    #[serde(rename = "rustNames", skip_serializing_if = "Option::is_none")]
    pub rust_names: Option<RustNames>,
    pub props: BTreeMap<String, PublicProperty>,
    pub models: BTreeMap<String, PublicProperty>,
    pub emits: BTreeMap<String, Vec<ValueType>>,
    pub exposed: BTreeMap<String, ValueType>,
    pub slots: BTreeSet<String>,
}
/// Port types keyed by public name. Optionality lives on PublicProperty.
#[derive(Debug, Clone, Serialize)]
pub struct RustComponentAbi {
    /// (Argument index, DOM interface) for synchronous forwarded events.
    #[serde(rename = "eventObjects", skip_serializing_if = "BTreeMap::is_empty")]
    pub event_objects: BTreeMap<String, (usize, String)>,
    /// Named scalar fields following the original DOM event, in ABI order.
    #[serde(rename = "eventRecords", skip_serializing_if = "BTreeMap::is_empty")]
    pub event_records: BTreeMap<String, Vec<String>>,
    pub version: u32,
    pub inputs: BTreeMap<String, ruvue_view::Type>,
    pub events: BTreeMap<String, Vec<ruvue_view::Type>>,
}
impl RustComponentAbi {
    /// Public listener parameters in call order. Replace DOM transport slots
    /// before grouping the fields of the optional second record argument.
    pub fn handler_arguments(&self) -> impl Serialize + '_ {
        use ruvue_view::Type;
        #[derive(Serialize)]
        #[serde(untagged)]
        enum Argument<'a> {
            Type(&'a str),
            Record { fields: Vec<(&'a str, &'a str)> },
        }
        let rust = |ty: &Type| match ty {
            Type::Bool => "bool",
            Type::Int => "i32",
            Type::F32 => "f32",
            Type::F64 => "f64",
            Type::String => "String",
            Type::Strings => "Vec<String>",
            Type::StringPairs => "Vec<(String, String)>",
            Type::Rows => "Rows",
        };
        self.events
            .iter()
            .map(|(name, types)| {
                let fields = self.event_records.get(name);
                let positional = if fields.is_some() { 1 } else { types.len() };
                let mut args: Vec<_> = types
                    .iter()
                    .take(positional)
                    .enumerate()
                    .map(|(i, ty)| {
                        let interface = self
                            .event_objects
                            .get(name)
                            .filter(|(index, _)| *index == i)
                            .map(|(_, interface)| interface.as_str());
                        Argument::Type(interface.unwrap_or_else(|| rust(ty)))
                    })
                    .collect();
                if let Some(fields) = fields {
                    args.push(Argument::Record {
                        fields: fields
                            .iter()
                            .zip(types.iter().skip(1))
                            .map(|(key, ty)| (key.as_str(), rust(ty)))
                            .collect(),
                    });
                }
                (name, args)
            })
            .collect::<BTreeMap<_, _>>()
    }
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct RustNames {
    pub props: BTreeMap<String, String>,
    pub models: BTreeMap<String, String>,
    pub emits: BTreeMap<String, String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct PublicProperty {
    pub ty: ValueType,
    pub required: bool,
    pub default: Option<String>,
}
impl Component {
    pub fn public_api(&self) -> ComponentApi {
        self.api.clone()
    }
}
impl ComponentApi {
    fn from_setup(setup: &Setup, root: &UiNode) -> Self {
        let field = |k: &String| {
            let p = &setup.interface.properties[k];
            PublicProperty {
                ty: p.ty.clone(),
                required: p.required,
                default: setup.defaults.get(k).cloned(),
            }
        };
        ComponentApi {
            rust_names: None,
            rust_abi: None,
            props: setup
                .interface
                .properties
                .iter()
                .filter(|(_, p)| p.access == Access::Input)
                .map(|(k, _)| (k.clone(), field(k)))
                .collect(),
            models: setup
                .models
                .iter()
                .map(|(k, v)| (k.clone(), field(v)))
                .collect(),
            emits: setup
                .interface
                .events
                .iter()
                .map(|(name, args)| (name.clone(), args.clone()))
                .chain(setup.models.iter().map(|(name, local)| {
                    (
                        format!("update:{name}"),
                        vec![setup.interface.properties[local].ty.clone()],
                    )
                }))
                .collect(),
            exposed: setup
                .exposed
                .iter()
                .map(|(k, v)| (k.clone(), setup.interface.properties[v].ty.clone()))
                .collect(),
            slots: root
                .descendants()
                .into_iter()
                .filter(|n| n.tag == "slot")
                .map(|n| n.attribute("name").unwrap_or("default").to_owned())
                .collect(),
        }
    }
}
impl Component {
    /// Bind statically known references. Platform members and scoped expressions
    /// keep their source expression until a backend resolves its component catalog.
    pub fn resolve_links(&mut self) {
        self.links.clear();
        for node in self.root.descendants() {
            for attr in &node.attributes {
                if !matches!(
                    attr.role,
                    Role::Binding
                        | Role::Event
                        | Role::Model
                        | Role::Condition
                        | Role::Repeat
                        | Role::Class
                        | Role::Style
                ) {
                    continue;
                }
                let name = match (&node.flow, attr.role) {
                    (Flow::For { source, .. }, Role::Repeat) => source.as_str(),
                    _ => attr.value.trim(),
                };
                let target = if attr.role == Role::Model && attr.name.is_empty() {
                    "default"
                } else {
                    &attr.name
                };
                let event = attr.role == Role::Event;
                self.links.push(Link {
                    byte: attr.byte,
                    role: attr.role,
                    target: target.into(),
                    source: name.into(),
                    ty: if event {
                        None
                    } else {
                        self.interface
                            .properties
                            .get(name.trim_start_matches('!'))
                            .map(|p| p.ty.clone())
                    },
                    arguments: if event {
                        self.handlers
                            .get(name)
                            .or_else(|| self.interface.events.get(name))
                            .cloned()
                    } else {
                        None
                    },
                });
            }
            if let Some(Content::Interpolation(name)) = &node.content {
                self.links.push(Link {
                    byte: node.byte,
                    role: Role::Binding,
                    target: "content".into(),
                    source: name.clone(),
                    ty: self.interface.properties.get(name).map(|p| p.ty.clone()),
                    arguments: None,
                });
            }
        }
    }
}
pub trait Backend {
    type Output;
    type Failure;
    fn lower(self, component: Component) -> std::result::Result<Self::Output, Self::Failure>;
}
pub fn compile(src: &str, dir: &Path) -> Result<Component> {
    compile_with_resolver(src, dir, &Resolver::standalone(dir))
}
pub fn compile_with_resolver(src: &str, dir: &Path, resolver: &Resolver) -> Result<Component> {
    let file = ruvue_parser::parse(src).map_err(|e| Error::new(e.offset, e.message))?;
    let offset = |s: &str| s.as_ptr() as usize - src.as_ptr() as usize;
    let mut rust = None;
    let (mut setup, declarations, setup_byte) = if let Some(script) = file.script
        && script.attributes.contains("lang")
        && script.attributes.contains("rust")
    {
        let at = offset(script.body);
        let module = rust::Module::parse(script.attributes, script.body, at, dir, resolver)?;
        let mut setup = Setup::default();
        setup.files.extend(module.external.iter().cloned());
        for (key, t) in &module.props {
            let model = module.models.contains(key);
            if model {
                setup.models.insert(key.clone(), key.clone());
            }
            setup.interface.properties.insert(
                key.clone(),
                Property {
                    ty: rust::value_type(*t),
                    access: if model { Access::Model } else { Access::Input },
                    required: !module.optional.contains(key),
                },
            );
        }
        for (name, (_, args)) in &module.emits {
            setup.interface.events.insert(
                name.clone(),
                args.iter().copied().map(rust::value_type).collect(),
            );
        }
        for key in module.actions.keys() {
            setup.functions.insert(key.clone(), vec![]);
        }
        rust = Some(module);
        (setup, Default::default(), at)
    } else if let Some(script) = file.script {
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
        let at = offset(script.body);
        let (setup, decl) = Setup::parse(script.body, at, dir, resolver)?;
        (setup, decl, at)
    } else {
        Default::default()
    };
    if !file.template.attributes.is_empty() {
        return Err(Error::new(
            offset(file.template.attributes),
            "Template attributes are unsupported",
        ));
    }
    let mut styles = sheets::load(
        src,
        dir,
        &file.styles,
        &setup.style_imports,
        resolver,
        &mut setup.files,
    )?;
    let base = offset(file.template.body);
    let expanded = normalize::expand(file.template.body);
    let xml = expanded.xml.as_str();
    let normalized = normalize::normalize(xml);
    let doc = roxmltree::Document::parse(&normalized).map_err(|e| {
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
        Error::new(
            base + expanded.source(start + col),
            format!("Invalid template syntax ({e})"),
        )
    })?;
    if doc.descendants().any(|n| n.is_pi()) {
        return Err(Error::new(
            base,
            "XML processing instructions are unsupported",
        ));
    }

    let mut root = UiNode::lower(doc.root_element(), xml, base, 0, false).map_err(|mut e| {
        if e.offset >= base {
            e.offset = base + expanded.source(e.offset - base)
        }
        e
    })?;
    fn remap(n: &mut UiNode, base: usize, map: &normalize::Expanded) {
        n.byte = base + map.source(n.byte - base);
        for a in &mut n.attributes {
            a.byte = base + map.source(a.byte - base)
        }
        for child in &mut n.children {
            remap(child, base, map)
        }
    }
    remap(&mut root, base, &expanded);
    // Named package imports are resolved later. Their local names already
    // shadow built-ins even before the resolver knows the concrete path.
    let aliases: BTreeSet<_> = setup
        .component_imports
        .iter()
        .filter_map(|site| site.alias.as_deref())
        .collect();
    elements::normalize_builtins(&mut root, &|name| {
        aliases.contains(name) || rust.as_ref().is_some_and(|m| m.imports.contains_key(name))
    });
    if rust.is_some() {
        rust::branches(&mut root)?;
    }
    sheets::inline(&mut root, &mut styles)?;
    let mut interface = setup.interface.clone();
    interface.slot = root.descendants().iter().any(|n| n.tag == "slot");
    let handlers = setup
        .functions
        .iter()
        .map(|(k, v)| (k.clone(), v.iter().map(|t| t.as_str().into()).collect()))
        .collect();
    let mut api = ComponentApi::from_setup(&setup, &root);
    if let Some(module) = &rust {
        module.publish_names(&mut api)?;
    }
    let mut component = Component {
        rust,
        api,
        imported_apis: BTreeMap::new(),
        links: vec![],
        root,
        styles,
        interface,
        imports: setup.imports.clone(),
        setup,
        declarations,
        setup_byte,
        handlers,
    };
    component.resolve_links();
    Ok(component)
}

pub fn check_handler(key: &str, args: &[String], sig: &[String], at: usize) -> Result<()> {
    if !args.is_empty()
        && (args.len() != sig.len() || args.iter().zip(sig).any(|(a, b)| a != "_" && a != b))
    {
        return Err(Error::new(
            at,
            format!("Event argument type mismatch for {key}"),
        ));
    }
    Ok(())
}
