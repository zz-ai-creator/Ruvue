// This module also compiles directly into both generated Rust hosts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    SignedLength,
    Length,
    Radius,
    Ratio,
    Opacity,
    Color,
    Image,
    Transform,
    Durations,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Impact {
    Layout,
    Paint,
    InheritedPaint,
    Composite,
    Transform,
    Animation,
}

#[derive(Clone, Copy)]
pub struct InlineProperty {
    pub name: &'static str,
    pub kind: ValueKind,
    pub impact: Impact,
    pub string: bool,
}

macro_rules! properties {
    ($($name:literal => $kind:ident, $impact:ident, $string:literal;)*) => {
        pub const INLINE_PROPERTIES: &[InlineProperty] = &[
            $(InlineProperty {name:$name,kind:ValueKind::$kind,impact:Impact::$impact,string:$string},)*
        ];
    }
}
properties! {
    "transform" => Transform, Transform, false;
    "border-radius" => Radius, Paint, false;
    "width" => Length, Layout, true;
    "height" => Length, Layout, true;
    "min-width" => Length, Layout, true;
    "max-width" => Length, Layout, true;
    "min-height" => Length, Layout, true;
    "max-height" => Length, Layout, true;
    "left" => SignedLength, Layout, true;
    "top" => SignedLength, Layout, true;
    "right" => SignedLength, Layout, true;
    "bottom" => SignedLength, Layout, true;
    "gap" => Length, Layout, true;
    "row-gap" => Length, Layout, true;
    "column-gap" => Length, Layout, true;
    "padding" => Length, Layout, true;
    "padding-left" => Length, Layout, true;
    "padding-right" => Length, Layout, true;
    "padding-top" => Length, Layout, true;
    "padding-bottom" => Length, Layout, true;
    "margin" => SignedLength, Layout, true;
    "margin-left" => SignedLength, Layout, true;
    "margin-right" => SignedLength, Layout, true;
    "margin-top" => SignedLength, Layout, true;
    "margin-bottom" => SignedLength, Layout, true;
    "flex-basis" => Length, Layout, true;
    "flex-grow" => Ratio, Layout, true;
    "flex-shrink" => Ratio, Layout, true;
    "animation-duration" => Durations, Animation, false;
    "background" => Color, Paint, true;
    "background-image" => Image, Paint, false;
    "color" => Color, InheritedPaint, true;
    "opacity" => Opacity, Composite, true;
}

pub const INLINE_ALIASES: &[(&str, &str)] = &[("background-color", "background")];
pub fn inline_slot(key: &str) -> &str {
    INLINE_ALIASES
        .iter()
        .find_map(|&(name, slot)| (name == key).then_some(slot))
        .unwrap_or(key)
}
pub fn inline_property(key: &str) -> Option<&'static InlineProperty> {
    let slot = inline_slot(key);
    INLINE_PROPERTIES.iter().find(|p| p.name == slot)
}

impl InlineProperty {
    pub fn scalar(self, value: &str) -> Option<(f32, bool)> {
        use ValueKind::*;
        let v = value.trim();
        let percent = v.ends_with('%');
        let raw = match self.kind {
            Opacity => v.strip_suffix('%').unwrap_or(v),
            Ratio => v,
            Radius => v.strip_suffix("px").unwrap_or(v),
            Length | SignedLength => v
                .strip_suffix('%')
                .or_else(|| v.strip_suffix("px"))
                .unwrap_or(v),
            _ => return None,
        };
        if raw.split(['e', 'E']).next()?.ends_with('.') {
            return None;
        }
        let mut n = raw.parse::<f64>().ok()?;
        if !n.is_finite() || (n < 0. && self.kind != SignedLength) {
            return None;
        }
        if percent {
            n /= 100.;
        }
        if self.kind == Opacity && n > 1. {
            return None;
        }
        let n = n as f32;
        n.is_finite()
            .then_some((n, percent && self.kind != Opacity))
    }
}

pub fn inline_sides(name: &str) -> &'static [&'static str] {
    match name {
        "padding" => &[
            "padding-left",
            "padding-top",
            "padding-right",
            "padding-bottom",
        ],
        "margin" => &["margin-left", "margin-top", "margin-right", "margin-bottom"],
        "gap" => &["column-gap", "row-gap"],
        _ => &[],
    }
}
