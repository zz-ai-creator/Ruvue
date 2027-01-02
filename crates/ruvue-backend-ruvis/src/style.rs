//! Lower scoped class rules to checked Ruvis style assignments at compile time.
use ruvue_compiler::{Role, UiNode};
use ruvue_css::{Declaration, StyleRule};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

type Error = (usize, String);
#[derive(Debug, Default, Serialize, Clone, PartialEq)]
pub(crate) struct Style {
    #[serde(skip)]
    animation_input: Option<std::sync::Arc<motion::AnimationInput>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) important: Vec<String>,
    #[serde(skip)]
    variables: BTreeMap<String, Vec<ruvue_view::binary::scalar::CssStep>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) measures: Vec<(String, Vec<ruvue_view::binary::scalar::CssStep>)>,
    #[serde(skip)]
    pub(crate) contents: bool,
    pub(crate) layout: BTreeMap<String, String>,
    #[serde(skip)]
    pub(crate) origins: Option<Arc<Vec<(String, usize)>>>,
    #[serde(skip)]
    // Winning direction, wrap and line-count sources. Use one-based offsets
    // so a missing longhand costs no extra allocation or discriminant.
    flex_sources: [usize; 3],
    #[serde(skip)]
    computed_lengths: BTreeMap<String, String>,
    #[serde(skip)]
    viewport: BTreeMap<String, (Length, bool)>,
    #[serde(skip)]
    comparisons: BTreeMap<String, (u8, Vec<Length>)>,
    rem: Option<f32>,
    basis: [Option<Length>; 2],
    content: [Option<Length>; 2],
    effects: effects::Effects,
    background: Option<u32>,
    propagate_body: bool,
    themed_button: bool,
    pub(crate) cursor: Option<String>,
    pub(crate) selectable: Option<bool>,
    pub(crate) overscroll: [u8; 2],
    pub(crate) visibility: Option<bool>,
    pub(crate) hide_scrollbars: bool,
    pub(crate) pointer_excluded: bool,
    // TRBL bits for native controls with a split stroke and inner inset.
    pub(crate) editor_rows: Option<(u16, bool)>,
    pub(crate) ua_inset: u8,
    pub(crate) relative_background: Option<String>,
    #[serde(skip)]
    pub(crate) background_url_byte: usize,
    pub(crate) box_media: u8,
    pub(crate) input_columns: Option<u16>,
    #[serde(default)]
    pub underline_style: Option<(bool, Option<u32>)>,
    #[serde(default)]
    pub(crate) compositing_hint: bool,
    pub(crate) range_vertical: bool,
    pub(crate) plain_control: bool,
    plain_select: bool,
    pub(crate) transition: u64,
    #[serde(skip)]
    outline: Outline,
    pub(crate) hide_outline: bool,
    pub(crate) inset_outline: Option<(f32, String)>,
    pub(crate) outer_outline: Option<(f32, String)>,
    pub(crate) inset_shadows: Vec<(f32, String)>,
    pub(crate) outline_offset: Option<f32>,
    pub(crate) typography: typography::Typography,
    #[serde(skip)]
    pub(crate) text_case: u8,
    radii: [f32; 4],
    image_radius: Option<f32>,
    object_fit: Option<String>,
    object_position: Option<[f32; 2]>,
    border: Option<String>,
    sides: [Option<String>; 4],
    pub(crate) visible_overflow: [bool; 2],
    pub(crate) shadows: Vec<String>,
    pub(crate) scroll: [bool; 2],
    pub(crate) families: Vec<String>,
    pub language: Option<String>,
    // HTML directionality survives independent CSS direction overrides.
    pub(crate) html_rtl: bool,
    line: Option<f32>,
    #[serde(skip)]
    line_factor: Option<f32>,
    align: Option<String>,
    pub(crate) resize: u8,
    wrap: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    overline: bool,
    pub(crate) inline_direction: Option<bool>,
    pub(crate) inline_text: bool,
    #[serde(skip)]
    pub(crate) implicit_inline_text: bool,
    pub(crate) inline_middle: bool,
    // 0 normal, then LTR/RTL pairs for isolate, override and isolate-override.
    pub(crate) inline_bidi: u8,
    pub(crate) paragraph: Option<ruvue_view::binary::Paragraph>,
    pub(crate) runs: Vec<RunPaint>,
    white_space: Option<bool>,
    pub(crate) preserve_spaces: bool,
    #[serde(skip)]
    fixed_table: bool,
    #[serde(skip)]
    collapsed_table: bool,
    #[serde(skip)]
    pub(crate) atomic_inline: bool,
    ellipsis: bool,
    pub(crate) scheme: Option<String>,
    alpha: Option<u32>,
    text_alpha: Option<u32>,
    placeholder: Option<String>,
    pub(crate) local_color: bool,
    color: Option<u32>,
    size: Option<f32>,
    weight: Option<u16>,
    #[serde(skip)]
    paths: std::collections::BTreeSet<String>,
    #[serde(skip)]
    scope_hops: BTreeMap<(Option<usize>, ruvue_css::CssScope), usize>,
    #[serde(skip)]
    token_hash: u64,
    tokens: Arc<BTreeMap<String, String>>,
}

fn direction(v: &str) -> Option<String> {
    match v {
        "ltr" => Some("ui::taffy::Direction::Ltr".into()),
        "rtl" => Some("ui::taffy::Direction::Rtl".into()),
        _ => None,
    }
}
// Split only top-level CSS values. Spaces inside calc() belong to the same edge.
fn logical_pair(value: &str) -> Option<(&str, &str)> {
    let [a, b] = css_components::<2>(value)?;
    Some((a, if b.is_empty() { a } else { b }))
}

fn css_components<const N: usize>(value: &str) -> Option<[&str; N]> {
    let mut parser = cssparser::Parser::new(value);
    let mut parts = [""; N];
    for (i, part) in parts.iter_mut().enumerate() {
        parser.skip_whitespace();
        if parser.is_exhausted() {
            return (i != 0).then_some(parts);
        }
        let start = parser.position();
        if matches!(parser.next().ok()?, cssparser::Token::Function(_)) {
            parser
                .parse_nested_block(|q| {
                    while q.next().is_ok() {}
                    Ok::<_, cssparser::ParseError<()>>(())
                })
                .ok()?;
        }
        *part = parser.slice_from(start);
    }
    parser.is_exhausted().then_some(parts)
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Outline {
    width: Option<f32>,
    color: Option<String>,
    line: Option<OutlineLine>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum OutlineLine {
    None,
    Solid,
    Auto,
}

fn edge_color(v: &str, dark: bool) -> Option<Option<String>> {
    if v.eq_ignore_ascii_case("currentcolor") {
        return Some(None);
    }
    if let Some(pair) = v
        .strip_prefix("light-dark(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (a, b) = pair.split_once(',')?;
        let (a, b) = (ink(a.trim())?, ink(b.trim())?);
        return Some(Some(if dark { b } else { a }));
    }
    ink(v).map(Some)
}
impl Outline {
    fn width(v: &str) -> Option<f32> {
        match v {
            "thin" => Some(1.),
            "medium" => Some(3.),
            "thick" => Some(5.),
            _ => px(v),
        }
    }
    fn parse(v: &str, dark: bool) -> Option<Self> {
        let mut result = Self::default();
        let mut color = false;
        for part in css_components::<3>(v)?
            .into_iter()
            .filter(|p| !p.is_empty())
        {
            let lower = part.to_ascii_lowercase();
            match lower.as_str() {
                "solid" | "none" | "auto" if result.line.is_none() => {
                    result.line = Some(match lower.as_str() {
                        "solid" => OutlineLine::Solid,
                        "auto" => OutlineLine::Auto,
                        _ => OutlineLine::None,
                    });
                }
                _ if result.width.is_none() && Self::width(&lower).is_some() => {
                    result.width = Self::width(&lower)
                }
                _ if !color => {
                    result.color = edge_color(part, dark)?;
                    color = true;
                }
                _ => return None,
            }
        }
        result.line.get_or_insert(OutlineLine::None);
        Some(result)
    }
}

fn number(s: &str) -> Option<f32> {
    s.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.)
}
fn signed_px(s: &str) -> Option<f32> {
    if let Some(n) = s.strip_prefix('-') {
        Some(-px(n)?)
    } else {
        px(s)
    }
}
fn px(s: &str) -> Option<f32> {
    if number(s) == Some(0.) {
        Some(0.)
    } else {
        number(s.strip_suffix("px")?)
    }
}
fn length(s: &str, auto: bool) -> Option<String> {
    if auto && s == "auto" {
        return Some("auto()".into());
    }
    if let Some(n) = s.strip_suffix('%') {
        return Some(format!("percent({:?})", number(n)? / 100.));
    }
    Some(format!("length({:?})", px(s)?))
}
fn signed(s: &str, allow: bool) -> Option<String> {
    if allow && let Some(rest) = s.strip_prefix('-') {
        if let Some(n) = rest.strip_suffix('%') {
            return Some(format!("percent({:?})", -number(n)? / 100.));
        }
        return Some(format!("length({:?})", -px(rest)?));
    }
    length(s, allow)
}
// Dimension keywords are not valid for margins, insets or padding.
// Taffy resolves them for preferred sizes and flex bases, not min/max bounds.
fn intrinsic(s: &str) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    let s = lower.as_str();
    let ctor = match s {
        "min-content" => "min_content()".to_string(),
        "max-content" => "max_content()".to_string(),
        "fit-content" => "fit_content()".to_string(),
        "stretch" => "stretch()".to_string(),
        _ => {
            let limit = s.strip_prefix("fit-content(")?.strip_suffix(')')?;
            let limit = limit.trim();
            if let Some(n) = limit.strip_suffix('%') {
                format!("fit_content_percent({:?})", number(n)? / 100.)
            } else {
                format!("fit_content_px({:?})", px(limit)?)
            }
        }
    };
    Some(format!("Dimension::{ctor}"))
}
fn dimension(s: &str) -> Option<String> {
    length(s, true).or_else(|| intrinsic(s))
}
fn track(s: &str, allow_fr: bool) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    let s = lower.as_str();
    match s {
        "min-content" => return Some("min_content()".into()),
        "max-content" => return Some("max_content()".into()),
        _ => {}
    }
    if let Some(n) = s.strip_suffix("fr").filter(|_| allow_fr) {
        return Some(format!("fr({:?})", number(n)?));
    }
    length(s, true)
}
pub(crate) mod grid;
#[derive(Default)]
struct Shadows {
    motion: Vec<([f32; 4], u32)>,
    outer: Vec<String>,
    inset: Vec<(f32, String)>,
}

fn box_shadows(s: &str, dark: bool, current: u32) -> Option<Shadows> {
    parse_shadows(s, dark, current, false)
}
fn parse_shadows(s: &str, dark: bool, current: u32, filter: bool) -> Option<Shadows> {
    let foreground = (current >> 8, current as u8);
    if s.eq_ignore_ascii_case("none") {
        return Some(Shadows::default());
    }
    let mut input = cssparser::Parser::new(s);
    let mut result = Shadows::default();
    input
        .parse_comma_separated(|layer| {
            let error = cssparser::ParseError::<()>::unexpected_token;
            let mut inset = layer
                .try_parse(|p| p.expect_ident_matching("inset"))
                .is_ok();
            let mut lengths = Vec::new();
            let mut color = None;
            let mut color_after_lengths = false;
            while !layer.is_exhausted() {
                layer.skip_whitespace();
                let start = layer.position();
                if layer
                    .try_parse(|p| p.expect_ident_matching("inset"))
                    .is_ok()
                {
                    if inset {
                        return Err(error());
                    }
                    inset = true;
                    // Inset may flank the color or the length group, but
                    // cannot split the contiguous length sequence.
                    color_after_lengths = !lengths.is_empty();
                    continue;
                }
                if layer
                    .try_parse(|p| p.expect_ident_matching("currentcolor"))
                    .is_ok()
                {
                    if color.is_some() {
                        return Err(error());
                    }
                    color_after_lengths = !lengths.is_empty();
                    color = Some(foreground);
                } else if layer
                    .try_parse(|p| p.expect_function_matching("light-dark"))
                    .is_ok()
                {
                    let pair = layer.parse_nested_block(|pair| {
                        pair.parse_comma_separated(perceptual::parse_literal)
                    })?;
                    if pair.len() != 2 || color.is_some() {
                        return Err(error());
                    }
                    color_after_lengths = !lengths.is_empty();
                    color = Some(pair[usize::from(dark)]);
                } else if let Ok((rgb, alpha)) = layer.try_parse(perceptual::parse_component) {
                    if color.is_some() {
                        return Err(error());
                    }
                    color_after_lengths = !lengths.is_empty();
                    color = Some((rgb, alpha));
                } else {
                    if color_after_lengths {
                        return Err(error());
                    }
                    layer.next()?;
                    let raw = layer.slice_from(start);
                    let n = if let Some(v) = raw.strip_prefix('-') {
                        -px(v).ok_or_else(error)?
                    } else {
                        px(raw).ok_or_else(error)?
                    };
                    if lengths.len() == 4 || (lengths.len() == 2 && n < 0.) {
                        return Err(error());
                    }
                    lengths.push(n);
                }
            }
            if lengths.len() < 2 || (filter && (inset || lengths.len() > 3)) {
                return Err(error());
            }
            lengths.resize(4, 0.);
            let (rgb, alpha) = color.unwrap_or(foreground);
            let rgba = (rgb << 8) | u32::from(alpha);
            let color = if alpha == 255 {
                format!("ui::Ink::Rgb({rgb})")
            } else {
                format!("ui::Ink::Rgba({rgba})")
            };
            if inset {
                if lengths[..3] == [0.; 3] && lengths[3] == 0. {
                    return Ok(());
                }
                if lengths[..3] != [0.; 3] || lengths[3] < 0. {
                    return Err(error());
                }
                result.inset.push((lengths[3], color));
                return Ok(());
            }
            result
                .motion
                .push(([lengths[0], lengths[1], lengths[2], lengths[3]], rgba));
            result.outer.push(format!(
                "ui::Shadow{{x:{:?},y:{:?},blur:{:?},spread:{:?},color:{}}}",
                lengths[0], lengths[1], lengths[2], lengths[3], color
            ));
            Ok(())
        })
        .ok()?;
    Some(result)
}

// Compute the element and pseudo-element custom properties separately.
// Inherited variables are already computed in the originating scope.
type Registrations<'a> = BTreeMap<&'a str, &'a ruvue_css::PropertyRegistration>;

fn apply_tokens<'a>(
    tokens: &mut Arc<BTreeMap<String, String>>,
    inherited: Option<&BTreeMap<String, String>>,
    declarations: impl Iterator<Item = &'a Declaration>,
    registrations: &Registrations<'_>,
) -> bool {
    let mut defaults = BTreeMap::new();
    for (&name, reg) in registrations {
        let default = if reg.inherits {
            inherited.and_then(|m| m.get(name))
        } else {
            None
        }
        .unwrap_or(&reg.initial);
        defaults.insert(name, default);
        if tokens.get(name) != Some(default) {
            Arc::make_mut(tokens).insert(name.to_owned(), default.clone());
        }
    }
    let mut locals = Vec::new();
    for d in declarations.filter(|d| d.name.starts_with("--")) {
        locals.push(d.name.as_str());
        let value = d.source.trim();
        let map = Arc::make_mut(tokens);
        let registration = registrations.get(d.name.as_str());
        if value.eq_ignore_ascii_case("initial")
            || (value.eq_ignore_ascii_case("unset") && registration.is_some_and(|r| !r.inherits))
        {
            if let Some(reg) = registration {
                map.insert(d.name.clone(), reg.initial.clone());
            } else {
                map.remove(&d.name);
            }
        } else if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") {
            if let Some(v) = inherited
                .and_then(|m| m.get(&d.name))
                .or_else(|| registration.map(|r| &r.initial))
            {
                map.insert(d.name.clone(), v.clone());
            } else {
                map.remove(&d.name);
            }
        } else {
            map.insert(d.name.clone(), d.source.clone());
        }
    }
    if locals.is_empty() {
        return !registrations.is_empty();
    }
    values::compute_tokens(Arc::make_mut(tokens), &locals, registrations, &defaults);
    true
}

