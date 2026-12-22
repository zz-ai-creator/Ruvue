use ruvue_runtime::app::{DomRect,LayoutObservation};
let rect=|[x,y,w,h]:[f32;4]| DomRect::new(x.into(),y.into(),w.into(),h.into());
if let Some(mut margin)=sub.intersection_margin(scene.logical_size()[0]){
    let explicit=sub.root_instance();
    let root_handle=explicit.and_then(|id|live.by_instance(id).map(|(_,m)|m.handle));
    let geometry=(||{
        if explicit.is_some(){
            let raw=scene.intersection_geometry(node.handle,Some(root_handle?),[0.;4]).ok()??;
            margin=sub.intersection_margin(raw.root_rect[2])?;
            if margin==[0.;4] {return Some(raw)}
        }
        scene.intersection_geometry(node.handle,root_handle,margin).ok()?
    })();
    if let Some(g)=geometry{
        let target=rect(g.target_rect);
        let overlap=g.intersection_rect.map(rect);
        sub.sample(LayoutObservation::from_intersection(target,rect(g.root_bounds),overlap,time));
    }else{sub.no_box(time,root)}
}else if let Ok(Some(boxes))=scene.layout_boxes(node.handle){
    let [w,h]=boxes.border_size;
    let mut record=LayoutObservation::clipped(rect([0.,0.,w,h]),scene.logical_size());
    record.time=time;
    record.content_rect=Some(rect(boxes.content_rect));
    record.device_content_size=Some(boxes.device_content_size);
    sub.sample(record);
}else{sub.no_box(time,root)}
