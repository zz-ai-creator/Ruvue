use crate::{Error, Result};
use std::collections::BTreeMap;

pub(crate) type Props = BTreeMap<String, String>;
pub(crate) struct Rule {
    class: String,
    values: Vec<(String, String, usize)>,
}

pub(crate) fn number(s: &str) -> bool {
    if crate::expression::number(s, "float", 0).is_err() {
        return false;
    }
    let mut parts = s.split('.');
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    digits(parts.next().unwrap()) && parts.next().is_none_or(digits) && parts.next().is_none()
}

pub(crate) fn property(k: &str, v: &str) -> Option<(String, String)> {
    let pair = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
    let token = v.strip_prefix("var(--").and_then(|t| t.strip_suffix(')'));
    match k {
        "visible" | "clip" if matches!(v, "true" | "false") => pair(k, v),
        "opacity" if number(v) && v.parse::<f64>().is_ok_and(|x| (0.0..=1.0).contains(&x)) => {
            pair(k, v)
        }
        "color-scheme" if matches!(v, "system" | "dark" | "light") => pair(k, v),
        "flex-wrap" => pair(
            k,
            match v {
                "nowrap" => "no-wrap",
                "wrap" | "wrap-reverse" => v,
                _ => return None,
            },
        ),
        "order" => pair("layout-order", &v.parse::<i32>().ok()?.to_string()),
        "align-items" | "align-self" | "align-content" | "justify-content" => {
            let name = match k {
                "align-items" => "cross-axis-alignment",
                "align-self" => "cross-axis-self-alignment",
                "align-content" => "cross-axis-line-alignment",
                _ => "alignment",
            };
            let val = match v {
                "flex-start" => "start",
                "flex-end" => "end",
                "start" | "end" | "stretch" | "center" => v,
                "auto" if k == "align-self" => v,
                "space-between" | "space-around" | "space-evenly" if k.ends_with("content") => v,
                _ => return None,
            };
            pair(name, val)
        }
        "display" if matches!(v, "flex" | "grid") => pair(k, v),
        "flex-direction" if matches!(v, "row" | "column" | "row-reverse" | "column-reverse") => {
            pair(k, v)
        }
        "font-weight" => pair(
            "weight",
            match v {
                "400" => "regular",
                "500" => "medium",
                "600" => "semibold",
                "700" => "bold",
                _ => return None,
            },
        ),
        "text-align" if matches!(v, "start" | "center" | "end") => pair("align", v),
        "background" | "color" | "border-color" => {
            if let Some(t) = token.and_then(|s| s.strip_prefix("palette-"))
                && PALETTE.contains(&t)
            {
                return pair(k, &format!("Palette.{t}"));
            }
            if v.strip_prefix('#').is_some_and(|s| {
                matches!(s.len(), 3 | 4 | 6 | 8) && s.bytes().all(|b| b.is_ascii_hexdigit())
            }) {
                pair(k, v)
            } else {
                None
            }
        }
        "horizontal-stretch" | "vertical-stretch" if number(v) => pair(k, v),
        "width" | "height" if v == "100%" => pair(k, &format!("parent.{k}")),
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height"
        | "padding" | "padding-top" | "padding-bottom" | "padding-left" | "padding-right"
        | "preferred-width" | "preferred-height" | "row-gap" | "column-gap" | "gap"
        | "border-radius" | "border-width" | "font-size" => {
            let name = match k {
                "gap" => "spacing",
                "row-gap" => "spacing-vertical",
                "column-gap" => "spacing-horizontal",
                _ => k,
            };
            if v == "0" {
                pair(name, "0px")
            } else if v.strip_suffix("px").is_some_and(number) {
                pair(name, v)
            } else {
                None
            }
        }
        _ => None,
    }
}

// Keep byte offsets stable while removing CSS comments. No string-valued CSS in M1.
pub(crate) fn adapt(styles: &[ruvue_compiler::StyleRule]) -> Result<Vec<Rule>> {
    let mut rules = vec![];
    for rule in styles {
        if rule.class.contains(':') {
            return Err(Error::new(
                rule.byte,
                "Slint accepts only single .class selectors",
            ));
        }
        let mut values = vec![];
        for decl in &rule.values {
            let (key, val, at) = (decl.name.as_str(), decl.source.as_str(), decl.byte);
            if crate::effects::expand(key, val, at, &mut values)? {
                continue;
            }
            if let ruvue_compiler::Measure::GridPlacement { start, span } = decl.value {
                let axis = if key == "grid-row" { "row" } else { "col" };
                values.push((axis.into(), (start - 1).to_string(), at));
                values.push((format!("{axis}span"), span.to_string(), at));
                continue;
            }
            let item = property(key, val).ok_or_else(|| {
                Error::new(at, format!("Unsupported CSS declaration {key}: {val}"))
            })?;
            values.push((item.0, item.1, at));
        }
        rules.push(Rule {
            class: rule.class.clone(),
            values,
        });
    }
    Ok(rules)
}