// After variable substitution, reject known type/arity mismatches. Preserve
// diagnostics for valid length units or functions without renderer support.
fn invalid_box_value(key: &str, v: &str) -> bool {
    if !(dimension_property(key) || box_property(key)) {
        return false;
    }
    let count = match key {
        "padding" | "margin" | "inset" => 4,
        "gap" | "padding-inline" | "padding-block" | "margin-inline" | "margin-block"
        | "inset-inline" | "inset-block" => 2,
        _ => 1,
    };
    let Some(parts) = css_components::<4>(v) else {
        return true;
    };
    let signed = key.starts_with("margin")
        || key.starts_with("inset")
        || matches!(key, "left" | "right" | "top" | "bottom");
    for (i, part) in parts.into_iter().take_while(|p| !p.is_empty()).enumerate() {
        if i >= count || color(part).is_some() || values::incompatible_length(part) {
            return true;
        }
        let mut parser = cssparser::Parser::new(part);
        match parser.next() {
            Ok(cssparser::Token::Dimension { value, .. }) if !signed && *value < 0. => return true,
            Ok(cssparser::Token::Percentage { unit_value, .. }) if !signed && *unit_value < 0. => {
                return true;
            }
            Ok(cssparser::Token::Ident(word)) => {
                let valid = match word.to_ascii_lowercase().as_str() {
                    "auto" => signed || dimension_property(key) && !key.starts_with("max-"),
                    "none" => key.starts_with("max-"),
                    "normal" => key.ends_with("gap"),
                    "min-content"
                    | "max-content"
                    | "fit-content"
                    | "stretch"
                    | "contain"
                    | "-webkit-fill-available"
                    | "available" => dimension_property(key),
                    "inherit" | "initial" | "unset" | "revert" | "revert-layer" => part == v,
                    _ => false,
                };
                if !valid {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn dimension_property(key: &str) -> bool {
    matches!(
        key,
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height"
    )
}

fn layout_defaults(key: &str) -> (&'static str, &'static [&'static str]) {
    match key {
        "grid" => (
            "none",
            &[
                "grid_template_columns",
                "grid_template_column_names",
                "grid_template_rows",
                "grid_template_row_names",
                "grid_template_areas",
                "grid_auto_flow",
                "grid_auto_columns",
                "grid_auto_rows",
            ],
        ),
        "grid-template" => (
            "none",
            &[
                "grid_template_columns",
                "grid_template_column_names",
                "grid_template_rows",
                "grid_template_row_names",
                "grid_template_areas",
            ],
        ),
        "grid-template-columns" => (
            "none",
            &["grid_template_columns", "grid_template_column_names"],
        ),
        "grid-template-rows" => ("none", &["grid_template_rows", "grid_template_row_names"]),
        "grid-template-areas" => ("none", &["grid_template_areas"]),
        "grid-auto-flow" => ("row", &["grid_auto_flow"]),
        "grid-auto-rows" => ("auto", &["grid_auto_rows"]),
        "grid-auto-columns" => ("auto", &["grid_auto_columns"]),
        "grid-area" => (
            "auto",
            &[
                "grid_row.start",
                "grid_row.end",
                "grid_column.start",
                "grid_column.end",
            ],
        ),
        "grid-column" => ("auto", &["grid_column.start", "grid_column.end"]),
        "grid-row" => ("auto", &["grid_row.start", "grid_row.end"]),
        "grid-row-start" => ("auto", &["grid_row.start"]),
        "grid-row-end" => ("auto", &["grid_row.end"]),
        "grid-column-start" => ("auto", &["grid_column.start"]),
        "grid-column-end" => ("auto", &["grid_column.end"]),
        "place-content" => ("normal", &["align_content", "justify_content"]),
        "place-items" => ("normal", &["align_items", "justify_items"]),
        "place-self" => ("auto", &["align_self", "justify_self"]),
        "align-content" => ("normal", &["align_content"]),
        "justify-content" => ("normal", &["justify_content"]),
        "align-items" => ("normal", &["align_items"]),
        "justify-items" => ("normal", &["justify_items"]),
        "align-self" => ("auto", &["align_self"]),
        "justify-self" => ("auto", &["justify_self"]),
        "flex" => ("0 1 auto", &["flex_grow", "flex_shrink", "flex_basis"]),
        "flex-flow" => ("row nowrap", &["flex_direction", "flex_wrap"]),
        "flex-direction" => ("row", &["flex_direction"]),
        "flex-wrap" => ("nowrap", &["flex_wrap"]),
        "flex-basis" => ("auto", &["flex_basis"]),
        "flex-grow" => ("0", &["flex_grow"]),
        "flex-shrink" => ("1", &["flex_shrink"]),
        "aspect-ratio" => ("auto", &["aspect_ratio"]),
        "contain" => ("none", &["contain"]),
        _ => ("", &[]),
    }
}

const CORNERS: [&str; 4] = [
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-right-radius",
    "border-bottom-left-radius",
];

fn rollback_components(key: &str) -> bool {
    box_property(key)
        || edges::property(key)
        || corner_radius(key)
        || !layout_defaults(key).1.is_empty()
}

fn layout_longhands(key: &str) -> &'static [&'static str] {
    match key {
        "place-items" => &["align-items", "justify-items"],
        "place-content" => &["align-content", "justify-content"],
        "place-self" => &["align-self", "justify-self"],
        "flex-flow" => &["flex-direction", "flex-wrap"],
        "flex" => &["flex-grow", "flex-shrink", "flex-basis"],
        "border-radius" => &CORNERS,
        "grid-area" => &[
            "grid-row-start",
            "grid-row-end",
            "grid-column-start",
            "grid-column-end",
        ],
        "grid-row" => &["grid-row-start", "grid-row-end"],
        "grid-column" => &["grid-column-start", "grid-column-end"],
        "grid" => &[
            "grid-template-rows",
            "grid-template-columns",
            "grid-template-areas",
            "grid-auto-flow",
            "grid-auto-rows",
            "grid-auto-columns",
        ],
        "grid-template" => &[
            "grid-template-rows",
            "grid-template-columns",
            "grid-template-areas",
        ],
        _ => &[],
    }
}

fn box_path(key: &str) -> String {
    match key {
        "top" | "left" | "bottom" | "right" => format!("inset.{key}"),
        "column-gap" => "gap.width".into(),
        "row-gap" => "gap.height".into(),
        _ => key.replace('-', "."),
    }
}
fn box_property(key: &str) -> bool {
    spacing_property(key)
        || matches!(key, "left" | "top" | "right" | "bottom" | "inset")
        || key.starts_with("inset-")
}

fn spacing_property(key: &str) -> bool {
    matches!(key, "gap" | "row-gap" | "column-gap" | "margin" | "padding")
        || matches!(
            key.split_once('-'),
            Some((
                "margin" | "padding",
                "left"
                    | "right"
                    | "top"
                    | "bottom"
                    | "inline"
                    | "block"
                    | "inline-start"
                    | "inline-end"
                    | "block-start"
                    | "block-end"
            ))
        )
}

// Only reset properties whose unset value is implemented on this node.
// An unsupported declaration must retain its original recovery diagnostic.
fn corner_radius(key: &str) -> bool {
    matches!(
        key,
        "border-radius"
            | "border-top-left-radius"
            | "border-top-right-radius"
            | "border-bottom-left-radius"
            | "border-bottom-right-radius"
            | "border-start-start-radius"
            | "border-start-end-radius"
            | "border-end-start-radius"
            | "border-end-end-radius"
    )
}

fn has_computed_reset(key: &str, node: &UiNode, features: crate::RendererFeatures) -> bool {
    match key {
        "word-spacing" | "word-break" | "overflow-wrap" | "word-wrap" | "line-break" => {
            features.paragraph_style
        }
        "cursor" => true,
        "user-select" => features.editor_selectable || !crate::elements::is_editor(node),
        "pointer-events" => features.pointer_events,
        "visibility" => features.visibility,
        "overscroll-behavior" | "overscroll-behavior-x" | "overscroll-behavior-y" => {
            features.scroll_axes
        }
        k if spacing_property(k) => node.tag != "text" || !k.ends_with("gap"),
        "inset" => true,
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height" => !node.root,
        "background" | "background-color" => true,
        "box-shadow" => node.tag != "text",
        k if corner_radius(k) || edges::property(k) => true,
        "background-image" => node.tag != "text",
        "mask-image" | "mask" => node.tag != "window",
        "inset-inline" | "inset-inline-start" | "inset-inline-end" | "inset-block"
        | "inset-block-start" | "inset-block-end" | "left" | "top" | "bottom" | "right"
        | "color" | "opacity" | "font" | "font-size" | "font-family" | "font-weight"
        | "font-style" | "line-height" | "text-align" | "letter-spacing" | "text-transform" => true,
        _ => false,
    }
}

fn placeholder_opacity(v: &str) -> Option<f32> {
    let (raw, scale) = v.strip_suffix('%').map_or((v, 1.), |p| (p, 100.));
    let value = raw.parse::<f32>().ok()?;
    value.is_finite().then(|| (value / scale).clamp(0., 1.))
}

fn ink(s: &str) -> Option<String> {
    if let Some(c) = rgba(s) {
        return Some(format!("ui::Ink::Rgba({c})"));
    }
    Some(format!("ui::Ink::Rgb({})", rgb(s)?))
}
fn color(s: &str) -> Option<(u32, u8)> {
    perceptual::parse(s)
}
fn rgba(s: &str) -> Option<u32> {
    let (rgb, a) = color(s)?;
    (a < 255).then_some((rgb << 8) | u32::from(a))
}
fn rgb(s: &str) -> Option<u32> {
    let (rgb, a) = color(s)?;
    (a == 255).then_some(rgb)
}
mod composite;
mod defaults;
mod edges;
mod effects;
mod inline;
mod layers;
mod motion;
use ruvue_css::perceptual;
mod typography;
// Quantize the 40/3 px UA control font to the 1/64 px layout grid.
const CONTROL_SIZE: f32 = 853. / 64.;
use ruvue_view::binary::RunPaint;
pub(crate) mod measures;
mod values;
#[cfg(test)]
mod variants_tests;
use values::Length;
pub use values::STATIC_MATH_FUNCTIONS;

// Resolve first appearances across the complete graph, before dropping repeated
// imports. A parent's direct declarations follow all its named sublayers.
pub(super) fn prepare(rules: &mut Vec<StyleRule>) {
    let mut names = BTreeMap::new();
    let mut paths = BTreeMap::new();
    for r in rules.iter() {
        if paths.contains_key(&r.layer) {
            continue;
        }
        let mut path = Vec::new();
        for i in 1..=r.layer.len() {
            let next = names.len();
            path.push(*names.entry(r.layer[..i].to_vec()).or_insert(next));
        }
        path.push(usize::MAX);
        paths.insert(r.layer.clone(), path);
    }
    let mut order = paths.into_iter().collect::<Vec<_>>();
    order.sort_by(|a, b| a.1.cmp(&b.1));
    let ranks = order
        .into_iter()
        .enumerate()
        .map(|(i, (name, _))| (name, i))
        .collect::<BTreeMap<_, _>>();
    // Identical imported rules always have the same specificity. Only their
    // last occurrence can win, including when an intervening import overrides one.
    let mut seen = std::collections::BTreeSet::new();
    rules.reverse();
    rules.retain_mut(|r| {
        if r.class.is_empty() {
            return false;
        }
        r.layer_rank = ranks[&r.layer];
        r.origin.as_ref().is_none_or(|file| {
            seen.insert((
                file.clone(),
                r.byte,
                // Nested rules split one selector into distinct declaration runs.
                // Repeated imports of the same run still share this location.
                r.values.first().map(|d| d.byte),
                r.scope,
                r.class.clone(),
                r.local_prefix,
                r.layer_rank,
            ))
        })
    });
    rules.reverse();
}
fn path_key(rule: &StyleRule, prefix: &str) -> String {
    if let Some(bounds) = &rule.css_scope {
        format!(
            "{:?}/{:?}/{bounds:?}:{prefix}",
            rule.scope, rule.local_prefix
        )
    } else {
        format!("{:?}/{:?}:{prefix}", rule.scope, rule.local_prefix)
    }
}

// A string binding may name any scoped class, including unrelated layout
// containers. Only enumerate classes usable on this kind of primitive.
pub(crate) fn class_candidate(node: &UiNode, rules: &[StyleRule], class: &str) -> bool {
    let mut found = false;
    for rule in rules {
        let mut parts = rule.class.split_whitespace().enumerate().peekable();
        while let Some((index, part)) = parts.next() {
            if rule.scope.is_some_and(|id| !node.scopes.contains(&id))
                && rule.local_prefix.is_none_or(|count| index < count)
            {
                continue;
            }
            let name = selector(part).0;
            if !references(name, class)
                || !name
                    .split('.')
                    .all(|atom| matches_atom(node, atom, |_| true))
            {
                continue;
            }
            if parts.peek().is_some() {
                found |= !node.children.is_empty() || !node.inline_children.is_empty();
                continue;
            }
            if rule
                .values
                .iter()
                .any(|d| !candidate_property(&node.tag, &d.name))
            {
                return false;
            }
            found = true;
        }
    }
    found
}

fn candidate_property(tag: &str, name: &str) -> bool {
    if name.starts_with("--") {
        return true;
    }
    match tag {
        "span" => matches!(
            name,
            "color"
                | "font-size"
                | "font-weight"
                | "font-style"
                | "text-decoration"
                | "text-decoration-line"
                | "font-family"
                | "background-color"
                | "letter-spacing"
                | "font-feature-settings"
                | "font-variation-settings"
                | "word-spacing"
                | "word-break"
                | "overflow-wrap"
                | "word-wrap"
                | "line-break"
        ),
        "text" => {
            !matches!(
                name,
                "flex-direction"
                    | "flex-wrap"
                    | "flex-flow"
                    | "flex-line-count"
                    | "gap"
                    | "row-gap"
                    | "column-gap"
                    | "box-shadow"
                    | "scrollbar-width"
            ) && !["background", "border", "grid-template", "grid-auto"]
                .iter()
                .any(|key| {
                    name == *key || name.strip_prefix(key).is_some_and(|s| s.starts_with('-'))
                })
        }
        _ => name != "text-overflow",
    }
}

// A selector prefix can only affect this branch if its next compound
// can occur here. Include every dynamic class candidate, even when inactive.
fn can_match_here(node: &UiNode, compound: &str, scope: Option<usize>) -> bool {
    let name = selector(compound).0;
    scope.is_none_or(|id| node.scopes.contains(&id))
        && name.split('.').all(|atom| {
            matches_atom(node, atom, |class| {
                node.attributes.iter().any(|a| match a.role {
                    Role::Literal if a.name == "class" => {
                        a.value.split_whitespace().any(|s| s == class)
                    }
                    Role::Class => a
                        .value
                        .trim()
                        .trim_start_matches('{')
                        .split(',')
                        .any(|pair| {
                            pair.split_once(':')
                                .is_some_and(|(key, _)| key.trim() == class)
                        }),
                    _ => false,
                })
            })
        })
}

pub(super) fn can_continue(node: &UiNode, compound: &str, scope: Option<usize>) -> bool {
    can_match_here(node, compound, scope)
        || node
            .children
            .iter()
            .chain(&node.inline_children)
            .any(|child| can_continue(child, compound, scope))
}

// Parse token references once per rule set. Rules sharing a terminal
// compound have exactly the same subtree reachability test.
// One pass over a changed branch, unioning its children's dependencies.
// Keys are addresses within the immutable lowering input; never dereferenced
// or retained across passes. Consume entries in preorder and cap scratch space.
#[derive(Default)]
pub(super) struct TokenPlan {
    rules: Option<BTreeMap<String, Option<Vec<String>>>>,
    rows: BTreeMap<*const UiNode, Option<Vec<String>>>,
    remaining: usize,
}
impl TokenPlan {
    pub fn new(rules: &[StyleRule]) -> Self {
        let mut by_subject = BTreeMap::new();
        for rule in rules {
            let Some(last) = rule.class.split_whitespace().next_back() else {
                return Self::default();
            };
            if !rule.values.iter().any(|d| d.source.contains('(')) {
                continue;
            }
            let group = by_subject
                .entry(last.to_string())
                .or_insert_with(|| Some(Vec::new()));
            if let Some(reads) = group
                && !rule
                    .values
                    .iter()
                    .all(|d| values::token_reads(&d.source, reads))
            {
                *group = None;
            }
        }
        by_subject.retain(|_, v| v.as_ref().is_none_or(|r| !r.is_empty()));
        Self {
            rules: Some(by_subject),
            remaining: 1 << 20,
            ..Self::default()
        }
    }
    pub fn reads(&mut self, node: &UiNode) -> Option<Vec<String>> {
        if let Some(reads) = self.rows.remove(&std::ptr::from_ref(node)) {
            return reads;
        }
        self.collect(node, true)
    }
    fn collect(&mut self, node: &UiNode, mounted: bool) -> Option<Vec<String>> {
        let mut reads = std::collections::BTreeSet::new();
        for (last, names) in self.rules.as_ref()? {
            if can_match_here(node, last, None) {
                reads.extend(names.as_ref()?.iter().cloned());
            }
        }
        for (c, child) in node.inline_children.iter().map(|c| (c, false)).chain(
            node.children
                .iter()
                .map(|c| (c, mounted && c.content.is_none())),
        ) {
            let names = self.collect(c, child);
            if child {
                let cost = 128
                    + names
                        .iter()
                        .flatten()
                        .map(|s| s.len() + size_of::<String>())
                        .sum::<usize>();
                if let Some(left) = self.remaining.checked_sub(cost) {
                    self.remaining = left;
                    self.rows.insert(std::ptr::from_ref(c), names.clone());
                }
            }
            reads.extend(names?);
        }
        Some(reads.into_iter().collect())
    }
}

pub(super) fn subtree_tokens(node: &UiNode, rules: &[StyleRule]) -> Option<Vec<String>> {
    // Custom properties are computed where declared. Only references in
    // reachable declarations (including fallbacks) can distinguish parents.
    // On an unrecognized token stream keep the full inherited environment.
    let mut reads = Vec::new();
    let project = rules.iter().all(|rule| {
        let Some(last) = rule.class.split_whitespace().next_back() else {
            return false;
        };
        !rule.values.iter().any(|d| d.source.contains('('))
            || !can_continue(node, last, None)
            || rule
                .values
                .iter()
                .all(|d| values::token_reads(&d.source, &mut reads))
    });
    reads.sort_unstable();
    reads.dedup();
    project.then_some(reads)
}

// A parent's paint and selectors that cannot continue anywhere in this
// subtree have no effect on the child's inherited style. Keep the original
// variant index as the representative so the runtime needs only one lookup.
#[cfg(test)]
fn inherited_ids(
    node: &UiNode,
    rules: &[StyleRule],
    parents: &[Style],
    reads: Option<&[String]>,
) -> Vec<usize> {
    project_parents(
        node,
        rules,
        parents,
        reads,
        &rules.iter().collect::<Vec<_>>(),
    )
    .ids
}

#[derive(Default, Clone)]
pub(super) struct ParentInputs {
    pub ignores_geometry: bool,
    pub ignores_minimum: bool,
    pub ids: Vec<usize>,
    pub paths: Option<std::collections::BTreeSet<String>>,
    // After selector matching, parent paths are replaced on every cache hit.
    pub values: Vec<usize>,
    pub passive: Passive,
}

#[derive(Default, Copy, Clone)]
pub(super) struct Passive {
    pointer: bool,
    color: bool,
}

fn parent_fields(node: &UiNode, rules: &[&StyleRule]) -> (bool, bool, Passive) {
    if !matches!(node.source_tag.as_str(), "div" | "span" | "img" | "label")
        || !node.inline_children.is_empty()
        || !CascadeMemo::simple_context(node, rules)
        || rules.iter().any(|r| {
            r.values
                .iter()
                .any(|d| d.keyframes.is_some() || d.name.starts_with("animation"))
        })
    {
        return Default::default();
    }
    // Eliminate a value from the input only for an unconditional literal
    // reset with no competing declaration or for a replaced image leaf.
    let image = node.source_tag == "img" && node.children.is_empty();
    let fixed = |field: &str, valid: fn(&str) -> bool| {
        let mut reset = false;
        for r in rules {
            for d in &r.values {
                if d.name == "font" && field == "line-height" {
                    return false;
                }
                if d.name != field {
                    continue;
                }
                if !valid(&d.source) {
                    return false;
                }
                reset |= r.media.is_none()
                    && r.media_upper.is_none()
                    && r.prefers_dark.is_none()
                    && r.reduced_motion.is_none()
                    && r.landscape.is_none()
                    && r.viewport_ranges.empty()
                    && r.scope.is_none_or(|id| node.scopes.contains(&id))
                    && node
                        .attribute("class")
                        .is_some_and(|a| a.split_whitespace().any(|c| c == r.class));
            }
        }
        reset
    };
    let declarations = || rules.iter().flat_map(|r| &r.values);
    let pointer = declarations().all(|d| d.name != "pointer-events");
    // Preserve a parent's ink on a hit only when the cascade cannot bake
    // it into a shadow, outline, background, inline run or motion track.
    let color = matches!(node.tag.as_str(), "div" | "img")
        && declarations().all(|d| match d.name.as_str() {
            "color" | "background-color" | "background" => {
                edge_color(&d.source, false).flatten().is_some()
            }
            "box-shadow"
            | "filter"
            | "backdrop-filter"
            | "background-image"
            | "background-blend-mode" => false,
            name if name.starts_with("outline") || name.starts_with("transition") => false,
            _ => true,
        });
    (
        image
            || fixed("line-height", |v| {
                v.parse::<f32>().is_ok_and(|x| x.is_finite() && x > 0.)
            }),
        image || fixed("text-align", |v| matches!(v, "left" | "right" | "center")),
        Passive { pointer, color },
    )
}

pub(super) fn project_parents(
    node: &UiNode,
    rules: &[StyleRule],
    parents: &[Style],
    reads: Option<&[String]>,
    applicable: &[&StyleRule],
) -> ParentInputs {
    if parents.len() < 2 {
        return ParentInputs {
            ids: vec![0],
            ..Default::default()
        };
    }
    let mut paths = std::collections::BTreeSet::new();
    if parents.iter().any(|s| !s.paths.is_empty()) {
        for rule in rules {
            for (i, (pos, _)) in rule.class.match_indices(' ').enumerate() {
                let key = path_key(rule, &rule.class[..pos]);
                if paths.contains(&key) || !parents.iter().any(|s| s.paths.contains(&key)) {
                    continue;
                }
                let next = rule.class[pos + 1..].split(' ').next().unwrap_or_default();
                let scope = rule
                    .scope
                    .filter(|_| rule.local_prefix.is_none_or(|n| i + 1 < n));
                if can_continue(node, next, scope) {
                    paths.insert(key);
                }
            }
        }
    }
    let matches_node = |rule: &StyleRule| {
        rule.class
            .split_whitespace()
            .next_back()
            .is_none_or(|last| {
                // Explicit inheritance reads the immediate parent only. A rule on
                // a descendant cannot read through an intervening layout box.
                let scope = rule.scope.filter(|_| {
                    rule.local_prefix
                        .is_none_or(|count| rule.class.split_whitespace().count() <= count)
                });
                can_match_here(node, last, scope)
                    || node
                        .inline_children
                        .iter()
                        .any(|child| can_continue(child, last, scope))
            })
    };
    // Resolve layout functions only when their inputs come entirely from
    // inherited tokens. A local override or registration can change which
    // fallback is selected; keep the full layout key when in doubt.
    let local_tokens = std::cell::OnceCell::new();
    let mut names = Vec::new();
    let mut may_inherit = |source: &str| {
        if source.trim().eq_ignore_ascii_case("inherit") {
            return true;
        }
        names.clear();
        if !node.inline_children.is_empty() || !values::token_reads(source, &mut names) {
            return true;
        }
        if !names.is_empty() {
            let local = local_tokens.get_or_init(|| {
                let mut keys = std::collections::BTreeSet::new();
                for r in rules {
                    if r.values.iter().any(|t| t.name.starts_with("--")) && matches_node(r) {
                        keys.extend(
                            r.values
                                .iter()
                                .filter(|t| t.name.starts_with("--"))
                                .map(|t| t.name.as_str()),
                        );
                    }
                    keys.extend(
                        r.values
                            .iter()
                            .filter(|t| t.registration.is_some())
                            .map(|t| t.name.as_str()),
                    );
                }
                keys
            });
            if names.iter().any(|name| local.contains(name.as_str())) {
                return true;
            }
        }
        parents
            .iter()
            .any(|p| match values::resolve_checked(source, &p.tokens, None) {
                Ok(value) => value.trim().eq_ignore_ascii_case("inherit"),
                Err(_) => true,
            })
    };
    let reads_layout = rules.iter().any(|rule| {
        rule.values.iter().any(|d| {
            (d.source.trim().eq_ignore_ascii_case("inherit") || d.source.contains('('))
                && (spacing_property(&d.name)
                    || dimension_property(&d.name)
                    || d.name.starts_with("inset")
                    || matches!(d.name.as_str(), "top" | "bottom" | "left" | "right")
                    || !layout_defaults(&d.name).1.is_empty())
                && matches_node(rule)
                && may_inherit(&d.source)
        })
    });
    // Background is not inherited by default. Distinguish parent paints
    // only for selectors that can explicitly request the computed color.
    let reads_background = rules.iter().any(|rule| {
        rule.values.iter().any(|d| {
            d.name == "background-color"
                && (d.source.eq_ignore_ascii_case("inherit") || d.source.contains("var("))
        }) && matches_node(rule)
    });
    // Logical paths consult ancestors independently of descendant combinators.
    let project = !rules.iter().any(|rule| rule.class.contains("@via("));
    let mut buckets = BTreeMap::new();
    let (reset_line, reset_align, passive) = parent_fields(node, applicable);
    // Only intrinsic editor sizing reads the parent's column stretch.
    // Explicit layout inheritance still keeps the full layout below.
    let editor = crate::elements::is_editor(node);
    let mut variants = BTreeMap::new();
    let mut values = Vec::with_capacity(parents.len());
    let ids = parents
        .iter()
        .enumerate()
        .map(|(id, style)| {
            let mut key = Style::inherited(Some(style));
            key.propagate_body = node.source_tag == "body" && style.propagate_body;
            key.retain_tokens(reads);
            if project {
                key.retain_paths(&paths);
            }
            // A block parent changes the formatting context of wrapping text.
            let line_context = (node.tag == "text" || node.source_tag == "button")
                .then(|| (style.block_container(), style.visible_overflow));
            let editor_context = (
                style.block_container(),
                editor.then(|| style.column_alignment()),
            );
            if reset_line {
                key.line = None;
                key.line_factor = None;
            }
            if reset_align {
                key.align = None;
                key.layout.remove("text_align");
            }
            let prefixes = (
                std::mem::take(&mut key.paths),
                passive
                    .pointer
                    .then(|| std::mem::take(&mut key.pointer_excluded)),
                passive
                    .color
                    .then(|| (key.color.take(), key.text_alpha.take())),
            );
            let key = (
                key,
                line_context,
                editor_context,
                style.layout.get("box_sizing"),
                reads_background.then_some((style.background, style.alpha)),
                reads_layout.then_some((
                    &style.layout,
                    &style.computed_lengths,
                    &style.viewport,
                    &style.comparisons,
                )),
            );
            let representatives = buckets.entry(key.0.bucket()).or_insert_with(Vec::new);
            let value = if let Some((first, _)) = representatives.iter().find(|(_, k)| k == &key) {
                *first
            } else {
                representatives.push((id, key));
                id
            };
            values.push(value);
            *variants.entry((value, prefixes)).or_insert(id)
        })
        .collect();
    ParentInputs {
        ignores_geometry: !reads_layout,
        // Other inherited dimensions (e.g. padding via a custom property)
        // cannot observe a fixed minimum. Keep aliases and shorthands conservative.
        ignores_minimum: !reads_layout
            || !rules.iter().any(|r| {
                r.values.iter().any(|d| {
                    matches!(
                        d.name.as_str(),
                        "min-width" | "min-height" | "min-block-size" | "min-inline-size" | "all"
                    ) && (d.source.contains('(') || d.source.trim().eq_ignore_ascii_case("inherit"))
                }) && matches_node(r)
            }),
        ids,
        paths: project.then_some(paths),
        passive,
        values,
    }
}

fn track_sources() -> bool {
    std::env::var("RUVUE_INSPECTOR_BUILD").as_deref() == Ok("1")
        && std::env::var_os("RUVUE_INSPECTOR_SOURCE_ROOT").is_some()
}

fn rule_specificity(r: &StyleRule) -> (usize, usize, usize) {
    let mut ids = 0;
    let mut classes = 0;
    let mut tags = 0;
    for part in r.class.split_whitespace() {
        for atom in selector(part).0.split('.') {
            let (id, class, tag) = specificity(atom);
            ids += id;
            classes += class + usize::from(r.css_scope.is_some() && atom == "@scope");
            tags += tag;
        }
        if part.contains("::") {
            tags += 1;
        }
        if selector(part).1 != 0 {
            classes += 1 + usize::from(part.contains(":input-modality("));
        }
    }
    (ids, classes, tags)
}

// Local to one node, its fixed rule slice and one switch assignment. A
// matched prefix may affect descendants even when this node's style is reused.
#[derive(Default)]
pub(super) struct CascadeMemo {
    pub(super) base_parent: Option<usize>,
    pub(super) conditional_reads: Vec<bool>,
    entries: BTreeMap<CascadeKey, Style>,
    pub(super) hits: usize,
    pub(super) resolved_parent: Option<usize>,
    pub(super) passive: Passive,
    selectors: Vec<SelectorMatch>,
    outlines: Vec<(usize, bool)>,
    failures: Vec<usize>,
    tokens: Option<LocalTokens>,
}

// The last custom-property result for this one node. Other rules do not
// participate in variable substitution or rollback of a custom property.
struct LocalTokens {
    parent: usize,
    rules: Vec<usize>,
    values: Arc<BTreeMap<String, String>>,
    hash: u64,
}

// Only the last evaluation of each rule. Media eligibility is always checked
// separately. Scope boundaries (which can remove paths) never use this table.
#[derive(Default)]
struct SelectorMatch {
    mask: usize,
    inputs: Option<(usize, usize, usize)>,
    paths: Vec<String>,
    matched: bool,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct CascadeKey {
    // Under pressure evict entries specific to a single parent first.
    shared: bool,
    parent: usize,
    direction: Option<bool>,
    environment: usize,
    rules: Vec<usize>,
}

impl CascadeMemo {
    // When state rules are dormant, only the remaining declarations
    // can observe inherited variables. With local writers, track all direct
    // reads and writes so the cached result can be overlaid on this parent.
    pub(super) fn base_reads(
        rules: &[&StyleRule],
        direct: Option<&UiNode>,
    ) -> Option<(Vec<String>, Vec<bool>)> {
        let mut reads = Vec::new();
        let mut conditional_reads = Vec::new();
        for rule in rules {
            // A prefix in this node can establish a descendant selector
            // path without applying its declarations here. Keep the rule's
            // index and refuse the shared entry if it does match directly.
            if rule
                .values
                .iter()
                .any(|d| d.registration.is_some() || d.keyframes.is_some())
            {
                return None;
            }
            if direct.is_some_and(|node| {
                rule.class
                    .rsplit_once(' ')
                    .is_some_and(|(_, last)| !can_match_here(node, last, None))
            }) {
                conditional_reads.push(true);
                continue;
            }
            let conditional = direct.is_none()
                && rule
                    .class
                    .split_whitespace()
                    .any(|part| selector(part).1 != 0);
            let start = reads.len();
            for d in &rule.values {
                if d.name.starts_with("--") {
                    direct?;
                    // Covers inherit/unset, layer rollback and invalidation.
                    reads.push(d.name.clone());
                }
                if d.name.starts_with("animation") || !values::token_reads(&d.source, &mut reads) {
                    return None;
                }
            }
            conditional_reads.push(conditional && reads.len() > start);
            if conditional {
                reads.truncate(start);
            }
        }
        reads.sort_unstable();
        reads.dedup();
        conditional_reads
            .contains(&true)
            .then_some((reads, conditional_reads))
    }

    pub(super) fn simple_context(node: &UiNode, rules: &[&StyleRule]) -> bool {
        // Synthetic ancestors, nested text, scopes and starting styles have
        // their own cascades and must keep the full environment.
        node.source_tag != "$viewport"
            && !(node.root && node.source_tag == "window")
            && !node.inline_children.iter().any(|c| c.tag == "span")
            && !rules.iter().any(|r| r.starting || r.css_scope.is_some())
    }

    pub(super) fn for_node(node: &UiNode, rules: &[&StyleRule]) -> Option<Self> {
        if !Self::simple_context(node, rules)
            || rules
                .iter()
                .any(|r| r.values.iter().any(|d| d.keyframes.is_some()))
        {
            return None;
        }
        let mut memo = Self::default();
        if rules.len() <= 512 {
            memo.selectors = rules
                .iter()
                .map(|rule| {
                    let mask = rule.class.split_whitespace().fold(0, |mask, part| {
                        let (name, flags) = selector(part);
                        name.split('.')
                            .map(predicate_mask)
                            .fold(mask | flags, |all, bit| all | bit)
                    });
                    SelectorMatch {
                        mask,
                        ..Default::default()
                    }
                })
                .collect();
            if node.tag != "span" && !track_sources() {
                memo.outlines = Self::outline_order(rules);
            }
        }
        Some(memo)
    }

    // A validated literal outline completely replaces the previous outline.
    // Compute its cascade order once, including source order on ties. Keep the
    // full key for rollback, invalid values, pseudo-elements and dynamic reads.
    fn outline_order(rules: &[&StyleRule]) -> Vec<(usize, bool)> {
        let mut order = Vec::new();
        for (i, r) in rules.iter().enumerate() {
            for d in &r.values {
                if d.name != "outline" {
                    continue;
                }
                if d.important
                    || r.class.contains("::")
                    || d.source.contains('(')
                    || Outline::parse(&d.source, false).is_none()
                {
                    return Vec::new();
                }
                let rank = (
                    !r.default_rule,
                    r.class.starts_with('!'),
                    r.layer_rank,
                    rule_specificity(r),
                    i,
                );
                order.push((rank, r.values.len() == 1));
            }
        }
        order.sort_unstable_by_key(|(rank, _)| *rank);
        order
            .into_iter()
            .map(|(rank, only)| (rank.4, only))
            .collect()
    }

    fn rule_key(&self, matched: &[(usize, usize)]) -> Vec<usize> {
        let mut key: Vec<_> = matched.iter().map(|&(i, _)| i).collect();
        // A rule with other declarations remains part of the key even when
        // its outline loses. The original cascade and selector paths are intact.
        if self.outlines.len() > 1 {
            let mut winner = false;
            for &(i, only) in self.outlines.iter().rev() {
                if let Ok(pos) = key.binary_search(&i) {
                    if winner && only {
                        key.remove(pos);
                    }
                    winner = true;
                }
            }
        }
        key
    }

    fn remember(&mut self, key: CascadeKey, style: &mut Style) {
        // Descendant paths belong to this match, not to the reusable style.
        let paths = std::mem::take(&mut style.paths);
        // The emitter visits parent IDs in ascending order.
        // Keep a bounded window for later combinations after saturation.
        if self.entries.len() == 512 {
            self.entries.pop_first();
        }
        self.entries.insert(key, style.clone());
        style.paths = paths;
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Viewport {
    pub features: crate::RendererFeatures,
    pub width: f32,
    pub extra: [f32; 3],
}
// The synthetic viewport forwards environment and structural relation bits,
// never its own interaction state, to the document roots.
pub(super) const DOCUMENT_ENVIRONMENT: usize = 8192 | 16384 | 32768 | (1023 << 21);

impl Viewport {
    pub(super) fn applies(self, rule: &StyleRule, state: usize) -> bool {
        rule.prefers_dark.is_none_or(|v| v == (state & 8192 != 0))
            && rule
                .reduced_motion
                .is_none_or(|v| v == (state & 16384 != 0))
            && rule.landscape.is_none_or(|v| v == (state & 32768 != 0))
            && rule.viewport_ranges.matches(self.extra)
            && !rule.media_upper.is_some_and(|max| self.width > max)
            && rule.media.is_none_or(|(min, x)| {
                if min {
                    self.width >= x
                } else {
                    self.width <= x
                }
            })
    }
}

impl From<f32> for Viewport {
    fn from(width: f32) -> Self {
        Self {
            width,
            extra: [0., 0., 1.],
            features: Default::default(),
        }
    }
}

impl Style {
    pub(super) fn has_animation_input(&self) -> bool {
        self.animation_input.is_some()
    }

    pub(super) fn retain_tokens(&mut self, reads: Option<&[String]>) {
        let Some(reads) = reads else {
            return;
        };
        self.variables.retain(|key, _| reads.contains(key));
        if self.tokens.is_empty() {
            return;
        }
        let tokens = reads
            .iter()
            .filter_map(|name| {
                self.tokens
                    .get_key_value(name)
                    .map(|(k, v)| (k.clone(), v.clone()))
            })
            .collect();
        self.tokens = Arc::new(tokens);
        self.hash_tokens();
    }

    fn hash_tokens(&mut self) {
        let mut hash = DefaultHasher::new();
        self.tokens.hash(&mut hash);
        self.token_hash = if self.tokens.is_empty() {
            0
        } else {
            hash.finish()
        };
    }

    // Narrow candidate sets without hashing floating-point lengths. Both
    // interning passes still compare complete styles before reusing an ID.
    pub(super) fn bucket(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        (
            &self.layout,
            &self.paths,
            &self.scheme,
            self.color,
            self.background,
            &self.border,
            self.weight,
            self.token_hash,
            self.local_color,
            &self.families,
        )
            .hash(&mut hash);
        hash.finish()
    }

    // Live tables are already specialized for the current system appearance.
    // Descendants inherit the resolved value until a new scheme is declared.
    pub(super) fn resolve_scheme(&mut self, dark: bool) {
        if !matches!(self.scheme.as_deref(), Some("light" | "dark")) {
            self.scheme = Some(if dark { "dark" } else { "light" }.into());
        }
    }

    pub(crate) fn block_container(&self) -> bool {
        self.layout
            .get("display")
            .is_some_and(|d| d == "Display::Block")
    }

    // A homogeneous line of atomic boxes can use Taffy's intrinsic flex
    // measurement. Do this after cascading so children keep their original
    // parent selectors, inheritance and block/inline classification.
    pub(crate) fn inline_line(&mut self) {
        if !self.block_container() {
            return;
        }
        // A synthetic line uses flex internally. Its layout is not proof
        // that the author's flex declarations had an effect.
        self.flex_sources = [0; 3];
        let justify = match self.resolved_align() {
            "Center" => "CENTER",
            "Right"
                if !self
                    .layout
                    .get("direction")
                    .is_some_and(|d| d.ends_with("::Rtl")) =>
            {
                "END"
            }
            "Left"
                if self
                    .layout
                    .get("direction")
                    .is_some_and(|d| d.ends_with("::Rtl")) =>
            {
                "END"
            }
            _ => "START",
        };
        for (key, value) in [
            ("display", "Display::Flex"),
            ("flex_direction", "FlexDirection::Row"),
            (
                "flex_wrap",
                if self.white_space == Some(false) {
                    "FlexWrap::NoWrap"
                } else {
                    "FlexWrap::Wrap"
                },
            ),
            ("align_items", "AlignItems::BASELINE"),
            ("align_content", "AlignContent::START"),
        ] {
            self.layout.insert(key.into(), value.into());
        }
        self.layout
            .insert("justify_content".into(), format!("AlignContent::{justify}"));
        for key in ["gap.width", "gap.height"] {
            self.layout.remove(key);
        }
    }

    // Flex is an implementation detail of a homogeneous inline line. An
    // atomic box participates at its own width, even when wrapping is off.
    pub(crate) fn inline_item(&mut self) {
        if !(self.atomic_inline || self.inline_text)
            || self
                .layout
                .get("position")
                .is_some_and(|v| matches!(v.as_str(), "Position::Absolute" | "Position::Fixed"))
        {
            return;
        }
        for field in ["flex_grow", "flex_basis", "align_self"] {
            self.layout.remove(field);
        }
        self.layout.insert("flex_shrink".into(), "0.0".into());
        // In an inline formatting context auto margins resolve to zero.
        for side in ["left", "right", "top", "bottom"] {
            let key = format!("margin.{side}");
            if self.layout.get(&key).is_some_and(|v| v == "auto()") {
                self.layout.remove(&key);
            }
        }
        // The per-variant inline override filter is shared by both hosts.
        // A runtime binding cannot enable flex participation on this box.
        if self.inline_text {
            // Non-replaced inline boxes are sized by their text and line metrics.
            for (name, field) in [
                ("width", "size.width"),
                ("height", "size.height"),
                ("min-width", "min_size.width"),
                ("min-height", "min_size.height"),
                ("max-width", "max_size.width"),
                ("max-height", "max_size.height"),
            ] {
                self.layout.remove(field);
                if !self.important.iter().any(|v| v == name) {
                    self.important.push(name.into());
                }
            }
        }
        for name in ["flex-grow", "flex-shrink", "flex-basis"] {
            if !self.important.iter().any(|x| x == name) {
                self.important.push(name.into());
            }
        }
    }

    fn column_alignment(&self) -> Option<bool> {
        let column = self
            .layout
            .get("flex_direction")?
            .starts_with("FlexDirection::Column");
        (column
            && self
                .layout
                .get("display")
                .is_none_or(|d| d == "Display::Flex"))
        .then(|| {
            self.layout
                .get("align_items")
                .is_none_or(|a| a == "AlignItems::STRETCH")
        })
    }

    pub(super) fn retain_paths(&mut self, paths: &std::collections::BTreeSet<String>) {
        self.paths.retain(|p| paths.contains(p));
    }

    // Only these non-inherited fields are elided, and only for children
    // whose parent projection already excludes explicit geometry inheritance.
    pub(super) fn same_except_geometry(&self, other: &Self) -> bool {
        if self == other {
            return true;
        }
        let mut adjusted = self.clone();
        for (map, src, names) in [
            (
                &mut adjusted.layout,
                &other.layout,
                [
                    "gap.width",
                    "gap.height",
                    "min_size.width",
                    "min_size.height",
                ],
            ),
            (
                &mut adjusted.computed_lengths,
                &other.computed_lengths,
                ["row-gap", "column-gap", "min-width", "min-height"],
            ),
        ] {
            for name in names {
                if let Some(value) = src.get(name) {
                    map.insert(name.into(), value.clone());
                } else {
                    map.remove(name);
                }
            }
        }
        adjusted == *other
    }
    // The caller proves that every candidate for this minimum is a distinct
    // fixed literal. Preserve all unaffected variants and their lookup IDs.
    pub(super) fn update_minimum(&mut self, name: &str, old: &str, new: &str) -> Option<()> {
        let path = match name {
            "min-width" => "min_size.width",
            "min-height" => "min_size.height",
            _ => return None,
        };
        if self.has_animation_input()
            || self.viewport.contains_key(path)
            || self.comparisons.contains_key(path)
        {
            return None;
        }
        let before = length(old, true)?;
        let after = length(new, true)?;
        let layout = self.layout.get(path);
        if self.computed_lengths.get(name).is_some_and(|v| v == old) {
            if layout != Some(&before) {
                return None;
            }
            self.layout.insert(path.into(), after);
            self.computed_lengths.insert(name.into(), new.to_owned());
        } else if layout == Some(&before) || layout == Some(&after) {
            return None;
        }
        Some(())
    }
    fn inherited(parent: Option<&Self>) -> Self {
        let mut style = Style::default();
        if let Some(p) = parent {
            style.cursor.clone_from(&p.cursor);
            style.selectable = p.selectable;
            style.pointer_excluded = p.pointer_excluded;
            style.visibility = p.visibility;
            style.paths.clone_from(&p.paths);
            style.scope_hops.clone_from(&p.scope_hops);
            for hops in style.scope_hops.values_mut() {
                *hops += 1;
            }
            style.rem = p.rem;
            style.basis = p.content;
            style.tokens.clone_from(&p.tokens);
            style.inherit_variables(p);
            style.token_hash = p.token_hash;
            style.language.clone_from(&p.language);
            style.html_rtl = p.html_rtl;
            if let Some(dir) = p.layout.get("direction") {
                style.layout.insert("direction".into(), dir.clone());
            }
            style.color = p.color;
            style.text_alpha = p.text_alpha;
            style.families.clone_from(&p.families);
            style.typography.clone_from(&p.typography);
            style.text_case = p.text_case;
            style.line = p.line;
            style.line_factor = p.line_factor;
            style.align.clone_from(&p.align);
            if let Some(legacy) = p.layout.get("text_align") {
                style.layout.insert("text_align".into(), legacy.clone());
            }
            style.wrap = p.wrap;
            style.italic = p.italic;
            style.underline = p.underline;
            if p.underline {
                style.underline_style = p.underline_style;
            }
            style.strike = p.strike;
            style.overline = p.overline;
            style.paragraph = p.paragraph;
            style.white_space = p.white_space;
            style.preserve_spaces = p.preserve_spaces;
            style.scheme.clone_from(&p.scheme);
            style.weight = p.weight;
            style.size = p.size;
        }
        style
    }
    pub fn lower(
        node: &UiNode,
        rules: &[&StyleRule],
        parent: Option<&Self>,
        active: &[&str],
        state: usize,
        viewport: impl Into<Viewport>,
    ) -> Result<Self, Error> {
        Self::lower_variant(node, rules, parent, active, state, viewport.into(), None)
    }

    pub(super) fn lower_variant(
        node: &UiNode,
        rules: &[&StyleRule],
        parent: Option<&Self>,
        active: &[&str],
        state: usize,
        viewport: Viewport,
        memo: Option<(&mut CascadeMemo, usize, usize)>,
    ) -> Result<Self, Error> {
        let regular: Vec<_>;
        let has_start = rules.iter().any(|r| r.starting);
        let normal = if has_start {
            regular = rules.iter().copied().filter(|r| !r.starting).collect();
            regular.as_slice()
        } else {
            rules
        };
        let mut style = Self::cascade(node, normal, parent, active, state, viewport, memo)?;
        if has_start {
            // The before-change style includes both sets of declarations, with
            // original specificity, source order, importance and layer order.
            let initial = Self::cascade(node, rules, parent, active, state, viewport, None)?;
            if let (Some(target), Some(source)) =
                (&mut style.effects.motion, initial.effects.motion.as_ref())
            {
                for (key, value) in &source.base {
                    if !matches!(
                        key.as_str(),
                        "opacity" | "scale" | "rotate" | "translate" | "transform"
                    ) || target.base.iter().any(|(k, v)| k == key && v == value)
                    {
                        continue;
                    }
                    if target
                        .transitions
                        .iter()
                        .rev()
                        .find(|t| t.name == "all" || t.name == *key)
                        .is_some_and(|t| i128::from(t.duration) + i128::from(t.delay) > 0)
                    {
                        target.starting.push((key.clone(), value.clone()));
                    }
                }
            }
        }
        // The anonymous box supplies inherited values and layout context, but
        // selectors must continue from the originating details element.
        if matches!(
            node.source_tag.as_str(),
            "$details-content" | "$progress-track"
        ) && let Some(owner) = parent
        {
            style.paths.clone_from(&owner.paths);
            style.scope_hops.clone_from(&owner.scope_hops);
        }
        if node.attribute("hidden").is_some() {
            style.contents = false;
            style
                .layout
                .insert("display".into(), "Display::None".into());
        }
        if node.source_tag == "table"
            && !(style.fixed_table
                && style.collapsed_table
                && style
                    .layout
                    .get("size.width")
                    .is_some_and(|w| w != "auto()"))
        {
            return Err((
                node.byte,
                "Tables require a width, table-layout: fixed and border-collapse: collapse".into(),
            ));
        }
        // Paint propagated backgrounds exactly once, even for translucent fills.
        if node.source_tag == "html" {
            style.propagate_body = style.transparent_background();
        }
        if node.source_tag == "html"
            || node.source_tag == "body" && parent.is_some_and(|p| p.propagate_body)
        {
            style.background = None;
            style.alpha = None;
            style.effects.gradient = None;
            style.effects.underlays.clear();
            style.effects.layer_background = None;
            style.effects.overlay = None;
            motion::partition_canvas(&mut style.effects.motion, false);
        }
        Ok(style)
    }

    fn transparent_background(&self) -> bool {
        self.background.is_none()
            && self.alpha.is_none_or(|v| v & 255 == 0)
            && self.effects.gradient.is_none()
            && self.effects.layer_background.is_none()
            && self.effects.overlay.is_none()
    }

    fn cascade(
        node: &UiNode,
        rules: &[&StyleRule],
        parent: Option<&Self>,
        active: &[&str],
        state: usize,
        viewport: Viewport,
        mut memo: Option<(&mut CascadeMemo, usize, usize)>,
    ) -> Result<Self, Error> {
        if node.source_tag == "$viewport" {
            let root = &node.children[0];
            let environment = state & DOCUMENT_ENVIRONMENT;
            let html = Self::cascade(root, rules, None, &[], environment, viewport, None)?;
            // Body paint may propagate to the viewport, but its color scheme
            // does not select the document's underlying page color.
            let scheme = html.scheme.clone();
            let paint = if html.transparent_background() {
                Self::cascade(
                    &root.children[0],
                    rules,
                    Some(&html),
                    &[],
                    environment,
                    viewport,
                    None,
                )?
            } else {
                html
            };
            // The viewport's column isolates root margins from body margins.
            let mut canvas = Self {
                scheme,
                background: paint.background,
                alpha: paint.alpha,
                ..Self::default()
            };
            canvas.effects.gradient = paint.effects.gradient;
            canvas.effects.overlay = paint.effects.overlay;
            canvas.effects.motion = paint.effects.motion;
            motion::partition_canvas(&mut canvas.effects.motion, true);
            return Ok(canvas);
        }
        let document;
        let parent = if node.root && node.source_tag == "window" && parent.is_none() {
            let mut ancestor = UiNode {
                imported: false,
                source_tag: "html".into(),
                tag: "div".into(),
                component_sites: vec![],
                scopes: node.scopes.clone(),
                flow: ruvue_compiler::Flow::Always,
                byte: node.byte,
                root: true,
                attributes: vec![],
                children: vec![],
                inline_children: vec![],
                content: None,
                conditional: false,
                raw_text: None,
                origin: None,
            };
            // Only environment flags apply to the document ancestors.
            let environment = state & DOCUMENT_ENVIRONMENT;
            let html = Self::cascade(&ancestor, rules, None, &[], environment, viewport, None)?;
            ancestor.source_tag = "body".into();
            ancestor.root = false;
            document = Self::cascade(
                &ancestor,
                rules,
                Some(&html),
                &[],
                environment,
                viewport,
                None,
            )?;
            Some(&document)
        } else {
            parent
        };
        let font_root = node.source_tag == "html" || node.root && node.source_tag != "window";
        let mut style = Self::inherited(parent);
        if node.source_tag == "html" {
            style.basis = [
                Some(Length {
                    vw: 1.,
                    ..Default::default()
                }),
                Some(Length {
                    vh: 1.,
                    ..Default::default()
                }),
            ];
        }
        // A child edge can still match against parent.paths below. Do not
        // forward it to grandchildren unless this node starts a new match.
        style.paths.retain(|path| !path.ends_with('>'));
        if node.source_tag == "html" {
            style.layout.insert("flex_shrink".into(), "0.0".into());
        }
        if node.source_tag == "window" && !node.root {
            style
                .layout
                .insert("display".into(), "Display::Block".into());
            style.visible_overflow = [true; 2];
        }
        style.browser_defaults(node, state);
        if viewport.features.editor_metrics && crate::elements::is_editor(node) {
            // Retain the UA font size (10pt) until the device scale is known.
            style.size = Some(10. * 96. / 72.);
        }
        style.element_defaults(node);
        if matches!(
            node.source_tag.as_str(),
            "$progress-track" | "$progress-value"
        ) {
            style
                .layout
                .insert("size.height".into(), "percent(1.0)".into());
            if node.source_tag == "$progress-track" {
                style
                    .layout
                    .insert("size.width".into(), "percent(1.0)".into());
            }
        }
        if node.attributes.iter().any(|a| {
            a.role == Role::SelectorBool && a.name == "$popover" && a.value == "$popover-open"
        }) {
            style
                .layout
                .insert("position".into(), "Position::Absolute".into());
            for side in ["left", "right", "top", "bottom"] {
                style
                    .layout
                    .insert(format!("inset.{side}"), "length(0.)".into());
                style
                    .layout
                    .insert(format!("margin.{side}"), "auto()".into());
            }
            style
                .layout
                .insert("size.width".into(), "Dimension::fit_content()".into());
            style
                .layout
                .insert("size.height".into(), "Dimension::fit_content()".into());
        }
        // Text ink may extend past the glyph advance inside a visible line box.
        if node.tag == "text"
            && let Some(parent) = parent
        {
            for (axis, visible) in parent.visible_overflow.iter().enumerate() {
                style.visible_overflow[axis] |= visible;
            }
        }
        // Element defaults precede author rules. Keep the engine defaults for
        // internal panels used by editors, switches and overlays.
        match node.source_tag.as_str() {
            "div" | "form" | "html" | "body" => {
                style
                    .layout
                    .insert("display".into(), "Display::Block".into());
            }
            "$select-value" if parent.is_some_and(|p| p.plain_select) => {
                // The author owns the padding and line box when appearance is none.
                style
                    .layout
                    .insert("align_self".into(), "Some(AlignSelf::SAFE_CENTER)".into());
                style.wrap = false;
            }
            "$select-value" => {
                // The anonymous single-select value box uses a normal line box,
                // inline inset and a trailing indicator gutter. Safe alignment must
                // center it when it fits and preserve its top edge when clipped.
                let rtl = style
                    .layout
                    .get("direction")
                    .is_some_and(|v| v.ends_with("::Rtl"));
                let (start, end) = if rtl {
                    ("right", "left")
                } else {
                    ("left", "right")
                };
                style
                    .layout
                    .insert(format!("margin.{start}"), "length(4.0)".into());
                style
                    .layout
                    .insert(format!("margin.{end}"), "length(17.0)".into());
                for edge in ["top", "bottom"] {
                    style
                        .layout
                        .insert(format!("padding.{edge}"), "length(1.0)".into());
                }
                style
                    .layout
                    .insert("align_self".into(), "Some(AlignSelf::SAFE_CENTER)".into());
                style.wrap = false;
                style.line = None;
                style.line_factor = None;
            }
            "button" => {
                // A button with no author display still has a normal text line.
                style.wrap = style.white_space.unwrap_or(true);
                style
                    .layout
                    .insert("align_items".into(), "AlignItems::CENTER".into());
                style
                    .layout
                    .insert("justify_content".into(), "AlignContent::CENTER".into());
            }
            "img" => style.wrap = style.white_space.unwrap_or(true),
            "textarea" => {
                style.wrap = style.white_space.unwrap_or(true);
                style.resize = 3;
            }
            // Text spans in normal flow inherit the same wrapping as anonymous
            // text, including when the containing block shrinks to fit.
            "" | "span"
                if node.tag == "text"
                    && parent.is_some_and(|p| {
                        matches!(
                            p.layout.get("display").map(String::as_str),
                            Some("Display::Block" | "Display::Flex" | "Display::Grid")
                        )
                    }) =>
            {
                style.wrap = style.white_space.unwrap_or(true);
            }
            _ => {}
        }
        for attr in &node.attributes {
            if attr.role != Role::Literal {
                // A missing binding inherits, defaulting to LTR. Represent that
                // initial value like explicit LTR for descendant layout keys.
                // Selector paths still distinguish the actual attribute.
                if attr.spelling == ":dir" && !style.layout.contains_key("direction") {
                    style
                        .layout
                        .insert("direction".into(), direction("ltr").unwrap());
                }
                continue;
            }
            match attr.name.as_str() {
                "lang" => {
                    if attr.value.split('-').any(|part| {
                        part.is_empty()
                            || part.len() > 8
                            || !part.bytes().all(|c| c.is_ascii_alphanumeric())
                    }) {
                        return Err((attr.byte, "Expected a language tag".into()));
                    }
                    if node.tag == "span" && !viewport.features.run_paragraphs {
                        return Err((
                            attr.byte,
                            "Inline lang requires Ruvis run-paragraphs".into(),
                        ));
                    }
                    style.language = Some(attr.value.clone());
                }
                "dir" => {
                    style.html_rtl = attr.value.eq_ignore_ascii_case("rtl");
                    style.layout.insert(
                        "direction".into(),
                        direction(&attr.value.to_ascii_lowercase())
                            .ok_or((attr.byte, "Expected ltr or rtl".into()))?,
                    );
                }
                _ => {}
            }
        }
        let mut bound_direction = None;
        for (token, value) in [("@[dir=ltr]", "ltr"), ("@[dir=rtl]", "rtl")] {
            if active.contains(&token) {
                // The selectors below still see the explicit attribute. A
                // matching direction need not fork the cascade when both
                // HTML directionality and CSS layout already agree.
                let rtl = value == "rtl";
                let dir = direction(value).unwrap();
                if style.html_rtl != rtl || style.layout.get("direction") != Some(&dir) {
                    style.html_rtl = rtl;
                    bound_direction = Some(rtl);
                    style.layout.insert("direction".into(), dir);
                }
            }
        }
        let mut classes = active.to_vec();
        for attr in node
            .attributes
            .iter()
            .filter(|a| a.role == Role::Literal && a.name == "class")
        {
            for name in attr.value.split_whitespace() {
                classes.push(name);
            }
        }
        // Each prefix must end on a strict ancestor of the next compound.
        let mut matched = Vec::new();
        for (rule_index, rule) in rules.iter().enumerate() {
            if !viewport.applies(rule, state) {
                continue;
            }
            let mut cached = memo.as_mut().and_then(|(m, pid, local)| {
                let entry = m.selectors.get_mut(rule_index)?;
                let key = (*pid, *local, state & entry.mask);
                Some((entry, key))
            });
            if let Some((entry, key)) = &mut cached {
                if entry.inputs == Some(*key) {
                    style.paths.extend(entry.paths.iter().cloned());
                    if entry.matched {
                        matched.push((rule_index, 0));
                    }
                    continue;
                }
                entry.inputs = Some(*key);
                entry.paths.clear();
                entry.matched = false;
            }
            let local = rule.scope.is_none_or(|id| node.scopes.contains(&id));
            let boundary = rule
                .css_scope
                .as_ref()
                .map(|scope| (rule.scope, scope.clone()));
            let distance = if let Some(key) = &boundary
                && rule.scope_boundary.is_none()
            {
                let Some(hops) = style.scope_hops.get(key) else {
                    continue;
                };
                *hops
            } else {
                usize::MAX
            };
            let mut prefix = String::new();
            for (index, part) in rule.class.split_whitespace().enumerate() {
                // A direct-child edge expires after one level. Its longer
                // matched prefix may still be present on the parent.
                let eligible = prefix.is_empty()
                    || parent.is_some_and(|p| p.paths.contains(&path_key(rule, &prefix)));
                if !prefix.is_empty() {
                    prefix.push(' ');
                }
                prefix.push_str(part);
                if !eligible {
                    continue;
                }
                let (class, flag) = selector(part);
                if (local || rule.local_prefix.is_some_and(|count| index >= count))
                    && class.split('.').all(|atom| {
                        matches_at_state(node, atom, Some(state), |v| {
                            if matches!(v, "@scope" | "@scope-self") {
                                distance == 0 || boundary.is_none()
                            } else if let Some(ranges) =
                                v.strip_prefix("@lang(").and_then(|s| s.strip_suffix(')'))
                            {
                                style.language.as_deref().is_some_and(|lang| {
                                    ranges.split('|').any(|range| {
                                        range == "*"
                                            || lang.eq_ignore_ascii_case(range)
                                            || (lang.as_bytes().get(range.len()) == Some(&b'-')
                                                && lang[..range.len()].eq_ignore_ascii_case(range))
                                    })
                                })
                            } else if matches!(v, "@dir(rtl)" | "@dir(ltr)") {
                                style.html_rtl == (v == "@dir(rtl)")
                            } else if let Some(path) = logical_path(v) {
                                parent.is_some_and(|p| p.paths.contains(&path_key(rule, &path)))
                            } else {
                                classes.contains(&v)
                            }
                        })
                    })
                    && (state & flag == flag)
                {
                    if prefix == rule.class {
                        if let (Some(key), Some(enter)) = (&boundary, rule.scope_boundary) {
                            if enter {
                                style.scope_hops.insert(key.clone(), 0);
                            } else if style.scope_hops.get(key) != Some(&0) {
                                style.scope_hops.remove(key);
                                let key_prefix = path_key(rule, "");
                                style.paths.retain(|p| !p.starts_with(&key_prefix));
                            }
                        } else {
                            matched.push((rule_index, usize::MAX - distance));
                            if let Some((entry, _)) = &mut cached {
                                entry.matched = true;
                            }
                        }
                    } else {
                        let path = path_key(rule, &prefix);
                        if let Some((entry, _)) = &mut cached {
                            entry.paths.push(path.clone());
                        }
                        style.paths.insert(path);
                    }
                }
            }
        }
        // Outside matching, disabled controls have distinct browser defaults
        // and motion and color resolution read the system preferences. Rule
        // indices preserve identity and order, including duplicate selectors.
        // Bound direction changes the HTML defaults directly. Other class
        // bits affect only the matched rules and the freshly computed paths.
        let mut pending = if let Some((memo, parent_id, _)) = memo
            && !parent.is_some_and(Self::has_animation_input)
        {
            let shared = memo
                .base_parent
                .filter(|_| !matched.iter().any(|&(i, _)| memo.conditional_reads[i]));
            let key = CascadeKey {
                shared: shared.is_some(),
                parent: shared.or(memo.resolved_parent).unwrap_or(parent_id),
                direction: bound_direction,
                environment: state & (8 | 8192 | 16384),
                rules: memo.rule_key(&matched),
            };
            if let Some(saved) = memo.entries.get(&key) {
                memo.hits += 1;
                let mut result = saved.clone();
                if shared.is_some() {
                    // Only these names can differ from the incoming map. Their
                    // previous values and all substitution inputs are in the key.
                    // Carry through every other variable for this branch's children.
                    let mut changed = false;
                    for &(i, _) in &matched {
                        for d in &rules[i].values {
                            if d.name.starts_with("--")
                                && style.tokens.get(&d.name) != saved.tokens.get(&d.name)
                            {
                                let map = Arc::make_mut(&mut style.tokens);
                                if let Some(value) = saved.tokens.get(&d.name) {
                                    map.insert(d.name.clone(), value.clone());
                                } else {
                                    map.remove(&d.name);
                                }
                                changed = true;
                            }
                        }
                    }
                    if changed {
                        style.hash_tokens();
                    }
                    result.tokens = style.tokens;
                    result.token_hash = style.token_hash;
                }
                result.paths = style.paths;
                if memo.passive.pointer {
                    result.pointer_excluded = style.pointer_excluded;
                }
                if memo.passive.color && !result.local_color {
                    result.color = style.color;
                    result.text_alpha = style.text_alpha;
                }
                return Ok(result);
            }
            Some((memo, key))
        } else {
            None
        };
        let mut cascade = Vec::new();
        let mut registrations = Registrations::new();
        let mut token_rules = Vec::new();
        for (i, proximity) in matched {
            let r = &rules[i];
            if node.source_tag != "select"
                && r.values
                    .first()
                    .is_some_and(|d| d.name.starts_with("::picker-icon/"))
            {
                continue;
            }
            if r.class.ends_with("::placeholder")
                && !matches!(node.source_tag.as_str(), "input" | "textarea")
            {
                continue;
            }
            if pending.is_some() && r.values.iter().any(|d| d.name.starts_with("--")) {
                token_rules.push(i);
            }
            let (ids, classes, tags) = rule_specificity(r);
            for d in &r.values {
                if let Some(reg) = &d.registration {
                    registrations.insert(&d.name, reg);
                    continue;
                }
                let layer = if d.important {
                    usize::MAX - r.layer_rank
                } else {
                    r.layer_rank
                };
                let priority = (
                    !r.default_rule,
                    d.important,
                    r.class.starts_with('!'),
                    layer,
                    (ids, classes),
                    tags,
                    proximity,
                );
                cascade.push((
                    priority,
                    d,
                    r.class.ends_with("::placeholder"),
                    r.origin
                        .as_deref()
                        .zip(r.css_warnings.as_ref())
                        .map(|(file, warnings)| (file, warnings, r.declaration_base)),
                ));
            }
        }
        cascade.sort_by_key(|item| item.0);
        let mut boxes = Vec::new();
        // Roll back before resolving inherited custom properties, motion or
        // colors. Keep placeholder, default and author cascades independent.
        if cascade.iter().any(|v| {
            v.1.source.eq_ignore_ascii_case("revert-layer")
                || v.1.source.eq_ignore_ascii_case("revert")
        }) {
            let mut origins = std::collections::BTreeSet::new();
            let mut layers = std::collections::BTreeSet::new();
            cascade.reverse();
            cascade.retain(
                |&((author, important, inline, rank, _, _, _), d, placeholder, _)| {
                    // Logical axes cannot be expanded until direction wins.
                    if !placeholder && rollback_components(&d.name) {
                        boxes.push((
                            author,
                            inline,
                            if important { usize::MAX - rank } else { rank },
                            d,
                        ));
                        return !d.source.eq_ignore_ascii_case("revert")
                            && !d.source.eq_ignore_ascii_case("revert-layer");
                    }
                    let property = (author, placeholder, d.name.as_str());
                    let layer = (
                        property,
                        inline,
                        if important { usize::MAX - rank } else { rank },
                    );
                    if origins.contains(&property) || layers.contains(&layer) {
                        return false;
                    }
                    if d.source.eq_ignore_ascii_case("revert") {
                        origins.insert(property);
                        return false;
                    }
                    if d.source.eq_ignore_ascii_case("revert-layer") {
                        layers.insert(layer);
                        return false;
                    }
                    true
                },
            );
            cascade.reverse();
        }
        let declarations: Vec<_> = cascade.iter().filter(|v| !v.2).map(|v| v.1).collect();

        // Rule order and specificity are fixed here (scoped cascades do not
        // have a memo). Include all custom-property rules, even overridden ones.
        let reusable = pending.as_mut().filter(|(_, key)| {
            !key.shared
                && registrations.is_empty()
                && !token_rules.is_empty()
                && token_rules.len() <= 512
        });
        if let Some((memo, key)) = &reusable
            && let Some(saved) = &memo.tokens
            && saved.parent == key.parent
            && saved.rules == token_rules
        {
            style.tokens = saved.values.clone();
            style.token_hash = saved.hash;
        } else if apply_tokens(
            &mut style.tokens,
            parent.map(|p| p.tokens.as_ref()),
            declarations.iter().copied(),
            &registrations,
        ) {
            style.hash_tokens();
            if let Some((memo, key)) = reusable {
                memo.tokens = Some(LocalTokens {
                    parent: key.parent,
                    rules: token_rules,
                    values: style.tokens.clone(),
                    hash: style.token_hash,
                });
            }
        }
        style.bind_variables(node, &declarations, &registrations)?;
        let mut hint_tokens = style.tokens.clone();
        apply_tokens(
            &mut hint_tokens,
            Some(style.tokens.as_ref()),
            cascade.iter().filter(|v| v.2).map(|v| v.1),
            &registrations,
        );
        let mut hint_color = None;
        let mut hint_opacity = None;
        for d in &declarations {
            if d.name == "color-scheme" {
                let scheme = values::resolve(&d.source, &style.tokens, None)
                    .as_deref()
                    .filter(|s| {
                        matches!(
                            *s,
                            "light" | "dark" | "system" | "light dark" | "dark light" | "normal"
                        )
                    })
                    .map(str::to_owned)
                    .ok_or((
                        d.byte,
                        "Expected normal, light, dark or a light/dark scheme list".to_string(),
                    ))?;
                style.scheme = Some(scheme);
            }
        }
        // Font size depends on the parent. Other em lengths depend on the
        // winning local size, even when their declarations occur first.
        let inherited_size = parent.and_then(|p| p.size).unwrap_or(16.);
        let font_units = values::FontUnits {
            rem: if font_root {
                16.
            } else {
                style.rem.unwrap_or(16.)
            },
            em: inherited_size,
            font_percentage: true,
        };
        let computed_size = cascade
            .iter()
            .rev()
            .filter(|v| !v.2)
            .find_map(|&(_, d, _, origin)| {
                if !matches!(d.name.as_str(), "font" | "font-size") {
                    return None;
                }
                let raw = match values::resolve_checked(
                    &d.source,
                    &style.tokens,
                    (d.name != "font").then_some(font_units),
                ) {
                    Ok(raw) if raw.trim().is_empty() && origin.is_some() => {
                        return Some(inherited_size);
                    }
                    Ok(raw) => raw,
                    Err(values::ResolutionError::MissingVariable) if origin.is_some() => {
                        return Some(inherited_size);
                    }
                    Err(_) => return None,
                };
                if raw.eq_ignore_ascii_case("initial") {
                    return Some(16.);
                }
                if raw.eq_ignore_ascii_case("inherit") || raw.eq_ignore_ascii_case("unset") {
                    return Some(inherited_size);
                }
                if d.name == "font" {
                    let font = ruvue_css::font_variants::font(&raw)?;
                    let size = values::resolve_checked(&font.size, &style.tokens, Some(font_units))
                        .ok()?;
                    return px(&size).filter(|n| *n > 0. && *n <= 512.);
                }
                px(&raw).filter(|n| *n > 0. && *n <= 512.)
            })
            .or(style.size)
            .unwrap_or(16.);
        if font_root {
            style.rem = Some(computed_size);
        }
        let mut native_appearance = true;
        let mut translation = [0.; 2];
        let mut rotation = 0.;
        let mut scaling = [1.; 2];
        let mut scale_source = None;
        let mut field_sources = [None, None];
        let mut text_fill_source = None;
        let mut clip_source = None;
        let mut motion = motion::Cascade::default();
        let mut motion_at = None;
        let mut project_transitions = false;
        let mut motion_dark = state & 8192 != 0;
        let native_motion = node
            .attributes
            .iter()
            .any(|a| a.role == Role::Selector && a.name == "$bound-transform")
            || declarations.iter().any(|d| {
                d.name.starts_with("animation")
                    || d.name.starts_with("transition")
                    || matches!(
                        d.name.as_str(),
                        "transform-origin" | "offset-path" | "offset-distance"
                    )
            });
        let mut edges = edges::Edges::from_defaults(&style);
        let mut native_frame = true;
        let mut author_border = false;
        let mut border_current = false;
        let mut hide_indicator = false;
        let mut generated = false;
        let mut masks = None;
        let track_sources = track_sources();
        for &(priority, d, hint, origin) in cascade
            .iter()
            // Direction is a computed input to logical properties regardless of source order.
            .filter(|v| !v.2 && v.1.name == "direction")
            // Background paints, including nested color-mix(), use the winning ink.
            .chain(cascade.iter().filter(|v| !v.2 && v.1.name == "color"))
            .chain(cascade.iter().filter(|v| {
                !v.2 && !matches!(
                    v.1.name.as_str(),
                    "direction" | "color" | "box-shadow" | "mask" | "mask-image"
                )
            }))
            // Resolve mixed radial stops against the winning definite width.
            .chain(
                cascade
                    .iter()
                    .filter(|v| !v.2 && matches!(v.1.name.as_str(), "mask" | "mask-image")),
            )
            // Omitted shadow colors and currentColor use the winning text ink.
            .chain(cascade.iter().filter(|v| !v.2 && v.1.name == "box-shadow"))
            .chain(cascade.iter().filter(|v| v.2))
        {
            if d.name.starts_with("--") {
                continue;
            }
            // Apply shorthands atomically, restoring only the components
            // excluded by a higher priority rollback in this origin/layer.
            let mut restore = Vec::new();
            let mut edge_restore = Vec::new();
            let mut radii_restore = Vec::new();
            let mut active_fields = Vec::new();
            if !hint && !boxes.is_empty() && rollback_components(&d.name) {
                let blocked = masks.get_or_insert_with(|| {
                    let mut origins = std::collections::BTreeSet::new();
                    let mut layers = std::collections::BTreeSet::new();
                    let mut blocked = BTreeMap::new();
                    for &(author, inline, rank, decl) in &boxes {
                        for field in style.box_fields(&decl.name) {
                            let origin = (author, field);
                            let layer = (origin, inline, rank);
                            if origins.contains(&origin) || layers.contains(&layer) {
                                blocked.insert((std::ptr::from_ref(decl), field), ());
                            } else if decl.source.eq_ignore_ascii_case("revert") {
                                origins.insert(origin);
                            } else if decl.source.eq_ignore_ascii_case("revert-layer") {
                                layers.insert(layer);
                            }
                        }
                    }
                    blocked
                });
                for field in style.box_fields(&d.name) {
                    if blocked.contains_key(&(std::ptr::from_ref(d), field)) {
                        if let Some(index) = CORNERS.iter().position(|&k| k == field) {
                            radii_restore.push((index, style.radii[index]));
                            continue;
                        }
                        if field.starts_with("border-") {
                            edge_restore.push(edges.save(&style, field, border_current));
                            continue;
                        }
                        let fields = layout_defaults(field).1;
                        if !fields.is_empty() {
                            for &path in fields {
                                restore.push((
                                    field,
                                    style.computed_lengths.get(field).cloned(),
                                    style.layout.get(path).cloned(),
                                    path.to_string(),
                                ));
                            }
                            continue;
                        }
                        let path = box_path(field);
                        restore.push((
                            field,
                            style.computed_lengths.get(field).cloned(),
                            style.layout.get(&path).cloned(),
                            path,
                        ));
                    } else {
                        active_fields.push(field);
                    }
                }
                if active_fields.is_empty() {
                    continue;
                }
            }
            let mut reset_warning = None;
            // Most external declarations succeed. For a new failure, discard
            // the partial cascade and retry with normal per-declaration rollback.
            // A known failure still needs a fresh attempt in every environment.
            let previous = origin
                .filter(|_| {
                    pending.as_ref().is_none_or(|(memo, _)| {
                        memo.failures.len() >= 32 || memo.failures.contains(&d.byte)
                    })
                })
                .map(|_| style.clone());
            let result = (|| -> Result<(), Error> {
                // In a shaped sentence the span is already an inline run. Keep
                // whitespace and shaping across its boundaries in that case.
                if node.tag == "span"
                    && d.name == "display"
                    && d.source.trim().eq_ignore_ascii_case("inline")
                {
                    return Ok(());
                }
                if node.tag == "span"
                    && !matches!(
                        d.name.as_str(),
                        "color"
                            | "font-size"
                            | "line-height"
                            | "font-weight"
                            | "font-style"
                            | "text-decoration"
                            | "text-decoration-line"
                    )
                    && !(viewport.features.run_paragraphs
                        && matches!(
                            d.name.as_str(),
                            "word-spacing"
                                | "line-break"
                                | "word-break"
                                | "overflow-wrap"
                                | "word-wrap"
                        ))
                    && !(viewport.features.run_styles
                        && matches!(d.name.as_str(), "font-family" | "background-color"))
                    && !(viewport.features.run_typography
                        && matches!(
                            d.name.as_str(),
                            "font-variation-settings" | "font-feature-settings" | "letter-spacing"
                        ))
                    && !d.name.starts_with("--")
                {
                    return Err((d.byte, format!("Inline span does not support {}", d.name)));
                }
                if hint && !matches!(d.name.as_str(), "color" | "opacity") {
                    return Err((
                        d.byte,
                        "Only color and opacity are supported on ::placeholder".into(),
                    ));
                }

                let dynamic = !hint
                    && style.bind_measure(
                        d,
                        &active_fields,
                        values::FontUnits {
                            rem: style.rem.unwrap_or(16.),
                            em: computed_size,
                            font_percentage: false,
                        },
                    )?;
                let v = match values::resolve_checked(
                    &d.source,
                    if hint { &hint_tokens } else { &style.tokens },
                    (d.name != "font").then_some(if d.name == "font-size" {
                        font_units
                    } else {
                        values::FontUnits {
                            rem: style.rem.unwrap_or(16.),
                            em: computed_size,
                            font_percentage: d.name == "line-height",
                        }
                    }),
                ) {
                    // An empty custom property is defined: var() must not take
                    // its fallback. Only the final empty property value is invalid.
                    Ok(v)
                        if v.trim().is_empty()
                            && has_computed_reset(&d.name, node, viewport.features) =>
                    {
                        let message = format!(
                            "Empty computed value for {} after substitution: {}",
                            d.name, d.source
                        );
                        if origin.is_none() {
                            return Err((d.byte, message));
                        }
                        reset_warning = Some(message);
                        "unset".to_string()
                    }
                    Ok(v)
                        if d.source.to_ascii_lowercase().contains("var(")
                            && invalid_box_value(&d.name, &v)
                            && has_computed_reset(&d.name, node, viewport.features) =>
                    {
                        let message = format!(
                            "Invalid computed dimension for {} after substitution: {}",
                            d.name, d.source
                        );
                        if origin.is_none() {
                            return Err((d.byte, message));
                        }
                        reset_warning = Some(message);
                        "unset".to_owned()
                    }
                    Ok(v) => v,
                    Err(values::ResolutionError::MissingVariable) if dynamic => "unset".to_owned(),
                    Err(reason) => {
                        let message = format!(
                            "Unknown or cyclic CSS variable or invalid expression {}",
                            d.source
                        );
                        // A missing variable in the winning declaration invalidates
                        // the computed value. Earlier declarations do not win again.
                        // Keep strict styles fatal and retain external diagnostics.
                        if origin.is_some()
                            && reason == values::ResolutionError::MissingVariable
                            && has_computed_reset(&d.name, node, viewport.features)
                        {
                            reset_warning = Some(message);
                            "unset".to_owned()
                        } else {
                            return Err((d.byte, message));
                        }
                    }
                };
                let use_dark = match style.scheme.as_deref() {
                    Some("dark") => true,
                    Some("light") => false,
                    _ => state & 8192 != 0,
                };
                let mode = layers::Mode {
                    dark: use_dark,
                    precise: viewport.features.precise_layers,
                };
                if d.name == "content" && matches!(node.source_tag.as_str(), "$before" | "$after") {
                    generated = match v.as_str() {
                        _ if node.raw_text.as_deref() == Some(d.source.as_str()) => true,
                        "\"\"" | "''" => true,
                        "normal" | "none" | "initial" | "unset" => false,
                        _ => {
                            return Err((
                                d.byte,
                                format!(
                                    "Unsupported Ruvis CSS declaration on generated-box: content: {v}"
                                ),
                            ));
                        }
                    };
                    return Ok(());
                }
                let mut v = v.as_str();
                let dimension_key = dimension_property(&d.name);
                // Keep computed font units but resolve percentages against the
                // inheriting box's own containing block, not its parent's basis.
                if dimension_key && v.eq_ignore_ascii_case("inherit") {
                    v = parent
                        .and_then(|p| p.computed_lengths.get(&d.name))
                        .map_or("initial", String::as_str);
                }
                let (fallback, fields) = layout_defaults(&d.name);
                let inherit_layout = v.eq_ignore_ascii_case("inherit") && !fields.is_empty();
                if !hint
                    && !fields.is_empty()
                    && (inherit_layout
                        || v.eq_ignore_ascii_case("initial")
                        || v.eq_ignore_ascii_case("unset"))
                {
                    v = fallback;
                }
                if !hint && (v.eq_ignore_ascii_case("initial") || v.eq_ignore_ascii_case("unset")) {
                    match d.name.as_str() {
                        "width" | "height" | "min-width" | "min-height" | "top" | "right"
                        | "bottom" | "left" | "inset-inline" | "inset-inline-start"
                        | "inset-inline-end" | "inset-block" | "inset-block-start"
                        | "inset-block-end" | "inset" => v = "auto",
                        key if spacing_property(key) => v = "0",
                        "max-width" | "max-height" => v = "none",
                        "box-sizing" => v = "content-box",
                        "box-shadow" => v = "none",
                        key if corner_radius(key) => v = "0",
                        "border-width" => v = "medium",
                        "border-color" => v = "currentcolor",
                        "opacity" => v = "1",
                        "background" | "background-image" => v = "none",
                        "background-color" => v = "transparent",
                        _ => {}
                    }
                }
                // A position-only shorthand resets every paint layer. With no
                // image, the position has no visible effect on the solid fill.
                if d.name == "background"
                    && v.split_whitespace().count() == 2
                    && v.split_whitespace().all(|x| values::measure(x).is_some())
                {
                    v = "none";
                }
                if !hint && d.name == "background-color" && v.eq_ignore_ascii_case("inherit") {
                    style.background = parent.and_then(|p| p.background);
                    style.alpha = parent.and_then(|p| p.alpha);
                    return Ok(());
                }
                if !hint && d.name == "box-sizing" && v.eq_ignore_ascii_case("inherit") {
                    let sizing = parent.map_or("BoxSizing::ContentBox", |p| {
                        p.layout
                            .get("box_sizing")
                            .map_or("BoxSizing::BorderBox", String::as_str)
                    });
                    style.layout.insert("box_sizing".into(), sizing.into());
                    return Ok(());
                }
                if !hint
                    && (v.eq_ignore_ascii_case("initial")
                        || v.eq_ignore_ascii_case("inherit")
                        || v.eq_ignore_ascii_case("unset")
                        || (d.name == "color" && v.eq_ignore_ascii_case("currentcolor")))
                {
                    let initial = Self::default();
                    let src = if v.eq_ignore_ascii_case("initial") {
                        &initial
                    } else {
                        parent.unwrap_or(&initial)
                    };
                    match d.name.as_str() {
                        "word-spacing" | "word-break" | "overflow-wrap" | "word-wrap"
                        | "line-break"
                            if viewport.features.paragraph_style =>
                        {
                            let p = style.paragraph.get_or_insert_with(Default::default);
                            let from = src.paragraph.unwrap_or_default();
                            match d.name.as_str() {
                                "word-spacing" => p.0 = from.0,
                                "word-break" => p.1 = from.1,
                                "line-break" => p.3 = from.3,
                                _ => p.2 = from.2,
                            }
                            return Ok(());
                        }
                        "color" => {
                            style.color = src.color;
                            style.text_alpha = src.text_alpha;
                            style.local_color = true;
                            return Ok(());
                        }
                        "text-align" => {
                            style.align.clone_from(&src.align);
                            if let Some(legacy) = src.layout.get("text_align") {
                                style.layout.insert("text_align".into(), legacy.clone());
                            } else {
                                style.layout.remove("text_align");
                            }
                            return Ok(());
                        }
                        "text-transform" => {
                            style.text_case = src.text_case;
                            return Ok(());
                        }
                        "letter-spacing" => {
                            style.typography.spacing = src.typography.spacing;
                            return Ok(());
                        }
                        "font-variant" => {
                            for key in typography::VARIANTS {
                                style.typography.copy_group(&src.typography, key);
                            }
                            return Ok(());
                        }
                        "font-kerning"
                        | "font-variant-alternates"
                        | "font-variant-east-asian"
                        | "font-variant-ligatures"
                        | "font-variant-numeric"
                        | "font-variant-caps" => {
                            style.typography.copy_group(&src.typography, &d.name);
                            return Ok(());
                        }
                        "font-feature-settings" => {
                            style
                                .typography
                                .copy_group(&src.typography, "font-feature-settings");
                            return Ok(());
                        }
                        "font-variation-settings" => {
                            style
                                .typography
                                .variations
                                .clone_from(&src.typography.variations);
                            return Ok(());
                        }
                        "font" => {
                            style.typography.copy_all_features(&src.typography);
                            style
                                .typography
                                .variations
                                .clone_from(&src.typography.variations);
                            style.size = src.size;
                            style.weight = src.weight;
                            style.italic = src.italic;
                            style.families.clone_from(&src.families);
                            style.line = src.line;
                            style.line_factor = src.line_factor;
                            return Ok(());
                        }
                        "font-size" => {
                            style.size = src.size;
                            return Ok(());
                        }
                        "font-family" => {
                            style.families.clone_from(&src.families);
                            return Ok(());
                        }
                        "font-weight" => {
                            style.weight = src.weight;
                            return Ok(());
                        }
                        "font-style" => {
                            style.italic = src.italic;
                            return Ok(());
                        }
                        "line-height" => {
                            style.line = src.line;
                            style.line_factor = src.line_factor;
                            return Ok(());
                        }
                        _ => {}
                    }
                }
                if d.name == "pointer-events" && viewport.features.pointer_events {
                    style.pointer_excluded = match v.to_ascii_lowercase().as_str() {
                        "auto" | "initial" => false,
                        "none" => true,
                        "inherit" | "unset" => parent.is_some_and(|p| p.pointer_excluded),
                        _ => return Err((d.byte, format!("Unsupported pointer-events: {v}"))),
                    };
                    return Ok(());
                }
                if d.name == "cursor"
                    && matches!(
                        v,
                        "initial"
                            | "unset"
                            | "inherit"
                            | "auto"
                            | "default"
                            | "pointer"
                            | "text"
                            | "grab"
                            | "grabbing"
                            | "crosshair"
                            | "move"
                            | "col-resize"
                            | "row-resize"
                            | "ew-resize"
                            | "ns-resize"
                            | "not-allowed"
                            | "no-drop"
                            | "none"
                    )
                {
                    style.cursor = match v {
                        "inherit" | "unset" => parent.and_then(|p| p.cursor.clone()),
                        "initial" | "auto" => None,
                        _ => Some(v.into()),
                    };
                    return Ok(());
                }
                if d.name == "vertical-align"
                    && viewport.features.inline_middle
                    && !matches!(node.source_tag.as_str(), "table" | "td" | "th")
                {
                    style.inline_middle = match v {
                        "middle" => true,
                        "baseline" | "unset" | "initial" => false,
                        "inherit" => parent.is_some_and(|p| p.inline_middle),
                        _ => return Err((d.byte, format!("Unsupported vertical-align: {v}"))),
                    };
                    return Ok(());
                }
                if d.name == "unicode-bidi" && viewport.features.inline_bidi {
                    let rtl = u8::from(
                        style
                            .layout
                            .get("direction")
                            .is_some_and(|s| s.ends_with("::Rtl")),
                    );
                    style.inline_bidi = match v {
                        "normal" | "unset" | "initial" => 0,
                        "isolate" => 1 + rtl,
                        "bidi-override" => 3 + rtl,
                        "isolate-override" => 5 + rtl,
                        _ => return Err((d.byte, format!("Unsupported unicode-bidi: {v}"))),
                    };
                    return Ok(());
                }
                if viewport.features.paragraph_style && style.apply_paragraph(&d.name, v).is_some()
                {
                    return Ok(());
                }
                if viewport.features.run_styles
                    && matches!(d.name.as_str(), "text-decoration" | "text-decoration-line")
                    && style.apply_decoration(v).is_some()
                {
                    return Ok(());
                }
                if d.name == "user-select"
                    && (viewport.features.editor_selectable || !crate::elements::is_editor(node))
                    && matches!(
                        v,
                        "text" | "none" | "auto" | "inherit" | "initial" | "unset"
                    )
                {
                    style.selectable = match v {
                        "text" => Some(true),
                        "none" => Some(false),
                        "inherit" => parent.and_then(|p| p.selectable),
                        _ => Some(!parent.is_some_and(|p| p.selectable == Some(false))),
                    };
                    return Ok(());
                }
                if let Some(property) = d.name.strip_prefix("::picker-icon/") {
                    if property != "display" {
                        return Err((
                            d.byte,
                            format!("Unsupported picker icon declaration: {property}: {v}"),
                        ));
                    }
                    hide_indicator = match v.to_ascii_lowercase().as_str() {
                        "none" => true,
                        "block" | "inline" | "initial" | "unset" => false,
                        _ => return Err((d.byte, format!("Unsupported picker icon display: {v}"))),
                    };
                    return Ok(());
                }
                if let Some(property) = d.name.strip_prefix("::-webkit-scrollbar/") {
                    if property == "display" {
                        match v.to_ascii_lowercase().as_str() {
                            "none" => style.hide_scrollbars = true,
                            "block" | "initial" | "unset" => style.hide_scrollbars = false,
                            _ => {
                                return Err((
                                    d.byte,
                                    format!("Unsupported scrollbar display: {v}"),
                                ));
                            }
                        }
                        return Ok(());
                    }
                    return Err((
                        d.byte,
                        format!("Unsupported scrollbar declaration: {property}: {v}"),
                    ));
                }
                if d.name == "visibility" && viewport.features.visibility {
                    style.visibility = match v.to_ascii_lowercase().as_str() {
                        "visible" | "initial" => Some(true),
                        "hidden" => Some(false),
                        "inherit" | "unset" => parent.and_then(|p| p.visibility),
                        _ => return Err((d.byte, format!("Unsupported visibility: {v}"))),
                    };
                    return Ok(());
                }
                if matches!(
                    d.name.as_str(),
                    "overscroll-behavior" | "overscroll-behavior-x" | "overscroll-behavior-y"
                ) && node.tag != "text"
                {
                    let axes = viewport.features.scroll_axes;
                    let shorthand = d.name == "overscroll-behavior";
                    let value = v.to_ascii_lowercase();
                    let invalid = || (d.byte, format!("Unsupported {}: {v}", d.name));
                    let (x, y) = logical_pair(&value).ok_or_else(invalid)?;
                    if !axes && (!shorthand || x != y) {
                        return Err((
                            d.byte,
                            "Independent overscroll requires scroll-chain-axes=1".into(),
                        ));
                    }
                    if value.split_whitespace().count() > 1
                        && (!shorthand
                            || [x, y]
                                .iter()
                                .any(|s| matches!(*s, "inherit" | "initial" | "unset")))
                    {
                        return Err(invalid());
                    }
                    for (axis, token) in [x, y].into_iter().enumerate() {
                        if shorthand || d.name.ends_with(['x', 'y'][axis]) {
                            style.overscroll[axis] = match token {
                                "auto" | "initial" | "unset" => 0,
                                "contain" => 1,
                                "none" => 2,
                                "inherit" => parent.map_or(0, |p| p.overscroll[axis]),
                                _ => return Err(invalid()),
                            };
                        }
                    }
                    return Ok(());
                }
                if d.name == "appearance"
                    && (matches!(node.source_tag.as_str(), "select" | "progress")
                        || node.source_tag == "input" && !crate::elements::is_editor(node))
                    && matches!(v, "none" | "auto" | "initial" | "unset")
                {
                    style.plain_control = v != "auto";
                    return Ok(());
                }
                if d.name == "appearance"
                    && node.source_tag == "button"
                    && matches!(v, "button" | "auto" | "none")
                {
                    native_appearance = v != "none";
                    return Ok(());
                }
                if node.tag != "text"
                    && !native_motion
                    && d.name == "scale"
                    && let Some(pair) = effects::scaling(v)
                {
                    motion.clear_property(&d.name);
                    scaling = pair;
                    scale_source = Some((d.byte, origin));
                    return Ok(());
                }
                if node.tag != "text"
                    && !native_motion
                    && d.name == "rotate"
                    && let Some(angle) = effects::rotation(v)
                {
                    motion.clear_property(&d.name);
                    rotation = angle;
                    return Ok(());
                }
                if d.name == "translate"
                    && !native_motion
                    && node.tag != "text"
                    && let Some(delta) = effects::translation(v)
                {
                    motion.clear_property(&d.name);
                    translation = delta;
                    return Ok(());
                }
                if matches!(
                    d.name.as_str(),
                    "outline"
                        | "outline-style"
                        | "outline-width"
                        | "outline-color"
                        | "outline-offset"
                ) {
                    let bad = || {
                        (
                            d.byte,
                            format!(
                                "Expected a solid outline, none or native auto, got {}: {v}",
                                d.name
                            ),
                        )
                    };
                    let reset = matches!(v, "initial" | "unset");
                    let inherited = parent.map(|p| &p.outline);
                    match d.name.as_str() {
                        "outline" => {
                            style.outline = match v {
                                "inherit" => inherited.cloned().unwrap_or_default(),
                                _ if reset => Outline::default(),
                                _ => Outline::parse(v, use_dark).ok_or_else(bad)?,
                            }
                        }
                        "outline-width" => {
                            style.outline.width = match v {
                                "inherit" => inherited.and_then(|o| o.width),
                                _ if reset => None,
                                _ => Some(Outline::width(v).ok_or_else(bad)?),
                            }
                        }
                        "outline-style" => {
                            style.outline.line = Some(match v {
                                "solid" => OutlineLine::Solid,
                                "auto" => OutlineLine::Auto,
                                "none" | "initial" | "unset" => OutlineLine::None,
                                "inherit" => {
                                    inherited.and_then(|o| o.line).unwrap_or(OutlineLine::None)
                                }
                                _ => return Err(bad()),
                            })
                        }
                        "outline-color" => {
                            style.outline.color = match v {
                                "inherit" => inherited.and_then(|o| o.color.clone()),
                                _ if reset => None,
                                _ => edge_color(v, use_dark).ok_or_else(bad)?,
                            }
                        }
                        _ => {
                            style.outline_offset = Some(match v {
                                "inherit" => parent.and_then(|p| p.outline_offset).unwrap_or(0.),
                                _ if reset => 0.,
                                _ => signed_px(v).ok_or_else(bad)?,
                            })
                        }
                    }
                    if d.name == "outline" && style.outline.line.is_none() {
                        style.outline.line = Some(OutlineLine::None);
                    }
                    return Ok(());
                }
                if d.name != "box-shadow"
                    && let Some(pair) = v
                        .strip_prefix("light-dark(")
                        .and_then(|s| s.strip_suffix(')'))
                {
                    let (light, dark) = pair
                        .split_once(',')
                        .ok_or((d.byte, "Expected two colors".to_string()))?;
                    if ink(light.trim()).is_none()
                        || ink(dark.trim()).is_none()
                        || !matches!(
                            d.name.as_str(),
                            "color"
                                | "background"
                                | "background-color"
                                | "border-color"
                                | "border-top-color"
                                | "border-right-color"
                                | "border-bottom-color"
                                | "border-left-color"
                                | "text-decoration-color"
                        )
                    {
                        return Err((d.byte, "Expected two literal colors".into()));
                    }
                    v = if use_dark { dark.trim() } else { light.trim() };
                }
                if d.name == "background-clip" && viewport.features.background_color_clip {
                    use ruvue_view::binary::BackgroundClip;
                    style.effects.background_clip = match v {
                        "padding-box" => Some(BackgroundClip::Padding),
                        "content-box" => Some(BackgroundClip::Content),
                        "border-box" | "initial" | "unset" => None,
                        _ => {
                            return Err((
                                d.byte,
                                "Expected border-box, padding-box or content-box".into(),
                            ));
                        }
                    };
                    clip_source = Some(d.byte);
                    return Ok(());
                }
                if d.name == "clip-path" && viewport.features.clip_polygon {
                    layers::set_clip_path(
                        &mut style.effects,
                        v,
                        viewport.features.empty_clip,
                        viewport.features.clip_inset,
                    )
                    .ok_or_else(|| {
                        (
                            d.byte,
                            "Expected a convex percentage polygon or a supported rectangular inset"
                                .to_owned(),
                        )
                    })?;
                    return Ok(());
                }
                if d.name == "will-change" && viewport.features.compositing_hint {
                    if matches!(v, "auto" | "initial" | "unset") {
                        style.compositing_hint = false;
                        return Ok(());
                    }
                    if v.split(',')
                        .all(|part| matches!(part.trim(), "transform" | "opacity"))
                    {
                        style.compositing_hint = true;
                        return Ok(());
                    }
                }
                if viewport.features.underline_style {
                    match d.name.as_str() {
                        "text-decoration-style" if matches!(v, "solid" | "double") => {
                            style.underline_style.get_or_insert_default().0 = v == "double";
                            return Ok(());
                        }
                        "text-decoration-color" => {
                            let ink = if v.eq_ignore_ascii_case("currentcolor") {
                                None
                            } else {
                                let (rgb, a) = color(v)
                                    .ok_or((d.byte, "Invalid text decoration color".to_owned()))?;
                                Some((rgb << 8) | u32::from(a))
                            };
                            style.underline_style.get_or_insert_default().1 = ink;
                            return Ok(());
                        }
                        _ => {}
                    }
                }
                if hint {
                    let key = v.to_ascii_lowercase();
                    if d.name == "opacity" {
                        hint_opacity = Some(match key.as_str() {
                            "inherit" => style.effects.opacity.unwrap_or(1.),
                            "initial" | "unset" => 1.,
                            _ => placeholder_opacity(v)
                                .ok_or((d.byte, "Expected a placeholder opacity".to_owned()))?,
                        });
                    } else {
                        hint_color = Some(match key.as_str() {
                            "inherit" | "currentcolor" | "unset" => style
                                .text_alpha
                                .map_or((style.color.unwrap_or(0), 255), |c| (c >> 8, c as u8)),
                            "initial" => (0, 255),
                            _ => color(v)
                                .ok_or((d.byte, "Expected a placeholder color".to_owned()))?,
                        });
                    }
                    return Ok(());
                }
                // Inline outer display is blockified on flex and grid items.
                let v = if d.name == "display"
                    && parent.is_some_and(|p| {
                        p.layout.get("display").is_some_and(|mode| {
                            matches!(mode.as_str(), "Display::Flex" | "Display::Grid")
                        })
                    }) {
                    match v {
                        "inline-flex" => "flex",
                        "inline-grid" => "grid",
                        "inline-block" => "block",
                        _ => v,
                    }
                } else {
                    v
                };
                let bad = || {
                    (
                        d.byte,
                        format!(
                            "Unsupported Ruvis CSS declaration on {}: {}: {}",
                            node.tag, d.name, d.source
                        ),
                    )
                };
                if d.name == "font" {
                    let font = ruvue_css::font_variants::font(v).ok_or_else(bad)?;
                    let size = values::resolve_checked(&font.size, &style.tokens, Some(font_units))
                        .map_err(|_| bad())?;
                    let line = values::resolve_checked(
                        &font.line,
                        &style.tokens,
                        Some(values::FontUnits {
                            rem: style.rem.unwrap_or(16.),
                            em: computed_size,
                            font_percentage: true,
                        }),
                    )
                    .map_err(|_| bad())?;
                    style
                        .set(d, "font-size", &size, node, mode)
                        .ok_or_else(bad)?;
                    style
                        .set(d, "line-height", &line, node, mode)
                        .ok_or_else(bad)?;
                    style.weight = Some(font.weight);
                    style.italic = font.italic;
                    style.families = font.families;
                    style.typography =
                        typography::Typography::with_spacing(style.typography.spacing);
                    if font.small_caps {
                        style
                            .typography
                            .apply("font-variant-caps", "small-caps")
                            .ok_or_else(bad)?;
                    }
                    return Ok(());
                }
                if edges
                    .apply(&mut style, &d.name, v, use_dark)
                    .ok_or_else(bad)?
                {
                    return Ok(());
                }
                if d.name == "border-style" {
                    if v == "dashed" && !viewport.features.border_pattern {
                        return Err(bad());
                    }
                    style.box_media = (style.box_media & !1) | u8::from(v == "dashed");
                    let v = if v == "dashed" { "solid" } else { v };
                    edges
                        .styles(if matches!(v, "initial" | "unset") {
                            "none"
                        } else {
                            v
                        })
                        .ok_or_else(bad)?;
                    style.themed_button = false;
                    return Ok(());
                }
                if d.name == "border-color" && v.eq_ignore_ascii_case("currentcolor") {
                    style.sides = Default::default();
                    edges.current.fill(false);
                    border_current = true;
                    style.themed_button = false;
                    return Ok(());
                }
                if d.name == "border" {
                    let dashed = v.split_ascii_whitespace().any(|x| x == "dashed");
                    if dashed && !viewport.features.border_pattern {
                        return Err(bad());
                    }
                    style.box_media = (style.box_media & !1) | u8::from(dashed);
                    let solid;
                    let v = if dashed {
                        solid = v.replace("dashed", "solid");
                        &solid
                    } else {
                        v
                    };
                    border_current = edges.shorthand(&mut style, v, use_dark).ok_or_else(bad)?;
                    return Ok(());
                }
                let handled = motion
                    .apply(
                        d,
                        v,
                        parent,
                        (
                            priority.0,
                            if d.important {
                                usize::MAX - priority.3
                            } else {
                                priority.3
                            },
                        ),
                    )
                    .ok_or_else(bad)?;
                if handled {
                    // A later relative value supersedes the earlier affine shortcut.
                    match d.name.as_str() {
                        "translate" => translation = [0.; 2],
                        "rotate" => rotation = 0.,
                        "scale" => {
                            scaling = [1.; 2];
                            scale_source = None;
                        }
                        _ => {}
                    }
                    motion_at = Some(d.byte);
                    motion_dark = use_dark;
                    if d.name == "transition" {
                        project_transitions = match style.effects.transition(v, node.tag != "text")
                        {
                            Some(t) => {
                                style.transition = t;
                                false
                            }
                            None => true,
                        };
                    } else if d.name.starts_with("transition-") {
                        project_transitions = true;
                    }
                    return Ok(());
                }
                let (first, second) = style.physical_edges(&d.name);
                if v.eq_ignore_ascii_case("inherit")
                    && (spacing_property(first)
                        || matches!(first, "inset" | "left" | "right" | "top" | "bottom"))
                {
                    let mut inherit = |key: &str| {
                        let path = box_path(key);
                        let initial = if path.starts_with("inset.") {
                            "auto"
                        } else {
                            "0"
                        };
                        let computed = parent.and_then(|p| p.computed_lengths.get(key));
                        style
                            .set(d, key, computed.map_or(initial, String::as_str), node, mode)
                            .ok_or_else(bad)?;
                        // Defaults from the element or host may have no author token.
                        if computed.is_none()
                            && let Some(value) = parent.and_then(|p| p.layout.get(&path))
                        {
                            style.computed_lengths.remove(key);
                            style.layout.insert(path, value.clone());
                        }
                        Ok::<_, Error>(())
                    };
                    match first {
                        "gap" => {
                            inherit("row-gap")?;
                            inherit("column-gap")?;
                        }
                        "margin" | "padding" | "inset" => {
                            for side in ["top", "right", "bottom", "left"] {
                                if first == "inset" {
                                    inherit(side)?;
                                } else {
                                    inherit(&format!("{first}-{side}"))?;
                                }
                            }
                        }
                        _ => {
                            inherit(first)?;
                            if let Some(end) = second {
                                inherit(end)?;
                            }
                        }
                    }
                    return Ok(());
                }
                if let Some(end) = second {
                    let (a, b) = logical_pair(v).ok_or_else(bad)?;
                    style.set(d, first, a, node, mode).ok_or_else(bad)?;
                    style.set(d, end, b, node, mode).ok_or_else(bad)?;
                } else {
                    if first == "height"
                        && !v.eq_ignore_ascii_case("stretch")
                        && intrinsic(v).is_some()
                        && !parent
                            .and_then(|p| p.layout.get("display"))
                            .is_some_and(|d| {
                                matches!(d.as_str(), "Display::Flex" | "Display::Grid")
                            })
                    {
                        // Block height supports stretch, but has no content measurement path.
                        return Err(bad());
                    }
                    style.set(d, first, v, node, mode).ok_or_else(bad)?;
                    if inherit_layout {
                        for &field in fields {
                            if let Some(value) = parent.and_then(|p| p.layout.get(field)) {
                                style.layout.insert(field.into(), value.clone());
                            }
                        }
                    }
                    if dimension_key {
                        style.computed_lengths.insert(d.name.clone(), v.to_owned());
                    }
                }
                if d.name == "border-color" {
                    edges.current.fill(false);
                    border_current = false;
                }
                Ok(())
            })();
            if result.is_ok()
                && origin.is_none()
                && !d.name.starts_with("--")
                && track_sources
                && let Some(owner) = rules.iter().find(|rule| {
                    rule.origin.is_none()
                        && rule.scope.unwrap_or(0) == node.scopes.first().copied().unwrap_or(0)
                        && rule.values.iter().any(|decl| std::ptr::eq(decl, d))
                })
            {
                Arc::make_mut(style.origins.get_or_insert_with(Default::default))
                    .push((d.name.clone(), d.byte - owner.declaration_base));
            }
            if let Err((at, message)) = result {
                if origin.is_some()
                    && previous.is_none()
                    && let Some((memo, key)) = pending.take()
                {
                    // No memo on retry, so recursion is bounded to one level.
                    // External diagnostics are deduplicated at their source.
                    memo.failures.push(d.byte);
                    let mut restored =
                        Self::cascade(node, rules, parent, active, state, viewport, None)?;
                    memo.remember(key, &mut restored);
                    return Ok(restored);
                }
                if let (Some((file, warnings, base)), Some(before)) = (origin, previous) {
                    style = before;
                    let at = at - base;
                    if warnings.lock().unwrap().insert((at, message.clone())) {
                        ruvue_compiler::css_diagnostics::warn(
                            file,
                            at,
                            format!("skipped declaration: {message}"),
                        );
                    }
                    continue;
                }
                return Err((at, message));
            }
            // Only successfully applied declarations can support or trigger
            // RV9101. A later longhand can override just half of flex-flow.
            match d.name.as_str() {
                "flex-direction" => style.flex_sources[0] = d.byte + 1,
                "flex-wrap" => style.flex_sources[1] = d.byte + 1,
                "flex-line-count" => style.flex_sources[2] = d.byte + 1,
                "flex-flow" => {
                    for (i, name) in layout_longhands("flex-flow").iter().enumerate() {
                        if active_fields.is_empty() || active_fields.contains(name) {
                            style.flex_sources[i] = d.byte + 1;
                        }
                    }
                }
                _ => {}
            }
            let edge = edges::property(&d.name);
            author_border |= edge;
            if corner_radius(&d.name) || edge {
                native_frame = false;
            }
            let partial =
                !restore.is_empty() || !edge_restore.is_empty() || !radii_restore.is_empty();
            if partial {
                for (index, radius) in radii_restore {
                    style.radii[index] = radius;
                }
                for old in edge_restore {
                    edges.restore(&mut style, old);
                }
                for (field, computed, layout, path) in restore {
                    style.layout.remove(&path);
                    style.computed_lengths.remove(field);
                    if let Some(v) = layout {
                        style.layout.insert(path, v);
                    }
                    if let Some(v) = computed {
                        style.computed_lengths.insert(field.into(), v);
                    }
                }
                if d.important {
                    for field in active_fields {
                        if !style.important.iter().any(|s| s == field) {
                            style.important.push(field.into());
                        }
                    }
                }
                if reset_warning.is_none() {
                    continue;
                }
            }
            if !hint
                && d.name == "background"
                && !style.important.iter().any(|k| k == "background-clip")
            {
                style.effects.background_clip = None;
            }
            if !hint && matches!(d.name.as_str(), "background" | "background-color") {
                text_fill_source = Some((d.byte, origin));
            }
            if !hint
                && matches!(
                    d.name.as_str(),
                    "background" | "background-image" | "mask-image" | "mask"
                )
            {
                field_sources[usize::from(d.name.starts_with("mask"))] = Some((d.byte, origin));
            }
            if let (Some((file, warnings, base)), Some(message)) = (origin, reset_warning) {
                let at = d.byte - base;
                if warnings.lock().unwrap().insert((at, message.clone())) {
                    ruvue_compiler::css_diagnostics::warn(file, at, message);
                }
            }
            if !partial && !hint && d.important && !d.name.starts_with("--") {
                let (first, second) = match d.name.as_str() {
                    "place-items" => ("align-items", Some("justify-items")),
                    "place-content" => ("align-content", Some("justify-content")),
                    "place-self" => ("align-self", Some("justify-self")),
                    "flex-flow" => ("flex-direction", Some("flex-wrap")),
                    "gap" => ("row-gap", Some("column-gap")),
                    _ => style.physical_edges(&d.name),
                };
                let expanded_keys: &[&str] = match first {
                    "font" => &[
                        "font-size",
                        "font-family",
                        "font-style",
                        "font-weight",
                        "line-height",
                        "font-kerning",
                        "font-feature-settings",
                        "font-variation-settings",
                        "font-variant",
                        "font-variant-caps",
                        "font-variant-numeric",
                        "font-variant-ligatures",
                        "font-variant-east-asian",
                        "font-variant-alternates",
                    ],
                    "font-variant" => typography::VARIANTS,
                    _ => layout_longhands(first),
                };
                for key in std::iter::once(first)
                    .chain(second)
                    .chain(expanded_keys.iter().copied())
                {
                    let key = if key == "background-color" {
                        "background"
                    } else {
                        key
                    };
                    if !style.important.iter().any(|s| s == key) {
                        style.important.push(key.into());
                    }
                }
            }
        }
        if hint_color.is_some() || hint_opacity.is_some() {
            let (rgb, alpha) = hint_color.unwrap_or((0x757575, 255));
            let alpha = (alpha as f32 * hint_opacity.unwrap_or(1.)).round() as u32;
            style.placeholder = Some(if alpha == 255 {
                format!("ui::Ink::Rgb({rgb})")
            } else {
                format!("ui::Ink::Rgba({})", (rgb << 8) | alpha)
            });
        }
        // Unitless line height inherits as a multiplier of each element's own font.
        if let Some(factor) = style.line_factor {
            style.line = Some(factor * style.size.unwrap_or(16.));
        }
        // A shaped sentence has a single line-height. An explicit declaration
        // can share it only after the cascade, variables and font-relative
        // values have been resolved, regardless of declaration order.
        if node.tag == "span"
            && style.line != parent.and_then(|p| p.line)
            && let Some((_, declaration, _, _)) = cascade
                .iter()
                .rev()
                .find(|(_, d, _, _)| d.name == "line-height")
        {
            return Err((
                declaration.byte,
                "Inline span requires the same computed line-height as its paragraph".into(),
            ));
        }
        // Empty editors have no text child to measure. Reserve one line for
        // inputs and two for textareas, with a nominal twenty-column width.
        if !generated && matches!(node.source_tag.as_str(), "$before" | "$after") {
            style
                .layout
                .insert("display".into(), "Display::None".into());
        }
        if crate::elements::is_editor(node) {
            let em = style.size.unwrap_or(CONTROL_SIZE);
            let multiline = node.source_tag == "textarea";
            let count = |key: &str, default: f32| -> Result<f32, Error> {
                let Some(attr) = node.attribute_node(key) else {
                    return Ok(default);
                };
                attr.value
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n > 0 && attr.role == Role::Literal)
                    .map(f32::from)
                    .ok_or_else(|| {
                        (
                            attr.byte,
                            format!("Expected a positive integer {key} up to 65535"),
                        )
                    })
            };
            let rows = if multiline { count("rows", 2.)? } else { 1. };
            let columns = count(if multiline { "cols" } else { "size" }, 20.)?;
            // Chromium's 20-column intrinsic sizes include the editor gutter.
            // These are content dimensions, before CSS padding and border.
            let advance = if multiline { 7. } else { 7.7 };
            let width = (columns * advance * em / CONTROL_SIZE).round() + 15.;
            let height = rows * style.line.unwrap_or((em * 1.125).round());
            // A fallback intrinsic width must not turn an auto cross size into
            // a definite width. Leave explicit widths and non-stretch items alone.
            let stretch = parent
                .and_then(Self::column_alignment)
                .is_some_and(|default| {
                    style
                        .layout
                        .get("align_self")
                        .map_or(default, |a| a == "Some(AlignSelf::STRETCH)")
                })
                && !style.layout.get("position").is_some_and(|p| {
                    matches!(p.as_str(), "Position::Absolute" | "Position::Fixed")
                });
            if viewport.features.editor_metrics {
                let gutter = multiline
                    && style
                        .layout
                        .get("overflow.y")
                        .is_none_or(|v| v.ends_with("::Scroll"));
                style.editor_rows = Some((rows as u16, gutter));
            }
            for (axis, value) in [("width", width), ("height", height)] {
                if axis == "height" && viewport.features.editor_metrics && style.line.is_none() {
                    continue;
                }
                if axis == "width"
                    && (viewport.features.editor_metrics
                        || (!multiline && viewport.features.input_columns))
                {
                    if !stretch && style.layout.get("size.width").is_none_or(|w| w == "auto()") {
                        style.input_columns = Some(columns as u16);
                    }
                    continue;
                }
                if axis == "width" && stretch {
                    continue;
                }
                style
                    .layout
                    .entry(format!("size.{axis}"))
                    .or_insert_with(|| format!("length({value:?})"));
            }
        }
        // text-overflow only replaces ink when this box clips its inline axis.
        if node.tag == "text" && style.ellipsis && !style.layout.contains_key("overflow.x") {
            style.visible_overflow[0] = true;
        }
        // Single-line select clips its closed face on both axes even with
        // appearance:none. The option list has a separate scrolling box.
        if node.source_tag == "select" {
            style.visible_overflow = [false; 2];
            style.scroll = [false; 2];
            for axis in ["overflow.x", "overflow.y"] {
                style
                    .layout
                    .insert(axis.into(), "ui::taffy::Overflow::Clip".into());
            }
        }
        style.resolve_overflow_axes();
        if style.visible_overflow[0] {
            style.ellipsis = false;
        }
        if node.root {
            style.content = [
                Some(Length {
                    vw: 1.,
                    ..Default::default()
                }),
                Some(Length {
                    vh: 1.,
                    ..Default::default()
                }),
            ];
        }
        style.finish_document_style(node);
        // Atomic inlines and buttons shrink to the available line width
        // in normal flow. Flex and grid parents size their items separately.
        if parent.is_some_and(Self::block_container)
            && (node.source_tag == "button" || (node.tag == "div" && style.atomic_inline))
            && style.layout.get("size.width").is_none_or(|x| x == "auto()")
            && !style
                .layout
                .get("position")
                .is_some_and(|x| matches!(x.as_str(), "Position::Absolute" | "Position::Fixed"))
        {
            style
                .layout
                .insert("size.width".into(), "Dimension::fit_content()".into());
        }
        // A normal-flow auto block fills its containing block after margins.
        let fills = !style.atomic_inline
            && !node.root
            && matches!(node.tag.as_str(), "div" | "window" | "form")
            && (node.source_tag == "html" || parent.is_some_and(Self::block_container))
            && style.layout.get("size.width").is_none_or(|x| x == "auto()")
            && !style
                .layout
                .get("position")
                .is_some_and(|x| matches!(x.as_str(), "Position::Absolute" | "Position::Fixed"))
            && !["min_size.width", "max_size.width", "aspect_ratio"]
                .iter()
                .any(|k| style.layout.contains_key(*k));
        if fills {
            style.content[0] = style.basis[0];
        }
        // For select the native appearance flag controls the indicator only.
        // Keep its cascade separate from appearance until both have resolved.
        if node.source_tag == "select" {
            style.plain_select = style.plain_control;
            style.plain_control |= hide_indicator;
        }
        edges.finish(&mut style, border_current);
        if node.source_tag == "button" {
            style.themed_button &= native_appearance;
            style.finish_button(state, text_fill_source.is_some(), author_border);
        }
        if style.editor_rows.is_some() {
            if native_frame {
                // Upper bit identifies the unstyled editor. Low nibble is TRBL.
                style.ua_inset |= 16;
            } else if style.ua_inset == 15
                && style.border == ink("#767676")
                && style.sides.iter().all(Option::is_none)
                && style.radii == [0.; 4]
            {
                // Author square corners disable the theme. The remaining UA
                // border is the full CSS inset, with dark top and left edges.
                style.ua_inset = 0;
                style.border = ink("#212121");
                style.sides[1] = ink("#cacaca");
                style.sides[2] = ink("#cacaca");
            }
        }
        for (axis, sides) in [["left", "right"], ["top", "bottom"]].iter().enumerate() {
            let auto_width = fills && axis == 0;
            if !auto_width
                && style
                    .layout
                    .get("box_sizing")
                    .is_some_and(|x| x == "BoxSizing::ContentBox")
            {
                continue;
            }
            for side in sides {
                for v in ["padding", "border", "margin"]
                    .iter()
                    .filter(|k| **k != "margin" || auto_width)
                    .filter_map(|kind| style.layout.get(&format!("{kind}.{side}")))
                {
                    style.content[axis] = style.content[axis].and_then(|n| {
                        Some(
                            n.plus(Length {
                                px: -v
                                    .strip_prefix("length(")?
                                    .strip_suffix(')')?
                                    .parse::<f32>()
                                    .ok()?,
                                ..Default::default()
                            }),
                        )
                    });
                }
            }
        }
        if let Some(at) = motion_at {
            motion.finish(&mut style, viewport, state, motion_dark, at)?;
            if project_transitions {
                style.transition = style.effects.project_transitions(node.tag != "text");
            }
        }
        if style.effects.background_clip.is_some()
            && (style.effects.gradient.is_some()
                || style.effects.overlay.is_some()
                || style.effects.layer_background.is_some()
                || style.relative_background.is_some())
        {
            return Err((
                clip_source.unwrap_or(node.byte),
                "Inner background clipping requires a solid background".into(),
            ));
        }
        if style
            .effects
            .compose(translation, rotation, scaling)
            .is_none()
        {
            let message = "Unsupported CSS transform composition (shear or overflow)".to_owned();
            if let Some((byte, Some((file, warnings, base)))) = scale_source {
                let at = byte - base;
                if warnings.lock().unwrap().insert((at, message.clone())) {
                    ruvue_compiler::css_diagnostics::warn(
                        file,
                        at,
                        format!("skipped declaration: {message}"),
                    );
                }
                style
                    .effects
                    .compose(translation, rotation, [1.; 2])
                    .ok_or((byte, message))?;
            } else {
                return Err((scale_source.map_or(node.byte, |v| v.0), message));
            }
        }
        if let Some(line) = style.outline.line {
            // A declared outline replaces the default keyboard focus decoration.
            style.hide_outline = true;
            if line == OutlineLine::Auto {
                style.ua_inset |= 32;
            }
            let width = style.outline.width.unwrap_or(3.);
            if line == OutlineLine::Auto || (line == OutlineLine::Solid && width > 0.) {
                style.outer_outline = Some((
                    width,
                    style
                        .outline
                        .color
                        .clone()
                        .unwrap_or_else(|| style.text_ink()),
                ));
            }
        }
        // Remember the default before choosing a Taffy display for text in
        // normal flow. A sibling may establish a line of separate inline boxes.
        style.implicit_inline_text = node.tag == "text"
            && node.source_tag == "span"
            && !style.layout.contains_key("display");
        // A flex leaf would avoid the entire float. Let Taffy share the parent
        // block context and leave explicit formatting contexts untouched.
        if node.tag == "text"
            && style.wrap
            && parent.is_some_and(Self::block_container)
            && !style.layout.contains_key("display")
            && !style
                .layout
                .get("position")
                .is_some_and(|v| matches!(v.as_str(), "Position::Absolute" | "Position::Fixed"))
            && style
                .layout
                .get("float")
                .is_none_or(|v| v == "ui::taffy::Float::None")
            && style
                .layout
                .get("contain")
                .is_none_or(|v| v == "ui::taffy::Contain::NONE")
            && !style.layout.contains_key("align_content")
        {
            style
                .layout
                .insert("display".into(), "Display::Block".into());
        }

        // Chrome's Chinese Windows profile applies a minimum to the default
        // heading font after resolving em margins. Keep explicit sizes intact.
        if node.source_tag == "h6" && !cascade.iter().any(|v| v.1.name == "font-size") {
            style.size = style.size.map(|size| size.max(12.));
        }
        if !node.inline_children.is_empty() {
            let mut paints = Vec::new();
            style.run_paints(
                &node.inline_children,
                rules,
                state,
                viewport,
                &mut paints,
                false,
            )?;
            style.runs = paints;
        } else if node.tag == "text"
            && (style.italic || style.underline || style.strike || style.overline)
        {
            style.runs.push(style.run_paint(false));
        }
        // An unset Ruvis paragraph enables emergency breaks. Wrapping CSS
        // text starts at overflow-wrap: normal, even without a declaration.
        if viewport.features.paragraph_style
            && ((node.tag == "text" && style.wrap)
                || style.runs.iter().any(|run| (run.8).1.is_some()))
        {
            style.paragraph.get_or_insert_with(Default::default);
        }
        // A software fill covers the draw clip in Ruvis 0.2.3 (CSS-43).
        // Never change overflow to make it match a background rectangle.
        if matches!(node.tag.as_str(), "text" | "span")
            && !(viewport.features.text_background && node.tag == "text")
            && !(viewport.features.run_styles && node.tag == "span")
            && style.text_background().is_some()
            && (node.tag == "span"
                || style.visible_overflow.contains(&true)
                || style.radii.iter().any(|&r| r != 0.))
        {
            let reason = "Text backgrounds require a rectangular, clipped text box";
            let (at, origin) = text_fill_source.unwrap_or((node.byte, None));
            if let Some((file, warnings, base)) = origin {
                let offset = at - base;
                if warnings.lock().unwrap().insert((offset, reason.into())) {
                    ruvue_compiler::css_diagnostics::warn(
                        file,
                        offset,
                        format!("skipped declaration: {reason}"),
                    );
                }
                style.background = None;
                style.alpha = None;
            } else {
                return Err((at, reason.into()));
            }
        }
        // Ruvis computes the polar angle in normalized coordinates. A
        // non-square box would change the angle at every off-axis sample.
        let square = style.layout.get("size.width").is_some_and(|w| {
            w.starts_with("length(") && style.layout.get("size.height") == Some(w)
        });
        for (index, layer) in [
            &mut style.effects.layer_background,
            &mut style.effects.layer_mask,
        ]
        .into_iter()
        .enumerate()
        {
            let Some(fill) = layer else { continue };
            let reason =
                if !square
                    && (matches!(fill.field, ruvue_view::binary::LayerField::Conic(..))
                        || index == 0
                            && style.effects.underlays.iter().any(|f| {
                                matches!(f.field, ruvue_view::binary::LayerField::Conic(..))
                            }))
                {
                    "conic-gradient requires equal definite dimensions"
                } else if index == 0 && !style.shadows.is_empty() {
                    "layer backgrounds require boxes without outer shadows"
                } else if index == 0
                    && style.radii.iter().any(|v| *v != 0.)
                    && !(viewport.features.precise_layers
                        && std::iter::once(&*fill)
                            .chain(&style.effects.underlays)
                            .all(|f| matches!(f.field, ruvue_view::binary::LayerField::Linear(..))))
                {
                    "rounded layer backgrounds require linear gradients and layer-effects=1"
                } else {
                    continue;
                };
            let (at, origin) = field_sources[index].unwrap_or((node.byte, None));
            if let Some((file, warnings, base)) = origin {
                let offset = at - base;
                if warnings.lock().unwrap().insert((offset, reason.into())) {
                    ruvue_compiler::css_diagnostics::warn(
                        file,
                        offset,
                        format!("skipped declaration: {reason}"),
                    );
                }
                if index == 0 {
                    style.effects.underlays.clear();
                }
                *layer = None;
            } else {
                return Err((at, reason.into()));
            }
        }
        if style.wrap && style.ellipsis {
            return Err((node.byte, "Ellipsis requires white-space: nowrap".into()));
        }
        if let Some((memo, key)) = pending {
            memo.remember(key, &mut style);
        }
        Ok(style)
    }

    fn box_fields<'a>(&self, key: &'a str) -> Vec<&'a str> {
        let longhands = layout_longhands(key);
        if !longhands.is_empty() {
            return longhands.to_vec();
        }
        match key {
            k if edges::property(k) => edges::fields(
                k,
                self.layout
                    .get("direction")
                    .is_some_and(|v| v.ends_with("::Rtl")),
            ),
            "padding" => vec![
                "padding-top",
                "padding-right",
                "padding-bottom",
                "padding-left",
            ],
            "margin" => vec!["margin-top", "margin-right", "margin-bottom", "margin-left"],
            "gap" => vec!["row-gap", "column-gap"],
            "inset" => vec!["top", "right", "bottom", "left"],
            _ => {
                let (first, second) = self.physical_edges(key);
                std::iter::once(first).chain(second).collect()
            }
        }
    }

    fn physical_edges<'a>(&self, key: &'a str) -> (&'a str, Option<&'a str>) {
        let rtl = self
            .layout
            .get("direction")
            .is_some_and(|v| v.ends_with("::Rtl"));
        // Resolve once for both the computed corner and its important key.
        match key {
            "border-start-start-radius"
            | "border-start-end-radius"
            | "border-end-start-radius"
            | "border-end-end-radius" => {
                let right = key.ends_with("-end-radius") ^ rtl;
                return (
                    match (key.starts_with("border-end-"), right) {
                        (false, false) => "border-top-left-radius",
                        (false, true) => "border-top-right-radius",
                        (true, true) => "border-bottom-right-radius",
                        (true, false) => "border-bottom-left-radius",
                    },
                    None,
                );
            }
            _ => {}
        }
        let (start, end) = match key {
            "inset-inline" | "inset-inline-start" | "inset-inline-end" => {
                if rtl {
                    ("right", "left")
                } else {
                    ("left", "right")
                }
            }
            "inset-block" | "inset-block-start" | "inset-block-end" => ("top", "bottom"),
            "padding-inline" | "padding-inline-start" | "padding-inline-end" => {
                if rtl {
                    ("padding-right", "padding-left")
                } else {
                    ("padding-left", "padding-right")
                }
            }
            "margin-inline" | "margin-inline-start" | "margin-inline-end" => {
                if rtl {
                    ("margin-right", "margin-left")
                } else {
                    ("margin-left", "margin-right")
                }
            }
            "padding-block" | "padding-block-start" | "padding-block-end" => {
                ("padding-top", "padding-bottom")
            }
            "margin-block" | "margin-block-start" | "margin-block-end" => {
                ("margin-top", "margin-bottom")
            }
            _ => return (key, None),
        };
        if key.ends_with("-start") {
            (start, None)
        } else if key.ends_with("-end") {
            (end, None)
        } else {
            (start, Some(end))
        }
    }

    fn set(
        &mut self,
        d: &Declaration,
        key: &str,
        v: &str,
        node: &UiNode,
        mode: layers::Mode,
    ) -> Option<()> {
        let dark = mode.dark;
        let panel = node.tag != "text";
        if key.starts_with("background") || key.starts_with("border") {
            self.themed_button = false;
        }
        if key == "display" {
            self.contents = false;
            self.inline_text = v == "inline" && node.source_tag == "span";
            self.atomic_inline = matches!(v, "inline-block" | "inline-flex" | "inline-grid");
        }
        match (key, v) {
            ("background-repeat", "no-repeat") => {
                self.box_media |= 2;
                return Some(());
            }
            ("background-size", "cover") => {
                self.box_media |= 4;
                return Some(());
            }
            _ => {}
        }
        let field = key.replace('-', "_");
        let value = match key {
            "letter-spacing"
            | "font-feature-settings"
            | "font-variation-settings"
            | "font-kerning"
            | "font-variant"
            | "font-variant-alternates"
            | "font-variant-east-asian"
            | "font-variant-ligatures"
            | "font-variant-numeric"
            | "font-variant-caps"
                if !matches!(node.source_tag.as_str(), "input" | "textarea") =>
            {
                return self.typography.apply(key, v);
            }
            "text-transform" if !matches!(node.source_tag.as_str(), "input" | "textarea") => {
                self.text_case = match v {
                    "none" => 0,
                    "uppercase" => 1,
                    "lowercase" => 2,
                    "capitalize" => 3,
                    _ => return None,
                };
                return Some(());
            }
            "writing-mode"
                if node.source_tag == "input" && node.attribute("type") == Some("range") =>
            {
                self.range_vertical = match v {
                    "horizontal-tb" | "initial" | "unset" => false,
                    "vertical-lr" | "vertical-rl" => true,
                    _ => return None,
                };
                return Some(());
            }
            "direction" => direction(v)?,
            "mask-image" | "mask" if node.tag != "window" => {
                let current = self
                    .text_alpha
                    .map_or((self.color.unwrap_or(0), 255), |c| (c >> 8, c as u8));
                let simple = effects::radial_mask(v);
                let layer = if simple.is_none() && !matches!(v, "none" | "initial" | "unset") {
                    let width = self
                        .layout
                        .get("size.width")
                        .and_then(|s| s.strip_prefix("length(")?.strip_suffix(')')?.parse().ok());
                    Some(layers::parse_mask(v, current, width, mode)?)
                } else {
                    None
                };
                self.effects.mask = simple;
                self.effects.layer_mask = layer;
                return Some(());
            }
            "opacity" => {
                let n = if let Some(t) = v.strip_suffix('%') {
                    number(t)? / 100.
                } else {
                    number(v)?
                };
                self.effects.opacity = Some((n <= 1.).then_some(n)?);
                return Some(());
            }
            "z-index" if node.tag != "window" => {
                self.effects.z = if v == "auto" {
                    None
                } else {
                    Some(v.parse().ok()?)
                };
                return Some(());
            }
            "transform" => {
                self.effects.transform = if v == "none" {
                    None
                } else {
                    Some(effects::transform(v)?)
                };
                return Some(());
            }
            "background" | "background-image"
                if node.tag == "div"
                    && (ruvue_css::relative::parse(v).is_some_and(|g| g.repeat)
                        || (key == "background-image" && ruvue_compiler::css_url(v).is_some())) =>
            {
                self.background_url_byte = d.byte;
                self.relative_background = Some(v.into());
                self.effects.underlays.clear();
                self.effects.layer_background = None;
                self.effects.gradient = None;
                self.effects.overlay = None;
                return Some(());
            }
            "background" | "background-image"
                if node.tag == "div"
                    && !matches!(node.source_tag.as_str(), "html" | "body")
                    && (layers::multiple(v)
                        || v.starts_with("conic-gradient(")
                        || v.starts_with("radial-gradient(")
                        || v.starts_with("linear-gradient(")
                            && effects::gradient(v).is_none()
                            && effects::overlay(v, dark).is_none()
                        || key == "background"
                            && (matches!(
                                v.to_ascii_lowercase().as_str(),
                                "scroll" | "repeat" | "no-repeat"
                            ) || css_components::<5>(v)
                                .is_some_and(|[_, second, ..]| !second.is_empty()))) =>
            {
                let current = self
                    .text_alpha
                    .map_or((self.color.unwrap_or(0), 255), |c| (c >> 8, c as u8));
                let stack = layers::stack(v, current, key == "background", mode)?;
                let mut images = stack.images.into_iter();
                self.effects.layer_background = images.next();
                self.effects.underlays = images.collect();
                if key == "background" {
                    self.background = stack.color.and_then(|(rgb, a)| (a == 255).then_some(rgb));
                    self.alpha = stack
                        .color
                        .and_then(|(rgb, a)| (a < 255).then_some((rgb << 8) | u32::from(a)));
                }
                self.effects.gradient = None;
                self.effects.overlay = None;
                return Some(());
            }
            "background" | "background-image"
                if panel && (v == "none" || v.starts_with("linear-gradient(")) =>
            {
                if key == "background" {
                    self.background = None;
                    self.alpha = None
                }
                self.effects.underlays.clear();
                self.effects.layer_background = None;
                self.background_url_byte = 0;
                self.relative_background = None;
                self.effects.overlay = effects::overlay(v, dark);
                self.effects.gradient = if v == "none" || self.effects.overlay.is_some() {
                    None
                } else {
                    Some(effects::gradient(v)?)
                };
                return Some(());
            }
            "background" if v == "none" => {
                self.background = None;
                self.alpha = None;
                return Some(());
            }
            "background" | "background-color" => {
                if key == "background" {
                    self.effects.overlay = None;
                    self.effects.underlays.clear();
                    self.effects.layer_background = None;
                    self.effects.gradient = None
                }
                let current = self
                    .text_alpha
                    .map_or((self.color.unwrap_or(0), 255), |c| (c >> 8, c as u8));
                let (rgb, a) = perceptual::parse_with_current(v, current)?;
                self.background = (a == 255).then_some(rgb);
                self.alpha = (a < 255).then_some((rgb << 8) | u32::from(a));
                return Some(());
            }
            "object-fit" if matches!(node.tag.as_str(), "img" | "surface") => {
                self.object_fit = Some(
                    match v {
                        "fill" => "Stretch",
                        "contain" => "Contain",
                        "cover" => "Cover",
                        "none" => "Natural",
                        "scale-down" => "ScaleDown",
                        _ => return None,
                    }
                    .into(),
                );
                return Some(());
            }
            "object-position" if matches!(node.tag.as_str(), "img" | "surface") => {
                let part = |v: &str, horizontal: bool| match v {
                    "center" => Some(0.5),
                    "left" if horizontal => Some(0.),
                    "right" if horizontal => Some(1.),
                    "top" if !horizontal => Some(0.),
                    "bottom" if !horizontal => Some(1.),
                    "0" => Some(0.),
                    _ => v
                        .strip_suffix('%')?
                        .parse::<f32>()
                        .ok()
                        .filter(|n| n.is_finite())
                        .map(|n| n / 100.),
                };
                let mut parts = v.split_whitespace();
                let first = parts.next()?;
                let second = parts.next().unwrap_or("center");
                if parts.next().is_some() {
                    return None;
                }
                let (x, y) =
                    if matches!(first, "top" | "bottom") || matches!(second, "left" | "right") {
                        (second, first)
                    } else {
                        (first, second)
                    };
                self.object_position = Some([part(x, true)?, part(y, false)?]);
                return Some(());
            }
            "border-radius"
                if matches!(node.tag.as_str(), "img" | "surface") && v.ends_with('%') =>
            {
                self.image_radius = Some(number(v.strip_suffix('%')?)? / 100.);
                return Some(());
            }
            "border-radius" => {
                self.image_radius = None;
                let values = v.split_whitespace().map(px).collect::<Option<Vec<_>>>()?;
                self.radii = match values.as_slice() {
                    [a] => [*a; 4],
                    [a, b] => [*a, *b, *a, *b],
                    [a, b, c] => [*a, *b, *c, *b],
                    [a, b, c, d] => [*a, *b, *c, *d],
                    _ => return None,
                };
                return Some(());
            }
            "color-scheme" => return Some(()),
            "resize" if node.source_tag == "textarea" => {
                self.resize = match v {
                    "none" => 0,
                    "horizontal" => 1,
                    "vertical" => 2,
                    "both" => 3,
                    _ => return None,
                };
                return Some(());
            }
            // Lists currently have no generated marker. Only accept explicit suppression.
            "list-style-type" | "list-style" if v.eq_ignore_ascii_case("none") => return Some(()),
            "box-sizing" => match v {
                "border-box" => "BoxSizing::BorderBox",
                "content-box" => "BoxSizing::ContentBox",
                _ => return None,
            }
            .into(),
            "contain" => format!(
                "ui::taffy::Contain::{}",
                match v {
                    "none" => "NONE",
                    "layout" => "LAYOUT",
                    "paint" => "PAINT",
                    "content" | "layout paint" | "paint layout" => "CONTENT",
                    _ => return None,
                }
            ),
            "scrollbar-width" if panel => format!(
                "{:?}",
                match v {
                    "none" | "auto" => 0.0,
                    "thin" => 8.0,
                    _ => px(v)?,
                }
            ),
            "overflow" | "overflow-x" | "overflow-y" => {
                let mut parts = v.split_whitespace();
                let first = parts.next()?;
                let second = if key == "overflow" {
                    parts.next().unwrap_or(first)
                } else {
                    first
                };
                if parts.next().is_some() {
                    return None;
                }
                for (i, (axis, val)) in [("x", first), ("y", second)].into_iter().enumerate() {
                    if key != "overflow" && !key.ends_with(axis) {
                        continue;
                    }
                    self.visible_overflow[i] = val == "visible";
                    self.scroll[i] = matches!(val, "auto" | "scroll");
                    let kind = match val {
                        "hidden" => "Hidden",
                        "clip" => "Clip",
                        "visible" => "Visible",
                        "auto" | "scroll" => "Scroll",
                        _ => return None,
                    };
                    self.layout.insert(
                        format!("overflow.{axis}"),
                        format!("ui::taffy::Overflow::{kind}"),
                    );
                }
                return Some(());
            }
            "border-color" => {
                if let Some(color) = ink(v) {
                    self.border = Some(color);
                    self.sides = Default::default();
                    return Some(());
                }
                let colors = v.split_whitespace().map(ink).collect::<Option<Vec<_>>>()?;
                let sides = match colors.as_slice() {
                    [a] => [a, a, a, a],
                    [a, b] => [a, b, a, b],
                    [a, b, c] => [a, b, c, b],
                    [a, b, c, d] => [a, b, c, d],
                    _ => return None,
                };
                self.border = Some(sides[0].clone());
                self.sides = sides.map(|s| (s != sides[0]).then(|| s.clone()));
                return Some(());
            }
            "border-top-left-radius"
            | "border-top-right-radius"
            | "border-bottom-right-radius"
            | "border-bottom-left-radius" => {
                self.radii[CORNERS.iter().position(|&k| k == key)?] = px(v)?;
                return Some(());
            }
            "box-shadow" if panel => {
                let current = self
                    .text_alpha
                    .unwrap_or((self.color.unwrap_or_default() << 8) | 255);
                let parsed = box_shadows(v, dark, current)?;
                self.shadows = parsed.outer;
                self.inset_shadows = parsed.inset;
                return Some(());
            }
            "font-family" => {
                self.families = v
                    .split(',')
                    .map(|s| s.trim().trim_matches(['\'', '"']).to_owned())
                    .collect();
                return (!self.families.iter().any(String::is_empty)).then_some(());
            }
            "line-height" => {
                let (line, factor) = if v == "normal" {
                    (None, None)
                } else if let Ok(n) = v.parse::<f32>() {
                    if !n.is_finite() || n < 0. {
                        return None;
                    }
                    (None, Some(n))
                } else {
                    (Some(px(v).filter(|v| *v >= 0.)?), None)
                };
                self.line = line;
                self.line_factor = factor;
                return Some(());
            }
            "float" => format!(
                "ui::taffy::Float::{}",
                match v {
                    "left" => "Left",
                    "right" => "Right",
                    "none" => "None",
                    _ => return None,
                }
            ),
            "clear" => format!(
                "ui::taffy::Clear::{}",
                match v {
                    "left" => "Left",
                    "right" => "Right",
                    "both" => "Both",
                    "none" => "None",
                    _ => return None,
                }
            ),
            "flex-line-count" if panel => {
                let mut input = cssparser::Parser::new(v);
                let n = u16::try_from(input.expect_integer().ok()?).ok()?;
                input.expect_exhausted().ok()?;
                (n > 0).then(|| n.to_string())?
            }
            "text-align" => {
                // Ordinary alignment affects glyphs only. Taffy's legacy values also move block children.
                let (align, legacy) = match v {
                    "auto" => (None, None),
                    "start" => (Some("Start"), None),
                    "end" => (Some("End"), None),
                    "left" => (Some("Left"), None),
                    "center" => (Some("Center"), None),
                    "right" => (Some("Right"), None),
                    "-webkit-left" | "-moz-left" => (Some("Left"), Some("LegacyLeft")),
                    "-webkit-right" | "-moz-right" => (Some("Right"), Some("LegacyRight")),
                    "-webkit-center" | "-moz-center" => (Some("Center"), Some("LegacyCenter")),
                    _ => return None,
                };
                self.align = align.map(str::to_owned);
                if let Some(kind) = legacy {
                    self.layout
                        .insert("text_align".into(), format!("ui::taffy::TextAlign::{kind}"));
                } else {
                    self.layout.remove("text_align");
                }
                return Some(());
            }
            "filter" | "backdrop-filter" | "mix-blend-mode" if node.tag == "div" => {
                let current = self
                    .text_alpha
                    .unwrap_or((self.color.unwrap_or_default() << 8) | 255);
                return composite::apply(&mut self.effects.composite, key, v, dark, current);
            }
            "text-wrap" | "text-wrap-mode" => {
                self.wrap = match v {
                    "wrap" | "initial" => true,
                    "nowrap" => false,
                    _ => return None,
                };
                self.white_space = Some(self.wrap);
                return Some(());
            }
            "white-space" => {
                self.preserve_spaces = v == "pre";
                self.wrap = match v {
                    "normal" => true,
                    "nowrap" | "pre" => false,
                    _ => return None,
                };
                self.white_space = Some(self.wrap);
                return Some(());
            }
            "text-overflow" if !panel => {
                self.ellipsis = match v {
                    "ellipsis" => true,
                    "clip" => false,
                    _ => return None,
                };
                return Some(());
            }
            "color" => {
                ink(v)?;
                self.local_color = true;
                self.color = rgb(v);
                self.text_alpha = rgba(v);
                return Some(());
            }
            "font-style" if matches!(v, "normal" | "italic") => {
                self.italic = v == "italic";
                return Some(());
            }
            "text-decoration" | "text-decoration-line" if matches!(v, "none" | "underline") => {
                self.underline = v == "underline";
                return Some(());
            }
            "font-size" => {
                self.size = Some(px(v).filter(|x| *x > 0. && *x <= 512.)?);
                return Some(());
            }
            "font-weight" => {
                self.weight = Some(match v {
                    "normal" => 400,
                    "bold" => 700,
                    _ => v.parse().ok().filter(|w| (1..=1000).contains(w))?,
                });
                return Some(());
            }
            "table-layout" if node.source_tag == "table" && v == "fixed" => {
                self.fixed_table = true;
                return Some(());
            }
            "border-collapse" if node.source_tag == "table" && v == "collapse" => {
                self.collapsed_table = true;
                return Some(());
            }
            "vertical-align"
                if matches!(node.source_tag.as_str(), "table" | "td" | "th") && v == "middle" =>
            {
                return Some(());
            }
            "display"
                if matches!(
                    (node.source_tag.as_str(), v),
                    ("table", "table")
                        | ("thead", "table-header-group" | "table-row-group")
                        | ("tbody", "table-row-group")
                        | ("tr", "table-row")
                        | ("td" | "th", "table-cell")
                ) =>
            {
                "Display::Block".into()
            }
            "display" if v == "none" && !node.root => "Display::None".into(),
            "display" => match v {
                "inline" if self.inline_text => "Display::Block",
                "contents"
                    if node.tag == "div"
                        && !node.root
                        && !matches!(
                            node.source_tag.as_str(),
                            "html" | "body" | "window" | "dialog"
                        )
                        && node.attribute("popover").is_none() =>
                {
                    self.contents = true;
                    "Display::None"
                }
                "inline-block" if node.source_tag == "button" => "Display::Flex",
                "inline-block" => "Display::Block",
                "inline-flex" | "flex" => "Display::Flex",
                "inline-grid" => "Display::Grid",
                "block" => "Display::Block",
                "grid" => "Display::Grid",
                _ => return None,
            }
            .into(),
            "flex-flow" if panel => {
                let (direction, wrap) = ruvue_css::parse_flex_flow(v)?;
                self.set(d, "flex-direction", direction, node, mode)?;
                return self.set(d, "flex-wrap", wrap, node, mode);
            }
            "place-items" | "place-content" | "place-self" => {
                let (align, justify) = ruvue_css::parse_alignment(key, v)?;
                let suffix = key.strip_prefix("place-")?;
                self.set(d, &format!("align-{suffix}"), &align, node, mode)?;
                return self.set(d, &format!("justify-{suffix}"), &justify, node, mode);
            }
            "flex-direction" if panel => format!(
                "FlexDirection::{}",
                match v {
                    "row" => "Row",
                    "column" => "Column",
                    "row-reverse" => "RowReverse",
                    "column-reverse" => "ColumnReverse",
                    _ => return None,
                }
            ),
            "flex-wrap" if panel => format!(
                "FlexWrap::{}",
                match v {
                    "wrap" => "Wrap",
                    "nowrap" => "NoWrap",
                    "wrap-reverse" => "WrapReverse",
                    "balance" | "wrap balance" | "balance wrap" => "Balance",
                    "wrap-reverse balance" | "balance wrap-reverse" => "BalanceReverse",
                    _ => return None,
                }
            ),
            "flex" => {
                let words = v.split_whitespace().collect::<Vec<_>>();
                let (g, s, b) = match words.as_slice() {
                    ["none"] => ("0", "0", "auto"),
                    ["initial"] => ("0", "1", "auto"),
                    [g] if number(g).is_some() => (*g, "1", "0%"),
                    [g, s] if number(s).is_some() => (*g, *s, "0%"),
                    [g, b] => (*g, "1", *b),
                    [b] if *b != "auto" => ("1", "1", *b),
                    ["auto"] => ("1", "1", "auto"),
                    [g, s, b] => (*g, *s, *b),
                    _ => return None,
                };
                self.layout
                    .insert("flex_grow".into(), format!("{:?}", number(g)?));
                self.layout
                    .insert("flex_shrink".into(), format!("{:?}", number(s)?));
                self.layout.insert("flex_basis".into(), dimension(b)?);
                return Some(());
            }
            "flex-grow" | "flex-shrink" => format!("{:?}", number(v)?),
            "flex-basis" => dimension(v)?,
            "position" if v == "static" => {
                // Taffy uses Relative as its default. Preserve the distinction
                // between normal flow and an explicitly positioned box.
                self.layout.remove("position");
                return Some(());
            }
            "position" => match v {
                "absolute" => "Position::Absolute",
                "fixed" => "Position::Fixed",
                "relative" => "Position::Relative",
                _ => return None,
            }
            .into(),
            "aspect-ratio" if v == "auto" => {
                self.layout.remove(&field);
                return Some(());
            }
            "aspect-ratio" => {
                let (a, b) = v.split_once('/').unwrap_or((v, "1"));
                let n = number(a.trim())? / number(b.trim())?;
                if !n.is_finite() || n <= 0. {
                    return None;
                }
                format!("Some({n:?})")
            }
            "justify-items" | "justify-self" | "align-items" | "justify-content"
            | "align-content" | "align-self" => {
                let content = key.ends_with("content");
                let (word, _) = ruvue_css::parse_alignment(key, v)?;
                if word == "auto" {
                    self.layout.remove(&field);
                    return Some(());
                }
                let constant = word.replace(['-', ' '], "_").to_ascii_uppercase();
                if content {
                    format!("AlignContent::{constant}")
                } else if key.ends_with("-self") {
                    format!("Some(AlignSelf::{constant})")
                } else {
                    format!("AlignItems::{constant}")
                }
            }
            "grid" | "grid-template" if panel => return grid::shorthand(&mut self.layout, key, v),
            "grid-template-rows" | "grid-template-columns" if panel => {
                let (tracks, names) = grid::tracks(v, false)?;
                self.layout
                    .insert(format!("{}_names", field.strip_suffix('s')?), names);
                tracks
            }
            "grid-template-areas" if panel => grid::areas(v)?,
            "grid-auto-columns" | "grid-auto-rows" if panel => grid::tracks(v, true)?.0,
            "grid-auto-flow" if panel => format!(
                "GridAutoFlow::{}",
                match v {
                    "row" => "Row",
                    "column" => "Column",
                    "dense" | "row dense" | "dense row" => "RowDense",
                    "column dense" | "dense column" => "ColumnDense",
                    _ => return None,
                }
            ),
            "grid-column" | "grid-row" | "grid-area" | "grid-column-start" | "grid-column-end"
            | "grid-row-start" | "grid-row-end" => {
                if let ruvue_css::Measure::GridPlacement { start, span } = d.value
                    && u32::from(start) + u32::from(span) > 32768
                {
                    return None;
                }
                return grid::place(&mut self.layout, key, v);
            }
            "padding" | "margin" | "inset" | "border-width" => {
                let sides = match css_components::<4>(v)? {
                    [a, "", "", ""] => [a; 4],
                    [a, b, "", ""] => [a, b, a, b],
                    [a, b, c, ""] => [a, b, c, b],
                    sides => sides,
                };
                if key == "border-width" {
                    self.ua_inset = 0;
                    for (side, val) in ["top", "right", "bottom", "left"].into_iter().zip(sides) {
                        self.layout.insert(
                            format!("border.{side}"),
                            format!("length({:?})", edges::width(val)?),
                        );
                    }
                    return Some(());
                }
                for (side, val) in ["top", "right", "bottom", "left"].into_iter().zip(sides) {
                    if key == "inset" {
                        self.set(d, side, val, node, mode)?;
                    } else {
                        self.set(d, &format!("{key}-{side}"), val, node, mode)?;
                    }
                }
                return Some(());
            }
            "gap" | "row-gap" | "column-gap" if panel => {
                let (a, b) = if key == "gap" {
                    logical_pair(v)?
                } else {
                    (v, v)
                };
                let gap = |v: &str| length(if v == "normal" { "0" } else { v }, false);
                let (val, column) = (gap(a)?, gap(b)?);
                if key != "column-gap" {
                    self.layout.insert("gap.height".into(), val.clone());
                }
                if key != "row-gap" {
                    self.layout.insert("gap.width".into(), column);
                }
                return Some(());
            }
            _ => {
                let (path, auto) = match key {
                    "top" | "left" | "bottom" | "right" => (format!("inset.{key}"), true),
                    "width" | "height" if !node.root => (format!("size.{key}"), true),
                    "min-width" | "min-height" | "max-width" | "max-height" if !node.root => {
                        (field.replace('_', "_size."), true)
                    }
                    "padding-left" | "padding-right" | "padding-top" | "padding-bottom"
                    | "margin-left" | "margin-right" | "margin-top" | "margin-bottom" => {
                        (field.replace('_', "."), key.starts_with("margin"))
                    }
                    _ => return None,
                };
                if spacing_property(key) || matches!(key, "top" | "bottom" | "left" | "right") {
                    self.computed_lengths.insert(key.into(), v.into());
                }
                let axis = usize::from(key.ends_with("height") || matches!(key, "top" | "bottom"));
                let measured = values::measure(v);
                if measured.is_none()
                    && matches!(
                        key,
                        "width"
                            | "height"
                            | "min-width"
                            | "max-width"
                            | "min-height"
                            | "max-height"
                    )
                    && let Some((op, terms)) = values::comparison(v)
                {
                    let terms = terms
                        .into_iter()
                        .map(|term| term.definite(self.basis[axis]))
                        .collect::<Option<Vec<_>>>()?;
                    if terms
                        .iter()
                        .any(|l| ![l.px, l.vw, l.vh].into_iter().all(f32::is_finite))
                    {
                        return None;
                    }
                    self.viewport.remove(&path);
                    if matches!(key, "width" | "height") {
                        self.content[axis] = None;
                    }
                    self.layout
                        .insert(path.clone(), values::comparison_formula(op, &terms));
                    self.comparisons.insert(path, (op, terms));
                    return Some(());
                }
                if matches!(key, "width" | "height") {
                    self.content[axis] = measured.and_then(|l| l.definite(self.basis[axis]));
                }
                if let Some(l) = measured
                    && (l.vw != 0. || l.vh != 0. || l.percent != 0. && l.px != 0.)
                {
                    let length = l.definite(self.basis[axis])?;
                    let formula = length.emit();
                    self.comparisons.remove(&path);
                    self.viewport.insert(
                        path.clone(),
                        (
                            length,
                            !(key.starts_with("margin-")
                                || matches!(key, "top" | "bottom" | "left" | "right")),
                        ),
                    );
                    let raw = if key.starts_with("margin-")
                        || matches!(key, "top" | "bottom" | "left" | "right")
                    {
                        formula
                    } else {
                        format!("{formula}.max(0.)")
                    };
                    self.layout.insert(path, format!("length({raw})"));
                    return Some(());
                }
                let v = if matches!(key, "max-width" | "max-height") && v == "none" {
                    "auto"
                } else {
                    v
                };
                let value = if key.starts_with("margin-")
                    || matches!(key, "top" | "bottom" | "left" | "right")
                {
                    signed(v, true)?
                } else if matches!(key, "width" | "height") {
                    dimension(v)?
                } else {
                    length(v, auto)?
                };
                self.viewport.remove(&path);
                self.comparisons.remove(&path);
                self.layout.insert(path, value);
                return Some(());
            }
        };
        self.layout.insert(field, value);
        Some(())
    }
    pub(crate) fn flex_declarations(&self) -> impl Iterator<Item = usize> {
        self.flex_sources
            .into_iter()
            .filter_map(|at| at.checked_sub(1))
    }
    pub(crate) fn explicit_flex(&self) -> bool {
        self.layout
            .get("display")
            .is_some_and(|v| v == "Display::Flex")
    }
    // Match the exact serialization inputs, including signed zero and
    // viewport formulae which are emitted separately from Style.
    pub(crate) fn development_key(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(&(self, &self.viewport, &self.comparisons))
    }
    pub(crate) fn development_style(&self) -> Option<serde_json::Value> {
        let mut value = serde_json::to_value(self).ok()?;
        if matches!(self.align.as_deref(), Some("Start" | "End")) {
            value["align"] = serde_json::json!(self.resolved_align());
        }
        let map = value.as_object_mut()?;
        for key in ["basis", "content", "tokens", "rem"] {
            map.remove(key);
        }
        for (key, formula) in &self.viewport {
            if self.layout.get(key).is_some_and(|v| v.contains("_vp[")) {
                value["layout"][key] = serde_json::json!(formula);
            }
        }
        for (key, formula) in &self.comparisons {
            if self.layout.get(key).is_some_and(|v| v.contains("_vp[")) {
                value["layout"][key] = serde_json::json!(formula);
            }
        }
        if !self.shadows.is_empty() {
            let mut layers = vec![];
            for shadow in &self.shadows {
                let parts = shadow
                    .strip_prefix("ui::Shadow{")?
                    .strip_suffix('}')?
                    .split(',')
                    .map(|p| p.split_once(':').map(|(_, v)| v))
                    .collect::<Option<Vec<_>>>()?;
                layers.push(parts);
            }
            value["shadows"] = serde_json::json!(layers);
        }
        Some(value)
    }
    pub fn layout(&self, base: &str) -> String {
        if self.layout.is_empty() && base.is_empty() {
            return "Style::default()".into();
        }
        let mut code = format!("{{ let mut s = Style::default(); {base}");
        for (key, value) in &self.layout {
            code.push_str(&format!("s.{key} = {};", grid::rust(value)));
        }
        code.push_str("s }");
        code
    }
    pub fn incompatible_window_effect(&self) -> Option<&'static str> {
        if self.effects.mask.is_some() || self.effects.layer_mask.is_some() {
            Some("mask-image")
        } else if self.effects.opacity.is_some_and(|alpha| alpha != 1.) {
            Some("opacity")
        } else if self.effects.transform.is_some() {
            Some("transform")
        } else if self.image_radius.unwrap_or(0.) != 0. || self.radii.iter().any(|r| *r != 0.) {
            Some("border-radius")
        } else {
            None
        }
    }
    pub fn surface_style(&self) -> String {
        let fit = self.object_fit.as_deref().unwrap_or("Stretch");
        let position = self.object_position.unwrap_or([0.5, 0.5]);
        let radius = self.image_radius.unwrap_or(self.radii[0]);
        format!(
            "(ui::ImageFit::{fit},{position:?},{radius:?}f32,{})",
            self.image_radius.is_some()
        )
    }
    pub fn image_style(&self) -> String {
        let fit = self.object_fit.as_deref().unwrap_or("Stretch");
        let position = self.object_position.unwrap_or([0.5, 0.5]);
        let radius = self.image_radius.unwrap_or(self.radii[0]);
        let color = if let Some(c) = self.background {
            format!("Some(ui::Ink::Rgb({c}))")
        } else if let Some(c) = self.alpha {
            format!("Some(ui::Ink::Rgba({c}))")
        } else {
            "None".into()
        };
        format!(
            "(ui::ImageFit::{fit},{position:?},{radius:?},{},{color})",
            self.image_radius.is_some()
        )
    }
    pub fn panel(&self) -> String {
        let radius = if self.radii.iter().all(|r| *r == self.radii[0]) {
            self.radii[0]
        } else {
            0.
        };
        if let Some(c) = self.background {
            return format!("ui::Visual::Panel(ui::Ink::Rgb({c}), {radius:?})");
        }
        if self.effects.gradient.is_some()
            || self.effects.layer_background.is_some()
            || self.effects.overlay.is_some()
            || self.alpha.is_some()
            || self.inset_outline.is_some()
            || self.outer_outline.is_some()
            || !self.inset_shadows.is_empty()
            || self.border.is_some()
            || self.has_side_colors()
            || !self.shadows.is_empty()
        {
            return format!(
                "ui::Visual::Panel(ui::Ink::Rgba({}), {radius:?})",
                self.alpha.unwrap_or(0)
            );
        }
        "ui::Visual::Empty".into()
    }
    pub(crate) fn placeholder_ink(&self) -> String {
        self.placeholder
            .clone()
            .unwrap_or_else(|| "ui::Ink::Rgb(0x757575)".to_owned())
    }
    fn svg_rgba(&self) -> u32 {
        self.text_alpha
            .unwrap_or_else(|| (self.color.unwrap_or(0) << 8) | 255)
    }
    pub(crate) fn paint_svg(&self, template: &str) -> String {
        ruvue_view::svg::painted(template, self.svg_rgba())
    }
    #[cfg(test)]
    pub(crate) fn svg_color(&self) -> String {
        self.paint_svg("currentColor")
    }
    pub fn text_ink(&self) -> String {
        self.text_alpha.map_or_else(
            || format!("ui::Ink::Rgb({})", self.color.unwrap_or(0x000000)),
            |c| format!("ui::Ink::Rgba({c})"),
        )
    }
    pub fn text(&self, id: usize) -> String {
        self.text_value(&format!("STRINGS[{id}].into()"))
    }
    pub(crate) fn text_value(&self, value: &str) -> String {
        let ink = self.text_ink();
        format!(
            "ui::Visual::Text({value}, {:?}, {}, {ink})",
            self.size.unwrap_or(16.),
            self.weight.unwrap_or(400)
        )
    }
    pub(crate) fn text_background(&self) -> Option<u32> {
        self.background
            .map(|c| (c << 8) | 255)
            .or(self.alpha)
            .filter(|rgba| rgba & 255 != 0)
    }
    pub fn effects(&self, text: bool) -> String {
        let fx = self.effects.emit(&self.text_ink());
        if text && let Some(rgba) = self.text_background() {
            return format!("css_text_background({fx},ui::Ink::Rgba({rgba}))");
        }
        fx
    }
    // Invisible zero-size fixed controls have neither painted area nor a
    // pointer target. Keep them out of flow without inventing author offsets.
    pub(crate) fn invisible_zero_box(&self) -> bool {
        self.effects.opacity == Some(0.0)
            && self.layout.iter().all(|(name, value)| {
                !["padding.", "border.", "min_size."]
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
                    || matches!(
                        value.as_str(),
                        "length(0.0)" | "length(0.)" | "percent(0.0)"
                    )
            })
            && ["size.width", "size.height"].iter().all(|key| {
                self.layout
                    .get(*key)
                    .is_some_and(|value| matches!(value.as_str(), "length(0.0)" | "length(0.)"))
            })
    }

    pub fn needs_scene_style(&self) -> bool {
        self.cursor.is_some()
            || self
                .layout
                .get("position")
                .is_some_and(|p| p == "Position::Fixed")
            || self.selectable.is_some()
            || self.pointer_excluded
            || self.hide_scrollbars
            || self.overscroll != [0; 2]
            || self.visibility.is_some()
            || self.plain_control
            || self.effects != effects::Effects::default()
            || self.layout.values().any(|v| v.contains("vp["))
            || self.scroll.iter().any(|v| *v)
            || self.inset_outline.is_some()
            || self.outer_outline.is_some()
            || !self.inset_shadows.is_empty()
            || self.border.is_some()
            || self.has_side_colors()
            || !self.shadows.is_empty()
            || self.radii.iter().any(|x| *x != self.radii[0])
            || self.text_case != 0
            || self.typography != typography::Typography::default()
            || !self.families.is_empty()
            || self.line.is_some()
            || self.align.is_some()
            || self.wrap
            || self.ellipsis
    }
    pub fn editor_style(&self) -> String {
        let style = self.text_style();
        format!(
            "({:?}f32,{}u16,{style})",
            self.size.unwrap_or(16.),
            self.weight.unwrap_or(400)
        )
    }
    // Keep logical alignment through inheritance. Descendants can change
    // direction independently of the ancestor declaring text-align.
    fn resolved_align(&self) -> &str {
        let rtl = self
            .layout
            .get("direction")
            .is_some_and(|v| v.ends_with("::Rtl"));
        match self.align.as_deref() {
            Some("Start") | None => {
                if rtl {
                    "Right"
                } else {
                    "Left"
                }
            }
            Some("End") => {
                if rtl {
                    "Left"
                } else {
                    "Right"
                }
            }
            Some(other) => other,
        }
    }

    fn text_style(&self) -> String {
        let families = self
            .families
            .iter()
            .map(|f| format!("{f:?}.into()"))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "ui::TextStyle{{families:vec![{families}],line_height:{:?},align:ui::TextAlign::{},wrap:{},ellipsis:{}}}",
            self.line,
            self.resolved_align(),
            self.wrap,
            self.ellipsis
        )
    }
    pub(crate) fn has_side_colors(&self) -> bool {
        self.sides.iter().any(Option::is_some)
    }
    pub fn extra(&self, text: bool) -> String {
        let opt = |s: &Option<String>| {
            s.as_ref()
                .map_or_else(|| "None".into(), |s| format!("Some({s})"))
        };
        let mut border = self.border.clone();
        let colors = if self.has_side_colors() {
            let fallback = border.get_or_insert_with(|| self.text_ink());
            let inks = self
                .sides
                .iter()
                .map(|side| side.as_ref().unwrap_or(fallback).as_str())
                .collect::<Vec<_>>();
            format!("Some([{}])", inks.join(","))
        } else {
            "None".into()
        };
        if text {
            format!(
                "Extras::Text({}, {:?}, {}, {colors}, {:?})",
                self.text_style(),
                self.visible_overflow,
                opt(&border),
                self.radii
            )
        } else {
            let (single, layers) = match self.shadows.as_slice() {
                [only] => (format!("Some({only})"), String::new()),
                layers => ("None".to_string(), layers.join(",")),
            };
            format!(
                "Extras::Panel(ui::Decoration{{radii:{:?},border:{},shadow:{single}}},{:?},{:?},{colors},&[{layers}],{})",
                self.radii,
                opt(&border),
                self.scroll,
                self.visible_overflow,
                self.themed_button
            )
        }
    }
}
pub fn matches_atom(node: &UiNode, atom: &str, has: impl FnMut(&str) -> bool) -> bool {
    matches_at_state(node, atom, None, has)
}

fn matches_at_state(
    node: &UiNode,
    atom: &str,
    state: Option<usize>,
    mut has: impl FnMut(&str) -> bool,
) -> bool {
    match_tree(node, atom, state, &mut has)
}

pub(crate) fn references(name: &str, class: &str) -> bool {
    name.split(['.', ',', '(', ')', '&'])
        .any(|part| part == class)
}
pub(crate) fn alternatives(atom: &str) -> Option<(&str, &str)> {
    let (op, args) = atom.split_once('(')?;
    if !matches!(op, "@is" | "@where" | "@not") {
        return None;
    }
    Some((op, args.strip_suffix(')')?))
}
pub(crate) fn branches(input: &str, delimiter: char) -> impl Iterator<Item = &str> {
    let mut depth = 0usize;
    input.split(move |c| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && c == delimiter
    })
}
pub(crate) fn relation_bit(atom: &str) -> Option<usize> {
    let bit = atom
        .strip_prefix("@rel")?
        .split_once('(')?
        .0
        .parse::<usize>()
        .ok()?;
    (bit < 10).then(|| 1usize << (21 + bit))
}
fn logical_state(atom: &str) -> Option<usize> {
    let name = atom.strip_prefix("@state(")?.strip_suffix(')')?;
    Some(selector(&format!(":{name}")).1)
}
pub(crate) fn predicate_mask(atom: &str) -> usize {
    if matches!(atom, "@[$enabled]" | "@[disabled]") {
        return 8;
    }
    if let Some((_, args)) = alternatives(atom) {
        return branches(args, ',')
            .flat_map(|branch| branches(branch, '&'))
            .map(predicate_mask)
            .fold(0, |a, b| a | b);
    }
    relation_bit(atom)
        .or_else(|| logical_state(atom))
        .unwrap_or(0)
}
// "/" and "&" separate path segments and atoms only at the current
// nesting depth. Leave inner predicates intact for their own evaluation.
pub(crate) fn logical_path(atom: &str) -> Option<String> {
    let path = atom.strip_prefix("@via(")?.strip_suffix(')')?;
    Some(
        branches(path, '/')
            .map(|part| branches(part, '&').collect::<Vec<_>>().join("."))
            .collect::<Vec<_>>()
            .join(" "),
    )
}
fn specificity(atom: &str) -> (usize, usize, usize) {
    if atom.starts_with("@[id=") && atom.ends_with(";#]") {
        return (1, 0, 0);
    }
    if let Some(path) = logical_path(atom) {
        return path
            .split_whitespace()
            .flat_map(|part| part.trim_end_matches('>').split('.'))
            .map(specificity)
            .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d));
    }
    if let Some(args) = atom
        .strip_prefix("@has(")
        .or_else(|| atom.strip_prefix("@prev("))
        .or_else(|| atom.strip_prefix("@earlier("))
        .or_else(|| atom.strip_prefix("@child("))
        .and_then(|s| s.strip_suffix(')'))
    {
        return branches(args, '&')
            .map(specificity)
            .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d));
    }
    if let Some(rank) = atom
        .strip_prefix("@rank(")
        .and_then(|s| s.strip_suffix(')'))
        && let Some(filters) = rank.splitn(4, ',').nth(3)
    {
        let (ids, classes, tags) = branches(filters, ',')
            .map(|f| {
                branches(f, '&')
                    .map(specificity)
                    .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d))
            })
            .max()
            .unwrap_or_default();
        return (ids, classes + 1, tags);
    }
    if logical_state(atom).is_some()
        || atom.starts_with("@lang(")
        || atom.starts_with("@dir(")
        || atom.starts_with("@rank(")
    {
        return (0, 1, 0);
    }
    if relation_bit(atom).is_some() || atom.starts_with("@absent(") {
        let args = atom.split_once('(').unwrap().1.strip_suffix(')').unwrap();
        if let Some(path) = args
            .strip_prefix("@chain(")
            .and_then(|v| v.strip_suffix(')'))
        {
            return branches(path, '/')
                .map(|step| {
                    let mut fields = step.splitn(4, ',');
                    let ordinal = usize::from(fields.nth(1) != Some("*"));
                    let filters = fields.nth(1).unwrap_or_default();
                    let (ids, classes, tags) = branches(filters, ',')
                        .map(|branch| {
                            branches(branch, '&')
                                .map(specificity)
                                .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d))
                        })
                        .max()
                        .unwrap_or_default();
                    (ids, classes + ordinal, tags)
                })
                .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d));
        }
        if let Some(filters) = args.splitn(4, ',').nth(3)
            && matches!(
                args.split(',').next().and_then(|v| v.parse::<usize>().ok()),
                Some(13 | 14 | 18..=29)
            )
        {
            let (ids, classes, tags) = branches(filters, ',')
                .map(|filter| {
                    filter
                        .split('&')
                        .map(specificity)
                        .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d))
                })
                .max()
                .unwrap_or_default();
            return (ids, 1 + classes, tags);
        }
        return branches(args, '&')
            .map(specificity)
            .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d));
    }
    if let Some((op, args)) = alternatives(atom) {
        if op == "@where" {
            return (0, 0, 0);
        }
        return branches(args, ',')
            .map(|branch| {
                branches(branch, '&')
                    .map(specificity)
                    .fold((0, 0, 0), |(i, a, b), (j, c, d)| (i + j, a + c, b + d))
            })
            .max()
            .unwrap_or_default();
    }
    if matches!(atom, "@scope" | "@scope-self" | "@*") {
        (0, 0, 0)
    } else if atom.starts_with('@')
        && !atom.starts_with("@[")
        && atom != "@root"
        && !matches!(
            atom,
            "@checked"
                | "@indeterminate"
                | "@empty"
                | "@placeholder-shown"
                | "@hover"
                | "@active"
                | "@focus"
                | "@focus-visible"
                | "@focus-within"
                | "@disabled"
        )
        && !atom.starts_with("@!")
    {
        (0, 0, 1)
    } else {
        (0, 1, 0)
    }
}
fn match_tree(
    node: &UiNode,
    atom: &str,
    state: Option<usize>,
    has: &mut dyn FnMut(&str) -> bool,
) -> bool {
    if matches!(atom, "@scope" | "@scope-self")
        || atom.starts_with("@via(")
        || atom.starts_with("@lang(")
        || atom.starts_with("@dir(")
    {
        return state.is_none() || has(atom);
    }
    if atom.starts_with("@absent(") {
        return false;
    }
    if let Some(bit) = relation_bit(atom).or_else(|| logical_state(atom)) {
        return state.is_none_or(|v| v & bit != 0);
    }
    if [
        "@self(",
        "@prev(",
        "@earlier(",
        "@has(",
        "@child(",
        "@chain(",
        "@next(",
        "@later(",
    ]
    .iter()
    .any(|prefix| atom.starts_with(prefix))
    {
        return state.is_none();
    }
    if let Some((op, args)) = alternatives(atom) {
        // Candidate filtering cannot disprove a negative selector using possible classes.
        if op == "@not" && state.is_none() {
            return true;
        }
        let matched = branches(args, ',')
            .any(|branch| branches(branch, '&').all(|part| match_tree(node, part, state, has)));
        return matched != (op == "@not");
    }
    matches_simple(node, atom, state, has)
}
// Index by the projected boolean. Presence is independent of the value.
pub(crate) fn boolean_selector<'a>(node: &'a UiNode, attr: &str) -> Option<(&'a str, [bool; 2])> {
    let attr = match (attr, node.source_tag.as_str()) {
        ("$open=true", "dialog") => "$modal=true",
        ("$open=true", "select") => "aria-expanded=true",
        ("$open=true" | "open", "details") => "open=true",
        ("$open=true", _) => return None,
        _ => attr,
    };
    let name = attr.split_once('=').map_or(attr, |(name, _)| {
        name.trim_end_matches(['~', '|', '^', '$', '*', '!'])
    });
    let binding = node
        .attributes
        .iter()
        .find(|a| a.role == Role::SelectorBool && a.name.eq_ignore_ascii_case(name))?;
    if name == "readonly" {
        // HTML boolean attributes disappear when false.
        return Some((
            &binding.spelling,
            [false, attribute_matches(attr, name, "")],
        ));
    }
    if let Some((_, excluded)) = attr.split_once("!=") {
        return Some((
            &binding.spelling,
            ["false", "true"].map(|v| !excluded.split('|').any(|x| x == v)),
        ));
    }
    Some((
        &binding.spelling,
        ["false", "true"].map(|v| attribute_matches(attr, &binding.name, v)),
    ))
}
fn attribute_matches(attr: &str, name: &str, actual: &str) -> bool {
    let Some((key, raw)) = attr.split_once('=') else {
        return attr.eq_ignore_ascii_case(name);
    };
    let (expected, flag) = raw.split_once(';').unwrap_or((raw, ""));
    let key_name = key.trim_end_matches(['~', '|', '^', '$', '*']);
    if !key_name.eq_ignore_ascii_case(name) {
        return false;
    }
    let ignore = flag == "i" || (flag.is_empty() && matches!(name, "type" | "dir" | "lang"));
    let (left, right);
    let (value, expected) = if ignore {
        left = actual.to_ascii_lowercase();
        right = expected.to_ascii_lowercase();
        (left.as_str(), right.as_str())
    } else {
        (actual, expected)
    };
    match &key[key_name.len()..] {
        "" => value == expected,
        "|" => {
            value == expected
                || value
                    .strip_prefix(expected)
                    .is_some_and(|s| s.starts_with('-'))
        }
        _ if expected.is_empty() => false,
        "~" => value.split_ascii_whitespace().any(|v| v == expected),
        "^" => value.starts_with(expected),
        "$" => value.ends_with(expected),
        "*" => value.contains(expected),
        _ => false,
    }
}

