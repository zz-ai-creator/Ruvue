//! Resolve CSS motion at the same cascade boundary as the other computed values.
pub(super) mod data;
pub(super) mod emit;
mod timing;
mod value;
use super::{Error, Style, values};
use data::*;
use ruvue_compiler::{Declaration, Keyframes};
use std::collections::BTreeMap;
pub(super) use value::angle;

// The CSS document background is painted on the viewport. Keep its
// channels there exactly once, leaving layout and other paint on the source.
pub(super) fn partition_canvas(motion: &mut Option<Box<CssPlan>>, viewport: bool) {
    let Some(plan) = motion else { return };
    let keep = |key: &str| matches!(key, "background-color" | "background-image") == viewport;
    plan.base.retain(|(key, _)| keep(key));
    plan.transitions
        .retain(|t| t.name == "all" || keep(&t.name));
    for player in &mut plan.animations {
        player.tracks.retain(|(key, _)| keep(key));
    }
    plan.animations.retain(|a| !a.tracks.is_empty());
    if plan.animations.is_empty() && plan.base.is_empty() && plan.transitions.is_empty() {
        *motion = None;
    }
}

// Inherit computed timing columns and scoped definitions, never a parent's
// resolved paint values, clock identity or elapsed time.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct AnimationInput {
    list: timing::List,
    sets: std::sync::Arc<[Keyframes]>,
}
type Layer = (bool, usize);
struct Assignment {
    layer: Layer,
    column: Option<usize>,
    value: Option<AnimationInput>,
    revert_origin: bool,
}
#[derive(Default)]
pub(super) struct Cascade<'a> {
    history: Vec<Assignment>,
    transition: timing::List,
    pub(super) external_frames: Option<(&'a std::path::Path, &'a ruvue_compiler::CssWarnings)>,
    properties: BTreeMap<String, String>,
    has_transition: bool,
    ordered_transform: bool,
}
fn specific(key: &str) -> bool {
    matches!(
        key,
        "translate"
            | "rotate"
            | "scale"
            | "transform-origin"
            | "offset-path"
            | "offset-anchor"
            | "offset-rotate"
            | "offset-distance"
            | "d"
    )
}
fn longhands(key: &str) -> &[&str] {
    match key {
        "padding" => &[
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ],
        "margin" => &["margin-top", "margin-right", "margin-bottom", "margin-left"],
        "gap" => &["row-gap", "column-gap"],
        _ => &[],
    }
}
fn channel(key: &str) -> bool {
    specific(key)
        || matches!(
            key,
            "transform"
                | "opacity"
                | "color"
                | "background-color"
                | "background-image"
                | "border-color"
                | "box-shadow"
                | "width"
                | "height"
                | "left"
                | "top"
                | "right"
                | "bottom"
                | "row-gap"
                | "column-gap"
                | "border-radius"
                | "margin"
                | "padding"
                | "margin-left"
                | "margin-top"
                | "margin-bottom"
                | "margin-right"
                | "padding-left"
                | "padding-top"
                | "padding-right"
                | "padding-bottom"
        )
}
fn name(key: &str) -> &str {
    if key == "background" {
        "background-color"
    } else {
        key
    }
}
impl<'a> Cascade<'a> {
    fn animation_declaration(
        &mut self,
        d: &Declaration,
        v: &str,
        parent: Option<&Style>,
        layer: Layer,
    ) -> Option<()> {
        let column = timing::List::column(&d.name)?;
        let value = match v.trim().to_ascii_lowercase().as_str() {
            "inherit" => Some(
                parent
                    .and_then(|s| s.animation_input.as_deref())
                    .cloned()
                    .unwrap_or_default(),
            ),
            "initial" | "unset" => Some(AnimationInput::default()),
            "revert-layer" | "revert" => None,
            _ => {
                let mut input = AnimationInput::default();
                input.list.apply(&d.name, v)?;
                if column.is_none_or(|i| i == 0) {
                    input.sets = d.keyframes.as_deref().unwrap_or_default().into();
                }
                Some(input)
            }
        };
        self.history.push(Assignment {
            layer,
            column,
            value,
            revert_origin: v.trim().eq_ignore_ascii_case("revert"),
        });
        Some(())
    }

