// One presenter for the legacy, mixed and native counter fixtures.
#[cfg(feature = "native-view")]
mod desktop_probe {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    pub fn run(origin: Instant) {
        let count: usize = std::env::var("RUVUE_COUNTER_STEPS")
            .map(|v| v.parse().expect("Invalid counter steps"))
            .unwrap_or(6);
        assert!((1..=100_000).contains(&count));
        let mut completed = 0;
        let mut started = false;
        let mut since = origin;
        let total = |n: usize| 10001 * (n / 2) + (n % 2);
        run_desktop_with(
            (320, 180),
            Some(1.),
            |_, _| {},
            |s, stats, wake, view| {
                let end = Instant::now();
                assert_eq!(s.physical_size(), [320, 180]);
                let actual = view
                    .live
                    .mounted
                    .values()
                    .find_map(|m| {
                        let Visual::Text(text, ..) = s.properties(m.handle).ok()?.0 else {
                            return None;
                        };
                        let (n, twice) = text.strip_prefix("Total ")?.split_once(" double ")?;
                        let n = n.parse::<usize>().ok()?;
                        assert_eq!(twice.parse::<usize>().unwrap(), n * 2);
                        Some(n)
                    })
                    .expect("Counter text missing");
                if started {
                    if completed == count {
                        return;
                    }
                    assert!((end - since).as_secs() < 5);
                    if actual == total(completed) {
                        return;
                    }
                    completed += 1;
                }
                assert_eq!(actual, total(completed));
                assert!(!stats.regions.is_empty());
                #[cfg(feature = "gpu")]
                let gpu = (&stats.gpu_renderer, stats.gpu_readback_bytes);
                #[cfg(not(feature = "gpu"))]
                let gpu = (None::<String>, 0);
                println!(
                    "{}",
                    json!({"index":completed, "total":actual,
                    "ns":(end-since).as_nanos(), "gpu":gpu,
                    "presentNs":stats.present_time.unwrap().as_nanos()})
                );
                started = true;
                if completed == count {
                    wake.close();
                    return;
                }
                let label = if completed % 2 == 0 { "One" } else { "Many" };
                let target = view
                    .live
                    .mounted
                    .values()
                    .map(|m| m.handle)
                    .find(|&h| s.semantics(h).is_some_and(|(name, _)| name == label))
                    .expect("Counter button missing");
                since = Instant::now();
                assert!(wake.input(ui::Input::Click(target)));
            },
        );
        assert_eq!(completed, count);
    }
}
