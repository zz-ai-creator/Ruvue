// Registry Ruvis 0.2.x has two looping primitives, and native style
// transitions, but no typed timeline. Reject unsupported animation plans.
const CSS_TRACKS: bool = false;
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
        legacy: Option<(u32, bool, [f32; 3])>,
        opacity: f32,
    ) -> Result<(), ui::Error> {
        let next = plan.and(legacy);
        if plan.is_some_and(|p| {
            p.animations.len() > usize::from(next.is_some())
                || p.base.iter().any(|(k, _)| {
                    matches!(
                        k.as_str(),
                        "rotate"
                            | "scale"
                            | "translate"
                            | "transform-origin"
                            | "offset-distance"
                            | "d"
                    )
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
