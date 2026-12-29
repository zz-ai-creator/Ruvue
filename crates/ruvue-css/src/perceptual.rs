//! CSS Color 4 conversions and two-stop color-mix(). Keep extended gamut
//! components through nested interpolation. Clip only at the Ruvis paint boundary.
use cssparser::{ParseError, Parser};
use cssparser_color::Color;

type Parsed<T> = Result<T, ParseError<()>>;
type Triple = [f64; 3];

#[derive(Clone, Copy, PartialEq)]
enum Space {
    Srgb,
    Linear,
    Lab,
    Lch,
}

#[derive(Clone, Copy)]
struct Sample {
    space: Space,
    coords: Triple,
    alpha: f64,
}

fn decode(v: f64) -> f64 {
    if v.abs() <= 0.04045 {
        v / 12.92
    } else {
        v.signum() * ((v.abs() + 0.055) / 1.055).powf(2.4)
    }
}
fn encode(v: f64) -> f64 {
    if v.abs() <= 0.0031308 {
        v * 12.92
    } else {
        v.signum() * (1.055 * v.abs().powf(1. / 2.4) - 0.055)
    }
}
fn to_lab([r, g, b]: Triple) -> Triple {
    let x = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let y = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let z = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * x + 0.793617785 * y - 0.0040720468 * z,
        1.9779984951 * x - 2.428592205 * y + 0.4505937099 * z,
        0.0259040371 * x + 0.7827717662 * y - 0.808675766 * z,
    ]
}
fn from_lab([l, a, b]: Triple) -> Triple {
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z,
    ]
}

impl Sample {
    fn literal(color: Color) -> Option<Self> {
        use Space::*;
        let (space, coords, alpha) = match color {
            Color::Rgba(c) => (
                Srgb,
                [c.red, c.green, c.blue].map(|v| f64::from(v) / 255.),
                c.alpha,
            ),
            Color::Hsl(c) => {
                let (r, g, b) =
                    cssparser_color::hsl_to_rgb(c.hue? / 360., c.saturation?, c.lightness?);
                (Srgb, [r, g, b].map(f64::from), c.alpha?)
            }
            Color::Hwb(c) => {
                let (r, g, b) =
                    cssparser_color::hwb_to_rgb(c.hue? / 360., c.whiteness?, c.blackness?);
                (Srgb, [r, g, b].map(f64::from), c.alpha?)
            }
            Color::Oklab(c) => (
                Lab,
                [c.lightness?.clamp(0., 1.), c.a?, c.b?].map(f64::from),
                c.alpha?,
            ),
            Color::Oklch(c) => (
                Lch,
                [c.lightness?.clamp(0., 1.), c.chroma?.max(0.), c.hue?].map(f64::from),
                c.alpha?,
            ),
            _ => return None,
        };
        Some(Self {
            space,
            coords,
            alpha: f64::from(alpha),
        })
    }

    fn in_space(self, target: Space) -> Triple {
        use Space::*;
        if target == self.space {
            return self.coords;
        }
        let lab = match self.space {
            Lab => self.coords,
            Lch => {
                let [l, c, h] = self.coords;
                let (s, k) = h.to_radians().sin_cos();
                [l, c * k, c * s]
            }
            Linear | Srgb => {
                let rgb = if self.space == Linear {
                    self.coords
                } else {
                    self.coords.map(decode)
                };
                if target == Linear {
                    return rgb;
                }
                if target == Srgb {
                    return rgb.map(encode);
                }
                to_lab(rgb)
            }
        };
        match target {
            Lab => lab,
            Lch => [
                lab[0],
                lab[1].hypot(lab[2]),
                lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.),
            ],
            Linear => from_lab(lab),
            Srgb => from_lab(lab).map(encode),
        }
    }

    fn paint(self) -> (u32, u8) {
        let byte = |v: f64| (v.clamp(0., 1.) * 255.).round() as u8;
        let [r, g, b] = self.in_space(Space::Srgb).map(byte);
        (u32::from_be_bytes([0, r, g, b]), byte(self.alpha))
    }
}

