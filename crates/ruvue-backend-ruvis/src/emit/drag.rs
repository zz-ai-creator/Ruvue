impl InputTree {
    pub fn drag_default(&self, h: Handle, link: bool, url: &str) {
        let mut defaults = self.drag_defaults.borrow_mut();
        let seed = defaults.entry(h).or_default();
        seed.0 = link;
        if seed.1 != url {
            url.clone_into(&mut seed.1);
        }
    }
    pub fn install_drag(self: &Rc<Self>, scene: &mut ui::Scene) {
        self.drag_scale.set(scene.scale_factor().into());
        let tree = self.clone();
        scene.on_drag_start(move |h, xy, offer| {
            tree.activations.pending.take();
            let Some(el) = tree.element(h) else {
                return true;
            };
            let mut transfer = Transfer::default();
            if let Some((link, url)) = tree.drag_defaults.borrow().get(&h) {
                if !url.is_empty() {
                    transfer.strings.push(("text/uri-list".into(), url.clone()));
                    if *link {
                        transfer.strings.push(("text/plain".into(), url.clone()));
                    }
                }
            } else {
                match primary(offer) {
                    None => {}
                    Some(ui::Transfer::Text(text)) => {
                        transfer.strings.push(("text/plain".into(), text.clone()))
                    }
                    Some(ui::Transfer::Files(files)) => transfer.files.clone_from(files),
                    _ => return true,
                }
            }
            let mouse = point(
                xy.map(f64::from),
                tree.drag_scale.get(),
                tree.drag_modifiers.get(),
            );
            let session = Rc::new(DragSession::new(transfer));
            if !session
                .dispatch(&tree.router, el, Kind::Dragstart, mouse)
                .unwrap_or(false)
            {
                return true;
            }
            if configure_offer(&session, offer).is_err() {
                return true;
            }
            tree.drag_source.replace(Some((offer.clone(), session)));
            false
        });
        let tree = self.clone();
        scene.on_drag_move(move |h, xy| {
            let source = tree.drag_source.borrow().clone();
            if let Some((_, session)) = source
                && let Some(el) = tree.element(h)
            {
                let mouse = point(
                    xy.map(f64::from),
                    tree.drag_scale.get(),
                    tree.drag_modifiers.get(),
                );
                let _ = session.dispatch(&tree.router, el, Kind::Drag, mouse);
            }
        });
        install_end(scene, self.clone());
    }
}
