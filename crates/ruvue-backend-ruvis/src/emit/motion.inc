fn css_gradient_dither(scene: &mut Scene, h: Handle) -> Result<(), ui::Error> {
    scene.set_gradient_dither(h, true)
}

fn css_compositor_opacity() -> bool {
    static COMPOSITE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *COMPOSITE.get_or_init(|| std::env::var("RUVUE_ANIMATED_OPACITY").as_deref() != Ok("native"))
}
use ui::{MotionProperty as CssProp, MotionValue as CssNative};
// Propagate only the inherited ink channel. A container cannot drive a
// text track on its own panel or inherit unrelated geometry from its parent.
fn css_foreground(
    plan: &mut Option<std::sync::Arc<CssPlan>>,
    parent: Option<&CssPlan>,
    text: bool,
    ink: ui::Ink,
) -> Option<std::sync::Arc<CssPlan>> {
    use std::sync::Arc;
    if parent.is_none()
        && plan.as_ref().is_none_or(|p| {
            !p.animations
                .iter()
                .any(|a| a.tracks.iter().any(|(k, _)| k == "color"))
                && !p
                    .transitions
                    .iter()
                    .any(|t| t.name == "color" || t.name == "all")
        })
    {
        return None;
    }
    let p = Arc::make_mut(plan.get_or_insert_with(Default::default));
    let mut child = CssPlan::default();
    for a in &mut p.animations {
        let tracks: Vec<_> = a
            .tracks
            .iter()
            .filter(|(k, _)| k == "color")
            .cloned()
            .collect();
        if !tracks.is_empty() {
            child.animations.push(CssPlayer {
                timing: a.timing.clone(),
                tracks,
            });
        }
        if !text {
            a.tracks.retain(|(k, _)| k != "color");
        }
    }
    p.animations.retain(|a| !a.tracks.is_empty());
    if child.animations.is_empty()
        && let Some(parent) = parent
    {
        child.animations = parent.animations.clone();
        if text {
            p.animations.extend(child.animations.iter().cloned());
        }
    }
    if let Some(t) = p
        .transitions
        .iter()
        .rev()
        .find(|t| t.name == "color" || t.name == "all")
    {
        child.transitions.push(CssTiming {
            name: "color".into(),
            ..t.clone()
        });
    } else if let Some(parent) = parent {
        child.transitions = parent.transitions.clone();
        if text {
            p.transitions.extend(child.transitions.iter().cloned());
        }
    }
    if text && !p.base.iter().any(|(k, _)| k == "color") {
        let rgba = match ink {
            ui::Ink::Rgb(c) => (c << 8) | 255,
            ui::Ink::Rgba(c) => c,
            _ => return None,
        };
        p.base.push(("color".into(), CssValue::Ink(rgba)));
    }
    if text { None } else { Some(Arc::new(child)) }
}
fn css_property(key: &str) -> CssProp {
    use CssProp::*;
    match key {
        "opacity" => Opacity,
        "translate" => Translate,
        "rotate" => Rotate,
        "scale" => Scale,
        "transform" => Transform,
        "transform-origin" => Origin,
        "background-color" => Background,
        "color" => Color,
        "border-color" => BorderColor,
        "background-image" => Gradient,
        "box-shadow" => Shadow,
        "border-radius" => Radius,
        "width" => Width,
        "height" => Height,
        // @max_height_channel
        "left" => Left,
        "top" => Top,
        "right" => Right,
        "bottom" => Bottom,
        "column-gap" => ColumnGap,
        "row-gap" => RowGap,
        "padding" => Padding,
        "margin" => Margin,
        "margin-left" => MarginLeft,
        "margin-top" => MarginTop,
        "margin-right" => MarginRight,
        "margin-bottom" => MarginBottom,
        "padding-left" => PaddingLeft,
        "padding-top" => PaddingTop,
        "padding-right" => PaddingRight,
        "padding-bottom" => PaddingBottom,
        "d" => Path,
        "offset-distance" => OffsetPath,
        _ => unreachable!("unknown computed motion channel {key}"),
    }
}
fn css_length([px, fraction]: [f32; 2]) -> ui::MotionLength {
    ui::MotionLength { px, fraction }
}
fn css_path(p: &CssPath) -> ui::MotionPath {
    ui::MotionPath {
        start: p.start,
        cubics: p.cubics.clone(),
        closed: p.closed,
    }
}
fn css_native_value(v: &CssValue, [width,height]: [f32;2]) -> CssNative {
    use CssNative::*;
    use ui::MotionTransform as T;
    let resolve_axis = |[px, fraction, vw, vh]: [f32; 4]| {
        css_length([px + width * vw + height * vh, fraction])
    };
    match v {
        CssValue::Scalar(n) => Scalar(*n),
        CssValue::Pair(p) => Pair(*p),
        CssValue::Position(p) => Position(p.map(css_length)),
        CssValue::Length(l) => Length(css_length(*l)),
        CssValue::Transform(ops) => Transform(
            ops.iter()
                .map(|op| match op {
                    CssOp::Translate(p) => T::Translate(p.map(css_length)),
                    CssOp::ViewportTranslate(p) => T::Translate(p.map(resolve_axis)),
                    CssOp::Translate3d(p) => T::Translate3d(p.map(resolve_axis)),
                    CssOp::Rotate(a) => T::Rotate(*a),
                    CssOp::Scale(s) => T::Scale(*s),
                    CssOp::Matrix(m) => T::Matrix(*m),
                })
                .collect(),
        ),
        CssValue::Gradient(start, end, stops) => DiscreteGradient(ui::BackgroundGradient {
            start: *start,
            end: *end,
            stops: stops.map(|(p, c)| (p, ui::Ink::Rgba(c))),
        }),
        CssValue::BorderColors(cs) => BorderColors(cs.map(ui::Ink::Rgba)),
        CssValue::Ink(c) => Ink(ui::Ink::Rgba(*c)),
        CssValue::Shadows(s) => Shadows(
            s.iter()
                .map(|&([x, y, blur, spread], c)| ui::Shadow {
                    x,
                    y,
                    blur,
                    spread,
                    color: ui::Ink::Rgba(c),
                })
                .collect(),
        ),
        CssValue::Travel(p, d, r) => OffsetPath(css_path(p), *d, *r),
        CssValue::Path(p, c) => Path(p.iter().map(css_path).collect(), ui::Ink::Rgba(*c)),
    }
}
fn css_default(p: CssProp) -> Option<CssNative> {
    use CssProp::*;
    Some(match p {
        Opacity => CssNative::Scalar(1.),
        Rotate | Radius => CssNative::Scalar(0.),
        Scale => CssNative::Pair([1.; 2]),
        Transform => CssNative::Transform(vec![]),
        Translate => CssNative::Position([css_length([0.; 2]); 2]),
        Origin => CssNative::Position([css_length([0., 0.5]); 2]),
        Background => CssNative::Ink(ui::Ink::Rgba(0)),
        Shadow => CssNative::Shadows(vec![]),
        /* @max_height_default */ Width | Height | Left | Right | Top | Bottom | Gradient | Path | OffsetPath | Color
        | BorderColor => return None,
        _ => CssNative::Length(css_length([0.; 2])),
    })
}
fn css_curve(c: Option<[f32; 4]>) -> ui::Easing {
    c.map_or(ui::Easing::Linear, |[a, b, c, d]| {
        ui::Easing::CubicBezier(a, b, c, d)
    })
}
fn css_timing(t: &CssTiming, layer: u32) -> ui::MotionTiming {
    use ui::{MotionDirection as D, MotionFill as F};
    ui::MotionTiming {
        duration: std::time::Duration::from_nanos(t.duration),
        delay_ns: t.delay,
        iterations: t.iterations.unwrap_or(f64::INFINITY),
        layer,
        direction: match t.direction.as_str() {
            "reverse" => D::Reverse,
            "alternate" => D::Alternate,
            "alternate-reverse" => D::AlternateReverse,
            _ => D::Normal,
        },
        fill: match t.fill.as_str() {
            "both" => F::Both,
            "forwards" => F::Forwards,
            "backwards" => F::Backwards,
            _ => F::None,
        },
    }
}
fn css_track(property: CssProp, mut frames: Vec<ui::MotionKey>) -> ui::MotionTrack {
    use ui::MotionTransform as T;
    let mut ops = vec![];
    let mut count = 0;
    for k in &frames {
        match &k.value {
            CssNative::Transform(l) if l.len() > ops.len() => ops = l.clone(),
            CssNative::Shadows(s) => count = count.max(s.len()),
            _ => (),
        }
    }
    for k in &mut frames {
        match &mut k.value {
            CssNative::Transform(l) => {
                for op in ops.iter().skip(l.len()) {
                    l.push(match op {
                        T::Translate(_) => T::Translate([css_length([0.; 2]); 2]),
                        T::Translate3d(_) => T::Translate3d([css_length([0.; 2]); 2]),
                        T::Scale(_) => T::Scale([1.; 2]),
                        T::Rotate(_) => T::Rotate(0.),
                        T::Matrix(_) => T::Matrix([1., 0., 0., 1., 0., 0.]),
                    })
                }
            }
            CssNative::Shadows(s) => s.resize(
                count,
                ui::Shadow {
                    color: ui::Ink::Rgba(0),
                    ..Default::default()
                },
            ),
            _ => (),
        }
    }
    ui::MotionTrack { property, frames }
}
struct CssTransition {
    id: ui::ClockId,
    reverse: CssNative,
    factor: f64,
}
#[derive(Default)]
struct CssClocks {
    previous: Option<CssPlan>,
    players: Vec<ui::ClockId>,
    running: BTreeMap<CssProp, CssTransition>,
}
impl CssClocks {
    fn apply(
        &mut self,
        scene: &mut Scene,
        h: Handle,
        plan: Option<&CssPlan>,
        entering:bool,
        paint: Option<ui::Ink>,
    ) -> Result<(), ui::Error> {
        if !(/* @max_height_supported */ false) && plan.is_some_and(|spec|
            spec.transitions.iter().any(|t|t.name=="max-height")
            || spec.animations.iter().any(|a|a.tracks.iter().any(|(name,_)|name=="max-height"))
            || spec.starting.iter().any(|(name,_)|name=="max-height")
            || spec.base.iter().any(|(name,_)|name=="max-height") && spec.transitions.iter().any(|t|t.name=="all")
        ){ return Err(ui::Error::Invalid); }
        if self.previous.as_ref() == plan {
            return Ok(());
        }
        if self.previous.is_none() {
            scene.set_compositor_opacity(h, css_compositor_opacity())?;
        }
        let viewport = scene.logical_size();
        let css_value = |value:&CssValue| css_native_value(value,viewport);
        let before = self.previous.take();
        let empty = CssPlan::default();
        let old = before.as_ref().unwrap_or(&empty);
        let next = plan.unwrap_or(&empty);
        let base = |spec: &CssPlan, p| {
            spec.base
                .iter()
                .find(|(k, _)| css_property(k) == p)
                .map(|(_, v)| css_value(v))
                .or_else(|| css_default(p))
        };
        let mut channels = BTreeSet::new();
        for spec in [old, next] {
            for (k, _) in &spec.base {
                if matches!(
                    k.as_str(),
                    "translate"
                        | "rotate"
                        | "scale"
                        | "transform"
                        | "transform-origin"
                        | "d"
                        | "offset-distance"
                ) || [old, next].iter().any(|s| {
                    s.transitions
                        .iter()
                        .any(|t| t.name == "all" || t.name == *k)
                }) {
                    channels.insert(css_property(k));
                }
            }
            for a in &spec.animations {
                for (k, _) in &a.tracks {
                    channels.insert(css_property(k));
                }
            }
        }
        if entering {
            channels.extend(next.starting.iter().map(|(name,_)|css_property(name)));
        }
        for p in channels {
            let initial=if entering {next.starting.iter().find(|(k,_)|css_property(k)==p).map(|(_,v)|css_value(v))} else {None};
            let has_previous=before.is_some() || initial.is_some();
            // A transition declaration alone must not repaint static style
            // (in particular, border/shadow shorthands and inherited ink).
            if !has_previous
                && !matches!(
                    p,
                    CssProp::Transform
                        | CssProp::Translate
                        | CssProp::Rotate
                        | CssProp::Scale
                        | CssProp::OffsetPath
                        | CssProp::Origin
                        | CssProp::Path
                )
            {
                continue;
            }
            let from = initial.or_else(||base(old, p));
            // A static variant may no longer need a plan. Restore its
            // computed paint when the preceding animation is retired.
            let to = if matches!(p, CssProp::Background | CssProp::Color)
                && !next.base.iter().any(|(key, _)| css_property(key) == p)
            {
                paint.map(CssNative::Ink).or_else(|| css_default(p))
            } else {
                base(next, p)
            };
            let timing = next
                .transitions
                .iter()
                .rev()
                .find(|t| t.name == "all" || css_property(&t.name) == p)
                // CSS background-image flips in keyframes. Normal transitions
                // do not start for discrete properties, even under "all".
                .filter(|_| p != CssProp::Gradient);
            if from == to
                && before.is_some()
                && (timing.is_some() || !self.running.contains_key(&p))
            {
                continue;
            }
            let mut factor = 1.;
            let mut start = from.clone();
            if let Some(active) = self.running.remove(&p) {
                if let Some(s) = scene.sample_motion(active.id) {
                    if s.phase != ui::MotionPhase::After {
                        let k = &s.tracks[0];
                        if Some(&active.reverse) == to.as_ref() {
                            factor = (k.eased * active.factor + 1. - active.factor).abs().min(1.)
                        }
                        start = Some(k.value.clone());
                    }
                }
                scene.cancel_motion(active.id, ui::MotionCancel::Restore);
            }
            if matches!(
                p,
                CssProp::Transform
                    | CssProp::Scale
                    | CssProp::Origin
                    | CssProp::Rotate
                    | CssProp::Translate
                    | CssProp::OffsetPath
            ) && !next.base.iter().any(|(k, _)| css_property(k) == p)
            {
                scene.clear_motion_transform(h, p)?;
                if timing.is_none() {
                    continue;
                }
            }
            let Some(to) = to else { continue };
            match (p, scene.properties(h)?.0) {
                (CssProp::Color, Visual::Text(..))
                | (CssProp::Background, Visual::Panel(..) | Visual::Empty) => (),
                (CssProp::Color | CssProp::Background, _) => continue,
                _ => (),
            }
            scene.set_motion_base(h, p, to.clone())?;
            if let (Some(t), Some(start), Some(reverse)) = (timing, start, from) {
                if !has_previous || start == to || t.duration as i128 + t.delay as i128 <= 0 {
                    continue;
                }
                let mut time = css_timing(t, u32::MAX);
                time.fill = ui::MotionFill::Backwards;
                time.duration = time.duration.mul_f64(factor);
                if time.delay_ns < 0 {
                    time.delay_ns = (time.delay_ns as f64 * factor).round() as i64
                }
                let frames = vec![
                    ui::MotionKey {
                        offset: 0.,
                        value: start,
                        easing: css_curve(t.easing),
                    },
                    ui::MotionKey {
                        offset: 1.,
                        value: to,
                        easing: ui::Easing::Linear,
                    },
                ];
                let id = scene.play_motion(h, &[css_track(p, frames)], time)?;
                self.running.insert(
                    p,
                    CssTransition {
                        id,
                        reverse,
                        factor,
                    },
                );
            }
        }
        let prior = std::mem::take(&mut self.players);
        // Match repeated names from the right. Move players that change
        // layer out of the way before writing to a currently occupied layer.
        let mut matches = vec![None; next.animations.len()];
        let mut taken = vec![false; prior.len()];
        for (i, a) in next.animations.iter().enumerate().rev() {
            if let Some(j) = (0..prior.len())
                .rev()
                .find(|&j| !taken[j] && old.animations[j].timing.name == a.timing.name)
            {
                matches[i] = Some(j);
                taken[j] = true;
            }
        }
        for (i, &id) in prior.iter().enumerate() {
            if !taken[i] {
                scene.cancel_motion(id, ui::MotionCancel::Restore);
                if std::env::var_os("RUVUE_MOTION_AUDIT").is_some() {
                    eprintln!(
                        "motion removed={id:?} sampled={}",
                        scene.sample_motion(id).is_some()
                    );
                }
            }
        }
        let mut batches = Vec::new();
        for (i, a) in next.animations.iter().enumerate() {
            let mut tracks = vec![];
            for (name, keys) in &a.tracks {
                let p = css_property(name);
                let mut frames = vec![];
                for key in keys {
                    let value = key
                        .value
                        .as_ref()
                        .map(css_value)
                        .or_else(|| base(next, p))
                        .or_else(|| scene.motion_base(h, p))
                        .ok_or(ui::Error::Invalid)?;
                    // An omitted endpoint can come from the renderer's
                    // continuous base gradient. Give both ends CSS semantics.
                    let value = match value {
                        CssNative::Gradient(g) => CssNative::DiscreteGradient(g),
                        other => other,
                    };
                    frames.push(ui::MotionKey {
                        offset: key.offset,
                        value,
                        easing: css_curve(key.easing),
                    });
                }
                tracks.push(css_track(p, frames));
            }
            if let Some(j) = matches[i]
                && i != j
            {
                scene.update_motion(
                    prior[j],
                    &tracks,
                    css_timing(&a.timing, u32::MAX - 1 - i as u32),
                )?;
            }
            batches.push(tracks);
        }
        for (i, (a, tracks)) in next.animations.iter().zip(batches).enumerate() {
            let time = css_timing(&a.timing, i as u32);
            let id = if let Some(j) = matches[i] {
                let id = prior[j];
                scene.update_motion(id, &tracks, time)?;
                id
            } else {
                scene.play_motion(h, &tracks, time)?
            };
            if a.timing.paused || matches[i].is_some_and(|j| old.animations[j].timing.paused) {
                scene.pause_motion(id, a.timing.paused)?;
            }
            if std::env::var_os("RUVUE_MOTION_AUDIT").is_some()
                && let Some(s) = scene.sample_motion(id)
            {
                eprintln!(
                    "motion name={} layer={} id={:?} elapsed_ns={} paused={}",
                    a.timing.name,
                    i,
                    id,
                    s.elapsed.as_nanos(),
                    a.timing.paused
                );
            }
            self.players.push(id)
        }
        self.previous = plan.cloned();
        Ok(())
    }
}

fn css_batch<T>(scene: &mut Scene, update: impl FnOnce(&mut Scene) -> T) -> T {
    // Do not override the test runner's absolute time. Bind all updates
    // including any second focus pass to the same desktop instant.
    #[cfg(not(target_arch = "wasm32"))]
    if scene.clock_time().is_none() {
        scene.set_clock_time(Some(std::time::Instant::now()));
        let result = update(scene);
        scene.set_clock_time(None);
        return result;
    }
    update(scene)
}
