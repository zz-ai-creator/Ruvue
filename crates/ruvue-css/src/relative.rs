//! Axis-aligned gradients with length/percentage stops.
//! Shared by style validation and generated hosts for bound background-image.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub repeat: bool,
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub stops: Vec<([f32; 2], [f32; 4])>,
}
fn color(s: &str, current: [u8; 4]) -> Option<[f32; 4]> {
    let hex = match s {
        "currentcolor" => return Some(current.map(|c| f32::from(c) / 255.)),
        "transparent" => return Some([0.; 4]),
        "white" => "ffffff",
        "black" => "000000",
        "red" => "ff0000",
        "green" => "008000",
        "blue" => "0000ff",
        _ => s.strip_prefix('#')?,
    };
    if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut result = [1.; 4];
    let stride = match hex.len() {
        3 | 4 => 1,
        6 | 8 => 2,
        _ => return None,
    };
    for (i, c) in hex.as_bytes().chunks_exact(stride).enumerate() {
        let v = u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()?;
        result[i] = f32::from(v) / if stride == 1 { 15. } else { 255. };
    }
    Some(result)
}
fn length(s: &str) -> Option<[f32; 2]> {
    let scalar = |x: &str| x.parse::<f32>().ok().filter(|x| x.is_finite());
    if let Some(raw) = s.strip_suffix('%') {
        return Some([0., scalar(raw)? / 100.]);
    }
    if let Some(raw) = s.strip_suffix("px") {
        return Some([scalar(raw)?, 0.]);
    }
    if scalar(s) == Some(0.) {
        return Some([0.; 2]);
    }
    let mut terms = s
        .strip_prefix("calc(")?
        .strip_suffix(')')?
        .split_ascii_whitespace();
    let a = terms.next()?;
    let sign = match terms.next()? {
        "+" => 1.,
        "-" => -1.,
        _ => return None,
    };
    let b = terms.next()?;
    if terms.next().is_some() || [a, b].iter().any(|term| term.contains('(')) {
        return None;
    }
    let [px, p] = length(a)?;
    let [x, y] = length(b)?;
    let v = [px + sign * x, p + sign * y];
    v.iter().all(|f| f.is_finite()).then_some(v)
}
pub fn parse(value: &str) -> Option<Gradient> {
    parse_scheme(value, false)
}
pub fn parse_scheme(value: &str, dark: bool) -> Option<Gradient> {
    parse_with_color(value, dark, [0, 0, 0, 255])
}

/// Resolve currentColor at used-value time, including bound gradient stops.
pub fn parse_with_color(value: &str, dark: bool, current: [u8; 4]) -> Option<Gradient> {
    let mut lower = value.trim().to_ascii_lowercase();
    let repeat = lower.starts_with("repeating-linear-gradient(");
    if !repeat && !lower.starts_with("linear-gradient(") {
        return None;
    }
    let mut from = 0;
    while let Some(pos) = lower[from..].find("light-dark(") {
        let pos = from + pos;
        let rest = &lower[pos + 11..];
        let close = rest.find(')')?;
        let (light, night) = rest[..close].split_once(',')?;
        color(light.trim(), current)?;
        color(night.trim(), current)?;
        let selected = if dark { night } else { light }.trim().to_owned();
        lower.replace_range(pos..pos + 12 + close, &selected);
        from = pos + selected.len();
    }
    let mut parts = lower
        .strip_prefix(if repeat {
            "repeating-linear-gradient("
        } else {
            "linear-gradient("
        })?
        .strip_suffix(')')?
        .split(',')
        .map(str::trim)
        .peekable();
    let (start, end) = match *parts.peek()? {
        "to right" | "90deg" => ([0., 0.], [1., 0.]),
        "to left" | "270deg" => ([1., 0.], [0., 0.]),
        "to top" | "0deg" => ([0., 1.], [0., 0.]),
        "to bottom" | "180deg" => ([0., 0.], [0., 1.]),
        _ if !repeat => ([0., 0.], [0., 1.]),
        _ => return None,
    };
    if repeat
        || matches!(
            *parts.peek()?,
            "to right"
                | "to left"
                | "to top"
                | "to bottom"
                | "0deg"
                | "90deg"
                | "180deg"
                | "270deg"
        )
    {
        parts.next();
    }
    let mut stops = Vec::new();
    for part in parts {
        if stops.len() >= 256 {
            return None;
        }
        let (ink, pos) = match part.split_once(char::is_whitespace) {
            Some((ink, pos)) => (ink, Some(length(pos.trim())?)),
            None if !repeat => (part, None),
            _ => return None,
        };
        stops.push((pos, color(ink, current)?));
    }
    if stops.len() < 2 {
        return None;
    }
    let last = stops.len() - 1;
    stops[0].0.get_or_insert([0., 0.]);
    stops[last].0.get_or_insert([0., 1.]);
    let mut left = 0;
    let mut a = stops[0].0?;
    let mut resolved = vec![(a, stops[0].1)];
    for (right, &(position, ink)) in stops.iter().enumerate().skip(1) {
        let Some(mut b) = position else { continue };
        if !repeat && a[0] == b[0] {
            b[1] = b[1].max(a[1]);
        }
        for (i, (_, color)) in stops[left + 1..right].iter().enumerate() {
            let t = (i + 1) as f32 / (right - left) as f32;
            let point = std::array::from_fn(|k| a[k] * (1. - t) + b[k] * t);
            resolved.push((point, *color));
        }
        resolved.push((b, ink));
        left = right;
        a = b;
    }
    Some(Gradient {
        repeat,
        start,
        end,
        stops: resolved,
    })
}
