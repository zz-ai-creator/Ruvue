use super::ink;
use super::motion::emit::EmitMotion;
use cssparser::{ParseError, Parser, Token};
use serde::Serialize;

#[derive(Debug, Serialize, Clone, PartialEq)]
pub(super) struct Gradient {
    start: [f32; 2],
    end: [f32; 2],
    from: String,
    to: String,
}
#[derive(Debug, Serialize, Clone, PartialEq)]
pub(super) struct Transform {
    translate: [f32; 2],
    degrees: f32,
    scale: [f32; 2],
}
#[derive(Debug, Default, Serialize, Clone, PartialEq)]
pub(super) struct Effects {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_clip: Option<ruvue_view::binary::BackgroundClip>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<Box<super::motion::data::CssPlan>>,
    pub overlay: Option<Stops>,
    pub mask: Option<[[f32; 2]; 4]>,
    pub opacity: Option<f32>,
    pub z: Option<i32>,
    pub gradient: Option<Gradient>,
    pub layer_background: Option<ruvue_view::binary::LayerFill>,
    pub underlays: Vec<ruvue_view::binary::LayerFill>,
    pub composite: ruvue_view::binary::Composite,
    pub clip_polygon: Vec<[f32; 2]>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub empty_clip: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip_inset: Option<[[f32; 2]; 4]>,
    pub layer_mask: Option<ruvue_view::binary::LayerFill>,
    pub transform: Option<Transform>,
    pub opacity_ns: u64,
    pub transform_ns: u64,
    pub height_ns: u64,
    pub width_ns: u64,
    border_ns: u64,
    color_ns: u64,
    easing: [Option<[f32; 4]>; 7],
}
impl Effects {
    pub fn emit(&self, ink: &str) -> String {
        let gradient = self.gradient.as_ref().map_or("None".into(), |g| {
            format!(
                "Some(ui::LinearGradient{{start:{:?},end:{:?},from:{},to:{}}})",
                g.start, g.end, g.from, g.to
            )
        });
        let transform = self.transform.as_ref().map_or_else(
            || "ui::Affine::default()".to_string(),
            |m| {
                format!(
                    "ui::Affine{{translate:{:?},degrees:{:?},scale:{:?}}}",
                    m.translate, m.degrees, m.scale
                )
            },
        );
        let curves = self
            .easing
            .map(|c| match c {
                None => "ui::Easing::Linear".to_owned(),
                Some([x, y, u, v]) => format!("ui::Easing::CubicBezier({x:?},{y:?},{u:?},{v:?})"),
            })
            .join(",");
        format!(
            "Effects{{background_clip:{},clip_polygon:vec!{:?},empty_clip:{},clip_inset:{:?},text_fill:None,layers:css_layers({},{},{}),plan:{},ink:{ink},border_ns:{},color_ns:{},overlay:{:?},mask:{:?},easing:[{curves}],opacity:{:?},z:{:?},gradient:{gradient},transform:{transform},opacity_ns:{},transform_ns:{},height_ns:{},width_ns:{}}}",
            match self.background_clip {
                None => "None",
                Some(ruvue_view::binary::BackgroundClip::Padding) => "Some(false)",
                Some(ruvue_view::binary::BackgroundClip::Content) => "Some(true)",
            },
            self.clip_polygon,
            self.empty_clip,
            self.clip_inset,
            super::layers::backgrounds(&self.layer_background, &self.underlays),
            super::layers::emit(&self.layer_mask),
            super::composite::emit(&self.composite),
            self.motion
                .as_deref()
                .map_or_else(|| "None".into(), |p| p.emit()),
            self.border_ns,
            self.color_ns,
            self.overlay,
            self.mask,
            self.opacity.unwrap_or(1.),
            self.z,
            self.opacity_ns,
            self.transform_ns,
            self.height_ns,
            self.width_ns
        )
    }
    // Measured sizes and old renderers use per-property clocks. Rebuild
    // those clocks after longhands or extended shorthand override a row.
    pub fn project_transitions(&mut self, panel: bool) -> u64 {
        let _ = self.transition("none", panel);
        let mut durations = [0; 7];
        if let Some(plan) = &self.motion {
            for row in &plan.transitions {
                let i = match row.name.as_str() {
                    "opacity" => 0,
                    "transform" => 1,
                    "height" if panel => 2,
                    "width" if panel => 3,
                    "background-color" if panel => 4,
                    "border-color" if panel => 5,
                    "color" => 6,
                    "all" => {
                        // The native track resolver handles wildcard matching.
                        durations.fill(0);
                        self.easing.fill(None);
                        continue;
                    }
                    _ => continue,
                };
                durations[i] = if row.delay == 0 { row.duration } else { 0 };
                self.easing[i] = row.easing;
            }
        }
        let background;
        [
            self.opacity_ns,
            self.transform_ns,
            self.height_ns,
            self.width_ns,
            background,
            self.border_ns,
            self.color_ns,
        ] = durations;
        background
    }

