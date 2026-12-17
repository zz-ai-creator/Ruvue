use super::{ink, number};
use cssparser::{ParseError, Parser, Token};
use serde::Serialize;

#[derive(Debug, Default, Serialize, Clone, PartialEq)]
pub(super) struct Effects {
    pub opacity: Option<f32>,
    pub z: i32,
    pub gradient: Option<String>,
    pub transform: Option<String>,
    pub opacity_ms: u32,
    pub transform_ms: u32,
}
impl Effects {
    pub fn emit(&self) -> String {
        let gradient = self
            .gradient
            .as_ref()
            .map_or("None".into(), |g| format!("Some({g})"));
        let transform = self.transform.as_deref().unwrap_or("ui::Affine::default()");
        format!(
            "Effects{{opacity:{:?},z:{},gradient:{gradient},transform:{transform},opacity_ms:{},transform_ms:{}}}",
            self.opacity.unwrap_or(1.),
            self.z,
            self.opacity_ms,
            self.transform_ms
        )
    }
    pub fn transition(&mut self, v: &str, panel: bool) -> Option<u32> {
        self.opacity_ms = 0;
        self.transform_ms = 0;
        let mut color = 0;
        if v != "none" {
            for item in v.split(',') {
                let mut parts = item.split_whitespace();
                let key = parts.next()?;
                let t = parts.next()?;
                let ms = if let Some(t) = t.strip_suffix("ms") {
                    number(t)?
                } else {
                    number(t.strip_suffix('s')?)? * 1000.
                };
                if parts.next().is_some() || ms > u32::MAX as f32 {
                    return None;
                }
                let dest = match key {
                    "opacity" => &mut self.opacity_ms,
                    "transform" => &mut self.transform_ms,
                    "background-color" if panel => &mut color,
                    "color" if !panel => &mut color,
                    _ => return None,
                };
                *dest = ms.round() as u32;
            }
        }
        Some(color)
    }
}
pub fn gradient(v: &str) -> Option<String> {
    let mut parts = v
        .strip_prefix("linear-gradient(")?
        .strip_suffix(')')?
        .split(',')
        .map(str::trim);
    let first = parts.next()?;
    let (start, end, a) = match first {
        "to right" | "90deg" => ([0., 0.], [1., 0.], parts.next()?),
        "to left" | "270deg" => ([1., 0.], [0., 0.], parts.next()?),
        "to top" | "0deg" => ([0., 1.], [0., 0.], parts.next()?),
        "to bottom" | "180deg" => ([0., 0.], [0., 1.], parts.next()?),
        _ => ([0., 0.], [0., 1.], first),
    };
    let from = ink(a)?;
    let to = ink(parts.next()?)?;
    parts
        .next()
        .is_none()
        .then(|| format!("ui::LinearGradient{{start:{start:?},end:{end:?},from:{from},to:{to}}}"))
}
fn scalar(p: &mut Parser<'_>, unit: &str) -> Result<f32, ParseError<()>> {
    match p.next()? {
        Token::Number { value, .. } if (unit.is_empty() || *value == 0.) && value.is_finite() => {
            Ok(*value)
        }
        Token::Dimension { value, unit: u, .. }
            if u.eq_ignore_ascii_case(unit) && value.is_finite() =>
        {
            Ok(*value)
        }
        _ => Err(ParseError::unexpected_token()),
    }
}
pub fn transform(v: &str) -> Option<String> {
    let mut p = Parser::new(v);
    let mut order = 0;
    let mut translate = [0., 0.];
    let mut degrees = 0.;
    let mut scale = [1., 1.];
    while !p.is_exhausted() {
        let Token::Function(name) = p.next().ok()?.clone() else {
            return None;
        };
        let (rank, unit) = match name.as_ref() {
            "translate" | "translateX" | "translateY" => (1, "px"),
            "rotate" => (2, "deg"),
            "scale" => (3, ""),
            _ => return None,
        };
        if rank <= order {
            return None;
        }
        order = rank;
        p.parse_nested_block(|q| {
            let x = scalar(q, unit)?;
            let mut second = |default| {
                if q.is_exhausted() {
                    Ok(default)
                } else {
                    q.expect_comma()?;
                    scalar(q, unit)
                }
            };
            match name.as_ref() {
                "translate" => translate = [x, second(0.)?],
                "translateX" => translate[0] = x,
                "translateY" => translate[1] = x,
                "rotate" => degrees = x,
                _ => scale = [x, second(x)?],
            }
            Ok::<_, ParseError<()>>(())
        })
        .ok()?;
    }
    (order > 0).then(|| {
        format!("ui::Affine{{translate:{translate:?},degrees:{degrees:?},scale:{scale:?}}}")
    })
}
