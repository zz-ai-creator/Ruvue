{
    let (deliveries,script)=live.size_index.sample(&self.app,&live.mounted,|m|m.instance,|m|{
        scene.layout_boxes(m.handle).ok().flatten().map(|b|ruvue_runtime::app::LayoutBoxes{
            content_rect:b.content_rect,border_size:b.border_size,device_content_size:b.device_content_size,
        }).unwrap_or_default()
    });
    for id in script {
        self.session.worker.push("__rvResize",vec![Value::String(id)],Policy::Ordered)?;
        sent=true;
    }
    for id in deliveries {
        self.session.worker.push("__rvTaskReady",vec![Value::Number(id as f64)],Policy::Ordered)?;
        sent=true;
    }
}
