fn motion(
    scene: &mut Scene,
    h: Handle,
    slot: &mut Slot,
    reduce: bool,
    cmd: app::Motion,
) -> Option<(R, bool)> {
    use app::Motion::*;
    use ui::{MotionDirection as D, MotionFill as F, MotionProperty as P, MotionValue as V};
    let updating = matches!(&cmd, Update(_));
    match cmd {
        Play(a) | Update(a) => {
            let mut tracks = Vec::new();
            for property in [P::Opacity, P::Translate, P::Rotate, P::Scale] {
                let mut frames = Vec::new();
                for k in &a.frames {
                    let value = match property {
                        P::Opacity => k.opacity.map(V::Scalar),
                        P::Translate => k
                            .translate
                            .map(|p| V::Position(p.map(ui::MotionLength::px))),
                        P::Rotate => k.rotate.map(V::Scalar),
                        P::Scale => k.scale.map(V::Pair),
                        _ => None,
                    };
                    if let Some(value) = value {
                        frames.push(ui::MotionKey {
                            offset: k.offset,
                            value,
                            easing: k
                                .easing
                                .map(|[x, y, u, v]| ui::Easing::CubicBezier(x, y, u, v))
                                .unwrap_or_default(),
                        });
                    }
                }
                if frames.is_empty() {
                    continue;
                }
                if frames.first()?.offset != 0. || frames.last()?.offset != 1. {
                    return None;
                }
                tracks.push(ui::MotionTrack { property, frames });
            }
            if tracks.is_empty() {
                return None;
            }
            let timing = ui::MotionTiming {
                duration: std::time::Duration::from_millis(if reduce {
                    0
                } else {
                    a.duration.into()
                }),
                delay_ns: if reduce {
                    0
                } else {
                    i64::from(a.delay) * 1_000_000
                },
                iterations: if reduce {
                    1.
                } else {
                    a.iterations.unwrap_or(1.)
                },
                direction: match (a.alternate, a.reverse) {
                    (false, false) => D::Normal,
                    (false, true) => D::Reverse,
                    (true, false) => D::Alternate,
                    (true, true) => D::AlternateReverse,
                },
                fill: match a.fill {
                    app::Fill::Forwards => F::Forwards,
                    app::Fill::Backwards => F::Backwards,
                    app::Fill::Both => F::Both,
                    app::Fill::None => F::None,
                },
                layer: 1 << 31,
            };
            if updating {
                scene.update_motion(slot.motion?, &tracks, timing).ok()?;
            } else {
                let id = scene.play_motion(h, &tracks, timing).ok()?;
                if let Some(old) = slot.motion.replace(id) {
                    scene.cancel_motion(old, ui::MotionCancel::Restore);
                }
            }
        }
        Pause | Resume => scene
            .pause_motion(slot.motion?, matches!(cmd, Pause))
            .ok()?,
        Cancel | Freeze => {
            let how = if matches!(cmd, Freeze) {
                ui::MotionCancel::Freeze
            } else {
                ui::MotionCancel::Restore
            };
            if !scene.cancel_motion(slot.motion.take()?, how) {
                return None;
            }
        }
        Sample | Presented => {
            let sample = if matches!(cmd, Sample) {
                scene.sample_motion(slot.motion?)
            } else {
                scene.presented_motion(slot.motion?)
            }?;
            let mut values = payload!({});
            for t in sample.tracks {
                match (t.property, t.value) {
                    (P::Opacity, V::Scalar(v)) => values["opacity"] = payload!(v),
                    (P::Rotate, V::Scalar(v)) => values["rotate"] = payload!(v),
                    (P::Scale, V::Pair(v)) => values["scale"] = payload!(v),
                    (P::Translate, V::Position(p)) => {
                        values["translate"] = payload!(p.map(|v| v.px))
                    }
                    _ => return None,
                }
            }
            return Some((
                R::Data(
                    payload!({"phase":format!("{:?}",sample.phase),"elapsedMs":sample.elapsed.as_secs_f64()*1000.,"values":values}),
                ),
                false,
            ));
        }
    }
    Some((R::Applied, true))
}
