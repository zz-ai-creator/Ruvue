//! Checked CSS Lite values for Slint brushes, shadows, transforms and animation.
use crate::{Error, Result, style};
fn decimal(s: &str) -> bool {
    style::number(s.strip_prefix('-').unwrap_or(s))
}
fn unit(s: &str, u: &str) -> bool {
    s.strip_suffix(u).is_some_and(decimal)
}
fn color(s: &str) -> Option<String> {
    style::property("color", s).map(|p| p.1)
}
fn gradient(s: &str) -> Option<String> {
    let (kind, body) = s.strip_suffix(')')?.split_once('(')?;
    let mut args = crate::rows::parts(body, ',').map(str::trim);
    let first = args.next()?;
    match kind {
        "linear-gradient" if unit(first, "deg") => {}
        "radial-gradient" if first == "circle" => {}
        _ => return None,
    }
    let mut stops = vec![];
    let mut last = 0.;
    for item in args {
        let mut words = item.split_whitespace();
        let mut stop = color(words.next()?)?;
        if let Some(v) = words.next() {
            let n = v.strip_suffix('%')?.parse::<f64>().ok()?;
            if !unit(v, "%") || !(last..=100.).contains(&n) || words.next().is_some() {
                return None;
            }
            last = n;
            stop.push(' ');
            stop.push_str(v);
        }
        stops.push(stop);
    }
    (stops.len() >= 2).then(|| format!("@{kind}({first}, {})", stops.join(", ")))
}
pub fn expand(
    key: &str,
    val: &str,
    at: usize,
    out: &mut Vec<(String, String, usize)>,
) -> Result<bool> {
    let bad = || Error::new(at, format!("Invalid CSS Lite {key} value: {val}"));
    let mut add = |k: &str, v: &str| out.push((k.into(), v.into(), at));
    let words = val.split_whitespace().collect::<Vec<_>>();
    match key {
        "background" if val.contains("gradient(") => add(key, &gradient(val).ok_or_else(bad)?),
        "box-shadow" => {
            let [x, y, blur, c] = words.as_slice() else {
                return Err(bad());
            };
            if !unit(x, "px") || !unit(y, "px") || !unit(blur, "px") || blur.starts_with('-') {
                return Err(bad());
            }
            add("drop-shadow-offset-x", x);
            add("drop-shadow-offset-y", y);
            add("drop-shadow-blur", blur);
            add("drop-shadow-color", &color(c).ok_or_else(bad)?);
        }
        "transform-origin" => {
            let [x, y] = words.as_slice() else {
                return Err(bad());
            };
            if !unit(x, "px") || !unit(y, "px") {
                return Err(bad());
            }
            add(key, &format!("{{ x: {x}, y: {y} }}"));
        }
        "transform" => {
            let mut seen = std::collections::BTreeSet::new();
            if words.is_empty() {
                return Err(bad());
            }
            for op in words {
                let (name, v) = op
                    .strip_suffix(')')
                    .and_then(|v| v.split_once('('))
                    .ok_or_else(bad)?;
                if !seen.insert(name) {
                    return Err(bad());
                }
                match name {
                    "rotate" if unit(v, "deg") => add("transform-rotation", v),
                    "scale" if decimal(v) => add("transform-scale", v),
                    _ => return Err(bad()),
                }
            }
        }
        "transition" => {
            for transition in val.split(',') {
                let tokens = transition.split_whitespace().collect::<Vec<_>>();
                let (target, duration, ease) = match tokens.as_slice() {
                    [k, d] => (*k, *d, "linear"),
                    [k, d, e] => (*k, *d, *e),
                    _ => return Err(bad()),
                };
                if !matches!(
                    target,
                    "opacity"
                        | "width"
                        | "height"
                        | "x"
                        | "y"
                        | "background"
                        | "color"
                        | "border-radius"
                        | "transform-rotation"
                        | "transform-scale"
                ) || !matches!(
                    ease,
                    "linear" | "ease" | "ease-in" | "ease-out" | "ease-in-out"
                ) || duration.starts_with('-')
                    || !(unit(duration, "ms") || unit(duration, "s"))
                {
                    return Err(bad());
                }
                add(
                    &format!("animate {target}"),
                    &format!("duration: {duration}; easing: {ease};"),
                );
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}
