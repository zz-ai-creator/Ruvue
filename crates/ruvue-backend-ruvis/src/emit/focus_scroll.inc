// Center a newly focused control only along axes where it is clipped.
// Preserve subsequent manual scrolling while the focus remains unchanged.
if let Some(h)=scene.focused().filter(|h|Some(*h)!=previous_focus)
    // Restoring a parked row is not a request to scroll it into view.
    && !parked_before.as_ref().and_then(|key|self.mounted.get(key)).is_some_and(|m|m.handle==h)
    && let Some(m)=self.mounted.values().find(|m|m.handle==h)
    && let Some([mut x,mut y,w,height])=scene.scroll_layout_bounds(h).ok().flatten()
{
    let mut parent=m.layout_parent().as_ref();
    while let Some(p)=parent.and_then(|k|self.mounted.get(k)) {
        if let Some((sy,max_y))=scene.scroll_range(p.handle)
            && let Some([left,top,width,view_height])=scene.scroll_layout_bounds(p.handle).ok().flatten()
        {
            let (sx,max_x)=scene.horizontal_range(p.handle).unwrap_or_default();
            let center=|pos:f32,len:f32,edge:f32,size:f32,offset:f64,max:f64| {
                if pos>=edge && pos+len<=edge+size {offset}
                else {(offset+f64::from(pos-edge+(len-size)*0.5)).clamp(0.,max)}
            };
            let nx=center(x,w,left,width,sx,max_x);
            let ny=center(y,height,top,view_height,sy,max_y);
            if nx!=sx || ny!=sy {
                scene.stop_scroll(p.handle);
                scene.scroll_xy(p.handle,nx,ny).map_err(|e|format!("Reveal focus: {e:?}"))?;
                x-=(nx-sx) as f32;
                y-=(ny-sy) as f32;
            }
        }
        if self.popups.iter().any(|key|self.mounted[key].handle==p.handle) { break; }
        parent=p.layout_parent().as_ref();
    }
}
