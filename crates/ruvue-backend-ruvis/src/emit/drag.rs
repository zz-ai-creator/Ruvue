impl InputTree {
    pub fn install_drag(self: &Rc<Self>, scene: &mut ui::Scene) {
        let scale = f64::from(scene.scale_factor());
        let tree = self.clone();
        scene.on_drag_start(move |h, xy, offer| {
            tree.activations.pending.take();
            let Some(el) = tree.element(h) else {
                return true;
            };
            let mut transfer = Transfer::default();
            match offer.data() {
                ui::Transfer::Text(text) => {
                    transfer.strings.push(("text/plain".into(), text.clone()))
                }
                ui::Transfer::Files(files) => transfer.files.clone_from(files),
                _ => return true,
            }
            let mouse = point(xy.map(f64::from), scale, Default::default());
            match tree.router.drag_start(el, mouse, transfer) {
                Ok(DragDecision::Original) => false,
                Ok(DragDecision::Text(text)) => {
                    let Ok(next) =
                        ui::DragOffer::new(ui::Transfer::Text(text), offer.preview().cloned())
                    else {
                        return true;
                    };
                    *offer = next;
                    false
                }
                _ => true,
            }
        });
        let tree = self.clone();
        let notify = move |h, xy: [i32; 2], kind, dropped| {
            if let Some(el) = tree.element(h) {
                let mouse = point(xy.map(f64::from), scale, Default::default());
                let transfer = Transfer {
                    dropped,
                    ..Default::default()
                };
                tree.fire(el, kind, Data::Drag { mouse, transfer }, kind == Kind::Drag);
            }
        };
        let movement = notify.clone();
        scene.on_drag_move(move |h, xy| movement(h, xy, Kind::Drag, false));
        scene.on_drag_end(move |h, xy, accepted| notify(h, xy, Kind::Dragend, accepted));
    }
}
