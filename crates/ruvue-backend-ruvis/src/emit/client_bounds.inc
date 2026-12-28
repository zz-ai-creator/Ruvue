#[allow(dead_code)]
fn css_box_size(scene:&Scene,h:Handle,client:bool)->Option<[f32;2]>{
    if client { /* @client_size */ return None }
    scene.layout_bounds(h).ok().map(|v|v.map_or([0.;2],|b|[b[2],b[3]]))
}
#[allow(dead_code)]
fn css_scroll_width(scene:&Scene,h:Handle)->Option<f64> {
    /* @scroll_width */ { let _=(scene,h); None }
}
// Client rectangles include transforms and scrolling, independent of clipping.
// Read only the last committed layout, including during listener dispatch.
#[allow(dead_code)]
fn client_bounds(scene:&Scene, h:Handle)->Option<[f32;4]> {
    // @client_geometry
    scene.layout_bounds(h).ok().flatten()
}

#[allow(dead_code)]
fn chosen_overlay(scene: &Scene, h: Handle) -> Option<ruvue_runtime::app::OverlaySelection> {
    use ruvis::ui;
    let (index, candidate) = scene.selected_overlay_candidate(h).ok()??;
    let side = match candidate.side {
        ui::OverlaySide::Top => "top",
        ui::OverlaySide::Right => "right",
        ui::OverlaySide::Bottom => "bottom",
        ui::OverlaySide::Left => "left",
    };
    let align = match candidate.align {
        ui::OverlayAlign::Min => "min",
        ui::OverlayAlign::Center => "center",
        ui::OverlayAlign::Max => "max",
    };
    Some(ruvue_runtime::app::OverlaySelection { index, side, align })
}
