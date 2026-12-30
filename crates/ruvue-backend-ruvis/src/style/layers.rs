//! Relative gradient fields supported by the Ruvis software compositor.
use cssparser::{ParseError, Parser, Token};
use ruvue_view::binary::{LayerField, LayerFill};
type Parsed<T> = Result<T, ParseError<()>>;

pub(super) fn polygon(value: &str) -> Option<Vec<[f32; 2]>> {
    if matches!(value, "none" | "initial" | "unset") {
        return Some(Vec::new());
    }
    let mut parser = Parser::new(value);
    parser.expect_function_matching("polygon").ok()?;
    let points = parser
        .parse_nested_block(|p| -> Parsed<_> {
            p.parse_comma_separated(|pair| {
                let mut point = [0.; 2];
                for v in &mut point {
                    *v = match pair.next()? {
                        Token::Percentage { unit_value, .. } => *unit_value,
                        Token::Number { value: 0., .. } => 0.,
                        _ => return Err(ParseError::unexpected_token()),
                    };
                }
                Ok(point)
            })
        })
        .ok()?;
    (parser.is_exhausted() && ruvue_view::binary::valid_clip_polygon(&points)).then_some(points)
}

pub(super) fn set_clip_path(
    fx: &mut super::effects::Effects,
    value: &str,
    empty_clip: bool,
    clip_inset: bool,
) -> Option<()> {
    if let Some(points) = polygon(value) {
        (fx.clip_polygon, fx.empty_clip, fx.clip_inset) = (points, false, None);
    } else {
        let sides = inset(value)?;
        if sides.iter().any(|[px, _]| *px != 0.) {
            if !clip_inset {
                return None;
            }
            (fx.clip_polygon, fx.empty_clip, fx.clip_inset) = (Vec::new(), false, Some(sides));
        } else {
            let (points, empty) = relative_clip(sides, empty_clip)?;
            (fx.clip_polygon, fx.empty_clip, fx.clip_inset) = (points, empty, None);
        }
    }
    Some(())
}

fn inset(value: &str) -> Option<[[f32; 2]; 4]> {
    let mut parser = Parser::new(value);
    parser.expect_function_matching("inset").ok()?;
    let sides = parser
        .parse_nested_block(|p| -> Parsed<_> {
            let mut input = [[0.; 2]; 4];
            let mut n = 0;
            while !p.is_exhausted() && n < 4 {
                input[n] = super::values::length_percentage(p)?;
                n += 1;
            }
            let [a, b, c, d] = input;
            Ok(match n {
                1 => [a; 4],
                2 => [a, b, a, b],
                3 => [a, b, c, b],
                4 => [a, b, c, d],
                _ => return Err(ParseError::unexpected_token()),
            })
        })
        .ok()?;
    (parser.is_exhausted() && ruvue_view::binary::valid_clip_inset(&sides)).then_some(sides)
}

/// Percentages alone have known intersections even before layout.
fn relative_clip(sides: [[f32; 2]; 4], empty_clip: bool) -> Option<(Vec<[f32; 2]>, bool)> {
    let [top, right, bottom, left] = sides.map(|[_, fraction]| fraction);
    if top + bottom >= 1. || left + right >= 1. {
        return empty_clip.then(|| (Vec::new(), true));
    }
    let (r, b) = (1. - right, 1. - bottom);
    let points = vec![[left, top], [r, top], [r, b], [left, b]];
    ruvue_view::binary::valid_clip_polygon(&points).then_some((points, false))
}