fn stop(
    p: &mut Parser<'_>,
    depth: usize,
    current: Option<Sample>,
) -> Parsed<(Sample, Option<f64>)> {
    let before = p.try_parse(|q| q.expect_percentage()).ok();
    let sample = component(p, depth, current)?;
    let pct = before.or_else(|| p.try_parse(|q| q.expect_percentage()).ok());
    if pct.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
        return Err(ParseError::unexpected_token());
    }
    Ok((sample, pct.map(f64::from)))
}

fn mix(p: &mut Parser<'_>, depth: usize, current: Option<Sample>) -> Parsed<Sample> {
    p.expect_ident_matching("in")?;
    let space = match p.expect_ident()?.to_ascii_lowercase().as_str() {
        "oklab" => Space::Lab,
        "oklch" => Space::Lch,
        "srgb" => Space::Srgb,
        "srgb-linear" => Space::Linear,
        _ => return Err(ParseError::unexpected_token()),
    };
    p.expect_comma()?;
    let (a, wa) = stop(p, depth, current)?;
    p.expect_comma()?;
    let (b, wb) = stop(p, depth, current)?;
    let wa = wa.unwrap_or_else(|| 1. - wb.unwrap_or(0.5));
    let wb = wb.unwrap_or(1. - wa);
    let sum = wa + wb;
    if sum == 0. {
        return Err(ParseError::unexpected_token());
    }
    let t = wb / sum;
    let aa = a.alpha * (1. - t);
    let ab = b.alpha * t;
    let alpha = aa + ab;
    let x = a.in_space(space);
    let y = b.in_space(space);
    let mut coords = [0.; 3];
    if alpha > 0. {
        for i in 0..3 {
            coords[i] = (aa * x[i] + ab * y[i]) / alpha;
        }
    }
    if space == Space::Lch {
        // Hue is not premultiplied. A powerless hue takes the other stop's hue.
        let mut h1 = x[2];
        let mut h2 = y[2];
        if x[1] <= 0.000004 {
            h1 = h2;
        }
        if y[1] <= 0.000004 {
            h2 = h1;
        }
        if h2 - h1 > 180. {
            h1 += 360.;
        }
        if h2 - h1 < -180. {
            h2 += 360.;
        }
        coords[2] = (h1 * (1. - t) + h2 * t).rem_euclid(360.);
    }
    Ok(Sample {
        space,
        coords,
        alpha: alpha * sum.min(1.),
    })
}

fn component(p: &mut Parser<'_>, depth: usize, current: Option<Sample>) -> Parsed<Sample> {
    if depth > 32 {
        return Err(ParseError::unexpected_token());
    }
    if p.try_parse(|q| q.expect_function_matching("color-mix"))
        .is_ok()
    {
        return p.parse_nested_block(|q| mix(q, depth + 1, current));
    }
    if let Some(color) = current
        && p.try_parse(|q| q.expect_ident_matching("currentcolor"))
            .is_ok()
    {
        return Ok(color);
    }
    literal(p)
}

fn literal(p: &mut Parser<'_>) -> Parsed<Sample> {
    Sample::literal(Color::parse(p).map_err(|_| ParseError::unexpected_token())?)
        .ok_or_else(ParseError::unexpected_token)
}

/// Consume one literal in a grammar that excludes currentColor and color-mix().
pub fn parse_literal(p: &mut Parser<'_>) -> Parsed<(u32, u8)> {
    Ok(literal(p)?.paint())
}

/// Consume one legacy RGBA stop, preserving the original floating-point alpha.
/// With a theme, both light-dark() arguments must parse, but only the selected
/// one has to be RGBA. Without a theme only a plain stop is accepted.
pub fn parse_rgba_stop(p: &mut Parser<'_>, dark: Option<bool>) -> Parsed<([u8; 3], f32)> {
    let color = if let Some(dark) = dark
        && p.try_parse(|q| q.expect_function_matching("light-dark"))
            .is_ok()
    {
        p.parse_nested_block(|q| {
            let a = Color::parse(q)?;
            q.expect_comma()?;
            let b = Color::parse(q)?;
            Ok(if dark { b } else { a })
        })?
    } else {
        Color::parse(p)?
    };
    let Color::Rgba(c) = color else {
        return Err(ParseError::unexpected_token());
    };
    Ok(([c.red, c.green, c.blue], c.alpha))
}