    pub fn transition(&mut self, v: &str, panel: bool) -> Option<u64> {
        self.opacity_ns = 0;
        self.transform_ns = 0;
        self.height_ns = 0;
        self.width_ns = 0;
        self.border_ns = 0;
        self.color_ns = 0;
        self.easing = [None; 7];
        let mut color = 0;
        if v == "none" {
            return Some(0);
        }
        let mut parser = Parser::new(v);
        parser
            .parse_comma_separated(|item| {
                let invalid = ParseError::<()>::unexpected_token;
                let key = item.expect_ident_cloned()?;
                let ms = match item.next()? {
                    Token::Dimension { value, unit, .. } if unit.eq_ignore_ascii_case("ms") => {
                        *value
                    }
                    Token::Dimension { value, unit, .. } if unit.eq_ignore_ascii_case("s") => {
                        *value * 1000.
                    }
                    _ => return Err(invalid()),
                };
                if !(0.0..u32::MAX as f32).contains(&ms) {
                    return Err(invalid());
                }
                let curve = if item.is_exhausted() {
                    None
                } else {
                    timing(item)?
                };
                let (dest, track) = match key.as_ref() {
                    "width" if panel => (&mut self.width_ns, Some(3)),
                    "height" if panel => (&mut self.height_ns, Some(2)),
                    "opacity" => (&mut self.opacity_ns, Some(0)),
                    "transform" => (&mut self.transform_ns, Some(1)),
                    "background-color" if panel => (&mut color, Some(4)),
                    "border-color" if panel => (&mut self.border_ns, Some(5)),
                    "color" => (&mut self.color_ns, Some(6)),
                    _ => return Err(invalid()),
                };
                // A positive submillisecond transition still has an initial frame.
                *dest = if ms == 0.0 {
                    0
                } else {
                    (f64::from(ms) * 1_000_000.0).round().max(1.0) as u64
                };
                if let Some(i) = track {
                    self.easing[i] = curve;
                }
                Ok(())
            })
            .ok()?;
        Some(color)
    }
}
type Stops = ([f32; 2], [f32; 2], [(f32, u32); 3]);
pub(super) fn overlay(v: &str, dark: bool) -> Option<Stops> {
    let mut p = Parser::new(v.strip_prefix("linear-gradient(")?.strip_suffix(')')?);
    let (start, end) = if p.try_parse(|q| q.expect_ident_matching("to")).is_ok() {
        let axis = match &**p.expect_ident().ok()? {
            "right" => ([0., 0.], [1., 0.]),
            "left" => ([1., 0.], [0., 0.]),
            "bottom" => ([0., 0.], [0., 1.]),
            "top" => ([0., 1.], [0., 0.]),
            _ => return None,
        };
        p.expect_comma().ok()?;
        axis
    } else {
        ([0., 0.], [0., 1.])
    };
    let mut stops = [(0., 0); 3];
    for (index, stop) in stops.iter_mut().enumerate() {
        if index > 0 {
            p.expect_comma().ok()?;
        }
        let ([r, g, b], alpha) = super::perceptual::parse_rgba_stop(&mut p, Some(dark)).ok()?;
        *stop = (
            p.try_parse(|q| q.expect_percentage())
                .unwrap_or(index as f32 * 0.5),
            u32::from_be_bytes([r, g, b, (alpha * 255.).round() as u8]),
        );
    }
    (p.is_exhausted() && stops[0].0 == 0. && stops[2].0 == 1. && stops[1].0 > 0. && stops[1].0 < 1.)
        .then_some((start, end, stops))
}