fn matches_simple(
    node: &UiNode,
    atom: &str,
    state: Option<usize>,
    has: &mut dyn FnMut(&str) -> bool,
) -> bool {
    match atom.strip_prefix('@') {
        // Candidate filtering runs before the two document contexts exist.
        // During the cascade only their own element selectors may match.
        Some("html" | "body" | "root")
            if node.root && matches!(node.source_tag.as_str(), "window" | "$viewport") =>
        {
            state.is_none()
        }
        Some("root") => node.root || node.source_tag == "html",
        Some("scope" | "scope-self" | "*") => true,
        // The live host moves the disabled attribute into its state table.
        // Keep candidates during filtering, then test the actual variant.
        Some("[$enabled]") => {
            matches!(
                node.source_tag.as_str(),
                "button" | "input" | "textarea" | "select"
            ) && state.is_none_or(|s| s & 8 == 0)
        }
        Some("[$link]") => {
            node.source_tag == "a"
                && node
                    .attributes
                    .iter()
                    .any(|a| a.name == "href" && matches!(a.role, Role::Literal | Role::Selector))
        }
        Some("[disabled]")
            if matches!(
                node.source_tag.as_str(),
                "button" | "input" | "textarea" | "select"
            ) =>
        {
            state.is_none_or(|s| s & 8 != 0)
        }
        Some(attr) if attr.starts_with('[') && attr.ends_with(']') => {
            let attr = &attr[1..attr.len() - 1];
            if let Some((key, values)) = boolean_selector(node, attr) {
                return state.map_or(values[0] || values[1], |_| values[usize::from(has(key))]);
            }
            node.attributes.iter().any(|a| {
                matches!(a.role, Role::Literal | Role::Selector)
                    && attribute_matches(attr, &a.name, &a.value)
            }) || ((attr.starts_with("data-") || attr.starts_with("dir=")) && has(atom))
        }
        Some(exclude) if exclude.starts_with('!') => !exclude[1..].split(',').any(|part| {
            let Some(attr) = part.strip_prefix('[').and_then(|v| v.strip_suffix(']')) else {
                return has(part);
            };
            if let Some((key, values)) = boolean_selector(node, attr) {
                return state.is_some() && values[usize::from(has(key))];
            }
            node.attributes.iter().any(|a| {
                if let Some((key, exclusions)) = attr.split_once("!=") {
                    return a.name == key
                        && (!matches!(a.role, Role::Literal | Role::Selector)
                            || !exclusions.split('|').any(|v| v == a.value));
                }
                match attr.split_once('=') {
                    Some((key, v)) => {
                        a.name == key
                            && (!matches!(a.role, Role::Literal | Role::Selector) || a.value == v)
                    }
                    None => a.name == attr,
                }
            })
        }),
        Some(tag) => tag == node.source_tag,
        None if atom.contains('\u{1f}') => has(&atom.replace('\u{1f}', ":")),
        None => has(atom),
    }
}
pub fn selector(s: &str) -> (&str, usize) {
    let s = s.strip_suffix('>').unwrap_or(s);
    let s = s.strip_suffix("::placeholder").unwrap_or(s);
    let (name, pseudo) = s.split_once(':').unwrap_or((s, ""));
    (
        name,
        match pseudo {
            "first-child" => 128,
            "last-child" => 256,
            "first-of-type" => 512,
            "last-of-type" => 1024,
            "nth-child(2)" => 2048,
            "hover" => 1,
            "active" => 2,
            "focus-visible" => 4,
            "disabled" => 8,
            "focus-within" => 16,
            "focus-within:input-modality(keyboard)" => 4096,
            "focus" => 32,
            // Bit 6 includes focus. The visible variant also needs bit 2.
            "focus:input-modality(keyboard)" => 64,
            "focus-visible:input-modality(keyboard)" => 64 | 4,
            _ => 0,
        },
    )
}

