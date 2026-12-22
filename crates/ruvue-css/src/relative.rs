//! Axis-aligned repeating gradients with explicit linear length/percentage stops.
//! Shared by style validation and generated hosts for bound background-image.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub stops: Vec<([f32; 2], [f32; 4])>,
}
fn color(s: &str) -> Option<[f32; 4]> {
    let hex = match s {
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
    let mut lower = value.trim().to_ascii_lowercase();
    if !lower.starts_with("repeating-linear-gradient(") {
        return None;
    }
    let mut from = 0;
    while let Some(pos) = lower[from..].find("light-dark(") {
        let pos = from + pos;
        let rest = &lower[pos + 11..];
        let close = rest.find(')')?;
        let (light, night) = rest[..close].split_once(',')?;
        color(light.trim())?;
        color(night.trim())?;
        let selected = if dark { night } else { light }.trim().to_owned();
        lower.replace_range(pos..pos + 12 + close, &selected);
        from = pos + selected.len();
    }
    let mut parts = lower
        .strip_prefix("repeating-linear-gradient(")?
        .strip_suffix(')')?
        .split(',')
        .map(str::trim)
        .peekable();
    let (start, end) = match *parts.peek()? {
        "to right" | "90deg" => ([0., 0.], [1., 0.]),
        "to left" | "270deg" => ([1., 0.], [0., 0.]),
        "to top" | "0deg" => ([0., 1.], [0., 0.]),
        "to bottom" | "180deg" => ([0., 0.], [0., 1.]),
        _ => return None,
    };
    parts.next();
    let mut stops = Vec::new();
    for part in parts {
        if stops.len() >= 256 {
            return None;
        }
        let (ink, pos) = part.split_once(char::is_whitespace)?;
        stops.push((length(pos.trim())?, color(ink)?));
    }
    (stops.len() >= 2).then_some(Gradient { start, end, stops })
}
