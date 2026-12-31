// Diagnostic binary only. Read the submitted timeline, not the next clock tick.
#[cfg(feature = "native-view")]
mod desktop_probe {
    use super::*;
    use std::time::Instant;
    pub fn run(origin: Instant) {
        let mut frames = 0;
        let mut requests = 0;
        run_desktop_with(
            (320, 240),
            Some(1.),
            |_, _| {},
            |scene, stats, wake, view| {
                let at = origin.elapsed().as_nanos();
                let mut samples = Vec::new();
                let mut transition = None;
                let mut request = requests == 0;
                let mut spin_elapsed = 0;
                for clocks in view.live.css_clocks.values() {
                    for running in clocks.running.values() {
                        if let Some(sample) = scene.presented_motion(running.id) {
                            let ui::MotionValue::Position(position) = &sample.tracks[0].value
                            else {
                                panic!("Expected a translate transition")
                            };
                            transition = Some(serde_json::json!({
                                "factor": running.factor, "elapsedNs":sample.elapsed.as_nanos(),
                                "x":position[0].px, "ended":sample.phase == ui::MotionPhase::After
                            }));
                            request |= requests == 1 && sample.elapsed.as_millis() >= 80;
                        }
                    }
                    let Some(plan) = &clocks.previous else {
                        continue;
                    };
                    assert_eq!(clocks.players.len(), plan.animations.len());
                    for (&id, player) in clocks.players.iter().zip(&plan.animations) {
                        if let Some(sample) = scene.presented_motion(id) {
                            if player.timing.name == "spin" {
                                spin_elapsed = sample.elapsed.as_nanos();
                            }
                            for t in sample.tracks {
                                samples.push(serde_json::json!({
                                "name":player.timing.name,"elapsedNs":sample.elapsed.as_nanos(),"property":format!("{:?}",t.property),
                                "segment":t.segment,"progress":t.linear,"eased":t.eased,
                                "value":format!("{:?}",t.value)
                            }));
                            }
                        }
                    }
                }
                #[cfg(feature = "gpu")]
                let (renderer, fallback) = (&stats.gpu_renderer, &stats.gpu_fallback);
                #[cfg(not(feature = "gpu"))]
                let (renderer, fallback) = (None::<String>, None::<String>);
                println!(
                    "{}",
                    serde_json::json!({"frame":frames,"presentedNs":at,"presentNs":stats.present_time.map(|t|t.as_nanos()),
                "renderer":renderer,"fallback":fallback,"layoutPasses":stats.layout_passes,"samples":samples,"transition":transition})
                );
                frames += 1;
                if request {
                    let target = view
                        .live
                        .mounted
                        .values()
                        .map(|m| m.handle)
                        .find(|&h| {
                            scene
                                .semantics(h)
                                .is_some_and(|(name, _)| name == "Reverse")
                        })
                        .expect("Transition trigger missing");
                    assert!(wake.input(ui::Input::Click(target)));
                    requests += 1;
                }
                if frames >= 65 && spin_elapsed >= 1_250_000_000 {
                    wake.close();
                }
            },
        );
        assert!(frames >= 65);
    }
}
