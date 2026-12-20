fn web_intersection(scene:&Scene,h:Handle,rect:ruvue_runtime::app::DomRect)->ruvue_runtime::app::LayoutObservation{
    use ruvue_runtime::app::LayoutObservation;
    let [w,height]=scene.logical_size().map(f64::from);
    let [pw,ph]=scene.physical_size().map(f64::from);
    if let Ok(Some(clip))=scene.clip_bounds(h) && pw>0. && ph>0.{
        let [l,t,r,b]=clip.edges().map(f64::from);
        LayoutObservation::intersect(rect,[(l*w/pw).max(0.),(t*height/ph).max(0.),(r*w/pw).min(w),(b*height/ph).min(height)])
    }else{LayoutObservation::clipped(rect,scene.logical_size())}
}
#[derive(Default)]
struct WebEffects {
    serial:u32,
    observations:BTreeMap<u32,ruvue_runtime::app::LayoutSubscription>,
    animations:BTreeMap<u32,(u64,ui::ClockId,u64,bool)>,
}
impl WebEffects {
    fn presented(&mut self,live:&Live,scene:&Scene){
        self.observations.retain(|_,sub|{
            let Some((_,node))=live.by_instance(sub.instance) else{return false};
            if let Ok(Some(bounds))=scene.layout_bounds(node.handle){
                use ruvue_runtime::app::DomRect;
                let [x,y,w,h]=bounds.map(f64::from);
                sub.sample(web_intersection(scene,node.handle,DomRect::new(x,y,w,h)));
            }else{sub.no_box()}
            true
        });

    }
    fn apply(&mut self,instance:u64,h:Handle,scene:&mut Scene,op:ruvue_runtime::app::WebOp)->ruvue_runtime::app::WebValue{
        use ruvue_runtime::app::{WebOp as W,WebValue as V,WebError,LayoutSubscription};
        if matches!(op,W::Observe(_)|W::Animate(..)){
            if self.observations.len()+self.animations.len()>=512||self.serial==u32::MAX{return V::Failure(WebError::ResourceLimit)}
            self.serial+=1;
        }
        match op{
            W::Observe(kind)=>{
                if let ruvue_runtime::app::ObservationKind::Intersection(values)=&kind
                    && (values.len()>128||values.iter().any(|v|!(0.0..=1.).contains(v))){return V::Missing}
                self.observations.insert(self.serial,LayoutSubscription::new(instance,kind));
                V::Number(self.serial.into())
            }
            W::Unobserve(id)=>V::Bool(self.observations.get(&id).is_some_and(|s|s.instance==instance)&&self.observations.remove(&id).is_some()),
            W::ReadObservation(id)=>self.observations.get_mut(&id).filter(|s|s.instance==instance)
                .and_then(|s|s.pending.take()).map(V::Layout).unwrap_or(V::Missing),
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