pub fn parse_component(p: &mut Parser<'_>) -> Parsed<(u32, u8)> {
    Ok(component(p, 0, None)?.paint())
}
pub fn parse(s: &str) -> Option<(u32, u8)> {
    Parser::new(s).parse_entirely(parse_component).ok()
}

/// Resolve currentColor at any depth in a two-stop color expression.
pub fn parse_with_current(s: &str, (rgb, alpha): (u32, u8)) -> Option<(u32, u8)> {
    let current = Sample {
        space: Space::Srgb,
        coords: [rgb >> 16, rgb >> 8, rgb].map(|v| f64::from(v as u8) / 255.),
        alpha: f64::from(alpha) / 255.,
    };
    Parser::new(s)
        .parse_entirely(|p| component(p, 0, Some(current)))
        .ok()
        .map(Sample::paint)
}

#[cfg(test)]
mod tests {
    use super::parse as color;
    #[test]
    fn literals_and_rgba_stops_have_distinct_grammars() {
        use super::{Parser, parse_literal, parse_rgba_stop};
        let stop = |s: &str, theme| {
            Parser::new(s)
                .parse_entirely(|p| parse_rgba_stop(p, theme))
                .ok()
        };
        let pair = "light-dark(hsl(0, 100%, 50%), rgba(1,2,3,.125))";
        assert_eq!(stop(pair, Some(true)), Some(([1, 2, 3], 0.125)));
        assert_eq!(stop(pair, Some(false)), None);
        assert_eq!(stop(pair, None), None);
        assert_eq!(stop("light-dark(red, nonsense)", Some(false)), None);
        assert_eq!(stop("light-dark(red, blue, green)", Some(true)), None);
        assert_eq!(stop("currentColor", None), None);
        let literal = |s: &str| Parser::new(s).parse_entirely(parse_literal).ok();
        assert_eq!(literal("hsl(0, 100%, 50%)"), Some((0xff0000, 255)));
        assert_eq!(literal("color-mix(in srgb, red, blue)"), None);
        assert_eq!(literal("currentColor"), None);
    }

    #[test]
    fn arbitrary_color_pairs_and_weights() {
        assert_eq!(color("oklch(54.6% 0.245 262.881)"), Some((0x155dfc, 255)));
        assert_eq!(color("oklch(100% 0 0 / 50%)"), Some((0xffffff, 128)));
        assert_eq!(
            color("color-mix(in oklab, oklch(45% .24 277.023), #000 7%)"),
            Some((0x3b25c1, 255))
        );
        assert_eq!(
            color("color-mix(in oklch, oklch(100% 0 0) 20%, transparent)"),
            Some((0xffffff, 51))
        );
        assert_eq!(
            color("color-mix(in srgb, red, blue)"),
            Some((0x800080, 255))
        );
        assert_eq!(
            color("color-mix(in srgb-linear, red, blue)"),
            Some((0xbc00bc, 255))
        );
        assert_eq!(
            color("color-mix(in oklab, red, blue)"),
            Some((0x8c53a2, 255))
        );
        assert_eq!(
            color("color-mix(in srgb, rgb(255,0,0) 20%, 20% blue)"),
            Some((0x800080, 102))
        );
        assert_eq!(
            color("color-mix(in srgb, red 80%, blue 80%)"),
            Some((0x800080, 255))
        );
        assert_eq!(
            color("color-mix(in srgb, color-mix(in srgb, red, blue), transparent)"),
            Some((0x800080, 128))
        );
        assert_eq!(
            color("color-mix(in oklch, oklch(60% .18 350), oklch(60% .18 10))"),
            color("oklch(60% .18 0)")
        );
        for invalid in [
            "red 0%, blue 0%",
            "red 110%,blue",
            "red,blue,green",
            "red 30% 20%,blue",
        ] {
            assert!(color(&format!("color-mix(in oklab, {invalid})")).is_none());
        }
    }
}
