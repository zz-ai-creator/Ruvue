//! Cascade individual edges before resolving currentColor and used widths.
use super::{Style, edge_color, logical_pair, px};

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
#[derive(Default)]
pub(super) struct Edges {
    // Preserve the UA style of native controls even when author color
    // declarations disable themed painting later in the cascade.
    initial_border: bool,
    pub solid: [Option<bool>; 4],
    pub current: [bool; 4],
}

pub(super) fn width(v: &str) -> Option<f32> {
    match v {
        "thin" => Some(1.),
        "medium" => Some(3.),
        "thick" => Some(5.),
        _ => px(v),
    }
}

fn kind(v: &str) -> Option<bool> {
    match v {
        "solid" => Some(true),
        "none" | "hidden" => Some(false),
        _ => None,
    }
}

#[derive(Default)]
struct Edge {
    width: Option<f32>,
    solid: Option<bool>,
    color: Option<Option<String>>,
}
fn parse(prop: &str, v: &str, dark: bool) -> Option<Edge> {
    let mut edge = Edge::default();
    let v = match (prop, v) {
        ("width", "initial" | "unset") => "medium",
        ("style" | "", "initial" | "unset") => "none",
        ("color", "initial" | "unset") => "currentcolor",
        _ => v,
    };
    match prop {
        "width" => edge.width = Some(width(v)?),
        "color" => edge.color = Some(edge_color(v, dark)?),
        "style" => edge.solid = Some(kind(v)?),
        "" if !v.trim().is_empty() => {
            let mut parser = cssparser::Parser::new(v);
            while !parser.is_exhausted() {
                parser.skip_whitespace();
                let start = parser.position();
                if matches!(parser.next().ok()?, cssparser::Token::Function(_)) {
                    parser
                        .parse_nested_block(|q| {
                            while q.next().is_ok() {}
                            Ok::<_, cssparser::ParseError<()>>(())
                        })
                        .ok()?;
                }
                let part = parser.slice_from(start);
                if let Some(w) = width(part) {
                    edge.width.replace(w).is_none().then_some(())?;
                } else if let Some(k) = kind(part) {
                    edge.solid.replace(k).is_none().then_some(())?;
                } else {
                    edge.color
                        .replace(edge_color(part, dark)?)
                        .is_none()
                        .then_some(())?;
                }
            }
            edge.width.get_or_insert(3.);
            edge.solid.get_or_insert(false);
            edge.color.get_or_insert(None);
        }
        _ => return None,
    }
    Some(edge)
}
pub(super) fn property(key: &str) -> bool {
    matches!(
        key,
        "border" | "border-color" | "border-style" | "border-width"
    ) || side_property(key, false).is_some()
}

fn side_property(key: &str, rtl: bool) -> Option<(usize, usize, &'static str)> {
    let name = key.strip_prefix("border-")?;
    let (start, end) = if rtl { (1, 3) } else { (3, 1) };
    for (side, i, j) in [
        ("top", 0, 0),
        ("right", 1, 1),
        ("bottom", 2, 2),
        ("left", 3, 3),
        ("block-start", 0, 0),
        ("block-end", 2, 2),
        ("inline-start", start, start),
        ("inline-end", end, end),
        ("block", 0, 2),
        ("inline", start, end),
    ] {
        let Some(rest) = name.strip_prefix(side) else {
            continue;
        };
        let prop = match rest {
            "" => "",
            "-width" => "width",
            "-color" => "color",
            "-style" => "style",
            _ => continue,
        };
        return Some((i, j, prop));
    }
    None
}
const FIELDS: [[&str; 3]; 4] = [
    ["border-top-width", "border-top-style", "border-top-color"],
    [
        "border-right-width",
        "border-right-style",
        "border-right-color",
    ],
    [
        "border-bottom-width",
        "border-bottom-style",
        "border-bottom-color",
    ],
    [
        "border-left-width",
        "border-left-style",
        "border-left-color",
    ],
];

pub(super) fn fields(key: &str, rtl: bool) -> Vec<&'static str> {
    let pair = side_property(key, rtl);
    let part = pair
        .map(|p| p.2)
        .unwrap_or_else(|| key.strip_prefix("border-").unwrap_or(""));
    FIELDS
        .iter()
        .enumerate()
        .filter(|(i, _)| pair.is_none_or(|(a, b, _)| *i == a || *i == b))
        .flat_map(|(_, names)| names.iter().copied())
        .filter(|s| s.ends_with(part))
        .collect()
}

