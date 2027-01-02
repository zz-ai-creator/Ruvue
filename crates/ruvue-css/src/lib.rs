#![doc = include_str!("../README.md")]
use serde::Serialize;
mod css;
pub mod properties;
pub mod font_variants;
pub mod perceptual;
pub mod relative;
#[doc(hidden)]
pub const RELATIVE_GRADIENT_SOURCE: &str = include_str!("relative.rs");
pub use css::{
    CacheStats, Recovery, SheetPrefix, bind_frames, cache_stats, layer_name, marker, parse,
    parse_alignment, parse_flex_flow, sheet, sheet_prefix,
};

#[derive(Debug)]
pub struct Error {
    pub offset: usize,
    pub message: String,
}
impl Error {
    fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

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
    /// The definition can live in a different file from its animation shorthand.
    #[serde(skip)]
    pub origin: Option<std::path::PathBuf>,
    #[serde(skip)]
    pub recover: bool,
    #[serde(skip)]
    pub declaration_base: usize,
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
#[derive(Debug, Clone, Serialize, PartialEq)]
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

#[derive(Debug, Clone, Serialize, PartialEq)]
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

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FontRule {
    pub family: String,
    pub urls: Vec<String>,
    pub weight: (u16, u16),
}

#[derive(Debug, Clone, Serialize)]
pub struct StyleRule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_face: Option<Box<FontRule>>,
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
    /// Owner of an embedded style block, independent of selector scoping and external CSS imports.
    #[serde(skip)]
    pub component_source: Option<std::sync::Arc<std::path::PathBuf>>,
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
