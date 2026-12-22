// Only use the authored reference. Never serialize resolved host paths or cached bytes.
let link=m.semantics.href.is_some();
let uri=m.semantics.href.as_deref().or_else(||drag_image_uri(spec,m));
if m.semantics.draggable.unwrap_or(uri.is_some_and(|url|!url.is_empty())) {
    let url=uri.unwrap_or("");
    if let std::collections::hash_map::Entry::Vacant(slot)=state.sources.entry(h){
        let offer=ui::DragOffer::new(ui::Transfer::Text(String::new()),None).map_err(|e|format!("Drag source: {e:?}"))?;
        slot.insert(scene.listen_drag_source(h,offer).map_err(|e|format!("Drag source: {e:?}"))?);
    }
    tree.drag_default(h,link,url);
} else if let Some(token)=state.sources.remove(&h) {
    scene.unlisten(token);
    tree.drag_defaults_remove(h);
}
