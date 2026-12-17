fn main() {
    let smoke = std::env::args_os().any(|a| a == "--smoke");
    let mut clicked = false;
    let mut prepared = false;
    run_desktop(SIZE, move |s, stats, w, view| {
        if smoke && stats.painted > 0 {
            let target = if SLOTS.contains(&"count") {
                "increment"
            } else if SLOTS.contains(&"ticks") {
                "toggle"
            } else {
                "reset"
            };
            // Resetting an untouched profile produces no damage. Change it first.
            if target == "reset" && !prepared {
                let (&h, _) = view
                    .live
                    .listeners
                    .iter()
                    .find(|(_, k)| view.live.specs[k.0].switch.is_some())
                    .unwrap();
                prepared = true;
                assert!(w.input(ui::Input::Click(h)));
                return;
            }
            if !clicked {
                if target == "reset" && view.bridge.model.fields["autosave"] != "true" {
                    return;
                }
                let h = view
                    .live
                    .listeners
                    .iter()
                    .find(|(_, k)| view.live.specs[k.0].event == Some(target))
                    .unwrap()
                    .0;
                clicked = true;
                assert!(w.input(ui::Input::Click(*h)));
                return;
            }
            let fields = &view.bridge.model.fields;
            if match target {
                "increment" => fields["count"] != "1",
                "toggle" => fields["ticks"] == "0",
                _ => fields["resets"] == "0" || fields["autosave"] != "false",
            } {
                return;
            }
            println!(
                "Presented {} draws, {} painted, action {target}",
                s.display_list().len(),
                stats.painted
            );
            w.close();
        }
    });
}
