//! Emit native constructors. Static apps do not parse CSS or a JSON plan at startup.
use super::data::*;

fn path(p: &CssPath) -> String {
    format!(
        "CssPath{{start:{:?},cubics:vec!{:?},closed:{}}}",
        p.start, p.cubics, p.closed
    )
}
fn timing(t: &CssTiming) -> String {
    format!(
        "CssTiming{{name:{:?}.into(),duration:{},delay:{},easing:{:?},iterations:{:?},direction:{:?}.into(),fill:{:?}.into(),paused:{}}}",
        t.name, t.duration, t.delay, t.easing, t.iterations, t.direction, t.fill, t.paused
    )
}
fn value(v: &CssValue) -> String {
    match v {
        CssValue::Transform(list) => format!(
            "CssValue::Transform(vec![{}])",
            list.iter()
                .map(|op| format!("CssOp::{op:?}"))
                .collect::<Vec<_>>()
                .join(",")
        ),
        CssValue::Shadows(list) => format!("CssValue::Shadows(vec!{list:?})"),
        CssValue::Path(list, ink) => format!(
            "CssValue::Path(vec![{}],{ink})",
            list.iter().map(path).collect::<Vec<_>>().join(",")
        ),
        CssValue::Travel(p, d, r) => format!("CssValue::Travel({},{d:?},{r})", path(p)),
        _ => format!("CssValue::{v:?}"),
    }
}
fn key(k: &CssKey) -> String {
    let v = k
        .value
        .as_ref()
        .map(|v| format!("Some({})", value(v)))
        .unwrap_or_else(|| "None".into());
    format!(
        "CssKey{{offset:{:?},value:{v},easing:{:?}}}",
        k.offset, k.easing
    )
}
pub(crate) trait EmitMotion {
    fn emit(&self) -> String;
}
impl EmitMotion for CssPlan {
    fn emit(&self) -> String {
        let players = self
            .animations
            .iter()
            .map(|p| {
                let tracks = p
                    .tracks
                    .iter()
                    .map(|(prop, frames)| {
                        format!(
                            "({prop:?}.into(),vec![{}])",
                            frames.iter().map(key).collect::<Vec<_>>().join(",")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "CssPlayer{{timing:{},tracks:vec![{tracks}]}}",
                    timing(&p.timing)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let transitions = self
            .transitions
            .iter()
            .map(timing)
            .collect::<Vec<_>>()
            .join(",");
        let starting = self
            .starting
            .iter()
            .map(|(k, v)| format!("({k:?}.into(),{})", value(v)))
            .collect::<Vec<_>>()
            .join(",");
        let base = self
            .base
            .iter()
            .map(|(k, v)| format!("({k:?}.into(),{})", value(v)))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "Some(std::sync::Arc::new(CssPlan{{starting:vec![{starting}],animations:vec![{players}], transitions:vec![{transitions}],base:vec![{base}]}}))"
        )
    }
}
