fn native_effect(name: &str) -> Option<ui::DragEffect> {
    match name {
        "copy" => Some(ui::DragEffect::Copy),
        "move" => Some(ui::DragEffect::Move),
        "link" => Some(ui::DragEffect::Link),
        _ => None,
    }
}
fn effect_name(effect: Option<ui::DragEffect>) -> &'static str {
    match effect {
        Some(ui::DragEffect::Copy) => "copy",
        Some(ui::DragEffect::Move) => "move",
        Some(ui::DragEffect::Link) => "link",
        None => "none",
    }
}
fn configure_offer(session: &DragSession, offer: &mut ui::DragOffer) -> Result<(), ui::Error> {
    let [copy, link, move_] = session.allowed_effects();
    let allowed = ui::DragEffects { copy, move_, link };
    let payload = session.payload();
    let mut formats = Vec::new();
    if !payload.files.is_empty() {
        formats.push(ui::Transfer::Files(payload.files))
    }
    for (name, text) in payload.strings {
        formats.push(match name.as_str() {
            "text/plain" => ui::Transfer::Text(text),
            "application/x-file-list" | "image/rgba8" => return Err(ui::Error::Invalid),
            _ => ui::Transfer::Custom(name, text.into_bytes().into()),
        });
    }
    let mut formats = formats.into_iter();
    let first = formats
        .next()
        .unwrap_or_else(|| ui::Transfer::Text(String::new()));
    *offer = ui::DragOffer::new(first, offer.preview().cloned())?
        .with_formats(formats.collect())?
        .with_allowed(allowed);
    Ok(())
}
fn install_end(scene: &mut ui::Scene, tree: Rc<InputTree>) {
    scene.on_drag_end_effect(move |h, xy, effect| {
        if let Some((_, session)) = tree.drag_source.take()
            && let Some(el) = tree.element(h)
        {
            session.set_operation(effect_name(effect));
            let mouse = point(xy.map(f64::from), tree.drag_scale.get(), Default::default());
            let _ = session.dispatch(&tree.router, el, Kind::Dragend, mouse);
        }
    });
}
impl InputTree {
    pub fn observe_drop(
        self: &Rc<Self>,
        scene: &mut ui::Scene,
        h: Handle,
    ) -> Result<ui::ListenerId, ui::Error> {
        let tree = self.clone();
        let el = tree.element(h).ok_or(ui::Error::Invalid)?;
        self.drag_scale.set(scene.scale_factor().into());
        scene.listen_drop_effect(h, move |phase, xy, view| {
            use ui::DropPhase::*;
            if !tree.router.mounted(el) {
                return None;
            }
            let mut data = Transfer::default();
            let mut files = false;
            for name in view.types() {
                if name == "application/x-file-list" {
                    files = true;
                    if let Some(ui::Transfer::Files(v)) = view.get(name) {
                        data.files.clone_from(v)
                    }
                    continue;
                }
                let text = match view.get(name) {
                    Some(ui::Transfer::Text(v)) => v.clone(),
                    Some(ui::Transfer::Custom(_, v)) => String::from_utf8(v.to_vec()).ok()?,
                    None => String::new(),
                    _ => return None,
                };
                data.strings.push((name.to_ascii_lowercase(), text));
            }
            let allowed = view.allowed;
            let session = DragSession::receiver(
                data,
                files,
                [allowed.copy, allowed.link, allowed.move_],
                effect_name(view.suggested),
            );
            let mouse = point(xy.map(f64::from), tree.drag_scale.get(), view.modifiers);
            let send = |kind| {
                session
                    .dispatch(&tree.router, el, kind, mouse)
                    .unwrap_or(false)
            };
            if phase == Enter {
                send(Kind::Dragenter);
            }
            let ok = match phase {
                Enter | Over => send(Kind::Dragover),
                Leave => send(Kind::Dragleave),
                Drop => send(Kind::Drop),
            };
            if ok {
                native_effect(session.operation())
            } else {
                None
            }
        })
    }
}