pub(crate) fn apply(
    origins: &mut crate::Offsets,
    rules: &[Rule],
    classes: &str,
    tag: &str,
    component: Option<&crate::registry::Entry>,
    at: usize,
) -> Result<Props> {
    let names: Vec<_> = classes.split_whitespace().collect();
    for name in &names {
        if !rules.iter().any(|r| r.class == *name) {
            return Err(Error::new(at, format!("Undefined class .{name}")));
        }
    }
    let mut result = Props::new();
    for r in rules.iter().filter(|r| names.contains(&r.class.as_str())) {
        for (k, v, pos) in &r.values {
            if let Some((key, value)) = component.and_then(|c| c.adapt_style(k, v)) {
                if key == "padding" || key == "spacing" {
                    result.retain(|name, _| !name.starts_with(&format!("{key}-")));
                }
                origins.insert(key.clone(), *pos);
                result.insert(key, value);
                continue;
            }
            let valid = match k.as_str() {
                k if k.starts_with("animate ") || k.starts_with("transform-") => true,
                k if k.starts_with("drop-shadow-") => matches!(tag, "div" | "Rectangle"),
                "color-scheme" => tag == "Window",
                "row"
                | "col"
                | "rowspan"
                | "colspan"
                | "layout-order"
                | "cross-axis-self-alignment" => true,
                "flex-wrap"
                | "flex-direction"
                | "alignment"
                | "cross-axis-alignment"
                | "cross-axis-line-alignment"
                | "spacing-horizontal"
                | "spacing-vertical" => tag == "div" || layout_tag(tag),
                "preferred-width" | "preferred-height" => true,
                "weight" | "align" | "font-size" | "color" => false,
                "background" => tag == "div",
                "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height" => {
                    tag != "Window" || !v.starts_with("parent.")
                }
                "horizontal-stretch" | "vertical-stretch" => tag != "Window",
                _ => tag == "div",
            };
            if !valid {
                return Err(Error::new(
                    *pos,
                    format!("{tag} does not support style {k}"),
                ));
            }
            if k == "padding" || k == "spacing" {
                result.retain(|name, _| !name.starts_with(&format!("{k}-")));
            }
            origins.insert(k.clone(), *pos);
            result.insert(k.clone(), v.clone());
        }
    }
    Ok(result)
}

fn layout_tag(t: &str) -> bool {
    matches!(
        t,
        "HorizontalLayout" | "VerticalLayout" | "FlexboxLayout" | "GridLayout"
    )
}
pub fn internal(k: &str) -> bool {
    k.starts_with("padding")
        || matches!(
            k,
            "spacing"
                | "spacing-horizontal"
                | "spacing-vertical"
                | "flex-direction"
                | "flex-wrap"
                | "alignment"
                | "cross-axis-alignment"
                | "cross-axis-line-alignment"
        )
}
pub fn layout<'a>(
    tag: &'a str,
    parent: &str,
    p: &mut Props,
    origins: &crate::Offsets,
    at: usize,
) -> Result<&'a str> {
    let kind = if tag == "div" {
        match p.remove("display").as_deref() {
            Some("grid") => "GridLayout",
            Some("flex") => {
                if [
                    "flex-wrap",
                    "cross-axis-line-alignment",
                    "cross-axis-alignment",
                    "spacing-horizontal",
                    "spacing-vertical",
                ]
                .iter()
                .any(|k| p.contains_key(*k))
                    || p.get("flex-direction")
                        .is_some_and(|d| d.ends_with("-reverse"))
                {
                    p.entry("flex-wrap".into())
                        .or_insert_with(|| "no-wrap".into());
                    "FlexboxLayout"
                } else if p.remove("flex-direction").as_deref() == Some("column") {
                    "VerticalLayout"
                } else {
                    "HorizontalLayout"
                }
            }
            _ => "",
        }
    } else {
        tag
    };
    for k in p.keys() {
        let valid = match k.as_str() {
            "row" | "col" | "rowspan" | "colspan" => matches!(parent, "GridLayout" | "Row"),
            "layout-order" | "cross-axis-self-alignment" => {
                layout_tag(parent) && parent != "GridLayout"
            }
            "flex-wrap" | "flex-direction" | "cross-axis-line-alignment" => kind == "FlexboxLayout",
            "alignment" | "cross-axis-alignment" => layout_tag(kind) && kind != "GridLayout",
            "spacing-horizontal" | "spacing-vertical" => {
                matches!(kind, "GridLayout" | "FlexboxLayout")
            }
            _ => !kind.is_empty() || !internal(k),
        };
        if !valid {
            return Err(Error::new(
                origins.get(k).copied().unwrap_or(at),
                format!("{tag} does not support {k} in this layout"),
            ));
        }
    }
    Ok(kind)
}

pub fn constraints(p: &Props, origins: &crate::Offsets, at: usize) -> Result<()> {
    for axis in ["width", "height"] {
        let fail = |msg: &str| {
            let pos = ["min", "max", "preferred"]
                .iter()
                .map(|prefix| format!("{prefix}-{axis}"))
                .chain(std::iter::once(axis.into()))
                .filter(|k| p.contains_key(k))
                .filter_map(|k| origins.get(&k))
                .max()
                .copied()
                .unwrap_or(at);
            Error::new(pos, msg)
        };
        if p.contains_key(axis)
            && ["min", "preferred", "max"]
                .iter()
                .any(|name| p.contains_key(&format!("{name}-{axis}")))
        {
            return Err(fail(&format!(
                "Fixed {axis} conflicts with constraints on the same axis"
            )));
        }
        let length = |prefix: &str| {
            p.get(&format!("{prefix}-{axis}"))?
                .strip_suffix("px")?
                .parse::<f64>()
                .ok()
        };
        if let (Some(min), Some(max)) = (length("min"), length("max"))
            && min > max
        {
            return Err(fail(&format!("min-{axis} exceeds max-{axis}")));
        }
    }
    Ok(())
}

pub(crate) const PALETTE: &[&str] = &[
    "background",
    "foreground",
    "alternate-background",
    "alternate-foreground",
    "control-background",
    "control-foreground",
    "accent-background",
    "accent-foreground",
    "selection-background",
    "selection-foreground",
    "border",
];
