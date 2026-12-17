//! Lower scoped class rules to checked Ruvis style assignments at compile time.
use ruvue_compiler::{Declaration, Measure, Role, StyleRule, UiNode};
use serde::Serialize;
use std::collections::BTreeMap;

type Error = (usize, String);
#[derive(Debug, Default, Serialize, Clone, PartialEq)]
pub(crate) struct Style {
    layout: BTreeMap<String, String>,
    rem: Option<f32>,
    basis: [Option<Length>; 2],
    content: [Option<Length>; 2],
    effects: effects::Effects,
    background: Option<u32>,
    pub(crate) transition: u32,
    radii: [f32; 4],
    border: Option<String>,
    shadow: Option<String>,
    pub(crate) scroll: bool,
    families: Vec<String>,
    pub language: Option<String>,
    line: Option<f32>,
    align: Option<String>,
    wrap: bool,
    ellipsis: bool,
    scheme: Option<String>,
    alpha: Option<u32>,
    text_alpha: Option<u32>,
    pub(crate) local_color: bool,
    color: Option<u32>,
    size: Option<f32>,
    weight: Option<u16>,
    tokens: BTreeMap<String, String>,
}

fn direction(v: &str) -> Option<String> {
    match v {
        "ltr" => Some("ui::taffy::Direction::Ltr".into()),
        "rtl" => Some("ui::taffy::Direction::Rtl".into()),
        _ => None,
    }
}
fn number(s: &str) -> Option<f32> {
    s.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.)
}
fn px(s: &str) -> Option<f32> {
    if s == "0" {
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
fn track(s: &str, allow_fr: bool) -> Option<String> {
    if let Some(n) = s.strip_suffix("fr").filter(|_| allow_fr) {
        return Some(format!("fr({:?})", number(n)?));
    }
    length(s, true)
}
fn tracks(s: &str) -> Option<String> {
    let compact = s.replace(", ", ",");
    let mut parts = vec![];
    for v in compact.split_whitespace() {
        let (count, v) =
            if let Some(rep) = v.strip_prefix("repeat(").and_then(|s| s.strip_suffix(')')) {
                let (n, t) = rep.split_once(',')?;
                (n.parse::<usize>().ok()?, t)
            } else {
                (1, v)
            };
        if count == 0 || count > 256 - parts.len() {
            return None;
        }
        if let Some(pair) = v.strip_prefix("minmax(").and_then(|v| v.strip_suffix(')')) {
            let (lo, hi) = pair.split_once(',')?;
            parts.push(format!(
                "minmax({},{})",
                track(lo, false)?,
                track(hi, true)?
            ));
        } else {
            parts.push(track(v, true)?)
        }
        parts.extend(std::iter::repeat_n(parts.last()?.clone(), count - 1));
    }
    (!parts.is_empty()).then(|| format!("vec![{}]", parts.join(",")))
}
fn ink(s: &str) -> Option<String> {
    if let Some(c) = rgba(s) {
        return Some(format!("ui::Ink::Rgba({c})"));
    }
    Some(format!("ui::Ink::Rgb({})", rgb(s)?))
}
fn color(s: &str) -> Option<(u32, u8)> {
    let mut parser = cssparser::Parser::new(s);
    let cssparser_color::Color::Rgba(color) =
        parser.parse_entirely(cssparser_color::Color::parse).ok()?
    else {
        return None;
    };
    let rgb = u32::from_be_bytes([0, color.red, color.green, color.blue]);
    Some((rgb, (color.alpha * 255.).round() as u8))
}
fn rgba(s: &str) -> Option<u32> {
    let (rgb, a) = color(s)?;
    (a < 255).then_some((rgb << 8) | u32::from(a))
}
fn rgb(s: &str) -> Option<u32> {
    let (rgb, a) = color(s)?;
    (a == 255).then_some(rgb)
}
mod effects;
mod values;
use values::Length;

impl Style {
    pub fn lower(
        node: &UiNode,
        rules: &[StyleRule],
        parent: Option<&Self>,
        active: &[&str],
        state: usize,
        viewport: f32,
    ) -> Result<Self, Error> {
        let mut style = Style::default();
        if let Some(p) = parent {
            style.rem = p.rem;
            style.basis = p.content;
            style.tokens.clone_from(&p.tokens);
            style.language.clone_from(&p.language);
            if let Some(dir) = p.layout.get("direction") {
                style.layout.insert("direction".into(), dir.clone());
            }
            style.color = p.color;
            style.text_alpha = p.text_alpha;
            style.families.clone_from(&p.families);
            style.line = p.line;
            style.align.clone_from(&p.align);
            style.wrap = p.wrap;
            style.scheme.clone_from(&p.scheme);
            style.weight = p.weight;
            style.size = p.size;
        }
        for attr in &node.attributes {
            if attr.role != Role::Literal {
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
                    style.language = Some(attr.value.clone());
                }
                "dir" => {
                    style.layout.insert(
                        "direction".into(),
                        direction(&attr.value).ok_or((attr.byte, "Expected ltr or rtl".into()))?,
                    );
                }
                _ => {}
            }
        }
        let mut classes = active.to_vec();
        for attr in node
            .attributes
            .iter()
            .filter(|a| a.role == Role::Literal && a.name == "class")
        {
            for name in attr.value.split_whitespace() {
                if !rules
                    .iter()
                    .any(|r| r.class.split(':').next() == Some(name))
                {
                    return Err((attr.byte, format!("Unknown CSS class {name}")));
                }
                classes.push(name);
            }
        }
        let mut matched: Vec<_> = rules
            .iter()
            .filter(|r| {
                let (class, flag) = selector(&r.class);
                r.media.is_none_or(|(min, x)| {
                    if min {
                        viewport >= x as f32
                    } else {
                        viewport <= x as f32
                    }
                }) && classes.contains(&class)
                    && (flag == 0 || state & flag != 0)
            })
            .collect();
        matched.sort_by_key(|r| r.class.contains(':'));
        let declarations: Vec<_> = matched.iter().flat_map(|r| &r.values).collect();
        for d in &declarations {
            if d.name.starts_with("--") {
                style.tokens.insert(d.name.clone(), d.source.clone());
            }
        }
        // Inherit computed custom properties, not aliases to descendant overrides.
        for d in &declarations {
            if d.name.starts_with("--")
                && let Some(raw) = style.tokens.get(&d.name)
                && let Some(value) = values::resolve(raw, &style.tokens, None)
            {
                style.tokens.insert(d.name.clone(), value);
            }
        }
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
        // Root font-size resolves its own rem against the initial size.
        if node.root
            && let Some(d) = declarations.iter().rev().find(|d| d.name == "font-size")
        {
            style.rem = values::resolve(&d.source, &style.tokens, Some(16.))
                .as_deref()
                .and_then(px);
        }
        for d in declarations {
            if d.name.starts_with("--") {
                continue;
            }
            let v = values::resolve(
                &d.source,
                &style.tokens,
                Some(if node.root && d.name == "font-size" {
                    16.
                } else {
                    style.rem.unwrap_or(16.)
                }),
            )
            .ok_or_else(|| {
                (
                    d.byte,
                    format!(
                        "Unknown or cyclic CSS variable or invalid expression {}",
                        d.source
                    ),
                )
            })?
            .to_owned();
            let mut v = v.as_str();
            if let Some(pair) = v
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
                        "color" | "background" | "background-color" | "border-color"
                    )
                {
                    return Err((d.byte, "Expected two literal colors".into()));
                }
                v = if match style.scheme.as_deref() {
                    Some("dark") => true,
                    Some("light") => false,
                    _ => state & 16 != 0,
                } {
                    dark.trim()
                } else {
                    light.trim()
                };
            }
            style.set(d, v, node).ok_or_else(|| {
                (
                    d.byte,
                    format!(
                        "Unsupported Ruvis CSS declaration on {}: {}: {}",
                        node.tag, d.name, d.source
                    ),
                )
            })?;
        }
        if node.root {
            style.rem = Some(style.size.unwrap_or(16.));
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
        for (axis, sides) in [["left", "right"], ["top", "bottom"]].iter().enumerate() {
            for side in sides {
                if let Some(v) = style.layout.get(&format!("padding.{side}")) {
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
        if style.wrap && style.ellipsis {
            return Err((node.byte, "Ellipsis requires white-space: nowrap".into()));
        }
        Ok(style)
    }

    fn set(&mut self, d: &Declaration, v: &str, node: &UiNode) -> Option<()> {
        let key = d.name.as_str();
        let panel = node.tag != "Text";
        let field = key.replace('-', "_");
        let value = match key {
            "direction" => direction(v)?,
            "transition" => {
                self.transition = self.effects.transition(v, panel)?;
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
            "z-index" if node.tag != "Window" => {
                self.effects.z = if v == "auto" { 0 } else { v.parse().ok()? };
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
                if panel && (v == "none" || v.starts_with("linear-gradient(")) =>
            {
                if key == "background" {
                    self.background = None;
                    self.alpha = None
                }
                self.effects.gradient = if v == "none" {
                    None
                } else {
                    Some(effects::gradient(v)?)
                };
                return Some(());
            }
            "background" | "background-color" if panel => {
                if key == "background" {
                    self.effects.gradient = None
                }
                ink(v)?;
                self.background = rgb(v);
                self.alpha = rgba(v);
                return Some(());
            }
            "border-radius" if panel => {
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
            "overflow" if panel && v == "hidden" => {
                self.layout
                    .insert("overflow.x".into(), "ui::taffy::Overflow::Clip".into());
                self.scroll = false;
                self.layout
                    .insert("overflow.y".into(), "ui::taffy::Overflow::Clip".into());
                return Some(());
            }
            "overflow-y" if panel && matches!(v, "auto" | "hidden") => {
                self.scroll = v == "auto";
                self.layout.insert(
                    "overflow.y".into(),
                    if self.scroll {
                        "ui::taffy::Overflow::Scroll"
                    } else {
                        "ui::taffy::Overflow::Clip"
                    }
                    .into(),
                );
                return Some(());
            }
            "border" if panel => {
                let parts = v.split_whitespace().collect::<Vec<_>>();
                let [width, "solid", color] = parts.as_slice() else {
                    return None;
                };
                self.border = Some(ink(color)?);
                format!("Rect::length({:?})", px(width)?)
            }
            "border-color" if panel => {
                self.border = Some(ink(v)?);
                return Some(());
            }
            "border-top-left-radius"
            | "border-top-right-radius"
            | "border-bottom-right-radius"
            | "border-bottom-left-radius"
                if panel =>
            {
                self.radii[match key {
                    "border-top-left-radius" => 0,
                    "border-top-right-radius" => 1,
                    "border-bottom-right-radius" => 2,
                    _ => 3,
                }] = px(v)?;
                return Some(());
            }
            "box-shadow" if panel => {
                if v == "none" {
                    self.shadow = None;
                    return Some(());
                }
                let values = v.split_whitespace().collect::<Vec<_>>();
                let (x, y, b, s, c) = match values.as_slice() {
                    [x, y, b, c] => (*x, *y, *b, "0", *c),
                    [x, y, b, s, c] => (*x, *y, *b, *s, *c),
                    _ => return None,
                };
                let offset = |v: &str| {
                    if let Some(n) = v.strip_prefix('-') {
                        px(n).map(|n| -n)
                    } else {
                        px(v)
                    }
                };
                self.shadow = Some(format!(
                    "ui::Shadow{{x:{:?},y:{:?},blur:{:?},spread:{:?},color:{}}}",
                    offset(x)?,
                    offset(y)?,
                    px(b)?,
                    offset(s)?,
                    ink(c)?
                ));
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
                self.line = Some(px(v).filter(|v| *v > 0.)?);
                return Some(());
            }
            "text-align" => {
                self.align = Some(
                    match v {
                        "left" => "Left",
                        "center" => "Center",
                        "right" => "Right",
                        _ => return None,
                    }
                    .into(),
                );
                return Some(());
            }
            "white-space" => {
                self.wrap = match v {
                    "normal" => true,
                    "nowrap" => false,
                    _ => return None,
                };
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
            "font-size" => {
                self.size = Some(px(v).filter(|x| *x > 0. && *x <= 512.)?);
                return Some(());
            }
            "font-weight" => {
                self.weight = Some(v.parse().ok().filter(|w| (1..=1000).contains(w))?);
                return Some(());
            }
            "display" if v == "none" && !node.root => "Display::None".into(),
            "display" if panel => match v {
                "flex" => "Display::Flex",
                "grid" => "Display::Grid",
                _ => return None,
            }
            .into(),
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
                self.layout.insert("flex_basis".into(), length(b, true)?);
                return Some(());
            }
            "flex-grow" | "flex-shrink" => format!("{:?}", number(v)?),
            "flex-basis" => length(v, true)?,
            "position" => match v {
                "absolute" => "Position::Absolute",
                "relative" => "Position::Relative",
                _ => return None,
            }
            .into(),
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
                if !matches!(
                    v,
                    "start" | "end" | "center" | "stretch" | "flex-start" | "flex-end"
                ) && !(content && matches!(v, "space-between" | "space-around" | "space-evenly"))
                {
                    return None;
                }
                let constant = v.replace('-', "_").to_ascii_uppercase();
                if content {
                    format!("AlignContent::{constant}")
                } else if key.ends_with("-self") {
                    format!("Some(AlignSelf::{constant})")
                } else {
                    format!("AlignItems::{constant}")
                }
            }
            "grid-template-rows" | "grid-template-columns" if panel => tracks(v)?,
            "grid-auto-flow" if panel => match v {
                "row" => "GridAutoFlow::Row",
                "column" => "GridAutoFlow::Column",
                _ => return None,
            }
            .into(),
            "grid-column" | "grid-row" => {
                let Measure::GridPlacement { start, span } = d.value else {
                    return None;
                };
                if u32::from(start) + u32::from(span) > 32768 {
                    return None;
                }
                format!("Line {{ start: line({start}), end: span({span}) }}")
            }
            "padding" | "margin" | "inset" => {
                let parts: Vec<_> = v.split_whitespace().collect();
                let sides = match parts.as_slice() {
                    [a] => [a, a, a, a],
                    [a, b] => [a, b, a, b],
                    [a, b, c] => [a, b, c, b],
                    [a, b, c, d] => [a, b, c, d],
                    _ => return None,
                };
                for (side, val) in ["top", "right", "bottom", "left"].into_iter().zip(sides) {
                    self.layout
                        .insert(format!("{key}.{side}"), signed(val, key != "padding")?);
                }
                return Some(());
            }
            "gap" | "row-gap" | "column-gap" if panel => {
                let val = length(v, false)?;
                if key != "column-gap" {
                    self.layout.insert("gap.height".into(), val.clone());
                }
                if key != "row-gap" {
                    self.layout.insert("gap.width".into(), val);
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
                let axis = usize::from(key.ends_with("height") || matches!(key, "top" | "bottom"));
                let measured = values::measure(v);
                if matches!(key, "width" | "height") {
                    self.content[axis] = measured.and_then(|l| l.definite(self.basis[axis]));
                }
                if let Some(l) = measured
                    && (l.vw != 0. || l.vh != 0. || l.percent != 0. && l.px != 0.)
                {
                    let formula = l.definite(self.basis[axis])?.emit();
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
                self.layout.insert(
                    path,
                    if key.starts_with("margin-")
                        || matches!(key, "top" | "bottom" | "left" | "right")
                    {
                        signed(v, true)?
                    } else {
                        length(v, auto)?
                    },
                );
                return Some(());
            }
        };
        self.layout.insert(field, value);
        Some(())
    }
    pub fn layout(&self, base: &str) -> String {
        if self.layout.is_empty() && base.is_empty() {
            return "Style::default()".into();
        }
        let mut code = format!("{{ let mut s = Style::default(); {base}");
        for (key, value) in &self.layout {
            code.push_str(&format!("s.{key} = {value};"));
        }
        code.push_str("s }");
        code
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
            || self.alpha.is_some()
            || self.border.is_some()
            || self.shadow.is_some()
        {
            return format!(
                "ui::Visual::Panel(ui::Ink::Rgba({}), {radius:?})",
                self.alpha.unwrap_or(0)
            );
        }
        "ui::Visual::Empty".into()
    }
    pub fn text(&self, id: usize) -> String {
        let ink = self.text_alpha.map_or_else(
            || format!("ui::Ink::Rgb({})", self.color.unwrap_or(0x213452)),
            |c| format!("ui::Ink::Rgba({c})"),
        );
        format!(
            "ui::Visual::Text(STRINGS[{id}].into(), {:?}, {}, {ink})",
            self.size.unwrap_or(22.),
            self.weight.unwrap_or(400)
        )
    }
    pub fn effects(&self) -> String {
        self.effects.emit()
    }
    pub fn needs_scene_style(&self) -> bool {
        self.effects != effects::Effects::default()
            || self.layout.values().any(|v| v.contains("vp["))
            || self.scroll
            || self.border.is_some()
            || self.shadow.is_some()
            || self.radii.iter().any(|x| *x != self.radii[0])
            || !self.families.is_empty()
            || self.line.is_some()
            || self.align.is_some()
            || self.wrap
            || self.ellipsis
    }
    pub fn extra(&self, text: bool) -> String {
        if text {
            let families = self
                .families
                .iter()
                .map(|f| format!("{f:?}.into()"))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "Extras::Text(ui::TextStyle{{families:vec![{families}],line_height:{:?},align:ui::TextAlign::{},wrap:{},ellipsis:{}}})",
                self.line,
                self.align.as_deref().unwrap_or("Left"),
                self.wrap,
                self.ellipsis
            )
        } else {
            let opt = |s: &Option<String>| {
                s.as_ref()
                    .map_or_else(|| "None".into(), |s| format!("Some({s})"))
            };
            format!(
                "Extras::Panel(ui::Decoration{{radii:{:?},border:{},shadow:{}}},{})",
                self.radii,
                opt(&self.border),
                opt(&self.shadow),
                self.scroll
            )
        }
    }
}
pub fn selector(s: &str) -> (&str, usize) {
    let (name, pseudo) = s.split_once(':').unwrap_or((s, ""));
    (
        name,
        match pseudo {
            "hover" => 1,
            "active" => 2,
            "focus-visible" => 4,
            "disabled" => 8,
            _ => 0,
        },
    )
}
