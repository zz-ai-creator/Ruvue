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
struct ElementAnimation {
    instance:u64,
    scope:u64,
    clock:ui::ClockId,
    paused:bool,
    // Handles from the options API stay readable and replayable after completion.
    replay:Option<(ui::MotionTrack,ui::MotionTiming)>,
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
    animations:BTreeMap<u32,ElementAnimation>,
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
        use ruvue_runtime::app::{AnimationFrames as Frames,AnimationFill};
        if matches!(op,W::Animate(..)|W::AnimateWithOptions(..)){
            if self.observations.len()+self.animations.len()>=512||self.serial==u32::MAX{return V::Failure(WebError::ResourceLimit)}
            self.serial+=1;
        }
        match op{
            W::Observe(..)|W::ReadObservation(_)=>self.observation(instance,op),
            W::Animate(..)|W::AnimateWithOptions(..)=>{
                let (frames,duration,fill,scope,managed)=match op{
                    W::Animate(f,d,s)=>(Frames::Opacity(f),d,AnimationFill::None,s,false),
                    W::AnimateWithOptions(f,o)=>(f,o.duration_ms,o.fill,0,true),
                    _=>unreachable!()
                };
                let (property,values):(_,Vec<_>)=match frames{
                    Frames::Opacity(f)=>{
                        if !(2..=128).contains(&f.len())||f.iter().any(|k|!(0.0..=1.0).contains(&k.opacity)){return V::Missing}
                        (ui::MotionProperty::Opacity,f.into_iter().map(|k|ui::MotionValue::Scalar(k.opacity)).collect())
                    }
                    Frames::RotateDegrees(f)=>{
                        if !(2..=128).contains(&f.len())||f.iter().any(|v|!v.is_finite()){return V::Missing}
                        (ui::MotionProperty::Transform,f.into_iter().map(|v|ui::MotionValue::Transform(vec![ui::MotionTransform::Rotate(v.to_radians())])).collect())
                    }
                };
                let segments=(values.len()-1) as f64;
                let track=ui::MotionTrack{property,frames:values.into_iter().enumerate().map(|(i,value)|
                    ui::MotionKey{offset:i as f64/segments,value,easing:ui::Easing::Linear}).collect()};
                let fill=match fill{AnimationFill::None=>ui::MotionFill::None,AnimationFill::Forwards=>ui::MotionFill::Forwards};
                let timing=ui::MotionTiming{duration:std::time::Duration::from_millis(duration.into()),fill,layer:(1<<31)+1+self.serial%0x3fff_ffff,..Default::default()};
                let Ok(clock)=scene.play_motion(h,std::slice::from_ref(&track),timing) else{return V::Missing};
                self.animations.insert(self.serial,ElementAnimation{instance,clock,scope,paused:false,replay:managed.then_some((track,timing))});
                V::Number(self.serial.into())
            }
            W::AnimationTime(id)|W::AnimationPaused(id)|W::AnimationState(id)=>{
                let Some(a)=self.animations.get(&id).filter(|a|a.instance==instance) else{return V::Missing};
                let Some(m)=scene.sample_motion(a.clock) else{return V::Missing};
                if matches!(op,W::AnimationPaused(_)){return V::Bool(a.paused)}
                if matches!(op,W::AnimationState(_)){
                    return V::Text(if m.phase==ui::MotionPhase::After{"finished"}else if a.paused{"paused"}else{"running"}.into())
                }
                let time=a.replay.as_ref().map_or(m.elapsed,|(_,t)|m.elapsed.min(t.duration));
                V::Number(time.as_secs_f64()*1000.)
            }
            W::FinishAnimation(id)=>{
                let Some(a)=self.animations.get_mut(&id).filter(|a|a.instance==instance) else{return V::Bool(false)};
                V::Bool(scene.finish_motion(a.clock).is_ok())
            }
            W::PauseAnimation(id,paused)=>{
                let Some(a)=self.animations.get_mut(&id).filter(|a|a.instance==instance) else{return V::Bool(false)};
                if !paused&&scene.sample_motion(a.clock).is_some_and(|m|m.phase==ui::MotionPhase::After){
                    let Some((track,timing))=&a.replay else{return V::Bool(false)};
                    let Ok(clock)=scene.play_motion(h,std::slice::from_ref(track),*timing) else{return V::Bool(false)};
                    scene.cancel_motion(a.clock,ui::MotionCancel::Restore);
                    a.clock=clock;
                }else if scene.pause_motion(a.clock,paused).is_err(){return V::Bool(false)}
                a.paused=paused;
                V::Bool(true)
            }
            W::CancelAnimation(id)=>{
                let Some(a)=self.animations.get(&id).filter(|a|a.instance==instance) else{return V::Bool(false)};
                let clock=a.clock;
                self.animations.remove(&id);
                V::Bool(scene.cancel_motion(clock,ui::MotionCancel::Restore))
            }
            _=>unreachable!()
        }
    }
}