#[cfg(test)]
mod selector_list_tests {
    use super::*;

    #[test]
    fn inherited_layout_distinguishes_only_reachable_parent_reads() {
        let mut source = ruvue_compiler::compile(
            r#"<template><div class="panel"><div class="inner"/></div></template>
               <style>.inner { width: inherit; }</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let parents = ["20", "30"].map(|width| {
            let mut style = Style::default();
            style.layout.insert("size.width".into(), width.into());
            style
        });
        let ids = |node: &UiNode, rules: &[StyleRule]| inherited_ids(node, rules, &parents, None);
        let panel = source
            .root
            .descendants()
            .into_iter()
            .find(|n| n.attribute("class") == Some("panel"))
            .unwrap();
        assert_eq!(ids(panel, &source.styles), [0, 0]);
        let inner = &panel.children[0];
        assert_eq!(ids(inner, &source.styles), [0, 1]);
        let rule = source
            .styles
            .iter_mut()
            .find(|r| r.class == "inner")
            .unwrap();
        rule.scope = Some(usize::MAX);
        assert_eq!(ids(inner, std::slice::from_ref(rule)), [0, 0]);
        rule.local_prefix = Some(0);
        assert_eq!(ids(inner, std::slice::from_ref(rule)), [0, 1]);
    }

    #[test]
    fn placeholder_alpha_and_custom_properties_are_scoped() {
        let c = ruvue_compiler::compile(
            r#"<template><input class="field" placeholder="Text" v-model="state"/></template>
        <script lang="rust">type State=String;</script>
        <style>
        .field::placeholder {--alpha:50%;color:inherit!important;opacity:var(--alpha);}
        .field {--alpha:25%;color:#11223380;}
        .field:focus::placeholder {--alpha:inherit;color:#445566!important;}
        </style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        for (state, expected) in [(0, 0x11223340u32), (32, 0x44556640)] {
            let style = Style::lower(&c.root, &refs, None, &[], state, 640.).unwrap();
            assert_eq!(
                style.placeholder_ink(),
                format!("ui::Ink::Rgba({expected})")
            );
            assert_eq!(style.text_alpha, Some(0x11223380));
            assert!(!style.important.iter().any(|k| k == "color"));
            assert_eq!(style.effects.opacity, None);
        }
        assert_eq!(placeholder_opacity("-20%"), Some(0.));
        assert_eq!(placeholder_opacity("2"), Some(1.));
        assert_eq!(placeholder_opacity("1px"), None);
    }

    #[test]
    fn outline_components_cascade_and_invalid_shorthands_fail_atomically() {
        for (css, width) in [
            ("outline: solid", 3.),
            ("outline: currentColor thick solid", 5.),
            (
                "outline: 2px solid;outline-style:none;outline-style:solid",
                2.,
            ),
            ("outline-width:thin!important;outline:solid 8px", 1.),
            ("outline:medium solid red;outline-color:unset", 3.),
            (
                "outline:solid 8px red;outline:solid;outline-offset:-2px",
                3.,
            ),
        ] {
            let style = css_box(&format!("{css};color:blue")).unwrap();
            assert_eq!(
                style.outer_outline,
                Some((width, style.text_ink())),
                "{css}"
            );
        }
        for value in ["0", "none", "unset", "initial", "solid 0 red", "red 4px"] {
            let style = css_box(&format!("outline:solid 2px;outline:{value}")).unwrap();
            assert!(
                style.outer_outline.is_none() && style.hide_outline,
                "{value}"
            );
        }
        for value in [
            "solid solid",
            "2px 3px",
            "red blue",
            "solid -1px",
            "dotted",
            "auto 3px auto",
        ] {
            assert!(css_box(&format!("outline:{value}")).is_err(), "{value}");
        }
    }

    #[test]
    fn inherited_background_tracks_only_the_parent_color() {
        let c = ruvue_compiler::compile(
            r#"<template><div><div class="actions"/><div class="plain"/></div></template>
            <style>.actions{background-color:red;background-color:inherit}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let plain = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        let mut parents = vec![plain; 3];
        parents[1].background = Some(0x123456);
        parents[2].alpha = Some(0x65432180);
        for parent in &parents {
            let child =
                Style::lower(&c.root.children[0], &refs, Some(parent), &[], 0, 640.).unwrap();
            assert_eq!(
                (child.background, child.alpha),
                (parent.background, parent.alpha)
            );
        }
        assert_eq!(
            super::inherited_ids(&c.root.children[0], &c.styles, &parents, None),
            [0, 1, 2]
        );
        assert_eq!(
            super::inherited_ids(&c.root.children[1], &c.styles, &parents, None),
            [0, 0, 0]
        );
    }

    #[test]
    fn outline_inheritance_preserves_offset_and_current_color() {
        let c = ruvue_compiler::compile(
            r#"<template><div class="parent"><text class="child">Hi</text></div></template>
        <style>.parent{outline:solid 4px;outline-offset:2px;color:red}
        .child{outline:inherit;outline-offset:inherit;color:blue}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let parent = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        let child = Style::lower(&c.root.children[0], &refs, Some(&parent), &[], 0, 640.).unwrap();
        assert_eq!(child.outer_outline, Some((4., child.text_ink())));
        assert_ne!(child.outer_outline, parent.outer_outline);
        assert_eq!(child.outline_offset, Some(2.));
    }

    #[test]
    fn current_outline_uses_final_color_and_empty_tokens_do_not_fall_back() {
        let c = ruvue_compiler::compile(
            r#"<template><div class="box"/></template>
               <style>.box { --prefix: ; outline-width:2px; outline-style:solid;
                   outline-color:currentColor; color:var(--prefix, blue) red; }</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let style = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        assert_eq!(style.color, Some(0xff0000));
        assert_eq!(style.outer_outline, Some((2., style.text_ink())));
    }

    #[test]
    fn scoped_rules_use_proximity_after_specificity_and_exclude_the_limit() {
        let c=ruvue_compiler::compile(r#"<template><window><div class="outer"><div class="inner"><div class="box"/><div class="stop box"><div class="box"/><div class="inner"><div class="box"/></div></div>
        </div></div></window></template><style>
        @scope (.inner) to (.stop) {
            :scope {padding-top:8px}
            :where(:scope) {padding-left:11px}
            :scope > .box {margin:6px}
            .box {width:96px;height:25px}
        }
        @scope (.outer) {.box {width:64px}}
        .box {width:32px}
        div.box {height:42px}
        </style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let lower = |node: &UiNode, parent: Option<&Style>| {
            Style::lower(node, &refs, parent, &[], 0, 640.).unwrap()
        };
        let root = lower(&c.root, None);
        let outer = &c.root.children[0];
        let a = lower(outer, Some(&root));
        let inner = &outer.children[0];
        let b = lower(inner, Some(&a));
        assert_eq!(b.layout["padding.top"], "length(8.0)");
        assert_eq!(b.layout["padding.left"], "length(11.0)");
        let child = lower(&inner.children[0], Some(&b));
        assert!(!child.layout.contains_key("padding.left"));
        assert_eq!(child.layout["size.width"], "length(96.0)");
        assert_eq!(child.layout["size.height"], "length(42.0)");
        assert_eq!(child.layout["margin.top"], "length(6.0)");
        let stop = &inner.children[1];
        let d = lower(stop, Some(&b));
        assert_eq!(d.layout["size.width"], "length(64.0)");
        assert!(!d.layout.contains_key("margin.top"));
        let e = lower(&stop.children[0], Some(&d));
        assert_eq!(e.layout["size.width"], "length(64.0)");
        let f = lower(&stop.children[1], Some(&d));
        let g = lower(&stop.children[1].children[0], Some(&f));
        assert_eq!(g.layout["size.width"], "length(96.0)");
    }

    #[test]
    fn registered_properties_compute_before_dependents_and_reset_on_descendants() {
        let c=ruvue_compiler::compile(r#"<template><window><div class="box"><div class="inner"/></div></window></template>
        <style>
        window {--angle:.5turn;--amount:75%;--count:6}
        .box {--amount:bad; --ref:var(--amount,20%); width:var(--ref);--angle:inherit;--count:var(--count)}
        .inner {--amount:calc(var(--count) * 1%);width:var(--amount);--mixed:calc(5% + 0px)}
        @property --mixed {syntax:"<percentage>"; inherits:false; initial-value:20%}
        @property --angle {syntax:"<angle>"; inherits:false; initial-value:1turn}
        @property --amount {syntax:"<percentage>"; inherits:true; initial-value:10%}
        @property --count {syntax:"<number>"; inherits:false; initial-value:4}
        </style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let root = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        let node = &c.root.children[0];
        let child = Style::lower(node, &refs, Some(&root), &[], 0, 640.).unwrap();
        assert_eq!(child.tokens["--angle"], "180deg");
        assert_eq!(child.tokens["--count"], "4");
        assert_eq!(child.tokens["--ref"], "75%");
        assert_eq!(child.layout["size.width"], "percent(0.75)");
        let inner = Style::lower(&node.children[0], &refs, Some(&child), &[], 0, 640.).unwrap();
        assert_eq!(inner.tokens["--angle"], "360deg");
        assert_eq!(inner.tokens["--mixed"], "20%");
        assert_eq!(inner.layout["size.width"], "percent(0.04)");
    }

    #[test]
    fn registered_properties_reject_invalid_descriptors() {
        for invalid in [
            r#"syntax:"<angle>";inherits:true;initial-value:12px"#,
            r#"syntax:"<number>";inherits:yes;initial-value:4"#,
            r#"syntax:"<percentage>";inherits:true;initial-value:var(--n)"#,
            r#"syntax:"<number>";inherits:false"#,
        ] {
            let source = format!(
                "<template><window/></template><style>@property --value {{{invalid}}}</style>"
            );
            assert!(
                ruvue_compiler::compile(&source, std::path::Path::new(".")).is_err(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn rollback_applies_to_each_spacing_longhand() {
        for (css, left, top) in [
            (
                ".item{padding:13px;padding-left:revert}",
                None,
                Some("length(13.0)"),
            ),
            (
                ".item{padding:13px!important;padding-left:revert!important}",
                None,
                Some("length(13.0)"),
            ),
            (".item{padding-left:13px;padding:revert}", None, None),
            (
                "@layer a,b;@layer a{.item{padding-left:19px}}@layer b{.item{padding:13px;padding-left:revert-layer}}",
                Some("length(19.0)"),
                Some("length(13.0)"),
            ),
            (
                ".item{--pad:8px 10px; padding:var(--pad);padding-inline-end:revert;direction:rtl}",
                None,
                Some("length(8.0)"),
            ),
        ] {
            let mut c = ruvue_compiler::compile(
                &format!(r#"<template><div class="item"/></template><style>{css}</style>"#),
                std::path::Path::new("."),
            )
            .unwrap();
            prepare(&mut c.styles);
            let item = Style::lower(
                &c.root,
                &c.styles.iter().collect::<Vec<_>>(),
                None,
                &[],
                0,
                640.,
            )
            .unwrap();
            assert_eq!(
                item.layout.get("padding.left").map(String::as_str),
                left,
                "{css}"
            );
            assert_eq!(
                item.layout.get("padding.top").map(String::as_str),
                top,
                "{css}"
            );
        }
        for css in [
            "border-left:13px solid red;border:revert",
            "border:13px solid red;border-left:revert",
        ] {
            let item = css_box(css).unwrap();
            assert!(!item.layout.contains_key("border.left"));
        }
        for (css, radii) in [
            (
                "border-radius:13px;border-top-left-radius:revert",
                [0., 13., 13., 13.],
            ),
            ("border-top-left-radius:13px;border-radius:revert", [0.; 4]),
            (
                "direction:rtl;border-radius:13px;border-start-start-radius:revert",
                [13., 0., 13., 13.],
            ),
        ] {
            assert_eq!(css_box(css).unwrap().radii, radii, "{css}");
        }
        let align = css_box("display:grid;place-items:center;align-items:revert").unwrap();
        assert!(!align.layout.contains_key("align_items"));
        assert!(align.layout.contains_key("justify_items"));
        let item = css_box("margin:11px;margin-left:revert").unwrap();
        assert!(!item.layout.contains_key("margin.left"));
        assert_eq!(item.layout["margin.right"], "length(11.0)");
    }

    #[test]
    fn invalid_dimension_substitutions_do_not_revive_an_earlier_value() {
        for (value, reset) in [
            ("var(--x)", true),
            ("var(--wrong,-2px)", true),
            ("var(--wrong,solid)", true),
            ("var(--wrong,13px 19px)", true),
            ("var(--wrong,red)", true),
            ("calc(var(--bad)*1deg)", true),
            ("red", false),
            ("var(--wrong,1cqw)", false),
        ] {
            let mut c=ruvue_compiler::compile(&format!(r#"<template><window><div class="item"/></window></template><style>.item{{width:13px;--x:red;--bad:1;width:{value}}}</style>"#),std::path::Path::new(".")).unwrap();
            let warnings = ruvue_css::CssWarnings::default();
            for rule in &mut c.styles {
                rule.origin = Some("dimension.css".into());
                rule.css_warnings = Some(warnings.clone());
            }
            let style = Style::lower(
                &c.root.children[0],
                &c.styles.iter().collect::<Vec<_>>(),
                None,
                &[],
                0,
                640.,
            )
            .unwrap();
            assert_eq!(
                style.computed_lengths["width"],
                if reset { "auto" } else { "13px" },
                "{value}"
            );
            assert_eq!(warnings.lock().unwrap().len(), 1);
        }
    }

    #[test]
    fn invalid_interaction_variables_use_computed_defaults() {
        let mut c = ruvue_compiler::compile(r#"<template><window><div class="box"/></window></template>
          <style>window { cursor: grab; pointer-events:none }
          .box { cursor: pointer; pointer-events:auto; user-select:none; --empty: ; }
          .box { cursor:var(--missing); pointer-events:var(--empty,auto); user-select:var(--missing); }</style>"#,
          std::path::Path::new(".")).unwrap();
        let warnings = ruvue_css::CssWarnings::default();
        for rule in &mut c.styles {
            rule.origin = Some("interaction.css".into());
            rule.css_warnings = Some(warnings.clone());
        }
        let rules = c.styles.iter().collect::<Vec<_>>();
        let mut viewport = Viewport::from(640.);
        viewport.features.pointer_events = true;
        let parent = Style::lower(&c.root, &rules, None, &[], 0, viewport).unwrap();
        assert!(parent.pointer_excluded);
        assert_eq!(parent.cursor.as_deref(), Some("grab"));
        let child =
            Style::lower(&c.root.children[0], &rules, Some(&parent), &[], 0, viewport).unwrap();
        assert!(child.pointer_excluded);
        assert_eq!(child.cursor, parent.cursor);
        assert_eq!(child.selectable, Some(true));
        let entries = warnings.lock().unwrap();
        assert_eq!(entries.len(), 3);
        assert!(
            entries
                .iter()
                .any(|(_, msg)| msg.contains("Empty computed value for pointer-events"))
        );
        assert!(css_box("cursor:var(--missing)").is_err());
    }

    #[test]
    fn missing_paint_variables_reset_only_the_winning_properties() {
        let mut c = ruvue_compiler::compile(r#"<template><window><div class="box"/></window></template>
            <style>.box {direction:rtl; color:blue; border:7px solid red; border-radius:9px; box-shadow:1px 2px black; --empty: ;}
            .box {border-width:var(--absent);border-inline-start:var(--empty, solid red);
                border-color:var(--absent); border-start-end-radius:var(--absent);
                box-shadow:var(--absent)}</style>"#, std::path::Path::new(".")).unwrap();
        for r in &mut c.styles {
            r.origin = Some("paint.css".into());
            r.css_warnings = Some(Default::default());
        }
        let refs = c.styles.iter().collect::<Vec<_>>();
        let root = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        let child = Style::lower(&c.root.children[0], &refs, Some(&root), &[], 0, 640.).unwrap();
        assert_eq!(child.layout["border.right"], "length(0.0)");
        assert_eq!(child.layout["border.left"], "length(3.0)");
        assert_eq!(child.border, ink("blue"));
        assert_eq!(child.radii, [0., 9., 9., 9.]);
        assert!(child.shadows.is_empty() && child.inset_shadows.is_empty());
        assert!(css_box("border:var(--absent)").is_err());
        assert!(css_box("border-radius:var(--absent)").is_err());
    }

    #[test]
    fn computed_spacing_resets_only_the_affected_axes() {
        let mut c = ruvue_compiler::compile(
            r#"<template><window><div class="box"/></window></template>
            <style>.box {direction:rtl; margin:10px; padding:12px; gap:4px 8px; --blank: ;}
            .box {margin-inline-start:var(--missing); padding-block:var(--blank); row-gap:unset; padding-left:initial}</style>"#,
            std::path::Path::new("."),
        ).unwrap();
        for rule in &mut c.styles {
            rule.origin = Some("external.css".into());
            rule.css_warnings = Some(Default::default());
        }
        let refs = c.styles.iter().collect::<Vec<_>>();
        let root = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        let child = Style::lower(&c.root.children[0], &refs, Some(&root), &[], 0, 640.).unwrap();
        for key in [
            "margin.right",
            "padding.top",
            "padding.bottom",
            "padding.left",
            "gap.height",
        ] {
            assert_eq!(child.layout[key], "length(0.0)", "{key}");
        }
        assert_eq!(child.layout["margin.left"], "length(10.0)");
        assert_eq!(child.layout["padding.right"], "length(12.0)");
        assert_eq!(child.layout["gap.width"], "length(8.0)");
    }

    #[test]
    fn empty_substitution_resets_external_height_and_inherits_family() {
        let mut c = ruvue_compiler::compile(
            r#"<template><window><div class="box"/></window></template>
            <style>window {font-family:Verdana}
            .box {--blank: ;font-family:Arial;height:64px}
            .box {font-family:var(--blank,Times);height:var(--blank,24px)}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        for external in [false, true] {
            if external {
                for rule in &mut c.styles {
                    rule.origin = Some("external.css".into());
                    rule.css_warnings = Some(Default::default());
                }
            }
            let refs = c.styles.iter().collect::<Vec<_>>();
            let root = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
            let child = Style::lower(&c.root.children[0], &refs, Some(&root), &[], 0, 640.);
            if external {
                let child = child.unwrap();
                assert_eq!(child.layout["size.height"], "auto()");
                assert_eq!(child.families, ["Verdana"]);
            } else {
                assert!(child.is_err());
            }
        }
    }

    #[test]
    fn duplicate_imports_keep_every_run_around_conditional_rules() {
        let c = ruvue_compiler::compile(
            r#"<template><div class="box"/></template>
               <style>.box { display:flex; color:blue;
                   @media(width >= 40rem) {color:red}
                   padding:2px; }</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let mut rules = c.styles.clone();
        for r in &mut rules {
            r.origin = Some("sheet.css".into());
        }
        rules.extend_from_within(..);
        prepare(&mut rules);
        assert_eq!(rules.len(), 3);
        let refs = rules.iter().collect::<Vec<_>>();
        for (width, color) in [(639., 0x0000ff), (640., 0xff0000)] {
            let style = Style::lower(&c.root, &refs, None, &[], 0, width).unwrap();
            assert_eq!(style.layout["display"], "Display::Flex");
            assert_eq!(style.layout["padding.left"], "length(2.0)");
            assert_eq!(style.color, Some(color));
        }
    }

    #[test]
    fn document_ancestors_cascade_independently_of_source_order() {
        for css in [
            "html{font-size:125%;color:red!important;--tone:red} body{font-size:75%;color:blue;--tone:blue}",
            "body{font-size:75%;color:blue;--tone:blue} html{font-size:125%;color:red!important;--tone:red}",
        ] {
            let src = format!(
                r#"<template><window><div/></window></template>
                <style>{css} div {{width:6rem; height:2em; background-color:var(--tone)}}</style>"#
            );
            let c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
            let refs = c.styles.iter().collect::<Vec<_>>();
            let host = Style::lower(&c.root, &refs, None, &[], 0, 800.).unwrap();
            assert_eq!(
                (host.rem, host.size, host.color),
                (Some(20.), Some(15.), Some(255))
            );
            let child =
                Style::lower(&c.root.children[0], &refs, Some(&host), &[], 0, 800.).unwrap();
            assert_eq!(child.layout["size.width"], "length(120.0)");
            assert_eq!(child.layout["size.height"], "length(30.0)");
            assert_eq!(child.background, Some(255));
        }
    }

    #[test]
    fn document_keywords_restore_parent_tokens_and_reset_font_size() {
        let c = ruvue_compiler::compile(
            r#"<template><window><div/></window></template>
            <style>html {font-size:20px;--a:red;--b:red}
            body {font-size:initial;--a:blue;--a:inherit;--b:initial}
            div {padding:1em 1rem; color:var(--a); background-color:var(--b,blue)}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let host = Style::lower(&c.root, &refs, None, &[], 0, 800.).unwrap();
        let child = Style::lower(&c.root.children[0], &refs, Some(&host), &[], 0, 800.).unwrap();
        assert_eq!(child.layout["padding.top"], "length(16.0)");
        assert_eq!(child.layout["padding.left"], "length(20.0)");
        assert_eq!(child.background, Some(255));
        assert_eq!(child.color, Some(0xff0000));
    }

    #[test]
    fn window_override_preserves_document_rem_and_ancestor_edges() {
        let c = ruvue_compiler::compile(
            r#"<template><window><div/></window></template>
            <style>:root {font-size:1.25rem;--src:red;--snapshot:var(--src)}
            body {font-size:inherit;--src:blue} window {font-size:1.5rem}
            html > body > window > div {padding:1rem 1em;background-color:var(--snapshot)}
            body > div {background-color:blue}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let host = Style::lower(&c.root, &refs, None, &[], 0, 800.).unwrap();
        assert_eq!((host.rem, host.size), (Some(20.), Some(30.)));
        let child = Style::lower(&c.root.children[0], &refs, Some(&host), &[], 0, 800.).unwrap();
        assert_eq!(child.layout["padding.top"], "length(20.0)");
        assert_eq!(child.layout["padding.left"], "length(30.0)");
        assert_eq!(child.background, Some(0xff0000));
    }

    #[test]
    fn document_font_is_inherited_through_a_control_reset() {
        let c = ruvue_compiler::compile(
            r#"<template><window><div><button>Text</button></div></window></template>
            <style>:root {--family: Verdana} body {font-family:var(--family); font-weight:500}
            div {font-weight:600} button {font:inherit}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let root = Style::lower(&c.root, &refs, None, &[], 0, 800.).unwrap();
        let panel = &c.root.children[0];
        let container = Style::lower(panel, &refs, Some(&root), &[], 0, 800.).unwrap();
        let control =
            Style::lower(&panel.children[0], &refs, Some(&container), &[], 0, 800.).unwrap();
        assert_eq!(control.families, ["Verdana"]);
        assert_eq!(control.weight, Some(600));
        assert!(!matches_atom(panel, "@body", |_| false));
    }

    #[test]
    fn rollback_precedes_custom_properties_and_animation_binding() {
        let mut c = ruvue_compiler::compile(
            r#"<template><div class="x"/></template>
          <style>@layer base, next;
          @layer base { .x {--ink:red; color:var(--ink); background-color:green!important;} }
          @layer next { .x {--ink:blue; --ink:revert-layer; color:blue; color:revert-layer;
          animation:revert-layer; background-color:red!important;} }
          .x {padding:8px; padding:revert;}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        prepare(&mut c.styles);
        let refs = c.styles.iter().collect::<Vec<_>>();
        let style = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        assert_eq!(style.color, Some(0xff0000));
        assert_eq!(style.background, Some(0x008000));
        assert!(!style.layout.contains_key("padding.left"));
    }
    #[test]
    fn late_border_color_and_item_blockification() {
        let c=ruvue_compiler::compile(r#"<template><window><div class="item"/></window></template>
            <style>window {display:grid} .item {display:inline-grid;border-width:2px;border-color:currentColor;
            border-style:solid;color:blue} .item:hover { border-style:none }</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let parent = Style::lower(&c.root, &refs, None, &[], 0, 800.).unwrap();
        for (flags, width) in [(0, "length(2.0)"), (1, "length(0.0)")] {
            let style =
                Style::lower(&c.root.children[0], &refs, Some(&parent), &[], flags, 800.).unwrap();
            assert_eq!(style.layout["display"], "Display::Grid");
            assert_eq!(style.layout["border.top"], width);
            assert_eq!(style.border, (flags == 0).then(|| style.text_ink()));
        }
    }
    #[test]
    fn static_attribute_operators_and_flags() {
        let c=ruvue_compiler::compile(r#"<template><div class="x card" data-ui="Menu-top"/></template>
           <style>[class~=card][data-ui^=menu i][data-ui$=top][data-ui*=nu][data-ui|=Menu]{color:blue}
           [data-ui^=menu s]{color:green} [data-ui*=""]{background-color:red}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let style = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        assert_eq!(style.color, Some(0x0000ff));
        assert_eq!(style.background, None);
        assert!(!attribute_matches("data-ui^=menu;s", "data-ui", "Menu-top"));
        assert!(!attribute_matches("class~=car", "class", "x card"));
    }
    #[test]
    fn relative_paths_sum_segments_and_keep_where_weightless() {
        assert_eq!(
            specificity("@rel3(@chain(18,*,0,@where(row)/19,0,1,@button,@input&@checked))"),
            (0, 2, 1)
        );
        assert_eq!(
            specificity("@absent(@chain(18,*,0,wrap/24,*,0,@button))"),
            (0, 1, 1)
        );
    }
    #[test]
    fn direction_and_concurrent_states_outrank_type_selectors() {
        let c = ruvue_compiler::compile(
            r#"<template><window><button class="sample">OK</button></window></template>
            <style>.sample:dir(ltr){color:red} button.sample {color:blue}
            .sample:active:focus {background-color:red}
            button.sample:focus {background-color:blue}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        for (state, expected) in [(32, 0x0000ff), (34, 0xff0000)] {
            let style = Style::lower(&c.root.children[0], &refs, None, &[], state, 800.).unwrap();
            assert_eq!(style.color, Some(0xff0000));
            assert_eq!(style.background, Some(expected));
        }
    }
    #[test]
    fn id_selectors_have_a_separate_cascade_component() {
        for (rule, expected) in [
            ("#Panel", 0xff0000),
            ("button#Panel", 0xff0000),
            (":is(#other,.sample)", 0xff0000),
            (":where(#Panel)", 0x008000),
            ("#panel", 0x008000),
            ("[id=Panel]", 0x008000),
        ] {
            let source = format!(
                r#"<template><window><button id="Panel" class="sample">Test</button></window></template>
                <style>{rule} {{color:red}} button.sample.sample {{color:green}}</style>"#
            );
            let c = ruvue_compiler::compile(&source, std::path::Path::new(".")).unwrap();
            let refs = c.styles.iter().collect::<Vec<_>>();
            let style = Style::lower(&c.root.children[0], &refs, None, &[], 0, 800.).unwrap();
            assert_eq!(style.color, Some(expected), "{rule}");
        }
    }
    #[test]
    fn nested_compound_logic_preserves_specificity() {
        let c = ruvue_compiler::compile(
            r#"<template><window><button class="sample" disabled>OK</button></window></template>
            <style>button:where(.sample):not([title],.other) {color:blue}
            :is(button.sample[disabled],.other) {color:red}
            button.sample { color:green }
            button:where(:not(.other,[title])) { background-color:blue }
            button:not(.sample) {background-color:red}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        for (state, expected) in [(0, 0x008000), (8, 0xff0000)] {
            let style = Style::lower(&c.root.children[0], &refs, None, &[], state, 800.).unwrap();
            assert_eq!(style.color, Some(expected));
            assert_eq!(style.background, Some(0x0000ff));
        }
    }
    #[test]
    fn lang_uses_inherited_subtags_and_local_override() {
        let c=ruvue_compiler::compile(r#"<template><window><div lang="zh-Hant-TW"><button>One</button><button lang="eng">Two</button></div></window></template>
            <style>button:lang(en,"ZH-hant"){color:red} button:not(:lang(zh)){color:blue}</style>"#,std::path::Path::new(".")).unwrap();
        let rules = c.styles.iter().collect::<Vec<_>>();
        let group = &c.root.children[0];
        let parent = Style::lower(group, &rules, None, &[], 0, 800.).unwrap();
        for (node, color) in group.children.iter().zip([0xff0000, 255]) {
            let st = Style::lower(node, &rules, Some(&parent), &[], 0, 800.).unwrap();
            assert_eq!(st.color, Some(color));
        }
    }
    #[test]
    fn enabled_is_a_control_state_not_absence_of_disabled() {
        let c = ruvue_compiler::compile(
            r#"<template><window><button>Run</button><div/></window></template>
            <style>:enabled {opacity:.5} :not(:enabled){color:blue}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let rules = c.styles.iter().collect::<Vec<_>>();
        for (index, flags, enabled) in [(0, 0, true), (0, 8, false), (1, 0, false)] {
            let st = Style::lower(&c.root.children[index], &rules, None, &[], flags, 800.).unwrap();
            assert_eq!(st.effects.opacity, enabled.then_some(0.5));
            assert_eq!(st.color == Some(255), !enabled);
        }
    }
    #[test]
    fn any_link_keeps_attribute_specificity_and_requires_anchor() {
        let c=ruvue_compiler::compile(r#"<template><window><a href="docs">Read</a><button>More</button></window></template>
            <style>:any-link{color:red} a{color:green} :where(:any-link){color:blue} button:not(:any-link){color:blue}</style>"#,std::path::Path::new(".")).unwrap();
        let rules = c.styles.iter().collect::<Vec<_>>();
        let color = |node: &UiNode| {
            Style::lower(node, &rules, None, &[], 0, 800.)
                .unwrap()
                .color
        };
        let mut link = c.root.children[0].clone();
        assert_eq!(color(&link), Some(0xff0000));
        assert_eq!(color(&c.root.children[1]), Some(255));
        link.attributes.retain(|a| a.name != "href");
        assert_eq!(color(&link), Some(0x008000));
    }
    #[test]
    fn selector_lists_keep_function_specificity_and_attributes() {
        let c=ruvue_compiler::compile(r#"<template><window><button class="sample" disabled>OK</button></window></template>
            <style>:where(:root) {font-size:18px} :is(button,[role=button]).sample { color:red }
            button.sample {color:blue} .sample[disabled] {opacity:.5}
            button {background-color:blue} :where(button,[role=button]) {background-color:red}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let root = Style::lower(&c.root, &refs, None, &[], 0, 800.).unwrap();
        let child = Style::lower(&c.root.children[0], &refs, Some(&root), &[], 8, 800.).unwrap();
        assert_eq!(root.size, Some(18.));
        assert_eq!(child.color, Some(0xff0000));
        assert_eq!(child.background, Some(0x0000ff));
        assert_eq!(child.effects.opacity, Some(0.5));
        let mut live = c.root.children[0].clone();
        live.attributes.retain(|a| a.name != "disabled");
        for (state, expected) in [(0, None), (8, Some(0.5))] {
            let variant = Style::lower(&live, &refs, Some(&root), &[], state, 800.).unwrap();
            assert_eq!(variant.effects.opacity, expected);
        }
    }

    #[test]
    fn document_font_and_relative_lengths_follow_computed_sizes() {
        let c=ruvue_compiler::compile(r#"<template><window><div/></window></template>
            <style>html {font-family: Verdana; font-size:125%; --space:.75em}
            div {padding:calc(var(--space) - 1px) 1rem; line-height:150%; font-size:1.2em}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let root = Style::lower(&c.root, &refs, None, &[], 0, 800.).unwrap();
        let child = Style::lower(&c.root.children[0], &refs, Some(&root), &[], 0, 800.).unwrap();
        assert_eq!(child.families, ["Verdana"]);
        assert_eq!(child.size, Some(24.));
        assert_eq!(child.line, Some(36.));
        assert_eq!(child.layout["padding.top"], "length(17.0)");
        assert_eq!(child.layout["padding.left"], "length(20.0)");
    }

    #[test]
    fn nested_paths_apply_only_at_matching_depth_and_state() {
        let c=ruvue_compiler::compile(r#"<template><div class="outer"><div><div/></div></div></template>
            <style>.outer { & > * {background-color:red} & div {color:blue} &:focus-within {color:red} }</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let outer = Style::lower(&c.root, &refs, None, &[], 16, 800.).unwrap();
        assert_eq!(outer.color, Some(0xff0000));
        let child = &c.root.children[0];
        let direct = Style::lower(child, &refs, Some(&outer), &[], 0, 800.).unwrap();
        assert_eq!(direct.background, Some(0xff0000));
        assert_eq!(direct.color, Some(0x0000ff));
        let nested = Style::lower(&child.children[0], &refs, Some(&direct), &[], 0, 800.).unwrap();
        assert_eq!(nested.background, None);
    }

    #[test]
    fn explicit_inheritance_and_independent_translation() {
        let c=ruvue_compiler::compile(r#"<template><div class="sample"/></template><style>.sample {color:red; font-size:11px; font:inherit; color:inherit; translate:0 .5px; transform:translateX(3px)}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let parent = Style {
            color: Some(0x123456),
            italic: true,
            ..Default::default()
        };
        let style = Style::lower(&c.root, &refs, Some(&parent), &[], 0, 800.).unwrap();
        assert_eq!(style.color, parent.color);
        assert_eq!(style.size, parent.size);
        assert!(style.italic);
        assert!(style.effects.emit("ink").contains("translate:[3.0, 0.5]"));
        assert!(effects::translation("10%").is_none());
        assert!(effects::translation("0 10%").is_none());
    }

    #[test]
    fn unsupported_external_keyframe_channel_keeps_independent_tracks() {
        let mut c = ruvue_compiler::compile(
            r#"<template><div class="item"/></template>
            <style>@keyframes pulse {from {opacity:0; background-position-x:10%} to {opacity:1}}
            .item {animation:pulse 1s linear}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let lower = |c: &ruvue_compiler::Component| {
            let rules = c.styles.iter().collect::<Vec<_>>();
            Style::lower(&c.root, &rules, None, &[], 0, 640.)
        };
        assert!(lower(&c).unwrap_err().1.contains("background-position-x"));
        // The definition owns recovery even if a different, strict sheet refers to it.
        for rule in &mut c.styles {
            for frame in rule
                .values
                .iter_mut()
                .flat_map(|d| d.keyframes.iter_mut().flatten())
            {
                frame.origin = Some("external.css".into());
                frame.recover = true;
            }
        }
        let (_, warnings) = ruvue_compiler::css_diagnostics::capture(|| {
            for _ in 0..2 {
                let style = lower(&c).unwrap();
                let tracks = &style.effects.motion.as_ref().unwrap().animations[0].tracks;
                assert_eq!(tracks.len(), 1);
                assert_eq!(tracks[0].0, "opacity");
                assert_eq!(tracks[0].1.len(), 2);
            }
        });
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            warnings.first().unwrap().file,
            std::path::Path::new("external.css")
        );
    }

    #[test]
    fn keyframes_follow_height_and_ratio_even_without_conditional_declarations() {
        let c = ruvue_compiler::compile(
            r#"<template><div class="item"/></template>
            <style>
            @media (min-height:240px) and (aspect-ratio >= 4/3) {
                @keyframes pulse {from {opacity:0} to {opacity:1}}
            }
            .item { animation:pulse 1s linear forwards }
            </style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let rules = c.styles.iter().collect::<Vec<_>>();
        for (height, expected) in [(240., true), (239., false), (241., false), (240., true)] {
            let viewport = Viewport {
                features: Default::default(),
                width: 320.,
                extra: [height, 320. / height, 1.],
            };
            let style = Style::lower(&c.root, &rules, None, &[], 0, viewport).unwrap();
            assert_eq!(
                style
                    .effects
                    .motion
                    .as_ref()
                    .is_some_and(|m| !m.animations.is_empty()),
                expected,
                "{height}"
            );
        }
    }
    #[test]
    fn substituted_animation_name_and_timing_bind_after_cascade() {
        let c = ruvue_compiler::compile(
            r#"<template><div class="item"/></template>
            <style>@keyframes pulse {from {opacity:0} to {opacity:1}}
            .item {animation:var(--empty) var(--name) calc(var(--time) * 2) linear forwards;
             --empty:; --time:125ms; --name:pulse;outline:2px solid currentColor;color:#f00;}
            .item:hover {animation:initial;}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let base = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        let anim = &base.effects.motion.as_ref().unwrap().animations[0];
        assert_eq!(anim.timing.name, "pulse");
        assert_eq!(anim.timing.duration, 250_000_000);
        assert_eq!(base.outer_outline, Some((2., base.text_ink())));
        let reset = Style::lower(&c.root, &refs, None, &[], 1, 640.).unwrap();
        assert!(
            reset
                .effects
                .motion
                .as_ref()
                .is_none_or(|m| m.animations.is_empty())
        );
    }
    #[test]
    fn entry_style_uses_the_same_cascade_without_overwriting_target() {
        use ruvue_view::binary::motion::CssValue;
        let src = r#"<template><div class="item"/></template><style>
        .item { --start:.2; opacity:.9; transition:opacity 1s,scale 1s;
            @starting-style {opacity:var(--start);scale:.5}
        }
        @media (height > 200px){@starting-style {.item{opacity:.3!important}}}
        .item {opacity:.7}
        </style>"#;
        let c = ruvue_compiler::compile(src, std::path::Path::new(".")).unwrap();
        let rules = c.styles.iter().collect::<Vec<_>>();
        for height in [200., 201.] {
            let style = Style::lower(
                &c.root,
                &rules,
                None,
                &[],
                0,
                Viewport {
                    features: Default::default(),
                    width: 320.,
                    extra: [height, 320. / height, 1.],
                },
            )
            .unwrap();
            assert_eq!(style.effects.opacity, Some(0.7));
            let plan = style.effects.motion.unwrap();
            assert!(
                plan.starting
                    .contains(&("scale".into(), CssValue::Pair([0.5, 0.5])))
            );
            assert_eq!(
                plan.starting
                    .contains(&("opacity".into(), CssValue::Scalar(0.3))),
                height > 200.
            );
        }
        for bad in [
            "@starting-style bad{opacity:0}",
            "@starting-style{display:none}",
            "@starting-style{@starting-style{opacity:0}}",
        ] {
            assert!(
                ruvue_compiler::compile(
                    &format!("<template><div/></template><style>div{{{bad}}}</style>"),
                    std::path::Path::new(".")
                )
                .is_err(),
                "{bad}"
            );
        }
    }
    #[test]
    fn measured_transitions_follow_the_final_cascade() {
        for (suffix, ns) in [
            ("transition-duration:1s", 1_000_000_000),
            ("transition-property:none", 0),
            ("transition-delay:50ms", 0),
            ("transition-property:height", 0),
            (
                "transition-duration:1s;transition:width 20ms linear",
                20_000_000,
            ),
        ] {
            let style = css_box(&format!("transition:width 200ms linear;{suffix}")).unwrap();
            assert_eq!(style.effects.width_ns, ns, "{suffix}");
        }
    }

    #[test]
    fn automatic_outline_resolves_ink_independently_of_focus_and_width() {
        for (css, width, rgb) in [
            ("outline:auto", 3., 255),
            ("outline:auto 3px", 3., 255),
            ("outline:0 auto #101010", 0., 0x101010),
            ("outline:auto red;outline-color:currentColor", 3., 255),
            ("outline:1px solid red;outline-style:auto", 1., 0xff0000),
        ] {
            let style = css_box(&format!("{css};color:blue")).unwrap();
            assert_eq!(
                style.outer_outline,
                Some((width, format!("ui::Ink::Rgb({rgb})"))),
                "{css}"
            );
            assert!(style.hide_outline && style.ua_inset & 32 != 0);
        }
        for (css, expected) in [
            ("outline:auto", true),
            ("outline:none", false),
            ("outline:auto;outline:none", false),
            ("outline:1px solid red", false),
            ("display:block", false),
        ] {
            assert_eq!(css_box(css).unwrap().ua_inset & 32 != 0, expected, "{css}");
        }
    }

    #[test]
    fn positioned_paint_tracks_computed_position() {
        for (css, positioned) in [
            ("display:flex", false),
            ("position:relative;display:flex", true),
            ("position:absolute", true),
            ("position:fixed;top:0;left:0", true),
            ("position:relative;position:static", false),
        ] {
            assert_eq!(
                css_box(css).unwrap().layout.contains_key("position"),
                positioned,
                "{css}"
            );
        }
    }

    #[test]
    fn dashed_border_and_background_cover_are_independent() {
        assert!(css_box("border:1px dashed #fff").is_err());
        assert!(css_box("border-style:dashed").is_err());
        let mut viewport = Viewport::from(800.);
        viewport.features.border_pattern = true;
        let css_box = |css| css_box_viewport(css, viewport);
        assert_eq!(css_box("border-style:dashed").unwrap().box_media, 1);
        let s=css_box("background-size:cover;background-repeat:no-repeat;border:1px dashed light-dark(#707070,#999999)").unwrap();
        assert_eq!(s.box_media, 7);
        assert_eq!(s.layout["border.left"], "length(1.0)");
        assert_eq!(s.border, ink("#707070"));
        let reset=css_box("border:1px dashed red;border-style:solid;background-size:cover;background-repeat:no-repeat").unwrap();
        assert_eq!(reset.box_media, 6);
        assert_eq!(
            css_box("border:1px dashed red;border:none")
                .unwrap()
                .box_media,
            0
        );
        assert!(css_box("border:1px dashdot red").is_err());
    }

    #[test]
    fn transparent_border_preserves_geometry_and_paint() {
        let s = css_box("box-sizing:border-box;border-radius:10000px;border:1px solid transparent")
            .unwrap();
        for side in ["left", "right", "top", "bottom"] {
            assert_eq!(s.layout[&format!("border.{side}")], "length(1.0)");
        }
        assert_eq!(s.border.as_deref(), Some("ui::Ink::Rgba(0)"));
    }

    #[test]
    fn themed_border_shorthand_after_substitution() {
        let s =
            css_box("--stroke:light-dark(#d1d1d1,#666666);border:1px solid var(--stroke)").unwrap();
        assert_eq!(s.layout["border.left"], "length(1.0)");
        assert_eq!(s.border, ink("#d1d1d1"));
        let s = css_box("color-scheme:dark;border:light-dark(#d1d1d1,#666666) solid 1px").unwrap();
        assert_eq!(s.border, ink("#666666"));
    }

    #[test]
    fn physical_and_logical_edge_cascade() {
        let s=css_box("border:none;border-inline: solid 2px red; border-block: 1px solid currentcolor; border-inline-start-width:5px!important;border-right-width:9px;direction:rtl;color:blue;border-bottom:none").unwrap();
        assert_eq!(s.layout["border.right"], "length(5.0)");
        assert_eq!(s.layout["border.left"], "length(2.0)");
        assert_eq!(s.layout["border.bottom"], "length(0.0)");
        assert_eq!(s.sides[0], ink("blue"));
        assert_eq!(s.sides[3], ink("red"));
        let b=css_box("border:3px solid green; border-block-color:red blue; border-inline-width:thin thick; border-left-style:none; border-left-style:solid").unwrap();
        assert_eq!(b.layout["border.left"], "length(1.0)");
        assert_eq!(b.layout["border.right"], "length(5.0)");
        assert_eq!(b.sides[2], ink("blue"));
        let recovered = css_box(
            "border:none;border-style:solid none; border-left:solid currentColor thin;color:blue",
        )
        .unwrap();
        assert_eq!(recovered.layout["border.top"], "length(3.0)");
        assert_eq!(recovered.layout["border.right"], "length(0.0)");
        assert_eq!(recovered.layout["border.left"], "length(1.0)");
        assert_eq!(recovered.sides[3], ink("blue"));
        assert!(css_box("border-right: 1px dotted red").is_err());
        assert!(css_box("border-bottom: solid solid").is_err());
    }
    #[test]
    fn horizontal_overflow_axes_and_line_wrapping() {
        let s=css_box("overflow-inline:clip;overflow-block:scroll;overflow-x:hidden;white-space:nowrap;text-wrap:wrap").unwrap();
        assert!(s.wrap);
        assert_eq!(s.scroll, [false, true]);
        assert_eq!(s.layout["overflow.x"], "ui::taffy::Overflow::Hidden");
        assert!(!css_box("text-wrap-mode:nowrap").unwrap().wrap);
        assert!(css_box("text-wrap:balance").is_err());
    }
    #[test]
    fn constrained_spans_follow_the_parent_white_space() {
        for tag in ["button", "div"] {
            for (css, wrap) in [
                ("", true),
                ("white-space:nowrap", false),
                ("white-space:normal", true),
            ] {
                let src = format!(
                    r#"<template><window><{tag} style="{css}"><span>Open file</span></{tag}></window></template>"#
                );
                let c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
                let refs = c.styles.iter().collect::<Vec<_>>();
                let node = &c.root.children[0];
                let parent = Style::lower(node, &refs, None, &[], 0, 640.).unwrap();
                // emit::inline::prepare lowers a standalone span to a text box.
                let mut leaf = node.children[0].clone();
                leaf.tag = "text".into();
                leaf.inline_children = std::mem::take(&mut leaf.children);
                let child = Style::lower(&leaf, &refs, Some(&parent), &[], 0, 640.).unwrap();
                assert_eq!(child.wrap, wrap, "{tag} {css}");
            }
        }
    }

    #[test]
    fn block_flow_controls_and_atomic_boxes_use_fit_content_for_auto_width() {
        for (outer, tag, css, expected) in [
            ("block", "button", "", Some("Dimension::fit_content()")),
            (
                "block",
                "button",
                "display:flex;width:auto",
                Some("Dimension::fit_content()"),
            ),
            (
                "block",
                "button",
                "display:block",
                Some("Dimension::fit_content()"),
            ),
            (
                "block",
                "div",
                "display:inline-flex",
                Some("Dimension::fit_content()"),
            ),
            (
                "block",
                "div",
                "display:inline-block",
                Some("Dimension::fit_content()"),
            ),
            ("block", "button", "width:100%", Some("percent(1.0)")),
            ("block", "button", "width:144px", Some("length(144.0)")),
            ("block", "button", "position:absolute", None),
            ("block", "div", "display:flex", None),
            ("flex", "button", "", None),
            ("grid", "button", "display:flex", None),
        ] {
            let src = format!(
                r#"<template><window><div style="display:{outer}"><{tag} style="{css}">Open file</{tag}></div></window></template>"#
            );
            let c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
            let refs = c.styles.iter().collect::<Vec<_>>();
            let node = &c.root.children[0];
            let parent = Style::lower(node, &refs, None, &[], 0, 640.).unwrap();
            let child =
                Style::lower(&node.children[0], &refs, Some(&parent), &[], 0, 640.).unwrap();
            assert_eq!(
                child.layout.get("size.width").map(String::as_str),
                expected,
                "{outer} {tag} {css}"
            );
        }
    }

    #[test]
    fn intrinsic_dimensions_keep_constraints_and_tracks_separate() {
        let child = |css: &str| {
            let src = format!(
                r#"<template><div><div class="item"/></div></template><style>.item {{{css}}}</style>"#
            );
            let c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
            Style::lower(
                &c.root.children[0],
                &c.styles.iter().collect::<Vec<_>>(),
                None,
                &[],
                0,
                800.,
            )
        };
        for (value, ctor) in [
            ("miN-content", "min_content()"),
            ("max-content", "max_content()"),
            ("stretch", "stretch()"),
            ("fit-content", "fit_content()"),
            ("fit-content(75%)", "fit_content_percent(0.75)"),
            ("fit-content(36px)", "fit_content_px(36.0)"),
        ] {
            let result = child(&format!("width:{value}")).unwrap();
            assert_eq!(result.layout["size.width"], format!("Dimension::{ctor}"));
        }
        for css in [
            "min-width:min-content",
            "max-height:max-content",
            "margin:fit-content",
            "padding:stretch",
            "width:fit-content(-1px)",
            "width:fit-content(30fr)",
            "grid-template-columns:fit-content",
            "grid-template-columns:fit-content(1fr)",
            "grid-template-columns:minmax(fit-content(10px),1fr)",
        ] {
            assert!(child(css).is_err(), "{css}");
        }
    }

    #[test]
    fn grid_shorthand_resets_implicit_tracks_only_for_grid() {
        let x = css_box("display:grid;grid-auto-rows:30px;grid-template:20px / 1fr 2fr").unwrap();
        assert!(x.layout.contains_key("grid_auto_rows"));
        let y = css_box(
            "display:grid;grid-auto-rows:30px;grid:20px / auto-flow dense 80px;grid-template:none",
        )
        .unwrap();
        assert_eq!(y.layout["grid_auto_flow"], "GridAutoFlow::ColumnDense");
        assert!(!y.layout.contains_key("grid_auto_rows"));
        assert!(y.layout.contains_key("grid_auto_columns"));
        assert_eq!(y.layout["grid_template_rows"], "vec![]");
        assert!(css_box("grid:auto-flow / auto-flow").is_err());
        assert!(css_box("grid-template:auto-flow / 20px").is_err());
        assert!(css_box("grid:1fr / 1fr / auto").is_err());
    }

    fn css_box(css: &str) -> Result<Style, Error> {
        css_box_viewport(css, 800.0.into())
    }
    fn css_box_viewport(css: &str, viewport: Viewport) -> Result<Style, Error> {
        let src =
            format!(r#"<template><div class="item"/></template><style>.item {{{css}}}</style>"#);
        let c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
        Style::lower(
            &c.root,
            &c.styles.iter().collect::<Vec<_>>(),
            None,
            &[],
            0,
            viewport,
        )
    }
    #[test]
    fn inner_background_clip_requires_solid_fill_and_renderer_support() {
        assert!(css_box("background-clip:content-box").is_err());
        let mut viewport: Viewport = 800.0.into();
        viewport.features.background_color_clip = true;
        let parse = |css: &str| css_box_viewport(css, viewport);
        assert!(parse("background-clip:text").is_err());
        assert!(
            parse(
                "background-clip:content-box;background-image:linear-gradient(to right,red,blue)"
            )
            .is_err()
        );
        for reset in ["initial", "unset", "border-box"] {
            assert!(
                parse(&format!(
                    "background-clip:content-box;background-clip:{reset}"
                ))
                .unwrap()
                .effects
                .background_clip
                .is_none()
            );
        }
    }

    #[test]
    fn static_math_reaches_layout_after_substitution() {
        let style = css_box("--step:3px; padding:hypot(var(--step),4px) abs(-6px);margin-left:calc(sin(90deg) * pow(2,3) * 1px);margin-top:mod(-5px,4px)").unwrap();
        assert_eq!(style.layout["padding.top"], "length(5.0)");
        assert_eq!(style.layout["padding.right"], "length(6.0)");
        assert_eq!(style.layout["margin.left"], "length(8.0)");
        assert_eq!(style.layout["margin.top"], "length(3.0)");
        for invalid in [
            "padding:pow(2px,2)",
            "margin-left:hypot(1s,2px)",
            "margin-top:calc(sqrt(-1) * 1px)",
        ] {
            assert!(css_box(invalid).is_err(), "{invalid}");
        }
    }
    #[test]
    fn inherited_flex_shorthands_keep_longhand_cascade() {
        let c = ruvue_compiler::compile(r#"<template><window><div class="parent"><div class="child"/></div></window></template>
        <style>.parent{display:flex;flex-flow:column wrap;flex:2 3 40px;aspect-ratio:2}
        .child{display:flex;flex-flow:inherit;flex-wrap:unset;flex:inherit;flex-shrink:initial;aspect-ratio:inherit}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let outer = &c.root.children[0];
        let a = Style::lower(outer, &refs, None, &[], 0, 800.).unwrap();
        let b = Style::lower(&outer.children[0], &refs, Some(&a), &[], 0, 800.).unwrap();
        for key in ["flex_direction", "flex_grow", "flex_basis", "aspect_ratio"] {
            assert_eq!(b.layout[key], a.layout[key]);
        }
        assert_eq!(b.layout["flex_shrink"], "1.0");
        assert_eq!(b.layout["flex_wrap"], "FlexWrap::NoWrap");
        let reset=css_box("box-sizing:border-box;box-sizing:unset;contain:paint;contain:initial;border-radius:6px;border-radius:unset;box-shadow:1px 1px red;box-shadow:initial").unwrap();
        assert_eq!(reset.layout["box_sizing"], "BoxSizing::ContentBox");
        assert_eq!(reset.radii, [0.; 4]);
        assert!(reset.shadows.is_empty());
    }
    #[test]
    fn background_mix_reads_winning_color_and_alpha() {
        let style=css_box("color:blue; background-color:color-mix(in oklab, CurrentColor 20%,transparent); color:#be2353").unwrap();
        assert_eq!(style.alpha, Some(0xbe235333));
        let style=css_box("background:color-mix(in srgb,color-mix(in srgb,currentColor 50%,transparent),transparent);color:#12345680").unwrap();
        assert_eq!(style.alpha, Some(0x12345620));
        assert_eq!(
            css_box("background:currentColor;color:red")
                .unwrap()
                .background,
            Some(0xff0000)
        );
    }

    #[test]
    fn font_shorthand_separates_parent_and_element_units() {
        let style=css_box(r#"padding-left:1em; letter-spacing:2px; font-feature-settings:"tnum"; --family:"Test Face", sans-serif; font:italic small-caps 600 125%/1.5em var(--family) !important; font-weight:300"#).unwrap();
        assert_eq!(style.size, Some(20.));
        assert_eq!(style.line, Some(30.));
        assert_eq!(style.layout["padding.left"], "length(20.0)");
        assert_eq!(style.families, ["Test Face", "sans-serif"]);
        assert!(style.italic);
        assert_eq!(style.weight, Some(600));
        assert_eq!(style.typography.features, [(*b"smcp", 1)]);
        assert_eq!(style.typography.spacing, 2.);
        assert!(style.important.contains(&"font-family".into()));
        let s = css_box("font:italic 10px/1.5 Arial;font:12pt serif").unwrap();
        assert_eq!((s.size, s.italic, s.line_factor), (Some(16.), false, None));
        for v in [
            "font:menu",
            "font:bold bold 10px Arial",
            "font:10px/0 Arial",
            "font:16px",
            "font:italic 1px Arial,",
        ] {
            assert!(css_box(v).is_err(), "{v}");
        }
    }
    #[test]
    fn variant_shorthand_respects_important_and_independent_features() {
        let style=css_box(r#"font-variant-numeric: tabular-nums; font-variant: ruby small-caps !important; font-variant-caps: normal; font-kerning: none; font-feature-settings: "hist" 1"#).unwrap();
        assert_eq!(
            style.typography.features,
            [(*b"kern", 0), (*b"smcp", 1), (*b"ruby", 1), (*b"hist", 1)]
        );
        for key in typography::VARIANTS {
            assert!(style.important.iter().any(|item| item == key));
        }
        let reset = css_box(
            "font-variant: tabular-nums small-caps; font-kerning: none; font-variant:initial",
        )
        .unwrap();
        assert_eq!(reset.typography.features, [(*b"kern", 0)]);
        assert!(css_box("font-variant: ruby simplified traditional").is_err());
    }
    #[test]
    fn shorthand_priority_defaults_and_units() {
        let s=css_box("display:flex; --g:normal 6pt; grid-gap:var(--g); grid-row-gap:1pc!important; row-gap:2px; flex-direction:column; flex-flow:wrap; place-content:center end!important; justify-content:start; padding-left:clamp(1px,calc(1in - 6pt),100px); padding-right:max(2px,min(20px,1pc)); outline:2px solid red;outline:-0.0; color:rebeccapurple").unwrap();
        for (key, val) in [
            ("gap.height", "length(16.0)"),
            ("gap.width", "length(8.0)"),
            ("flex_direction", "FlexDirection::Row"),
            ("flex_wrap", "FlexWrap::Wrap"),
            ("justify_content", "AlignContent::END"),
            ("padding.left", "length(88.0)"),
            ("padding.right", "length(16.0)"),
        ] {
            assert_eq!(s.layout[key], val, "{key}");
        }
        assert_eq!(s.color, Some(0x663399));
        assert!(s.outer_outline.is_none());
        assert!(s.important.contains(&"justify-content".to_string()));
        for v in [
            "padding-left:min(1px,2)",
            "padding-left:clamp(1px,2px)",
            "gap:normal garbage",
            "place-items:start invalid",
            "flex-flow:wrap nowrap",
            "scale:2 1;transform:rotate(45deg)",
        ] {
            assert!(css_box(v).is_err(), "{v}");
        }
    }
    #[test]
    fn independent_transform_order_and_cascade() {
        let a=css_box("rotate:0.25turn;scale:200%;translate:10px 5px;transform:translate(3px,4px) rotate(100grad)").unwrap();
        let b=css_box("transform:translate(3px,4px) rotate(90deg);translate:10px 5px;scale:2!important;scale:3;rotate:z 90deg").unwrap();
        assert_eq!(a.effects, b.effects);
        let out = a.effects.emit("ink");
        assert!(
            out.contains("degrees:180.0") && out.contains("scale:[2.0, 2.0]"),
            "{out}"
        );
        assert!(
            css_box("rotate:1rad; rotate:none;scale:none;transform:none")
                .unwrap()
                .effects
                .transform
                .is_none()
        );
    }
    #[test]
    fn size_inheritance_uses_computed_units_and_preserves_percentages() {
        let c = ruvue_compiler::compile(r#"<template><window><div class="parent"><div class="child"/></div></window></template>
        <style>.parent{font-size:20px;width:5em;height:50%;min-inline-size:2em;max-height:50vh}
        .child{font-size:10px;width:75vw;inline-size:inherit;height:inherit;min-width:inherit;max-height:inherit}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let outer = &c.root.children[0];
        let a = Style::lower(outer, &refs, None, &[], 0, 800.).unwrap();
        let b = Style::lower(&outer.children[0], &refs, Some(&a), &[], 0, 800.).unwrap();
        assert_eq!(b.layout["size.width"], "length(100.0)");
        assert_eq!(b.layout["min_size.width"], "length(40.0)");
        assert_eq!(b.layout["size.height"], a.layout["size.height"]);
        assert!(!b.viewport.contains_key("size.width"));
        assert_eq!(b.viewport["max_size.height"], a.viewport["max_size.height"]);
    }
    #[test]
    fn size_and_paint_resets_clear_previous_values() {
        let child = |css: &str| {
            let src = format!(
                r#"<template><div><div class="item"/></div></template><style>.item {{{css}}}</style>"#
            );
            let c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
            Style::lower(
                &c.root.children[0],
                &c.styles.iter().collect::<Vec<_>>(),
                None,
                &[],
                0,
                800.,
            )
            .unwrap()
        };
        let reset = child(
            "width:50vw;width:unset;height:33px;height:initial;background:red;background:0 0",
        );
        let initial = child("width:auto;height:auto;background:none");
        assert_eq!(reset.layout, initial.layout);
        assert_eq!(reset.viewport, initial.viewport);
        assert_eq!(reset.background, initial.background);
        assert_eq!(reset.alpha, initial.alpha);
    }
    #[test]
    fn interaction_values_inherit_and_reset() {
        let a = css_box(
            "cursor:pointer;-webkit-user-select:none;overscroll-behavior:contain;overflow:auto",
        )
        .unwrap();
        assert_eq!(a.cursor.as_deref(), Some("pointer"));
        assert_eq!(a.selectable, Some(false));
        assert_eq!(a.overscroll, [1; 2]);
        let child = Style::inherited(Some(&a));
        assert_eq!(child.cursor, a.cursor);
        assert_eq!(child.selectable, a.selectable);
        assert_eq!(child.overscroll, [0; 2]);
        let b=css_box("cursor:pointer;cursor:auto;user-select:none;user-select:text;overscroll-behavior:none;overscroll-behavior:auto").unwrap();
        assert_eq!(
            (b.cursor, b.selectable, b.overscroll),
            (None, Some(true), [0; 2])
        );
        for v in [
            "cursor:progress",
            "user-select:all",
            "overscroll-behavior:auto contain",
        ] {
            assert!(css_box(v).is_err());
        }
    }

    #[test]
    fn logical_insets_use_computed_direction_and_physical_cascade() {
        let style=css_box("position:absolute;inset-inline:10px 24px;inset-block:18px 40px;inset-inline-start:7px;inset-block-end:unset;direction:rtl;left:-4px").unwrap();
        assert_eq!(style.layout["inset.right"], "length(7.0)");
        assert_eq!(style.layout["inset.left"], "length(-4.0)");
        assert_eq!(style.layout["inset.top"], "length(18.0)");
        assert_eq!(style.layout["inset.bottom"], "auto()");
    }

    #[test]
    fn grid_keywords_keep_line_identity_names_and_implicit_tracks() {
        let c=ruvue_compiler::compile(r#"<template><window><div class="outer"><div class="inner"/></div></window></template>
        <style>.outer{display:grid;grid-template-columns:[a] 20px [b] 40px;grid-template-areas:"left right";grid-auto-flow:column dense;grid-auto-rows:24px;grid-column:1 / 4;grid-row:1 / span 3}
        .inner{display:grid;grid:inherit;grid-column:inherit;grid-column-start:2;grid-row:inherit;grid-row-start:2}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let outer = &c.root.children[0];
        let a = Style::lower(outer, &refs, None, &[], 0, 800.).unwrap();
        let b = Style::lower(&outer.children[0], &refs, Some(&a), &[], 0, 800.).unwrap();
        for field in [
            "grid_template_columns",
            "grid_template_column_names",
            "grid_template_areas",
            "grid_auto_flow",
            "grid_auto_rows",
        ] {
            assert_eq!(a.layout[field], b.layout[field], "{field}");
        }
        assert_eq!(b.layout["grid_column.start"], "line(2)");
        assert_eq!(b.layout["grid_column.end"], "line(4)");
        assert_eq!(b.layout["grid_row.end"], "span(3)");
        let reset=css_box("display:grid;grid-template-columns:[slot] 8px;grid-template-columns:unset;grid-area:1 / 2 / 3 / 4;grid-area:initial!important;grid-column-start:2").unwrap();
        assert_eq!(reset.layout["grid_template_column_names"], "vec![]");
        assert_eq!(reset.layout["grid_column.start"], "GridPlacement::Auto");
        assert!(reset.important.contains(&"grid-row-end".into()));
        assert!(css_box("grid-column:32767 / span 2").is_err());
        let reverse = css_box("grid-row:4 / 1;grid-column:2 / 2").unwrap();
        assert_eq!(reverse.layout["grid_row.end"], "line(1)");
        assert_eq!(reverse.layout["grid_column.end"], "line(2)");
    }

    #[test]
    fn alignment_modifiers_and_wide_keywords_follow_each_axis() {
        let style=css_box("display:grid;place-items:safe center unsafe end;place-self:auto safe end;place-content:safe start space-around!important;justify-content:center").unwrap();
        for (field, expected) in [
            ("align_items", "AlignItems::SAFE_CENTER"),
            ("justify_items", "AlignItems::END"),
            ("justify_self", "Some(AlignSelf::SAFE_END)"),
            ("align_content", "AlignContent::SAFE_START"),
            ("justify_content", "AlignContent::SPACE_AROUND"),
        ] {
            assert_eq!(style.layout[field], expected);
        }
        assert!(!style.layout.contains_key("align_self"));
        let reset = css_box(
            "display:grid;place-items:end;place-items:initial;place-self:center;place-self:unset",
        )
        .unwrap();
        for axis in ["align", "justify"] {
            assert_eq!(reset.layout[&format!("{axis}_items")], "AlignItems::NORMAL");
            assert!(!reset.layout.contains_key(&format!("{axis}_self")));
        }
        for bad in [
            "place-content:safe",
            "place-items:unsafe stretch",
            "place-self:auto safe",
            "place-items:center end start",
        ] {
            assert!(css_box(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn inherited_spacing_keeps_computed_units_and_updates_longhands() {
        let c=ruvue_compiler::compile(r#"<template><window><div class="outer"><div class="inner"/></div></window></template>
        <style>.outer{display:flex;font-size:20px;margin:1em auto -3px 5%;padding:1px 2px 3px 4px;inset:1px auto 6px 8px;gap:7px 9px}
        .inner{display:flex;direction:rtl;font-size:10px;margin-left:10vw;margin:inherit;padding:0;padding-inline:inherit;padding-block-start:inherit;inset:inherit;gap:inherit;column-gap:11px}</style>"#,std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        let outer = &c.root.children[0];
        let a = Style::lower(outer, &refs, None, &[], 0, 800.).unwrap();
        let b = Style::lower(&outer.children[0], &refs, Some(&a), &[], 0, 800.).unwrap();
        for key in [
            "margin.top",
            "margin.right",
            "margin.bottom",
            "margin.left",
            "padding.top",
            "padding.left",
            "padding.right",
            "inset.left",
            "inset.right",
            "gap.height",
        ] {
            assert_eq!(a.layout[key], b.layout[key], "{key}");
        }
        assert_eq!(b.layout["margin.top"], "length(20.0)");
        assert_eq!(b.layout["gap.width"], "length(11.0)");
        assert_eq!(b.layout["padding.bottom"], "length(0.0)");
        assert!(!b.viewport.contains_key("margin.left"));
        let reset = css_box("margin-left:10vw;margin:calc(2px + 5px) 8px").unwrap();
        assert!(!reset.viewport.contains_key("margin.left"));
        assert_eq!(reset.layout["margin.top"], "length(7.0)");
    }
    #[test]
    fn logical_pairs_follow_computed_direction_and_preserve_physical_order() {
        let component = ruvue_compiler::compile(
            r#"<template><div class="box"/></template>
               <style>.box { --edges: 7px 19px; padding-inline: var(--edges);
                 margin-inline-start: 11px; padding-left: 23px;
                 border-start-start-radius: 5px; direction: rtl; }</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let rules = component.styles.iter().collect::<Vec<_>>();
        let style = Style::lower(&component.root, &rules, None, &[], 0, 800.).unwrap();
        assert_eq!(style.layout["padding.left"], "length(23.0)");
        assert_eq!(style.layout["padding.right"], "length(7.0)");
        assert_eq!(style.layout["margin.right"], "length(11.0)");
        assert_eq!(style.radii, [0., 5., 0., 0.]);
    }

    #[test]
    fn shadow_requires_two_supported_light_dark_literals() {
        let css = "0 1px light-dark(hsl(0, 100%, 50%), rgba(1,2,3,.5))";
        assert_eq!(box_shadows(css, false, 0).unwrap().motion[0].1, 0xff0000ff);
        assert_eq!(box_shadows(css, true, 0).unwrap().motion[0].1, 0x01020380);
        for invalid in [
            "0 0 light-dark(red)",
            "0 0 light-dark(red, currentColor)",
            "0 0 light-dark(red, color-mix(in srgb, red, blue))",
        ] {
            assert!(box_shadows(invalid, false, 0).is_none(), "{invalid}");
        }
    }

    #[test]
    fn shadow_uses_computed_foreground_and_contiguous_lengths() {
        let style =
            css_box("box-shadow:currentColor inset 0 0 0 2px, 0 0 0 3px; color:#12345680").unwrap();
        assert_eq!(
            style.inset_shadows,
            [(2., format!("ui::Ink::Rgba({})", 0x12345680))]
        );
        assert!(style.shadows[0].contains(&format!("ui::Ink::Rgba({})", 0x12345680)));
        let reset = css_box("box-shadow:0 0 0 1px inset red;box-shadow:0 0 inset").unwrap();
        assert!(reset.inset_shadows.is_empty());
        for invalid in [
            "0 inset 0 0 1px",
            "red 0 0 currentColor",
            "inset 0 0 0 1px inset",
            "0 0 1px inset",
            "inset 0 1px",
        ] {
            assert!(box_shadows(invalid, false, 255).is_none(), "{invalid}");
        }
    }
    #[test]
    fn invalid_external_spacing_preserves_all_previous_sides() {
        let mut c = ruvue_compiler::compile(
            r#"<template><div class="box"/></template>
            <style>.box {gap:4px 8px;gap:12px bogus;padding:1px 2px 3px 4px;padding:8px 9px -1px 6px}</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        for rule in &mut c.styles {
            rule.origin = Some("external.css".into());
            rule.css_warnings = Some(Default::default());
        }
        let refs = c.styles.iter().collect::<Vec<_>>();
        let actual = Style::lower(&c.root, &refs, None, &[], 0, 640.).unwrap();
        assert_eq!(actual.layout["gap.height"], "length(4.0)");
        for (edge, v) in [("top", 1.), ("right", 2.), ("bottom", 3.), ("left", 4.)] {
            assert_eq!(
                actual.layout[&format!("padding.{edge}")],
                format!("length({v:?})")
            );
        }
        assert_eq!(actual.layout["gap.width"], "length(8.0)");
        assert!(
            c.styles
                .iter()
                .any(|r| !r.css_warnings.as_ref().unwrap().lock().unwrap().is_empty())
        );
    }

    #[test]
    fn signed_offset_never_creates_shadows_and_diagnostics_are_local() {
        let mut component = ruvue_compiler::compile(
            r#"<template><div class="box"/></template>
               <style>.box { outline: 3px solid red; outline-offset: 5px; unsupported-probe: 7px }</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let parent = Style {
            background: Some(0x123456),
            ..Default::default()
        };
        let lower = |component: &ruvue_compiler::Component| {
            let rules = component.styles.iter().collect::<Vec<_>>();
            Style::lower(&component.root, &rules, Some(&parent), &[], 0, 800.)
        };
        assert!(
            lower(&component)
                .unwrap_err()
                .1
                .contains("unsupported-probe")
        );
        let rule = &mut component.styles[0];
        let local = rule
            .values
            .iter()
            .find(|d| d.name == "unsupported-probe")
            .unwrap()
            .byte;
        rule.declaration_base = 1000;
        for d in &mut rule.values {
            d.byte += rule.declaration_base;
        }
        rule.origin = Some("external.css".into());
        rule.css_warnings = Some(Default::default());
        let style = lower(&component).unwrap();
        assert_eq!(style.outline_offset, Some(5.));
        assert!(style.shadows.is_empty());
        assert_eq!(
            component.styles[0]
                .css_warnings
                .as_ref()
                .unwrap()
                .lock()
                .unwrap()
                .first()
                .unwrap()
                .0,
            local
        );
        assert_eq!(
            style.outer_outline,
            Some((3., "ui::Ink::Rgb(16711680)".into()))
        );
        assert_eq!(
            component.styles[0]
                .css_warnings
                .as_ref()
                .unwrap()
                .lock()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn normal_restores_font_metrics_and_default_text_uses_sixteen_pixels() {
        let component = ruvue_compiler::compile(
            r#"<template><text>Ticket</text></template>
            <style>text { line-height: 32px; } text { line-height: normal; }</style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let rules = component.styles.iter().collect::<Vec<_>>();
        let style = Style::lower(&component.root, &rules, None, &[], 0, 800.).unwrap();
        assert_eq!(style.line, None);
        assert!(style.text(0).contains(", 16.0, 400,"));
    }

    #[test]
    fn only_matching_branches_contribute_specificity_in_their_scope() {
        let mut component = ruvue_compiler::compile(
            r#"<template><div class="card"/></template>
            <style>
                .missing.strong, div { font-size: 10px }
                .other, .card { font-size: 11px }
                .card, .last { font-size: 12px }
            </style>
            <style scoped>
                div, .card:hover { font-size: 13px }
                .card { font-size: 14px }
            </style>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let rules = component.styles.iter().collect::<Vec<_>>();
        let size = |node: &UiNode, state| {
            Style::lower(node, &rules, None, &[], state, 800.)
                .unwrap()
                .size
        };
        assert_eq!(size(&component.root, 0), Some(14.));
        assert_eq!(size(&component.root, 1), Some(13.));
        component.root.scopes.clear();
        assert_eq!(size(&component.root, 1), Some(12.));
    }
}

mod font_matching;
