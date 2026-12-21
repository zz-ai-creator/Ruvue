//! Backend-independent component frontend. Offsets are UTF-8 bytes in the source file.
pub use ruvue_view::{events, web};
pub mod event_binding;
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
    "navigator",
    "takeWebError",
    "takeResult",
];
pub const SETUP_RUNTIME: &str = concat!(include_str!("setup.js"), "\n", include_str!("bridge.js"));
/// Public element vocabulary for native templates and tooling.
pub const TAGS: &[&str] = &[
    "window",
    "switch",
    "div",
    "button",
    "text",
    "input",
    "textarea",
    "label",
    "dialog",
    "svg",
    "surface",
    "img",
    "span",
    "p",
    "br",
    "hr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "a",
    "form",
    "select",
    "option",
    "progress",
    "canvas",
    "drawing",
    "nav",
    "strong",
    "b",
    "section",
    "article",
    "main",
    "aside",
    "header",
    "footer",
    "em",
    "i",
    "u",
    "ins",
    "small",
    "mark",
    "code",
    "kbd",
    "samp",
    "var",
    "cite",
    "abbr",
    "time",
    "data",
    "dfn",
    "figure",
    "figcaption",
    "blockquote",
    "address",
    "hgroup",
    "dl",
    "dt",
    "dd",
    "search",
    "ul",
    "ol",
    "li",
    "fieldset",
    "details",
    "summary",
    "legend",
    "output",
];

/// Layout primitives eligible for a literal HTML popover on a standalone box.
/// The backend additionally rejects roots, choice controls and anchored dialogs.
pub fn popover_box(layout: &str) -> bool {
    matches!(layout, "div" | "text" | "button")
}

/// Keep source identity for CSS. This maps only the layout primitive.
pub fn layout_tag(tag: &str) -> &str {
    match tag {
        "strong" | "b" | "em" | "i" | "u" | "ins" | "small" | "mark" | "code" | "kbd" | "samp"
        | "var" | "cite" | "abbr" | "time" | "data" | "dfn" => "span",
        "figure" | "figcaption" | "blockquote" | "address" | "hgroup" | "dl" | "dt" | "dd"
        | "search" | "ul" | "ol" | "li" | "fieldset" | "legend" | "output" => "div",
        "summary" => "button",
        "details" => "div",
        "nav" | "section" | "article" | "main" | "aside" | "header" | "footer" => "div",
        _ => tag,
    }
}

/// HTML editor dimensions expressed in rows or character columns.
pub fn intrinsic_count(tag: &str, key: &str) -> bool {
    matches!(
        (tag, key),
        ("input", "size") | ("textarea", "rows" | "cols")
    )
}

/// Literal attributes preserved for CSS matching or source inspection.
pub fn metadata_attribute(tag: &str, key: &str) -> bool {
    (key == "title" && tag != "window")
        || key.starts_with("data-")
        || matches!(
            (tag, key),
            ("input" | "button", "type")
                | ("time" | "ins", "datetime")
                | ("data", "value")
                | ("blockquote" | "ins", "cite")
        )
}

