use super::data::*;
use cssparser::{ParseError, Parser, Token};

pub fn length(v: &str) -> Option<[f32; 2]> {
    let value = crate::style::values::measure(v.trim())?;
    (value.vw == 0. && value.vh == 0.).then_some([value.px, value.percent])
}
#[path = "operation.rs"]
mod operation;
pub use operation::angle;
use operation::{finite, ratio};
fn position(v: &str, origin: bool) -> Option<[[f32; 2]; 2]> {
    // A calc expression occupies one axis even when its terms contain spaces.
    let mut depth = 0usize;
    let parts = v
        .split(|ch: char| {
            match ch {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && ch.is_ascii_whitespace()
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    if !origin {
        return match parts.as_slice() {
            ["none"] => Some([[0.; 2]; 2]),
            [x] => Some([length(x)?, [0.; 2]]),
            [x, y] => Some([length(x)?, length(y)?]),
            _ => None,
        };
    }
    let (x, y) = match parts.as_slice() {
        [one] => (*one, "center"),
        [a, b] => (*a, *b),
        _ => return None,
    };
    let (x, y) = if matches!(x, "top" | "bottom") || matches!(y, "left" | "right") {
        (y, x)
    } else {
        (x, y)
    };
    let axis = |s: &str, a: &str, b: &str| {
        if s == a {
            Some([0., 0.])
        } else if s == b {
            Some([0., 1.])
        } else if s == "center" {
            Some([0., 0.5])
        } else {
            length(s)
        }
    };
    Some([axis(x, "left", "right")?, axis(y, "top", "bottom")?])
}
pub(super) fn transform(v: &str) -> Option<Vec<CssOp>> {
    if v == "none" {
        return Some(vec![]);
    }
    let mut p = Parser::new(v);
    let mut ops = vec![];
    while !p.is_exhausted() {
        let Token::Function(name) = p.next().ok()?.clone() else {
            return None;
        };
        ops.push(
            p.parse_nested_block(|q| {
                let pos = q.position();
                // The next read consumes the previous nested block. An
                // is_exhausted lookahead rewinds before a trailing calc().
                while q.next().is_ok() {}
                operation::parse(
                    &name.to_ascii_lowercase(),
                    &crate::style::branches(q.slice_from(pos).trim(), ',')
                        .map(str::trim)
                        .collect::<Vec<_>>(),
                    |v| {
                        let m = crate::style::values::measure(v.trim())?;
                        Some([m.px, m.percent, m.vw, m.vh])
                    },
                )
                .ok_or_else(ParseError::<()>::unexpected_token)
            })
            .ok()?,
        );
    }
    (!ops.is_empty()).then_some(ops)
}
pub fn paths(v: &str) -> Option<Vec<CssPath>> {
    use svgtypes::{SimplePathSegment::*, SimplifyingPathParser};
    let mut p = Parser::new(v);
    p.expect_function_matching("path").ok()?;
    let s = p
        .parse_nested_block(|q| {
            q.expect_string_cloned()
                .map_err(|_| ParseError::<()>::unexpected_token())
        })
        .ok()?;
    p.expect_exhausted().ok()?;
    let mut paths: Vec<CssPath> = vec![];
    let mut last = [0., 0.];
    for cmd in SimplifyingPathParser::from(s.as_ref()) {
        let c = match cmd.ok()? {
            MoveTo { x, y } => {
                last = [x, y];
                paths.push(CssPath {
                    start: last.map(|n| n as f32),
                    cubics: vec![],
                    closed: false,
                });
                continue;
            }
            LineTo { x, y } => [
                last[0] + (x - last[0]) / 3.,
                last[1] + (y - last[1]) / 3.,
                x + (last[0] - x) / 3.,
                y + (last[1] - y) / 3.,
                x,
                y,
            ],
            Quadratic { x1, y1, x, y } => [
                (last[0] + 2. * x1) / 3.,
                (last[1] + 2. * y1) / 3.,
                (x + 2. * x1) / 3.,
                (y + 2. * y1) / 3.,
                x,
                y,
            ],
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => [x1, y1, x2, y2, x, y],
            ClosePath => {
                let path = paths.last_mut()?;
                path.closed = true;
                last = path.start.map(f64::from);
                continue;
            }
        };
        last = [c[4], c[5]];
        paths.last_mut()?.cubics.push(c.map(|n| n as f32));
    }
    (!paths.is_empty()
        && paths.iter().all(|p| {
            !p.cubics.is_empty()
                && p.start
                    .iter()
                    .chain(p.cubics.iter().flatten())
                    .all(|v| v.is_finite())
        }))
    .then_some(paths)
}
fn next_color<'s>(p: &mut Parser<'s>) -> Option<&'s str> {
    let start = p.position();
    if matches!(p.next().ok()?, Token::Function(_)) {
        p.parse_nested_block(|q| {
            while !q.is_exhausted() {
                q.next()?;
            }
            Ok::<_, ParseError<()>>(())
        })
        .ok()?;
    }
    Some(p.slice_from(start).trim())
}
fn ink(v: &str, dark: bool, current: u32) -> Option<u32> {
    if v.eq_ignore_ascii_case("currentColor") {
        return Some(current);
    }
    if let Some(body) = v
        .strip_prefix("light-dark(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let mut p = Parser::new(body);
        let colors = p
            .parse_comma_separated(|q| {
                let (rgb, a) = next_color(q)
                    .and_then(super::super::color)
                    .ok_or_else(ParseError::<()>::unexpected_token)?;
                Ok((rgb << 8) | u32::from(a))
            })
            .ok()?;
        return (colors.len() == 2).then(|| colors[usize::from(dark)]);
    }
    let (rgb, a) = super::super::color(v)?;
    Some((rgb << 8) | u32::from(a))
}
pub fn parse(
    key: &str,
    v: &str,
    dark: bool,
    current: u32,
    path: Option<(&CssPath, bool)>,
) -> Option<CssValue> {
    let ink = |s: &str| ink(s, dark, current);
    Some(match key {
        "opacity" => CssValue::Scalar(Some(ratio(v)?).filter(|x| (0.0..=1.0).contains(x))?),
        "rotate" => CssValue::Scalar(if v == "none" { 0. } else { angle(v)? }),
        "translate" | "transform-origin" => {
            CssValue::Position(position(v, key == "transform-origin")?)
        }
        "scale" => CssValue::Pair(match v.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["none"] => [1., 1.],
            [n] => [ratio(n)?; 2],
            [x, y] => [ratio(x)?, ratio(y)?],
            _ => return None,
        }),
        "transform" => CssValue::Transform(transform(v)?),
        "background-image" => {
            let (a, b, c) = super::super::effects::overlay(v, dark)?;
            CssValue::Gradient(a, b, c)
        }
        "border-color" => {
            let colors = if let Some(c) = ink(v) {
                [c; 4]
            } else if v.eq_ignore_ascii_case("currentColor") {
                [current; 4]
            } else {
                let mut parser = Parser::new(v);
                let mut list = Vec::new();
                while !parser.is_exhausted() {
                    list.push(ink(next_color(&mut parser)?)?);
                }
                match list.as_slice() {
                    [a, b] => [*a, *b, *a, *b],
                    [a, b, c] => [*a, *b, *c, *b],
                    [a, b, c, d] => [*a, *b, *c, *d],
                    _ => return None,
                }
            };
            CssValue::BorderColors(colors)
        }
        "color" | "background-color" => CssValue::Ink(if v.eq_ignore_ascii_case("currentColor") {
            current
        } else {
            ink(v)?
        }),
        "width" | "height" | "max-height" | "left" | "top" | "right" | "bottom" | "padding"
        | "margin" | "padding-left" | "padding-right" | "padding-top" | "padding-bottom"
        | "margin-left" | "margin-right" | "margin-top" | "margin-bottom" | "column-gap"
        | "row-gap" => CssValue::Length(length(v)?),
        "border-radius" => CssValue::Scalar(super::super::px(v)?),
        "box-shadow" => {
            let shadows = super::super::box_shadows(v, dark, current)?;
            if !shadows.inset.is_empty() {
                return None;
            }
            CssValue::Shadows(shadows.motion)
        }
        "d" => CssValue::Path(paths(v)?, current),
        "offset-distance" => {
            let (curve, auto) = path?;
            CssValue::Travel(curve.clone(), finite(v.strip_suffix('%')?)? / 100., auto)
        }
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn viewport_translation_preserves_independent_bases() {
        assert!(crate::style::values::measure("calc(0px - 100vw)").is_some());
        assert_eq!(
            transform("translateX(calc(0px - 100vw))"),
            Some(vec![CssOp::ViewportTranslate([[0., 0., -1., 0.], [0.; 4]])])
        );
        assert_eq!(
            transform("translate(100vw,calc(50% + 25vh))"),
            Some(vec![CssOp::ViewportTranslate([
                [0., 0., 1., 0.],
                [0., 0.5, 0., 0.25]
            ])])
        );
        assert_eq!(
            transform("translateY(100%)"),
            Some(vec![CssOp::Translate([[0.; 2], [0., 1.]])])
        );
    }
    #[test]
    fn translate3d_preserves_identity_and_rejects_depth() {
        for depth in ["0", "0px", "-0", "calc(1px - 1px)"] {
            assert_eq!(
                transform(&format!("translate3D(0, 0, {depth})")),
                Some(vec![CssOp::Translate3d([[0.; 4]; 2])])
            );
        }
        assert_eq!(
            transform("translate3d(calc(50% - 2px), 25vh, 0)"),
            Some(vec![CssOp::Translate3d([
                [-2., 0.5, 0., 0.],
                [0., 0., 0., 0.25]
            ])])
        );
        for value in [
            "translate3d(1px, 0)",
            "translate3d(0, 0, 0, 0)",
            "translate3d(0, 0, 0%)",
            "translate3d(0, 0, calc(0% + 0px))",
            "translate3d(0, 0, -1px)",
            "translate3d(0, 0, 1vw)",
            "translate3d(1, 0, 0)",
            "translate3d(0, 0, 0deg)",
            "translateZ(0)",
        ] {
            assert!(transform(value).is_none(), "{value}");
        }
    }

    #[test]
    fn turns_order_and_relative_lengths() {
        assert_eq!(
            transform("scale(2) rotate(2turn) translate(10%, -5px)").unwrap(),
            vec![
                CssOp::Scale([2., 2.]),
                CssOp::Rotate(std::f32::consts::TAU * 2.),
                CssOp::Translate([[0., 0.1], [-5., 0.]])
            ]
        );
        assert_eq!(
            position("-12.5% calc(-50% - 1.75px)", false),
            Some([[0., -0.125], [-1.75, -0.5]])
        );
        assert_eq!(
            position("calc(25% + 8px) center", true),
            Some([[8., 0.25], [0., 0.5]])
        );
        assert_eq!(
            transform("translate(calc(50% - 3px), 1px)"),
            Some(vec![CssOp::Translate([[-3., 0.5], [1., 0.]])])
        );
        assert!(position("calc(2vw + 1px) 0", false).is_none());
        assert_eq!(position("top left", true), Some([[0.; 2]; 2]));
        assert!(transform("rotate(1px)").is_none());
    }
    #[test]
    fn theme_and_four_edge_colors() {
        assert_eq!(
            ink("light-dark(rgb(1, 2, 3), #eee)", false, 0),
            Some(0x010203ff)
        );
        assert_eq!(
            parse(
                "border-color",
                "rgb(1, 2, 3) light-dark(red, #eee)",
                true,
                0,
                None
            ),
            Some(CssValue::BorderColors([
                0x010203ff, 0xeeeeeeff, 0x010203ff, 0xeeeeeeff
            ]))
        );
    }
    #[test]
    fn path_normalization() {
        let p = paths("path('M0 0 l 5 0 Q 10 0 10 5 Z')").unwrap();
        assert!(p[0].closed);
        assert_eq!(p[0].cubics.len(), 2);
        assert!(paths("path('M0 0 !')").is_none());
    }
}
