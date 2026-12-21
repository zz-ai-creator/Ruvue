use ruvue_runtime::app::{DomRect,LayoutObservation};
let rect=|[x,y,w,h]:[f32;4]| DomRect::new(x.into(),y.into(),w.into(),h.into());
if let Some(margin)=sub.intersection_margin(scene.logical_size()[0]){
    if let Ok(Some(g))=scene.intersection_geometry(node.handle,None,margin){
        let target=rect(g.target_rect);
        let overlap=g.intersection_rect.map(rect);
        sub.sample(LayoutObservation::from_intersection(target,root,overlap,time));
    }else{sub.no_box(time,root)}
}else if let Ok(Some(boxes))=scene.layout_boxes(node.handle){
    let [w,h]=boxes.border_size;
    let mut record=LayoutObservation::clipped(rect([0.,0.,w,h]),scene.logical_size());
    record.time=time;
    sub.sample(record);
}else{sub.no_box(time,root)}
