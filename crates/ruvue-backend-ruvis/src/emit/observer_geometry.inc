use ruvue_runtime::app::{DomRect,LayoutObservation};
let rect=|[x,y,w,h]:[f32;4]| DomRect::new(x.into(),y.into(),w.into(),h.into());
if let Some(margin)=sub.intersection_margin(scene.logical_size()[0]){
    if let Ok(Some(g))=scene.intersection_geometry(node.handle,None,margin){
        let target=rect(g.target_rect);
        let overlap=g.intersection_rect.map(rect);
        let mut record=LayoutObservation::intersect(target,[root.left,root.top,root.right,root.bottom]);
        record.time=time;
        record.is_intersecting=overlap.is_some();
        record.intersection_rect=overlap.unwrap_or_else(||DomRect::new(0.,0.,0.,0.));
        let area=target.width*target.height;
        record.intersection_ratio=if area>0.{
            (record.intersection_rect.width*record.intersection_rect.height/area).clamp(0.,1.)
        }else{if record.is_intersecting{1.}else{0.}};
        sub.sample(record);
    }else{sub.no_box(time,root)}
}else if let Ok(Some(boxes))=scene.layout_boxes(node.handle){
    let [w,h]=boxes.border_size;
    let mut record=LayoutObservation::clipped(rect([0.,0.,w,h]),scene.logical_size());
    record.time=time;
    sub.sample(record);
}else{sub.no_box(time,root)}
