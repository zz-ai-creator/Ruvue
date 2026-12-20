// Registry Ruvis 0.2.x has two looping primitives, and native style
// transitions, but no typed timeline. Reject unsupported animation plans.
const CSS_TRACKS: bool = false;
fn css_gradient_dither(_: &mut Scene, _: Handle) -> Result<(), ui::Error> {
    Ok(())
}
// A transition declaration must not disable independent static transforms.
// Fold the representable T R S prefix into the old renderer's affine value.
fn css_static_transform(fx: &mut Effects) -> Result<(), String> {
    let Some(plan) = fx.plan.as_deref() else {
        return Ok(());
    };
    let mut delta = [0.; 2];
    let mut angle = 0.0f32;
    let mut scale = [1.; 2];
    let unsupported = "CSS transform requires Ruvis motion-tracks revision 1";
    for (name, value) in &plan.base {
        match (name.as_str(), value) {
            ("translate", CssValue::Position([[x, 0.], [y, 0.]])) => delta = [*x, *y],
            ("rotate", CssValue::Scalar(r)) => angle = *r,
            ("scale", CssValue::Pair(pair)) => scale = *pair,
            ("translate" | "rotate" | "scale", _) => return Err(unsupported.into()),
            _ => {}
        }
    }
    if delta == [0.; 2] && angle == 0. && scale == [1.; 2] {
        return Ok(());
    }
    let t = &mut fx.transform;
    let [sx, sy] = scale;
    let [x, y] = [sx * t.translate[0], sy * t.translate[1]];
    let (sin, cos) = angle.sin_cos();
    t.translate = [delta[0] + x * cos - y * sin, delta[1] + x * sin + y * cos];
    let axes = if sx == sy || t.degrees % 180. == 0. {
        scale
    } else if t.degrees % 90. == 0. {
        [sy, sx]
    } else if sx == -sy {
        t.degrees = -t.degrees;
        scale
    } else {
        return Err(unsupported.into());
    };
    t.degrees += angle.to_degrees();
    t.scale[0] *= axes[0];
    t.scale[1] *= axes[1];
    if !t.degrees.is_finite() || !t.scale.iter().chain(&t.translate).all(|v| v.is_finite()) {
        return Err(unsupported.into());
    }
    Ok(())
}
#[derive(Default)]
struct CssClocks {
    running: Option<(ui::ClockId, (u32, bool, [f32; 3]))>,
}
fn css_foreground(
    _: &mut Option<std::sync::Arc<CssPlan>>,
    _: Option<&CssPlan>,
    _: bool,
    _: ui::Ink,
) -> Option<std::sync::Arc<CssPlan>> {
    None
}
impl CssClocks {
    fn apply(
        &mut self,
        scene: &mut Scene,
        h: Handle,
        plan: Option<&CssPlan>,
        _:bool,
        legacy: Option<(u32, bool, [f32; 3])>,
        opacity: f32,
        _: Option<ui::Ink>,
    ) -> Result<(), ui::Error> {
        let next = plan.and(legacy);
        if plan.is_some_and(|p| {
            p.animations.len() > usize::from(next.is_some())
                || p.base.iter().any(|(k, _)| {
                    matches!(k.as_str(), "transform-origin" | "offset-distance" | "d")
                })
        }) {
            return Err(ui::Error::Invalid);
        }
        if self.running.map(|v| v.1) == next {
            return Ok(());
        }
        if let Some((id, (_, fade, _))) = self.running.take() {
            scene.stop(id);
            if fade {
                scene.set_opacity(h, opacity)?
            } else {
                scene.set_translate_x_fraction(h, 0.)?
            }
        }
        if let Some((ms, fade, v)) = next {
            let duration = std::time::Duration::from_millis(ms.into());
            let id = if fade {
                scene.loop_opacity(h, v, duration, ui::Easing::Linear)?
            } else {
                scene.loop_translate_x(h, v[0], v[2], duration, ui::Easing::Linear)?
            };
            self.running = Some((id, (ms, fade, v)))
        }
        Ok(())
    }
}

fn css_batch<T>(scene: &mut Scene, update: impl FnOnce(&mut Scene) -> T) -> T {
    update(scene)
}
