impl InputTree {
    pub fn observe_drop(
        self: &Rc<Self>,
        scene: &mut ui::Scene,
        h: Handle,
    ) -> Result<ui::ListenerId, ui::Error> {
        let tree = self.clone();
        let el = self.element(h).ok_or(ui::Error::Invalid)?;
        self.drag_scale.set(scene.scale_factor().into());
        let mut external = None;
        scene.listen_drop(h, move |phase, xy, data| {
            use ui::DropPhase::*;
            if !tree.router.mounted(el) {
                return false;
            }
            let local = tree
                .drag_source
                .borrow()
                .as_ref()
                .filter(|(offer, _)| std::ptr::eq(offer.data(), data))
                .map(|(_, s)| s.clone());
            let session = if let Some(session) = local {
                session
            } else {
                if phase == Enter {
                    let mut transfer = Transfer::default();
                    match data {
                        ui::Transfer::Text(text) => {
                            transfer.strings.push(("text/plain".into(), text.clone()))
                        }
                        ui::Transfer::Files(files) => transfer.files.clone_from(files),
                        _ => return false,
                    }
                    external = Some(Rc::new(DragSession::new(transfer)));
                }
                let Some(session) = external.clone() else {
                    return false;
                };
                if matches!(phase, Leave | Drop) {
                    external = None
                }
                session
            };
            let mouse = point(xy.map(f64::from), tree.drag_scale.get(), Default::default());
            let send = |kind| {
                session
                    .dispatch(&tree.router, el, kind, mouse)
                    .unwrap_or(false)
            };
            if phase == Enter {
                send(Kind::Dragenter);
            }
            match phase {
                Enter | Over => send(Kind::Dragover),
                Leave => send(Kind::Dragleave),
                Drop => send(Kind::Drop),
            }
        })
    }
}
