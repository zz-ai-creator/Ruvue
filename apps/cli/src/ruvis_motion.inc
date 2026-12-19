// Diagnostic binary only. Read the submitted timeline, not the next clock tick.
#[cfg(feature = "script")]
mod desktop_probe {
    use super::*;
    use std::time::Instant;
    pub fn run(origin: Instant) {
        let mut frames = 0;
        run_desktop_with(
            (320, 240),
            Some(1.),
            |_, _| {},
            |scene, stats, wake, view| {
                let at = origin.elapsed().as_nanos();
                let mut samples = Vec::new();
                for clocks in view.live.css_clocks.values() {
                    for &id in &clocks.players {
                        if let Some(sample) = scene.presented_motion(id) {
                            for t in sample.tracks {
                                samples.push(serde_json::json!({
                                "elapsedNs":sample.elapsed.as_nanos(),"property":format!("{:?}",t.property),
                                "segment":t.segment,"progress":t.linear,"eased":t.eased,
                                "value":format!("{:?}",t.value)
                            }));
                            }
                        }
                    }
                }
                #[cfg(feature = "gles")]
                let (renderer, fallback) = (&stats.gpu_renderer, &stats.gpu_fallback);
                #[cfg(not(feature = "gles"))]
                let (renderer, fallback) = (None::<String>, None::<String>);
                println!(
                    "{}",
                    serde_json::json!({"frame":frames,"presentedNs":at,"presentNs":stats.present_time.map(|t|t.as_nanos()),
                "renderer":renderer,"fallback":fallback,"layoutPasses":stats.layout_passes,"samples":samples})
                );
                frames += 1;
                if frames >= 65 {
                    wake.close();
                }
            },
        );
        assert!(frames >= 65);
    }
}
