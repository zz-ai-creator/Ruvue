#[allow(dead_code)]
fn css_box_size(scene:&Scene,h:Handle,client:bool)->Option<[f32;2]>{
    if client { /* @client_size */ return None }
    scene.layout_bounds(h).ok().map(|v|v.map_or([0.;2],|b|[b[2],b[3]]))
}
#[allow(dead_code)]
fn css_scroll_width(scene:&Scene,h:Handle)->Option<f64> {
    /* @scroll_width */ { let _=(scene,h); None }
}
#[allow(dead_code)]
fn css_scroll_height(scene:&Scene,h:Handle)->Option<f64> {
    /* @scroll_height */ { let _=(scene,h); None }
}
// Client rectangles include transforms and scrolling, independent of clipping.
// Read only the last committed layout, including during listener dispatch.
#[allow(dead_code)]
fn client_bounds(scene:&Scene, h:Handle, boxless:bool)->Option<[f32;4]> {
    if boxless {return Some([0.;4])}
    // @client_geometry
    scene.layout_bounds(h).ok().flatten()
}

#[allow(dead_code)]
fn overlay_side(side: ruvis::ui::OverlaySide) -> &'static str {
    use ruvis::ui::OverlaySide;
    match side {
        OverlaySide::Top => "top",
        OverlaySide::Right => "right",
        OverlaySide::Bottom => "bottom",
        OverlaySide::Left => "left",
    }
}

#[allow(dead_code)]
fn placed_overlay(scene: &Scene, h: Handle) -> Option<ruvue_runtime::app::OverlayGeometry> {
    let geometry = scene.overlay_geometry(h).ok()??;
    let rect = |[x,y,w,h]: [f32;4]| ruvue_runtime::app::DomRect::new(x.into(),y.into(),w.into(),h.into());
    Some(ruvue_runtime::app::OverlayGeometry {
        side: overlay_side(geometry.side),
        anchor: rect(geometry.anchor),
        bounds: rect(geometry.bounds),
    })
}

#[allow(dead_code)]
fn chosen_overlay(scene: &Scene, h: Handle) -> Option<ruvue_runtime::app::OverlaySelection> {
    use ruvis::ui;
    let (index, candidate) = scene.selected_overlay_candidate(h).ok()??;
    let side = overlay_side(candidate.side);
    let align = match candidate.align {
        ui::OverlayAlign::Min => "min",
        ui::OverlayAlign::Center => "center",
        ui::OverlayAlign::Max => "max",
    };
    Some(ruvue_runtime::app::OverlaySelection { index, side, align })
}
