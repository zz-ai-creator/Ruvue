//! Relative gradient fields supported by the Ruvis software compositor.
use cssparser::{ParseError, Parser, Token};
use ruvue_view::binary::{LayerField, LayerFill};
type Parsed<T> = Result<T, ParseError<()>>;

fn turns(p: &mut Parser<'_>) -> Parsed<f32> {
    let Token::Dimension { unit, value, .. } = p.next()? else {
        return Err(ParseError::unexpected_token());
    };
    let n = match unit.to_ascii_lowercase().as_str() {
        "turn" => *value,
        "deg" => *value / 360.,
        "grad" => *value / 400.,
        "rad" => *value / std::f32::consts::TAU,
        _ => return Err(ParseError::unexpected_token()),
    };
    Ok(n)
}

fn position(p: &mut Parser<'_>) -> Parsed<[f32; 2]> {
    if p.try_parse(|q| q.expect_ident_matching("center")).is_ok() {
        return Ok([0.5; 2]);
    }
    Ok([p.expect_percentage()?, p.expect_percentage()?])
}

fn field(p: &mut Parser<'_>, conic: bool) -> Parsed<LayerField> {
    let mut prelude = false;
    let mut angle = 0.;
    let mut radii = None;
    if conic {
        if p.try_parse(|q| q.expect_ident_matching("from")).is_ok() {
            angle = turns(p)?;
            prelude = true;
        }
    } else {
        prelude = p.try_parse(|q| q.expect_ident_matching("ellipse")).is_ok();
        if let Ok(x) = p.try_parse(|q| q.expect_percentage()) {
            radii = Some([x, p.expect_percentage()?]);
            prelude = true;
        } else if p
            .try_parse(|q| q.expect_ident_matching("farthest-corner"))
            .is_ok()
        {
            prelude = true;
        }
    }
    let center = if p.try_parse(|q| q.expect_ident_matching("at")).is_ok() {
        prelude = true;
        position(p)?
    } else {
        [0.5; 2]
    };
    if prelude {
        p.expect_comma()?;
    }
    Ok(if conic {
        // CSS starts at twelve o'clock. Both systems increase clockwise.
        LayerField::Conic(center, angle - 0.25)
    } else {
        LayerField::Radial(
            center,
            radii.unwrap_or_else(|| {
                center.map(|c| c.abs().max((1. - c).abs()) * std::f32::consts::SQRT_2)
            }),
        )
    })
}

pub(super) fn parse(value: &str, current: (u32, u8)) -> Option<LayerFill> {
    let mut parser = Parser::new(value);
    let conic = match parser.expect_function().ok()?.to_ascii_lowercase().as_str() {
        "conic-gradient" => true,
        "radial-gradient" => false,
        _ => return None,
    };
    let fill = parser
        .parse_nested_block(|p| -> Parsed<_> {
            let field = field(p, conic)?;
            let mut stops = p.parse_comma_separated(|q| -> Parsed<_> {
                q.skip_whitespace();
                let start = q.position();
                if matches!(q.next()?, Token::Function(_)) {
                    q.parse_nested_block(|inner| -> Parsed<()> {
                        while inner.next().is_ok() {}
                        Ok(())
                    })?;
                }
                let (color, alpha) =
                    super::perceptual::parse_with_current(q.slice_from(start), current)
                        .ok_or_else(ParseError::unexpected_token)?;
                let pos = if q.is_exhausted() {
                    None
                } else if let Ok(v) = q.try_parse(|x| x.expect_percentage()) {
                    Some(v)
                } else if conic {
                    Some(turns(q)?)
                } else {
                    return Err(ParseError::unexpected_token());
                };
                Ok((pos, (color << 8) | u32::from(alpha)))
            })?;
            if !(2..=256).contains(&stops.len()) {
                return Err(ParseError::unexpected_token());
            }
            stops[0].0.get_or_insert(0.);
            stops.last_mut().unwrap().0.get_or_insert(1.);
            let mut previous = 0;
            for i in 1..stops.len() {
                if let Some(end) = stops[i].0 {
                    let start = stops[previous].0.unwrap();
                    let delta = (end - start) / (i - previous) as f32;
                    for (j, item) in stops[previous + 1..i].iter_mut().enumerate() {
                        item.0 = Some(start + delta * (j + 1) as f32);
                    }
                    previous = i;
                }
            }
            Ok(LayerFill {
                field,
                stops: stops.into_iter().map(|(p, c)| (p.unwrap(), c)).collect(),
            })
        })
        .ok()?;
    (parser.is_exhausted() && fill.valid()).then_some(fill)
}

pub(super) fn emit(layer: &Option<LayerFill>) -> String {
    let Some(layer) = layer else {
        return "None".into();
    };
    let shape = match layer.field {
        LayerField::Conic(center, turns) => {
            format!("ui::Field::Conic{{center:{center:?},turns:{turns:?}}}")
        }
        LayerField::Radial(center, radii) => {
            format!("ui::Field::Radial{{center:{center:?},radii:{radii:?}}}")
        }
    };
    let stops = layer
        .stops
        .iter()
        .map(|(p, c)| format!("({p:?},ui::Ink::Rgba({c}))"))
        .collect::<Vec<_>>()
        .join(",");
    format!("Some(ui::LayerFill{{field:{shape},stops:vec![{stops}]}})")
}

#[test]
fn stop_interpolation_and_geometry() {
    let current = (0x123456, 255);
    let layer = parse(
        "conic-gradient(from 90deg at 20% 30%, red, currentColor, blue 270deg, white)",
        current,
    )
    .unwrap();
    assert_eq!(layer.field, LayerField::Conic([0.2, 0.3], 0.));
    assert_eq!(layer.stops[1], (0.375, 0x123456ff));
    let mask = parse(
        "radial-gradient(ellipse 30% 50%, black, transparent)",
        current,
    )
    .unwrap();
    assert_eq!(mask.field, LayerField::Radial([0.5, 0.5], [0.3, 0.5]));
    for invalid in [
        "conic-gradient(red 20%,blue 20%)",
        "conic-gradient(red 90%,blue 20%)",
        "repeating-conic-gradient(red,blue)",
        "radial-gradient(ellipse 0% 30%,red,blue)",
        "radial-gradient(red 2px,blue 3px)",
    ] {
        assert!(parse(invalid, current).is_none(), "{invalid}");
    }
}

#[test]
fn conic_requires_square_geometry_and_rejects_unrepresentable_stops() {
    for (size, image) in [
        ("width:80px;height:40px", "conic-gradient(red,blue)"),
        ("width:80px;height:80px", "conic-gradient(red 50%,blue 50%)"),
        (
            "width:80px;height:80px",
            "repeating-conic-gradient(red,blue)",
        ),
    ] {
        let source = format!(
            r#"<template><window><div/></window></template><style>div{{background-image:{image};{size}}}</style>"#
        );
        let c = ruvue_compiler::compile(&source, std::path::Path::new(".")).unwrap();
        let refs = c.styles.iter().collect::<Vec<_>>();
        assert!(
            super::Style::lower(&c.root.children[0], &refs, None, &[], 0, 640.).is_err(),
            "{image}"
        );
    }
}