pub(super) enum Saved {
    Width(String, Option<String>, u8),
    Style(usize, Option<bool>),
    Color(usize, Option<String>, bool),
}
impl Edges {
    pub fn from_defaults(style: &Style) -> Self {
        Self {
            initial_border: style.border.is_some(),
            ..Self::default()
        }
    }
    pub fn save(&self, style: &Style, field: &str, base_current: bool) -> Saved {
        let (i, _, part) = side_property(field, false).unwrap();
        match part {
            "style" => Saved::Style(i, self.solid[i]),
            "color" => {
                let current = self.current[i]
                    || (style.sides[i].is_none() && (base_current || style.border.is_none()));
                Saved::Color(
                    i,
                    style.sides[i].clone().or_else(|| style.border.clone()),
                    current,
                )
            }
            _ => {
                let path = format!("border.{}", SIDES[i]);
                let value = style.layout.get(&path).cloned();
                Saved::Width(path, value, style.ua_inset & (1 << i))
            }
        }
    }
    pub fn restore(&mut self, style: &mut Style, old: Saved) {
        match old {
            Saved::Width(path, value, inset) => {
                style.ua_inset |= inset;
                style.layout.remove(&path);
                if let Some(v) = value {
                    style.layout.insert(path, v);
                }
            }
            Saved::Style(i, v) => self.solid[i] = v,
            Saved::Color(i, v, current) => {
                self.current[i] = current;
                style.sides[i] = v;
            }
        }
    }

    pub fn shorthand(&mut self, style: &mut Style, v: &str, dark: bool) -> Option<bool> {
        let edge = parse("", v, dark)?;
        let width = edge.width?;
        style.ua_inset = 0;
        let color = edge.color?;
        self.solid.fill(edge.solid);
        self.current.fill(false);
        style.themed_button = false;
        style.sides = Default::default();
        style.border = color;
        for side in SIDES {
            style
                .layout
                .insert(format!("border.{side}"), format!("length({width:?})"));
        }
        Some(style.border.is_none())
    }

    pub fn styles(&mut self, v: &str) -> Option<()> {
        let values = v.split_whitespace().map(kind).collect::<Option<Vec<_>>>()?;
        self.solid = match values.as_slice() {
            [a] => [*a; 4],
            [a, b] => [*a, *b, *a, *b],
            [a, b, c] => [*a, *b, *c, *b],
            [a, b, c, d] => [*a, *b, *c, *d],
            _ => return None,
        }
        .map(Some);
        Some(())
    }

    pub fn apply(&mut self, style: &mut Style, key: &str, v: &str, dark: bool) -> Option<bool> {
        let rtl = style
            .layout
            .get("direction")
            .is_some_and(|d| d.ends_with("::Rtl"));
        if let Some((i, j, prop)) = side_property(key, rtl) {
            let (a, b) = if i != j && !prop.is_empty() {
                logical_pair(v)?
            } else {
                (v, v)
            };
            let first = parse(prop, a, dark)?;
            let second = if i != j {
                Some(parse(prop, b, dark)?)
            } else {
                None
            };
            style.themed_button = false;
            for (k, e) in std::iter::once((i, first)).chain(second.map(|e| (j, e))) {
                if let Some(w) = e.width {
                    style.ua_inset &= !(1 << k);
                    style
                        .layout
                        .insert(format!("border.{}", SIDES[k]), format!("length({w:?})"));
                }
                if let Some(s) = e.solid {
                    self.solid[k] = Some(s);
                }
                if let Some(c) = e.color {
                    self.current[k] = c.is_none();
                    style.sides[k] = c;
                }
            }
            return Some(true);
        }
        Some(false)
    }
    pub fn finish(&self, style: &mut Style, base_current: bool) {
        if self.solid == [Some(false); 4] {
            style.border = None;
            style.sides = Default::default();
        } else if base_current || (self.solid.contains(&Some(true)) && style.border.is_none()) {
            style.border = Some(style.text_ink());
        }
        for (i, side) in SIDES.iter().enumerate() {
            match self.solid[i] {
                Some(false) => {
                    style
                        .layout
                        .insert(format!("border.{side}"), "length(0.0)".into());
                    style.sides[i] = None;
                }
                Some(true) => {
                    style
                        .layout
                        .entry(format!("border.{side}"))
                        .or_insert_with(|| "length(3.0)".into());
                }
                // Initial border-style is none. Keep the computed width until
                // all styles have cascaded, then suppress its layout contribution.
                None if !self.initial_border => {
                    style.layout.remove(&format!("border.{side}"));
                }
                None => {}
            }
            if self.current[i] && self.solid[i] != Some(false) {
                style.sides[i] = Some(style.text_ink());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_width_requires_a_border_style() {
        for (ua, solid, expected) in [
            (false, None, None),
            (false, Some(true), Some("length(3.0)")),
            (true, None, Some("length(3.0)")),
            (true, Some(false), Some("length(0.0)")),
        ] {
            let mut s = Style::default();
            if ua {
                s.border = crate::style::ink("black");
            }
            let mut edges = Edges::from_defaults(&s);
            s.layout.insert("border.left".into(), "length(3.0)".into());
            edges.solid[3] = solid;
            edges.finish(&mut s, false);
            assert_eq!(s.layout.get("border.left").map(String::as_str), expected);
        }
    }
}
