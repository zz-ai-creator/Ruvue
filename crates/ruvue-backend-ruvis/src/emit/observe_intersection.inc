{
let (deliveries,script)=live.intersection_index.sample_intersections(&self.app,&live.mounted,|m|m.instance,scene.clock_time().unwrap_or_else(std::time::Instant::now),|m,root,options|{
let query=|margin|scene.intersection_geometry(m.handle,root.map(|r|r.handle),margin).ok().flatten();
let width=if options.relative(){let Some(g)=query([0.;4]) else{return Default::default()};g.root_rect[2]}else{0.};
query(options.resolve(width)).map(|g|ruvue_runtime::app::IntersectionGeometry{target_rect:g.target_rect,root_bounds:g.root_bounds,intersection_rect:g.intersection_rect}).unwrap_or_default()
});
    for id in script {
        self.session.worker.push("__rvIntersect",vec![Value::String(id)],Policy::Ordered)?;
        sent=true;
    }
    for id in deliveries {
        self.session.worker.push("__rvTaskReady",vec![Value::Number(id as f64)],Policy::Ordered)?;
        sent=true;
    }
}