pub(super) fn gradient(v: &str) -> Option<Gradient> {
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
    parts.next().is_none().then_some(Gradient {
        start,
        end,
        from,
        to,
    })
}
fn mask_coordinate(p: &mut Parser<'_>) -> Result<[f32; 2], ParseError<()>> {
    p.skip_whitespace();
    let start = p.position();
    if matches!(p.next()?, Token::Function(_)) {
        p.parse_nested_block(|inner| -> Result<(), ParseError<()>> {
            while inner.next().is_ok() {}
            Ok(())
        })?;
    }
    let length =
        super::values::measure(p.slice_from(start)).ok_or_else(ParseError::unexpected_token)?;
    if length.vw != 0. || length.vh != 0. {
        return Err(ParseError::unexpected_token());
    }
    Ok([length.percent, length.px])
}

#[test]
fn circle_mask_keeps_relative_center_until_layout() {
    for (pos, x, dx) in [
        ("calc(100% - 5px) calc(100% - 5px)", 1., -5.),
        ("5px calc(100% - 5px)", 0., 5.),
        ("25% calc(100% - 5px)", 0.25, 0.),
        ("right 5px bottom 5px", 1., -5.),
    ] {
        let css = format!("radial-gradient(circle at {pos}, transparent 5.75px, white 6.25px)");
        assert_eq!(
            radial_mask(&css),
            Some([[x, 1.], [dx, -5.], [5.75, 6.25], [0., 1.]])
        );
    }
    for pos in ["4px", "5vw 5px", "50% 5px 1px", "calc(50% - 2deg) 3px"] {
        assert!(
            radial_mask(&format!(
                "radial-gradient(circle at {pos}, transparent 1px, white 2px)"
            ))
            .is_none()
        );
    }
}

pub(super) fn radial_mask(v: &str) -> Option<[[f32; 2]; 4]> {
    let mut parser = Parser::new(v);
    parser.expect_function_matching("radial-gradient").ok()?;
    let mask = parser
        .parse_nested_block(|p| {
            let invalid = ParseError::<()>::unexpected_token;
            p.expect_ident_matching("circle")?;
            let mut center = [0.5; 2];
            let mut offset = [0.; 2];
            if p.try_parse(|p| p.expect_ident_matching("at")).is_ok()
                && p.try_parse(|p| p.expect_ident_matching("center")).is_err()
            {
                if let Ok([x, dx]) = p.try_parse(mask_coordinate) {
                    let [y, dy] = mask_coordinate(p)?;
                    center = [x, y];
                    offset = [dx, dy];
                } else {
                    let mut seen = [false; 2];
                    for _ in 0..2 {
                        let (axis, end) = match p.expect_ident()?.as_ref() {
                            "left" => (0, false),
                            "right" => (0, true),
                            "top" => (1, false),
                            "bottom" => (1, true),
                            _ => return Err(invalid()),
                        };
                        if seen[axis] {
                            return Err(invalid());
                        }
                        seen[axis] = true;
                        center[axis] = if end { 1. } else { 0. };
                        let distance = scalar(p, "px")?;
                        offset[axis] = if end { -distance } else { distance };
                    }
                }
            }
            let mut radii = [0.; 2];
            let mut alpha = [0.; 2];
            for i in 0..2 {
                p.expect_comma()?;
                alpha[i] = super::perceptual::parse_rgba_stop(p, None)?.1;
                radii[i] = scalar(p, "px")?;
            }
            if radii[0] < 0. || radii[1] <= radii[0] {
                return Err(invalid());
            }
            Ok([center, offset, radii, alpha])
        })
        .ok()?;
    parser.is_exhausted().then_some(mask)
}