#[test]
fn mixed_insets_replace_previous_clips_only_when_supported() {
    let mut fx = super::effects::Effects::default();
    set_clip_path(&mut fx, "inset(10%)", true, false).unwrap();
    assert_eq!(fx.clip_polygon.len(), 4);
    let css = "inset(calc(100% - 2px) -1px 0)";
    assert_eq!(set_clip_path(&mut fx, css, true, false), None);
    for bad in [
        "inset(1px 2px round 3px)",
        "inset(4px,2px)",
        "inset(4px 2)",
        "inset(4vw)",
        "inset(1s)",
        "inset(10px 20px 0 0 1px)",
    ] {
        assert_eq!(set_clip_path(&mut fx, bad, true, true), None);
    }
    assert_eq!(fx.clip_polygon.len(), 4);
    set_clip_path(&mut fx, css, true, true).unwrap();
    assert_eq!(
        fx.clip_inset,
        Some([[-2., 1.], [-1., 0.], [0., 0.], [-1., 0.]])
    );
    assert!(fx.clip_polygon.is_empty() && !fx.empty_clip);
    set_clip_path(&mut fx, "inset(50%)", true, true).unwrap();
    assert!(fx.empty_clip && fx.clip_inset.is_none());
    set_clip_path(&mut fx, "inset(2px)", true, true).unwrap();
    assert!(!fx.empty_clip && fx.clip_inset.is_some());
    set_clip_path(&mut fx, "none", true, true).unwrap();
    assert!(fx.clip_polygon.is_empty() && fx.clip_inset.is_none() && !fx.empty_clip);
}

#[test]
fn relative_insets_distinguish_empty_and_none() {
    let clip_path = |s, empty| {
        let mut fx = super::effects::Effects::default();
        set_clip_path(&mut fx, s, empty, false)?;
        Some((fx.clip_polygon, fx.empty_clip))
    };
    for css in [
        "inset(50%)",
        "inset(0 51%)",
        "inset(40% 0px 60%)",
        "inset(0 90% -1% 20%)",
    ] {
        assert_eq!(clip_path(css, true), Some((vec![], true)));
        assert_eq!(clip_path(css, false), None);
    }
    assert_eq!(clip_path("none", true), Some((vec![], false)));
    assert_eq!(
        clip_path("inset(-25% 25% 0)", false),
        Some((
            vec![[0.25, -0.25], [0.75, -0.25], [0.75, 1.], [0.25, 1.]],
            false
        ))
    );
    for css in [
        "inset()",
        "inset(10% round 10%)",
        "inset(1px)",
        "inset(0 0 0 0 0)",
        "inset(50%) x",
    ] {
        assert_eq!(clip_path(css, true), None);
    }
}

#[test]
fn polygon_requires_convex_relative_coordinates() {
    assert_eq!(
        polygon("polygon(0% 0%,100% 100%,0% 100%)").unwrap(),
        [[0., 0.], [1., 1.], [0., 1.]]
    );
    assert_eq!(polygon("none"), Some(vec![]));
    assert!(polygon("polygon(0 0,100% 100%,0 100%,100% 0)").is_none());
    assert!(polygon("polygon(0 0,1px 100%,0 100%)").is_none());
}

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

