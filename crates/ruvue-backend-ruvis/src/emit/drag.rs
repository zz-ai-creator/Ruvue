impl InputTree {
    pub fn drag_default(&self, h: Handle, link: bool, url: &str) {
        let mut defaults = self.drag_defaults.borrow_mut();
        let seed = defaults.entry(h).or_default();
        seed.0 = link;
        if seed.1 != url {
            url.clone_into(&mut seed.1);
        }
    }
    fn start_drag(
        &self,
        h: Handle,
        xy: [i32; 2],
        offer: &mut ui::DragOffer,
        mods: ui::ActivationModifiers,
    ) -> bool {
        // The renderer starts dragging at the threshold crossing. DragEvent
        // reports the original press when this window observed it.
        let origin = self
            .activations
            .pending
            .take()
            .map_or_else(|| xy.map(f64::from), |p| p.position);
        let Some(el) = self.element(h) else {
            return true;
        };
        let mut transfer = Transfer::default();
        if let Some((link, url)) = self.drag_defaults.borrow().get(&h) {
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
        let mouse = Pointer {
            buttons: 1,
            ..point(origin, self.drag_scale.get(), mods)
        };
        let session = Rc::new(DragSession::new(transfer));
        if !session
            .dispatch(&self.router, el, Kind::Dragstart, mouse)
            .unwrap_or(false)
        {
            return true;
        }
        if configure_offer(&session, offer).is_err() {
            return true;
        }
        self.drag_source.replace(Some((offer.clone(), session)));
        false
    }
    fn move_drag(&self, h: Handle, xy: [i32; 2], mods: ui::ActivationModifiers) -> bool {
        let source = self.drag_source.borrow().clone();
        if let Some((_, session)) = source
            && let Some(el) = self.element(h)
        {
            let mouse = point(xy.map(f64::from), self.drag_scale.get(), mods);
            return !session.dispatch(&self.router, el, Kind::Drag, mouse).unwrap_or(false);
        }
        true
    }
    fn end_drag(
        &self,
        h: Handle,
        xy: [i32; 2],
        effect: Option<&str>,
        mods: ui::ActivationModifiers,
    ) {
        if let Some((_, session)) = self.drag_source.take()
            && let Some(el) = self.element(h)
        {
            if let Some(effect) = effect {
                session.set_operation(effect)
            }
            let mouse = point(xy.map(f64::from), self.drag_scale.get(), mods);
            let _ = session.dispatch(&self.router, el, Kind::Dragend, mouse);
        }
    }
}