// Component imports take precedence even when their name differs from a
// built-in by case alone. Never lowercase prop names or binding expressions.
fn normalize_builtins(n: &mut UiNode, imported: &impl Fn(&str) -> bool) {
    let lower = n.tag.to_ascii_lowercase();
    // PascalCase names can be registered primitives even without imports.
    let pascal =
        n.tag.starts_with(char::is_uppercase) && n.tag.chars().any(|c| c.is_ascii_lowercase());
    if !pascal && !imported(&n.tag) && TAGS.contains(&lower.as_str()) {
        n.tag = lower;
        n.source_tag.clone_from(&n.tag);
        if n.tag == "svg" {
            return;
        }
        for a in &mut n.attributes {
            if !matches!(a.role, Role::Literal | Role::Binding) || a.name.starts_with("v-") {
                continue;
            }
            a.name.make_ascii_lowercase();
            match a.name.as_str() {
                "classname" => a.name = "class".into(),
                "htmlfor" if n.tag == "label" => a.name = "for".into(),
                "arialabel" => a.name = "aria-label".into(),
                "ariadescription" => a.name = "aria-description".into(),
                "ariahidden" => a.name = "aria-hidden".into(),
                "ariacurrent" => a.name = "aria-current".into(),
                _ => {}
            }
            if a.role == Role::Binding {
                a.spelling = format!(":{}", a.name);
                match a.name.as_str() {
                    "class" => a.role = Role::Class,
                    "style" => a.role = Role::Style,
                    _ => {}
                }
            } else {
                a.spelling.clone_from(&a.name);
                if matches!(
                    a.name.as_str(),
                    "dir"
                        | "role"
                        | "type"
                        | "aria-checked"
                        | "aria-hidden"
                        | "aria-current"
                        | "aria-pressed"
                        | "aria-selected"
                        | "aria-expanded"
                        | "aria-invalid"
                        | "aria-disabled"
                        | "aria-required"
                        | "aria-modal"
                        | "aria-orientation"
                        | "aria-haspopup"
                        | "tab-boundary"
                ) || matches!(
                    a.name.as_str(),
                    "autofocus"
                        | "checked"
                        | "disabled"
                        | "required"
                        | "readonly"
                        | "selected"
                        | "hidden"
                ) && a.value.eq_ignore_ascii_case(&a.name)
                {
                    a.value.make_ascii_lowercase();
                }
            }
        }
    }
    for child in &mut n.children {
        normalize_builtins(child, imported);
    }
}

mod flow;
pub use flow::Flow;
mod css;
pub mod css_diagnostics;
pub mod font_variants;
pub mod native;
/// Shared CSS color expressions for feature queries and native painting.
pub mod perceptual;
mod resolver;
mod sheets;
pub use css::{
    CacheStats as StylesheetCacheStats, cache_stats as stylesheet_cache_stats,
    parse as parse_stylesheet, parse_alignment, parse_flex_flow,
};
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
pub use template::slot_condition;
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
#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum Measure {
    /// CSS grid lines are one-based. Each backend owns its index conversion.
    GridPlacement {
        start: u16,
        span: u16,
    },
    Px(f64),
    Percent(f64),
    Number(f64),
    Ms(f64),
    Token(String),
    Color(String),
    Keyword(String),
}
impl Measure {
    fn parse(v: &str) -> Self {
        for (unit, make) in [
            ("px", Self::Px as fn(f64) -> Self),
            ("%", Self::Percent),
            ("ms", Self::Ms),
            ("", Self::Number),
        ] {
            if let Some(n) = v
                .strip_suffix(unit)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|n| n.is_finite())
            {
                return make(n);
            }
        }
        if let Some(t) = v.strip_prefix("var(--").and_then(|v| v.strip_suffix(')')) {
            Self::Token(t.into())
        } else if v.starts_with('#') {
            Self::Color(v.into())
        } else {
            Self::Keyword(v.into())
        }
    }
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum Domain {
    Layout,
    Grid,
    Paint,
    Motion,
    Theme,
}
/// One property at one normalized time, with its original CSS location.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FrameDeclaration {
    pub offset: f64,
    pub name: String,
    pub source: String,
    pub byte: usize,
}

/// Inclusive lower/upper bounds for logical height, width-to-height ratio and resolution (dppx).
#[derive(Debug, Clone, Copy, Serialize, Default, PartialEq)]
pub struct ViewportRanges(pub [[Option<f32>; 2]; 3]);
impl ViewportRanges {
    pub fn empty(&self) -> bool {
        self.0 == [[None; 2]; 3]
    }
    pub fn matches(&self, values: [f32; 3]) -> bool {
        self.0
            .iter()
            .zip(values)
            .all(|([lo, hi], v)| lo.is_none_or(|x| v >= x) && hi.is_none_or(|x| v <= x))
    }
}