fn linear_field(p: &mut Parser<'_>) -> Parsed<LayerField> {
    if p.try_parse(|q| q.expect_ident_matching("to")).is_ok() {
        // CSS corner keywords point along the normal of the opposite
        // diagonal. In normalized box coordinates both axes contribute
        // equally even on a non-square box.
        let mut start = [0.; 2];
        let mut end = [0.; 2];
        for _ in 0..2 {
            let (axis, positive) = match p.expect_ident_cloned()?.to_ascii_lowercase().as_str() {
                "right" => (0, true),
                "left" => (0, false),
                "bottom" => (1, true),
                "top" => (1, false),
                _ => return Err(ParseError::unexpected_token()),
            };
            if start[axis] != end[axis] {
                return Err(ParseError::unexpected_token());
            }
            if positive {
                end[axis] = 1.
            } else {
                start[axis] = 1.
            }
            if p.try_parse(|q| q.expect_comma()).is_ok() {
                return Ok(LayerField::Linear(start, end));
            }
        }
        return Err(ParseError::unexpected_token());
    }
    let angle = if let Ok(n) = p.try_parse(turns) {
        p.expect_comma()?;
        n.rem_euclid(1.)
    } else if let Ok(n) = p.try_parse(|q| q.expect_number()) {
        if n != 0. {
            return Err(ParseError::unexpected_token());
        }
        p.expect_comma()?;
        0.
    } else {
        0.5
    };
    match angle {
        0. => Ok(LayerField::Linear([0., 1.], [0., 0.])),
        0.25 => Ok(LayerField::Linear([0., 0.], [1., 0.])),
        0.5 => Ok(LayerField::Linear([0., 0.], [0., 1.])),
        0.75 => Ok(LayerField::Linear([1., 0.], [0., 0.])),
        _ => Err(ParseError::unexpected_token()),
    }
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
    let mut closest = false;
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
            .try_parse(|q| q.expect_ident_matching("closest-side"))
            .is_ok()
        {
            closest = true;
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
    if closest {
        radii = Some(center.map(|c| c.abs().min((1. - c).abs())));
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

#[derive(Clone, Copy, Default)]
pub(super) struct Mode {
    pub dark: bool,
    pub precise: bool,
}

fn stop_color(q: &mut Parser<'_>, current: (u32, u8), dark: bool) -> Parsed<(u32, u8)> {
    let read = |q: &mut Parser<'_>| -> Parsed<_> {
        q.skip_whitespace();
        let start = q.position();
        if matches!(q.next()?, Token::Function(_)) {
            q.parse_nested_block(|inner| -> Parsed<()> {
                while inner.next().is_ok() {}
                Ok(())
            })?;
        }
        super::perceptual::parse_with_current(q.slice_from(start), current)
            .ok_or_else(ParseError::unexpected_token)
    };
    if q.try_parse(|p| p.expect_function_matching("light-dark"))
        .is_ok()
    {
        q.parse_nested_block(|p| {
            let pair = p.parse_comma_separated(read)?;
            if pair.len() != 2 {
                return Err(ParseError::unexpected_token());
            }
            Ok(pair[usize::from(dark)])
        })
    } else {
        read(q)
    }
}

#[cfg(test)]
fn parse(value: &str, current: (u32, u8)) -> Option<LayerFill> {
    parse_mask(value, current, None, Mode::default())
}
pub(super) fn parse_mask(
    value: &str,
    current: (u32, u8),
    width: Option<f32>,
    mode: Mode,
) -> Option<LayerFill> {
    let mut parser = Parser::new(value);
    let name = parser.expect_function().ok()?.to_ascii_lowercase();
    let conic = match name.as_str() {
        "linear-gradient" => false,
        "conic-gradient" => true,
        "radial-gradient" => false,
        _ => return None,
    };
    let fill = parser
        .parse_nested_block(|p| -> Parsed<_> {
            let field = if name == "linear-gradient" {
                linear_field(p)?
            } else {
                field(p, conic)?
            };
            let stops = p.parse_comma_separated(|q| -> Parsed<_> {
                let (color, alpha) = stop_color(q, current, mode.dark)?;
                let position = |q: &mut Parser<'_>| -> Parsed<Option<f32>> {
                    if q.is_exhausted() {
                        return Ok(None);
                    }
                    if let Ok(v) = q.try_parse(|x| x.expect_percentage()) {
                        return Ok(Some(v));
                    }
                    if conic {
                        return turns(q).map(Some);
                    }
                    // CSS radial gradient lengths are measured along the
                    // horizontal radius of the ending ellipse.
                    if let LayerField::Radial(_, radii) = &field {
                        q.skip_whitespace();
                        let start = q.position();
                        if matches!(q.next()?, Token::Function(_)) {
                            q.parse_nested_block(|inner| -> Parsed<()> {
                                while inner.next().is_ok() {}
                                Ok(())
                            })?;
                        }
                        let length = super::values::measure(q.slice_from(start))
                            .ok_or_else(ParseError::unexpected_token)?;
                        if length.vw != 0. || length.vh != 0. {
                            return Err(ParseError::unexpected_token());
                        }
                        if length.px == 0. {
                            return Ok(Some(length.percent));
                        }
                        let radius = width.ok_or_else(ParseError::unexpected_token)? * radii[0];
                        if radius <= 0. {
                            return Err(ParseError::unexpected_token());
                        }
                        return Ok(Some(length.percent + length.px / radius));
                    }
                    if q.expect_number()? == 0. {
                        Ok(Some(0.))
                    } else {
                        Err(ParseError::unexpected_token())
                    }
                };
                let rgba = (color << 8) | u32::from(alpha);
                Ok((position(q)?, position(q)?, rgba))
            })?;
            // A double-position stop is two consecutive stops of the same color.
            let mut stops = stops
                .into_iter()
                .flat_map(|(a, b, rgba)| {
                    std::iter::once((a, rgba)).chain(b.map(|v| (Some(v), rgba)))
                })
                .collect::<Vec<_>>();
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
            // Non-repeating conic fields extend the endpoint colors. A
            // coincident pair alone would have no span in the renderer.
            if conic && stops.first().unwrap().0 == stops.last().unwrap().0 {
                let (first, last) = (stops[0], *stops.last().unwrap());
                if first.0.unwrap() > 0. {
                    stops.insert(0, (Some(0.), first.1));
                }
                if last.0.unwrap() < 1. {
                    stops.push((Some(1.), last.1));
                }
            }
            Ok(LayerFill {
                field,
                stops: stops.into_iter().map(|(p, c)| (p.unwrap(), c)).collect(),
            })
        })
        .ok()?;
    // Coincident linear stops require set_precise_layers on the target.
    if !mode.precise
        && matches!(fill.field, LayerField::Linear(..))
        && fill.stops.windows(2).any(|w| w[0].0 == w[1].0)
    {
        return None;
    }
    (parser.is_exhausted() && fill.valid()).then_some(fill)
}

pub(super) fn multiple(value: &str) -> bool {
    let mut parser = Parser::new(value);
    parser.next().is_ok() && parser.expect_comma().is_ok()
}

#[derive(Default)]
pub(super) struct Background {
    pub images: Vec<LayerFill>,
    pub color: Option<(u32, u8)>,
}

pub(super) fn stack(
    value: &str,
    current: (u32, u8),
    shorthand: bool,
    mode: Mode,
) -> Option<Background> {
    let mut result = Background::default();
    let mut parser = Parser::new(value);
    parser
        .parse_comma_separated(|p| -> Parsed<()> {
            let error = ParseError::unexpected_token;
            // A color terminates the list, even when the final image is none.
            if result.color.is_some() {
                return Err(error());
            }
            let start = p.position();
            while p.next().is_ok() {}
            let parts = super::css_components::<5>(p.slice_from(start).trim()).ok_or_else(error)?;
            let mut image = false;
            let mut repeat_index = None;
            let mut attachment = false;
            for (index, part) in parts.into_iter().filter(|v| !v.is_empty()).enumerate() {
                // The supported images fill their entire positioning area.
                // The default scrolling attachment and a single full tile
                // use the same geometry. Still reset omitted images/colors.
                if shorthand && part.eq_ignore_ascii_case("scroll") {
                    if attachment {
                        return Err(error());
                    }
                    attachment = true;
                } else if shorthand
                    && (part.eq_ignore_ascii_case("no-repeat")
                        || part.eq_ignore_ascii_case("repeat"))
                {
                    match repeat_index {
                        None => repeat_index = Some(index),
                        Some(first) if index == first + 1 => {}
                        _ => return Err(error()),
                    }
                } else if part.eq_ignore_ascii_case("none") {
                    if image {
                        return Err(error());
                    }
                    image = true;
                } else if let Some(fill) = parse_mask(part, current, None, mode) {
                    if image || result.images.len() == 15 {
                        return Err(error());
                    }
                    result.images.push(fill);
                    image = true;
                } else if shorthand && result.color.is_none() {
                    result.color = Some(
                        super::perceptual::parse_with_current(part, current).ok_or_else(error)?,
                    );
                } else {
                    return Err(error());
                }
            }
            Ok(())
        })
        .ok()?;
    Some(result)
}

pub(super) fn backgrounds(top: &Option<LayerFill>, underlays: &[LayerFill]) -> String {
    let fields = underlays
        .iter()
        .rev()
        .chain(top)
        .map(emit_fill)
        .collect::<Vec<_>>()
        .join(",");
    format!("vec![{fields}]")
}

pub(super) fn emit(layer: &Option<LayerFill>) -> String {
    let Some(layer) = layer else {
        return "None".into();
    };
    format!("Some({})", emit_fill(layer))
}
fn emit_fill(layer: &LayerFill) -> String {
    let shape = match layer.field {
        LayerField::Linear(start, end) => {
            format!("ui::Field::Linear{{start:{start:?},end:{end:?}}}")
        }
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
    format!("ui::LayerFill{{field:{shape},stops:vec![{stops}]}}")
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
    let sector = parse("conic-gradient(red 20%,blue 20%)", current).unwrap();
    assert_eq!(
        sector.stops,
        [
            (0., 0xff0000ff),
            (0.2, 0xff0000ff),
            (0.2, 0x0000ffff),
            (1., 0x0000ffff)
        ]
    );
    for invalid in [
        "conic-gradient(red 20%,blue 19%)",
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
        ("width:80px;height:80px", "conic-gradient(red 50%,blue 49%)"),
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

#[test]
fn image_lists_are_atomic_and_keep_css_order() {
    let current = (0x123456, 255);
    let ramp = "linear-gradient(to left, rgb(255,0,0),currentColor)";
    assert!(!multiple(ramp));
    let text = format!("{ramp}, radial-gradient(white, black)");
    assert!(multiple(&text));
    let layers = stack(&text, current, false, Mode::default())
        .unwrap()
        .images;
    assert_eq!(layers[0].field, LayerField::Linear([1., 0.], [0., 0.]));
    assert_eq!(layers[0].stops, vec![(0., 0xff0000ff), (1., 0x123456ff)]);
    assert!(matches!(layers[1].field, LayerField::Radial(..)));
    for invalid in [
        "url(image.png)",
        "linear-gradient(45deg,red,blue)",
        "radial-gradient(red,blue 0%)",
        "",
    ] {
        assert!(
            stack(
                &format!("{ramp},{invalid}"),
                current,
                false,
                Mode::default()
            )
            .is_none()
        );
    }
    assert!(stack(&[ramp; 15].join(","), current, false, Mode::default()).is_some());
    assert!(stack(&[ramp; 16].join(","), current, false, Mode::default()).is_none());
}

#[test]
fn linear_directions_are_relative_to_the_box() {
    let field = |dir: &str| {
        parse(
            &format!("linear-gradient({dir},black,transparent)"),
            (0, 255),
        )
        .map(|f| f.field)
    };
    for dir in ["to bottom left", "to left bottom", "to LEFT BOTTOM"] {
        assert_eq!(field(dir), Some(LayerField::Linear([1., 0.], [0., 1.])));
    }
    assert_eq!(
        field("to top right"),
        Some(LayerField::Linear([0., 1.], [1., 0.]))
    );
    assert_eq!(field("0"), field("to top"));
    assert_eq!(field("-90deg"), field("to left"));
    for dir in [
        "to right left",
        "to top top",
        "to top right left",
        "1",
        "to center",
        "45deg",
    ] {
        assert!(field(dir).is_none(), "{dir}");
    }
}

#[test]
fn transparent_slots_last_color_and_stop_pairs() {
    let current = (0x112233, 255);
    let ramp = "linear-gradient(red 0 25%,blue 75% 100%)";
    let layers = stack(
        &format!("none,{ramp},none,currentColor"),
        current,
        true,
        Mode::default(),
    )
    .unwrap();
    assert_eq!(layers.color, Some(current));
    assert_eq!(layers.images.len(), 1);
    assert_eq!(
        layers.images[0].stops,
        vec![
            (0., 0xff0000ff),
            (0.25, 0xff0000ff),
            (0.75, 0x0000ffff),
            (1., 0x0000ffff)
        ]
    );
    assert!(
        stack("none,none", current, false, Mode::default())
            .unwrap()
            .images
            .is_empty()
    );
    for css in [
        "red,none",
        "none none",
        "red blue",
        "none,",
        "linear-gradient(red 30% 20%,blue)",
        "linear-gradient(red 0% 20% 40%,blue)",
        "none,linear-gradient(red 0% 50%,blue 50% 100%)",
    ] {
        assert!(
            stack(css, current, true, Mode::default()).is_none(),
            "{css}"
        );
    }
    assert!(stack("none,red", current, false, Mode::default()).is_none());
    assert!(parse("conic-gradient(red 0deg 30deg,blue 180deg 360deg)", current).is_some());
}

#[test]
fn whole_tile_shorthands_reset_images_and_validate_each_layer() {
    let current = (0, 255);
    let value = stack(
        "no-repeat linear-gradient(red,red) scroll, scroll blue none repeat",
        current,
        true,
        Mode::default(),
    )
    .unwrap();
    assert_eq!(value.images.len(), 1);
    assert_eq!(value.color, Some((0xff, 255)));
    for raw in ["scroll", "no-repeat", "scroll repeat", "repeat no-repeat"] {
        let empty = stack(raw, current, true, Mode::default()).unwrap();
        assert!(empty.images.is_empty() && empty.color.is_none());
        assert!(stack(raw, current, false, Mode::default()).is_none());
    }
    for raw in [
        "red scroll, none",
        "scroll scroll",
        "repeat scroll no-repeat",
        "repeat no-repeat repeat",
        "fixed red",
        "local",
        "red no-repeat blue",
    ] {
        assert!(
            stack(raw, current, true, Mode::default()).is_none(),
            "{raw}"
        );
    }
}

#[test]
fn hard_linear_stops_require_precise_layers_and_use_the_local_scheme() {
    let css = "linear-gradient(0deg, light-dark(currentColor, rgb(10,20,30)) 0% 50%, transparent 50% 100%)";
    let current = (0xfedcba, 255);
    assert!(stack(css, current, false, Mode::default()).is_none());
    for (dark, color) in [(false, 0xfedcbaff), (true, 0x0a141eff)] {
        let mode = Mode {
            dark,
            precise: true,
        };
        let layers = stack(css, current, false, mode).unwrap();
        assert_eq!(
            layers.images[0].stops,
            [(0., color), (0.5, color), (0.5, 0), (1., 0)]
        );
        for invalid in [
            "red 75%,blue 50%",
            "light-dark(red),blue",
            "light-dark(red,green,blue),white",
        ] {
            assert!(
                parse_mask(&format!("linear-gradient({invalid})"), current, None, mode).is_none()
            );
        }
    }
}

#[test]
fn radial_stop_lengths_use_horizontal_ending_radius() {
    let css = "radial-gradient(closest-side,transparent calc(100% - 3px - 1px),white calc(100% - 3px) calc(100% - 1px),transparent 100%)";
    let fill = parse_mask(css, (0, 255), Some(32.), Mode::default()).unwrap();
    assert_eq!(
        fill.stops.iter().map(|s| s.0).collect::<Vec<_>>(),
        [0.75, 0.8125, 0.9375, 1.]
    );
    assert!(parse_mask(css, (0, 255), None, Mode::default()).is_none());
    assert!(parse_mask(css, (0, 255), Some(0.), Mode::default()).is_none());
    let fill = parse_mask(
        "radial-gradient(closest-side at 25% 50%,red 2px,blue 75%)",
        (0, 255),
        Some(32.),
        Mode::default(),
    )
    .unwrap();
    assert_eq!(fill.stops[0].0, 0.25);
}

#[test]
fn radial_mask_uses_winning_variables_even_before_dimensions() {
    let source = r#"<template><window><div/></window></template><style>
        div { mask-image: radial-gradient(closest-side,
              transparent calc(100% - var(--stroke) - 1px),
              white calc(100% - var(--stroke)) calc(100% - 1px), transparent 100%);
              width:16px; height:32px; --stroke:3px }
        div { width:32px }
    </style>"#;
    let c = ruvue_compiler::compile(source, std::path::Path::new(".")).unwrap();
    let refs = c.styles.iter().collect::<Vec<_>>();
    let style = super::Style::lower(&c.root.children[0], &refs, None, &[], 0, 640.).unwrap();
    let fill = style.effects.layer_mask.unwrap();
    assert_eq!(
        fill.stops.iter().map(|s| s.0).collect::<Vec<_>>(),
        [0.75, 0.8125, 0.9375, 1.]
    );
}