    // Resolve each longhand once, after sorting by layer and importance.
    // A rollback can expose another rollback in a lower layer.
    fn computed_animation(mut history: Vec<Assignment>) -> AnimationInput {
        if history.len() == 1 && history[0].column.is_none() {
            return history.pop().unwrap().value.unwrap_or_default();
        }
        let mut input = AnimationInput::default();
        for i in 0..8 {
            let mut skipped = std::collections::BTreeSet::new();
            let mut origin = None;
            for a in history.iter().rev() {
                if a.column.is_some_and(|c| c != i)
                    || origin == Some(a.layer.0)
                    || skipped.contains(&a.layer)
                {
                    continue;
                }
                if let Some(src) = &a.value {
                    input.list.columns[i].clone_from(&src.list.columns[i]);
                    if i == 0 {
                        input.sets = src.sets.clone();
                    }
                    break;
                }
                if a.revert_origin {
                    origin = Some(a.layer.0);
                } else {
                    skipped.insert(a.layer);
                }
            }
        }
        input
    }
    pub fn apply(
        &mut self,
        d: &Declaration,
        v: &str,
        parent: Option<&Style>,
        layer: Layer,
    ) -> Option<bool> {
        let k = d.name.as_str();
        if k == "animation" || k.starts_with("animation-") {
            self.animation_declaration(d, v, parent, layer)?;
            return Some(true);
        }
        if k == "transition" || k.starts_with("transition-") {
            let mut candidate = self.transition.clone();
            candidate.apply(k, v)?;
            if candidate.rows(false).iter().any(|t| {
                matches!(
                    t.name.as_str(),
                    "offset-path" | "offset-rotate" | "offset-anchor"
                ) || !matches!(t.name.as_str(), "none" | "all")
                    && !channel(name(&t.name))
                    && longhands(&t.name).is_empty()
            }) {
                return None;
            }
            self.transition = candidate;
            self.has_transition = true;
            return Some(true);
        }
        let k = name(k);
        if !longhands(k).is_empty() {
            for &side in longhands(k) {
                self.properties.insert(side.into(), v.into());
            }
        } else if channel(k) {
            self.properties.insert(k.into(), v.into());
        }
        if k == "transform"
            && v != "none"
            && super::effects::transform(v).is_none()
            && value::transform(v).is_some()
        {
            self.ordered_transform = true;
            return Some(true);
        }
        Some(specific(k))
    }
    pub fn finish(
        self,
        style: &mut Style,
        viewport: super::Viewport,
        environment: usize,
        dark: bool,
        at: usize,
    ) -> Result<(), Error> {
        let reduce = environment & 16384 != 0;
        let system_dark = environment & 8192 != 0;
        if !self.ordered_transform
            && !self.has_transition
            && self.history.is_empty()
            && !self.properties.keys().any(|k| specific(k))
        {
            return Ok(());
        }
        let mut plan = CssPlan::default();
        let current = style
            .text_alpha
            .unwrap_or((style.color.unwrap_or_default() << 8) | 255);
        if let Some(anchor) = self.properties.get("offset-anchor")
            && !matches!(
                anchor.as_str(),
                "0 0" | "0px 0px" | "left top" | "top left" | "0% 0%"
            )
        {
            return Err((at, "Only top-left offset-anchor is supported".into()));
        }
        let path = match self.properties.get("offset-path").map(String::as_str) {
            Some("none") | None => None,
            Some(src) => {
                let mut paths = value::paths(src)
                    .filter(|p| p.len() == 1)
                    .ok_or((at, "Expected one offset-path contour".to_owned()))?;
                let auto = match self.properties.get("offset-rotate").map(String::as_str) {
                    None | Some("auto") => true,
                    Some("0deg" | "0") => false,
                    _ => return Err((at, "Expected auto or zero offset-rotate".into())),
                };
                Some((paths.remove(0), auto))
            }
        };
        let parse = |key: &str, v: &str| {
            value::parse(key, v, dark, current, path.as_ref().map(|(p, a)| (p, *a)))
        };
        if let Some((p, a)) = &path {
            plan.base.push((
                "offset-distance".into(),
                CssValue::Travel(p.clone(), 0., *a),
            ))
        }
        for (k, v) in &self.properties {
            if matches!(
                k.as_str(),
                "offset-path" | "offset-rotate" | "offset-anchor"
            ) {
                continue;
            }
            if let Some(value) = parse(k, v) {
                plan.base.retain(|(name, _)| name != k);
                plan.base.push((k.clone(), value))
            } else if specific(k) {
                return Err((at, format!("Unsupported motion value for {k}: {v}")));
            }
        }
        if self.has_transition {
            for mut t in self.transition.rows(false) {
                if t.name == "none" {
                    continue;
                }
                t.name = name(&t.name).into();
                if !longhands(&t.name).is_empty() {
                    for &side in longhands(&t.name) {
                        plan.transitions.push(CssTiming {
                            name: side.into(),
                            ..t.clone()
                        });
                    }
                    continue;
                }
                if !channel(&t.name) && t.name != "all" {
                    return Err((at, format!("Unsupported transition property {}", t.name)));
                }
                plan.transitions.push(t)
            }
        }
        if !self.history.is_empty() {
            let animation = std::sync::Arc::new(Self::computed_animation(self.history));
            style.animation_input = Some(animation.clone());
            for timing in animation.list.rows(true) {
                if timing.name == "none" {
                    continue;
                }
                let mut winner = None;
                let mut found = false;
                for set in animation.sets.iter().filter(|set| set.name == timing.name) {
                    found = true;
                    if !set.viewport_ranges.matches(viewport.extra)
                        || set.prefers_dark.is_some_and(|dark| dark != system_dark)
                        || set
                            .landscape
                            .is_some_and(|v| v != (environment & 32768 != 0))
                        || set.reduced_motion.is_some_and(|v| v != reduce)
                        || set.media_upper.is_some_and(|max| viewport.width > max)
                        || set.media.is_some_and(|(min, x)| {
                            if min {
                                viewport.width < x
                            } else {
                                viewport.width > x
                            }
                        })
                    {
                        continue;
                    }
                    if winner.is_none_or(|prev: &Keyframes| {
                        !prev.layer.is_empty() || set.layer.is_empty()
                    }) {
                        winner = Some(set);
                    }
                }
                let Some(set) = winner else {
                    if found {
                        continue;
                    }
                    return Err((at, format!("Unknown keyframes {}", timing.name)));
                };
                let mut tracks: BTreeMap<String, Vec<CssKey>> = BTreeMap::new();
                let mut easing = timing.easing;
                let mut start = 0;
                while start < set.frames.len() {
                    let offset = set.frames[start].offset;
                    let end = start + set.frames[start..].partition_point(|f| f.offset == offset);
                    let mut declarations = BTreeMap::new();
                    for frame in &set.frames[start..end] {
                        let key = name(&frame.name);
                        if longhands(key).is_empty() {
                            declarations.insert(key, frame);
                        } else {
                            for &side in longhands(key) {
                                declarations.insert(side, frame);
                            }
                        }
                    }
                    if let Some(frame) = declarations.remove("animation-timing-function") {
                        let v = resolve(style, frame)?;
                        let mut parser = cssparser::Parser::new(&v);
                        easing = timing::curve(&mut parser)
                            .ok()
                            .filter(|_| parser.is_exhausted())
                            .ok_or((frame.byte, "Expected a segment easing".to_string()))?;
                    }
                    for (k, frame) in declarations {
                        if style.important.iter().any(|s| name(s) == k) {
                            continue;
                        }
                        // Only direct external styles opt into recovery. One
                        // unsupported channel must not discard other tracks.
                        if !channel(k)
                            && let Some((file, warnings)) = self.external_frames
                        {
                            let message = format!("Unsupported keyframe property {k}");
                            // Frame bytes are local. Linking offsets declaration bytes only.
                            if warnings
                                .lock()
                                .unwrap()
                                .insert((frame.byte, message.clone()))
                            {
                                eprintln!(
                                    "warning: {}:{}: skipped declaration: {message}",
                                    file.display(),
                                    frame.byte
                                );
                            }
                            continue;
                        }
                        let v = resolve(style, frame)?;
                        let value = parse(k, &v).ok_or_else(|| {
                            (frame.byte, format!("Unsupported keyframe {k}: {v}"))
                        })?;
                        tracks.entry(k.to_string()).or_default().push(CssKey {
                            offset,
                            value: Some(value),
                            easing,
                        });
                    }
                    start = end;
                    easing = timing.easing;
                }
                for (k, keys) in &mut tracks {
                    if keys[0].offset != 0. {
                        keys.insert(
                            0,
                            CssKey {
                                offset: 0.,
                                value: None,
                                easing: timing.easing,
                            },
                        );
                    }
                    if keys.last().unwrap().offset != 1. {
                        keys.push(CssKey {
                            offset: 1.,
                            value: None,
                            easing: timing.easing,
                        });
                    }
                    validate(k, keys, set.byte)?;
                }
                if !tracks.is_empty() {
                    plan.animations.push(CssPlayer {
                        timing,
                        tracks: tracks.into_iter().collect(),
                    });
                }
            }
        }
        if !plan.animations.is_empty() || !plan.transitions.is_empty() || !plan.base.is_empty() {
            style.effects.motion = Some(Box::new(plan));
        }
        Ok(())
    }
}
fn resolve(style: &Style, frame: &ruvue_compiler::FrameDeclaration) -> Result<String, Error> {
    values::resolve(
        &frame.source,
        &style.tokens,
        Some(values::FontUnits {
            rem: style.rem.unwrap_or(16.),
            em: style.size.unwrap_or(16.),
            font_percentage: false,
        }),
    )
    .ok_or_else(|| {
        (
            frame.byte,
            format!("Invalid keyframe value {}", frame.source),
        )
    })
}
fn validate(key: &str, keys: &[CssKey], at: usize) -> Result<(), Error> {
    let mut values = keys.iter().filter_map(|k| k.value.as_ref());
    let Some(mut first) = values.next() else {
        return Ok(());
    };
    for value in values {
        let compatible = match (first, value) {
            (CssValue::Transform(a), CssValue::Transform(b)) => a
                .iter()
                .zip(b)
                .all(|(a, b)| std::mem::discriminant(a) == std::mem::discriminant(b)),
            (CssValue::Path(a, _), CssValue::Path(b, _)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(a, b)| a.closed == b.closed && a.cubics.len() == b.cubics.len())
            }
            _ => true,
        };
        if let (CssValue::Transform(a), CssValue::Transform(b)) = (first, value)
            && b.len() > a.len()
        {
            first = value;
        }
        if !compatible {
            return Err((at, format!("Incompatible {key} keyframe lists")));
        }
    }
    Ok(())
}
