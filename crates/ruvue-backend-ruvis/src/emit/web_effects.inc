fn web_intersection(scene:&Scene,h:Handle,rect:ruvue_runtime::app::DomRect,root:ruvue_runtime::app::DomRect,time:f64)->ruvue_runtime::app::LayoutObservation{
    let [w,height]=scene.logical_size().map(f64::from);
    let [pw,ph]=scene.physical_size().map(f64::from);
    let bounds=if let Ok(Some(clip))=scene.clip_bounds(h) && pw>0. && ph>0.{
        let [l,t,r,b]=clip.edges().map(f64::from);
        [(l*w/pw).max(root.left),(t*height/ph).max(root.top),(r*w/pw).min(root.right),(b*height/ph).min(root.bottom)]
    }else{[root.left,root.top,root.right,root.bottom]};
    let mut record=ruvue_runtime::app::LayoutObservation::intersect(rect,bounds);
    record.time=time;
    record.root_bounds=root;
    record
}
#[derive(Default)]
struct WebEffects {
    paths:BTreeMap<u32,ui::canvas::PathBuilder>,
    path_id:u32,
    serial:u32,
    // First Web write since presentation, in the coordinate system of layout_bounds.
    scroll_origins:BTreeMap<u64,[f64;2]>,
    directions:BTreeMap<u64,([usize;2],ruvue_runtime::app::SelectionDirection)>,
    observations:BTreeMap<u32,(u64,ruvue_runtime::app::LayoutSubscription)>,
    animations:BTreeMap<u32,(u64,ui::ClockId,u64,bool)>,
}
impl WebEffects {
    fn presented(&mut self,live:&Live,scene:&Scene,app:&ruvue_runtime::app::Host)->bool{
        self.scroll_origins.clear();
        self.directions.retain(|&id,(offsets,_)|live.by_instance(id).and_then(|(_,node)|scene.editor(node.handle)).is_some_and(|ed|ed.selection_offsets()==*offsets));
        if self.observations.is_empty(){return false}
        let time=app.frame_timestamp(std::time::Instant::now());
        let mut ready=false;
        self.observations.retain(|_,(owner,sub)|{
            let Some((key,node))=live.by_instance(sub.instance) else{ready|=*owner!=0;return *owner!=0};
            let pending=sub.pending.is_some();
            if let Some(filter)=sub.subtree_filter(){
                let tree=WebTree{live,switches:0};
                let mut snapshot=BTreeMap::new();
                for k in std::iter::once(key).chain(live.order.iter().filter(|k|*k!=key && live.specs[k.0].source_element() && live.mounted.contains_key(*k) && tree.descendant(k,sub.instance))){
                    let m=&live.mounted[k];
                    let attrs=filter.iter().map(|name|match name.as_str(){
                        "disabled"=>m.html_disabled(live.specs[k.0].source_tag).then(String::new),
                        "tabindex"=>m.semantics.index.map(|v|v.to_string()),
                        "id"=>m.semantics.element_id.clone(),
                        "role"=>m.semantics.bound_role.or(live.specs[k.0].authored_role).map(str::to_owned),
                        _=>m.semantics.data_attrs.as_deref().unwrap_or_default().iter().find(|(a,_)|a.eq_ignore_ascii_case(name)).map(|(_,v)|v.clone()),
                    }).collect();
                    snapshot.entry(m.instance).or_insert_with(Vec::new).insert(0,(m.instance,attrs));
                    if k!=key && let Some((_,parent))=m.logical_parent(&live.mounted,&live.specs){
                        snapshot.entry(parent.instance).or_default().push((m.instance,Vec::new()));
                    }
                }
                sub.sample_subtree(snapshot,time);
                ready|=!pending&&sub.pending.is_some();
                return true
            }
            if sub.observes_children(){
                let children=live.order.iter().filter(|k|live.specs[k.0].source_element())
                    .filter_map(|k|live.mounted.get(k))
                    .filter(|m|m.logical_parent(&live.mounted,&live.specs).is_some_and(|(parent,_)|parent==key))
                    .map(|m|m.instance).collect();
                sub.sample_children(children,time);
                ready|=!pending&&sub.pending.is_some();
                return true
            }
            let root=sub.root_bounds(scene.logical_size());
            // @layout_sample_begin
            if let Ok(Some(bounds))=scene.layout_bounds(node.handle){
                use ruvue_runtime::app::DomRect;
                let [x,y,w,h]=bounds.map(f64::from);
                sub.sample(web_intersection(scene,node.handle,DomRect::new(x,y,w,h),root,time));
            }else{sub.no_box(time,root)}
            // @layout_sample_end
            ready|=!pending&&sub.pending.is_some();
            true
        });
        ready
    }
    fn observation(&mut self,instance:u64,op:ruvue_runtime::app::WebOp)->ruvue_runtime::app::WebValue{
        use ruvue_runtime::app::{WebOp as W,WebValue as V,WebError,LayoutSubscription};
        if matches!(op,W::Observe(..)){
            // Keep layout subscriptions bounded while allowing a full worker queue plus overflow.
            let limit=2048;
            if self.observations.len()+self.animations.len()>=limit||self.serial==u32::MAX{return V::Failure(WebError::ResourceLimit)}
            self.serial+=1;
        }
        match op{
            W::Observe(kind,owner)=>{
                if !kind.valid(){return V::Missing}
                self.observations.insert(self.serial,(owner,LayoutSubscription::new(instance,kind)));
                V::Number(self.serial.into())
            }
            W::ReadObservation(id)=>self.observations.get_mut(&id).map(|(_,s)|s).filter(|s|s.instance==instance)
                .and_then(|s|s.pending.take()).map(Box::new).map(V::Layout).unwrap_or(V::Missing),
            _=>V::Missing,
        }
    }
    fn apply(&mut self,instance:u64,h:Handle,scene:&mut Scene,op:ruvue_runtime::app::WebOp)->ruvue_runtime::app::WebValue{
        use ruvue_runtime::app::{WebOp as W,WebValue as V,WebError};
        if matches!(op,W::Animate(..)){
            if self.observations.len()+self.animations.len()>=512||self.serial==u32::MAX{return V::Failure(WebError::ResourceLimit)}
            self.serial+=1;
        }
        match op{
            W::Observe(..)|W::ReadObservation(_)=>self.observation(instance,op),
            W::Animate(frames,duration,scope)=>{
                if !(2..=128).contains(&frames.len()){return V::Missing}
                let segments=(frames.len()-1) as f64;
                if frames.iter().any(|k|!(0.0..=1.0).contains(&k.opacity)){return V::Missing}
                let track=ui::MotionTrack{property:ui::MotionProperty::Opacity,frames:frames.into_iter().enumerate().map(|(i,k)|
                    ui::MotionKey{offset:i as f64/segments,value:ui::MotionValue::Scalar(k.opacity),easing:ui::Easing::Linear}).collect()};
                let timing=ui::MotionTiming{duration:std::time::Duration::from_millis(duration.into()),fill:ui::MotionFill::None,layer:(1<<31)+1+self.serial%0x3fff_ffff,..Default::default()};
                let Ok(clock)=scene.play_motion(h,&[track],timing) else{return V::Missing};
                self.animations.insert(self.serial,(instance,clock,scope,false));
                V::Number(self.serial.into())
            }
            W::AnimationTime(id)|W::AnimationPaused(id)=>{
                let Some(&(owner,clock,_,paused))=self.animations.get(&id) else{return V::Missing};
                if owner!=instance{return V::Missing}
                if matches!(op,W::AnimationPaused(_)){return V::Bool(paused)}
                scene.sample_motion(clock).map(|m|V::Number(m.elapsed.as_secs_f64()*1000.)).unwrap_or(V::Missing)
            }
            W::PauseAnimation(id,paused)=>{
                let Some((owner,clock,_,state))=self.animations.get_mut(&id) else{return V::Bool(false)};
                if *owner!=instance||scene.pause_motion(*clock,paused).is_err(){return V::Bool(false)}
                *state=paused;
                V::Bool(true)
            }
            W::CancelAnimation(id)=>{
                let Some(&(owner,clock,_,_))=self.animations.get(&id) else{return V::Bool(false)};
                if owner!=instance{return V::Bool(false)}
                self.animations.remove(&id);
                V::Bool(scene.cancel_motion(clock,ui::MotionCancel::Restore))
            }
            _=>unreachable!()
        }
    }
}