/// A definition stays distinct until the active media and layer are known.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Keyframes {
    pub name: String,
    pub frames: Vec<FrameDeclaration>,
    pub media: Option<(bool, f32)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_upper: Option<f32>,
    pub reduced_motion: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefers_dark: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landscape: Option<bool>,
    #[serde(default, skip_serializing_if = "ViewportRanges::empty")]
    pub viewport_ranges: ViewportRanges,
    pub layer: Vec<String>,
    pub byte: usize,
}
#[derive(Debug, Clone, Serialize)]
pub struct PropertyRegistration {
    pub syntax: String,
    pub inherits: bool,
    pub initial: String,
}

impl PropertyRegistration {
    pub fn compute(&self, value: &str) -> Option<String> {
        css::typed_scalar(&self.syntax, value)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Declaration {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration: Option<PropertyRegistration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keyframes: Option<Vec<Keyframes>>,
    pub important: bool,
    pub name: String,
    pub domain: Domain,
    pub value: Measure,
    pub byte: usize,
    #[serde(skip)]
    pub source: String,
}
impl Declaration {
    fn new(name: &str, value: &str, byte: usize) -> Self {
        let domain = match name {
            "position" | "top" | "right" | "bottom" | "left" | "aspect-ratio" | "display"
            | "gap" | "row-gap" | "column-gap" | "order" | "width" | "height" | "spacing" => {
                Domain::Layout
            }
            "animation" | "transition" | "transform" | "translate" | "rotate" | "scale"
            | "transform-origin" => Domain::Motion,
            _ if name.starts_with("animation-")
                || name.starts_with("transition-")
                || name.starts_with("offset-") =>
            {
                Domain::Motion
            }
            "color-scheme" => Domain::Theme,
            _ if [
                "flex", "margin", "padding", "min-", "max-", "align-", "justify-", "grid-",
            ]
            .iter()
            .any(|s| name.starts_with(s)) =>
            {
                Domain::Layout
            }
            _ => Domain::Paint,
        };
        Self {
            important: false,
            registration: None,
            keyframes: None,
            name: name.into(),
            domain,
            value: Measure::parse(value),
            source: value.into(),
            byte,
        }
    }
    pub fn layout_grid(&self) -> bool {
        self.domain == Domain::Grid
    }
}
pub type CssWarnings =
    std::sync::Arc<std::sync::Mutex<std::collections::BTreeSet<(usize, String)>>>;

#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CssScope {
    pub root: String,
    pub limit: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StyleRule {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starting: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub css_scope: Option<CssScope>,
    /// Boundary markers enter (true) or leave (false) a CSS scope.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope_boundary: Option<bool>,
    /// Number of local selector compounds before an explicit scope escape.
    pub local_prefix: Option<usize>,
    pub layer: Vec<String>,
    #[serde(skip)]
    pub layer_rank: usize,
    #[serde(skip)]
    pub default_rule: bool,
    /// Shared by rules from one direct style src. Report each failed value once across UI states.
    #[serde(skip)]
    pub css_warnings: Option<CssWarnings>,
    /// Virtual source base added to declaration bytes during backend linking.
    #[serde(skip)]
    pub declaration_base: usize,
    pub scope: Option<usize>,
    pub origin: Option<std::path::PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media: Option<(bool, f32)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_upper: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reduced_motion: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefers_dark: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landscape: Option<bool>,
    #[serde(default, skip_serializing_if = "ViewportRanges::empty")]
    pub viewport_ranges: ViewportRanges,
    pub byte: usize,
    pub class: String,
    pub values: Vec<Declaration>,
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
        self.name.strip_suffix(".once").unwrap_or(&self.name)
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
    /// Original tag before lowering native controls into layout primitives.
    #[serde(skip)]
    pub source_tag: String,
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
            scopes: vec![0],
            source_tag: tag.clone(),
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
    pub version: u32,
    pub inputs: BTreeMap<String, ruvue_view::Type>,
    pub events: BTreeMap<String, Vec<ruvue_view::Type>>,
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
    normalize_builtins(&mut root, &|name| {
        setup.imports.contains_key(name)
            || rust.as_ref().is_some_and(|m| m.imports.contains_key(name))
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