pub(super) fn timing(p: &mut Parser<'_>) -> Result<Option<[f32; 4]>, ParseError<()>> {
    let invalid = ParseError::<()>::unexpected_token;
    if let Ok(name) = p.try_parse(|p| p.expect_ident_cloned()) {
        return Ok(match name.as_ref() {
            "linear" => None,
            "ease" => Some([0.25, 0.1, 0.25, 1.]),
            "ease-in" => Some([0.42, 0., 1., 1.]),
            "ease-out" => Some([0., 0., 0.58, 1.]),
            "ease-in-out" => Some([0.42, 0., 0.58, 1.]),
            _ => return Err(invalid()),
        });
    }
    p.expect_function_matching("cubic-bezier")?;
    p.parse_nested_block(|p| {
        let points: [f32; 4] = p
            .parse_comma_separated(|p| scalar(p, ""))?
            .try_into()
            .map_err(|_| invalid())?;
        if !(0.0..=1.0).contains(&points[0]) || !(0.0..=1.0).contains(&points[2]) {
            return Err(invalid());
        }
        Ok(Some(points))
    })
}
fn scalar(p: &mut Parser<'_>, unit: &str) -> Result<f32, ParseError<()>> {
    match p.next()? {
        Token::Percentage { unit_value, .. } if unit.is_empty() && unit_value.is_finite() => {
            Ok(*unit_value)
        }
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
pub(super) fn translation(v: &str) -> Option<[f32; 2]> {
    if v.eq_ignore_ascii_case("none") {
        return Some([0.; 2]);
    }
    let mut p = Parser::new(v);
    let x = scalar(&mut p, "px").ok()?;
    let y = if p.is_exhausted() {
        0.
    } else {
        scalar(&mut p, "px").ok()?
    };
    p.expect_exhausted().ok()?;
    Some([x, y])
}

pub(super) fn rotation(v: &str) -> Option<f32> {
    if v == "none" {
        return Some(0.);
    }
    let mut p = Parser::new(v);
    let _ = p.try_parse(|q| q.expect_ident_matching("z"));
    p.parse_entirely(|q| scalar(q, "deg")).ok()
}
pub(super) fn scaling(v: &str) -> Option<[f32; 2]> {
    if v == "none" {
        return Some([1.; 2]);
    }
    let mut p = Parser::new(v);
    let x = scalar(&mut p, "").ok()?;
    let y = if p.is_exhausted() {
        x
    } else {
        scalar(&mut p, "").ok()?
    };
    p.expect_exhausted().ok()?;
    Some([x, y])
}
impl Effects {
    // CSS composes T R S before the transform list. Ruvue can only encode
    // matrices with orthogonal columns in Ruvis's translation/rotation/scale.
    pub(super) fn compose(&mut self, delta: [f32; 2], angle: f32, scale: [f32; 2]) -> Option<()> {
        if delta == [0.; 2] && angle == 0. && scale == [1.; 2] {
            return Some(());
        }
        // An ordered list owns the local matrix. Keep the independent
        // properties on that same plan instead of writing a second affine.
        if let Some(plan) = &mut self.motion
            && plan.base.iter().any(|(key, _)| key == "transform")
        {
            use super::motion::data::CssValue;
            if delta != [0.; 2] {
                plan.base.push((
                    "translate".into(),
                    CssValue::Position(delta.map(|px| [px, 0.])),
                ));
            }
            if angle != 0. {
                plan.base
                    .push(("rotate".into(), CssValue::Scalar(angle.to_radians())));
            }
            if scale != [1.; 2] {
                plan.base.push(("scale".into(), CssValue::Pair(scale)));
            }
            return Some(());
        }
        let mut t = self.transform.clone().unwrap_or(Transform {
            translate: [0.; 2],
            degrees: 0.,
            scale: [1.; 2],
        });
        let [sx, sy] = scale;
        let [x, y] = [t.translate[0] * sx, t.translate[1] * sy];
        let (sin, cos) = angle.to_radians().sin_cos();
        t.translate = [delta[0] + x * cos - y * sin, delta[1] + x * sin + y * cos];
        let axes = if sx == sy || t.degrees % 180. == 0. {
            scale
        } else if t.degrees % 90. == 0. {
            [sy, sx]
        } else if sx == -sy {
            t.degrees = -t.degrees;
            scale
        } else {
            return None;
        };
        t.degrees += angle;
        t.scale[0] *= axes[0];
        t.scale[1] *= axes[1];
        if !t.degrees.is_finite() || !t.scale.iter().chain(&t.translate).all(|x| x.is_finite()) {
            return None;
        }
        self.transform = Some(t);
        Some(())
    }
}

pub(super) fn transform(v: &str) -> Option<Transform> {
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
            "scale" | "scaleX" | "scaleY" => (3, ""),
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
                "scaleX" => scale[0] = x,
                "scaleY" => scale[1] = x,
                _ => scale = [x, second(x)?],
            }
            Ok::<_, ParseError<()>>(())
        })
        .ok()?;
    }
    (order > 0).then_some(Transform {
        translate,
        degrees,
        scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_keep_fractional_alpha_and_gradients_quantize_once() {
        let mask = radial_mask("radial-gradient(circle, rgba(1,2,3,.125) 1px, white 2px)").unwrap();
        assert_eq!(mask[3], [0.125, 1.]);
        let gradient = "linear-gradient(transparent, light-dark(white, rgba(1,2,3,.125)), black)";
        assert_eq!(overlay(gradient, true).unwrap().2[1].1, 0x01020320);
        assert_eq!(overlay(gradient, false).unwrap().2[1].1, 0xffffffff);
    }

    #[test]
    fn independent_color_tracks() {
        let mut fx = Effects::default();
        let css = "color 0.2s ease, border-color 50ms linear, background-color 100ms cubic-bezier(.33,0,.67,1)";
        assert_eq!(fx.transition(css, true), Some(100_000_000));
        assert_eq!((fx.border_ns, fx.color_ns), (50_000_000, 200_000_000));
        assert_eq!(fx.easing[4], Some([0.33, 0., 0.67, 1.]));
        assert_eq!(fx.easing[5], None);
        assert_eq!(fx.easing[6], Some([0.25, 0.1, 0.25, 1.]));
        assert_eq!(fx.transition("none", true), Some(0));
        assert_eq!(fx, Effects::default());
    }

    #[test]
    fn preserve_fractional_transition_durations() {
        let mut effects = Effects::default();
        assert_eq!(effects.transition("transform 0.01ms, opacity 0ms, height 0.00001s, width 1.5ms, background-color 0.01ms", true), Some(10_000));
        assert_eq!(effects.transform_ns, 10_000);
        assert_eq!(effects.opacity_ns, 0);
        assert_eq!(effects.height_ns, 10_000);
        assert_eq!(effects.width_ns, 1_500_000);
    }

    #[test]
    fn height_transition_tracks_are_independent_and_reset() {
        let mut effects = Effects::default();
        assert_eq!(
            effects.transition("height 0.2s linear, opacity 60ms, transform 150ms", true),
            Some(0)
        );
        assert_eq!(effects.height_ns, 200_000_000);
        assert_eq!(effects.opacity_ns, 60_000_000);
        assert_eq!(effects.transform_ns, 150_000_000);
        assert_eq!(effects.transition("width 300ms ease, height 200ms cubic-bezier(.8, 0, .2, 1), transform 0.2s ease-out, opacity 100ms linear",true),Some(0));
        assert_eq!(
            effects.easing,
            [
                None,
                Some([0., 0., 0.58, 1.]),
                Some([0.8, 0., 0.2, 1.]),
                Some([0.25, 0.1, 0.25, 1.]),
                None,
                None,
                None
            ]
        );
        assert_eq!(effects.width_ns, 300_000_000);
        assert_eq!(effects.transition("none", true), Some(0));
        assert_eq!(effects, Effects::default());
        for invalid in [
            "height -1ms",
            "height 10ms linear 1s",
            "height NaNms",
            "height 20ms unknown",
            "height 50ms cubic-bezier(-1,0,.3,1)",
            "height 50ms cubic-bezier(.2,0,1.2,1)",
            "height 50ms cubic-bezier(0,1,0)",
        ] {
            assert!(effects.transition(invalid, true).is_none(), "{invalid}");
        }
        assert!(effects.transition("height 20ms", false).is_none());
    }
}

#[test]
fn three_stop_gradient_defaults() {
    let implicit = overlay(
        "linear-gradient(transparent, rgba(0,0,0,.05) 40%, black)",
        false,
    )
    .unwrap();
    assert_eq!(
        implicit,
        overlay(
            "linear-gradient(to bottom, transparent 0%, rgba(0,0,0,.05) 40%, black 100%)",
            false
        )
        .unwrap()
    );
    assert_eq!(
        overlay("linear-gradient(to left, red, green, blue)", false)
            .unwrap()
            .2[1]
            .0,
        0.5
    );
    assert!(overlay("linear-gradient(red 15%,green,blue)", false).is_none());
    assert!(overlay("linear-gradient(red,green 20px,blue)", false).is_none());
}
