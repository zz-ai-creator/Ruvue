#[derive(Default)]
struct WebEffects {
    serial:u32,
    observations:BTreeMap<u32,ruvue_runtime::app::LayoutSubscription>,
    animations:BTreeMap<u32,(u64,ui::ClockId,u64)>,
}
impl WebEffects {
    fn presented(&mut self,live:&Live,scene:&Scene){
        self.observations.retain(|_,sub|{
            let Some((_,node))=live.by_instance(sub.instance) else{return false};
            if let Ok(Some(bounds))=scene.layout_bounds(node.handle){
                use ruvue_runtime::app::{DomRect,LayoutObservation};
                let [x,y,w,h]=bounds.map(f64::from);
                sub.sample(LayoutObservation::clipped(DomRect::new(x,y,w,h),scene.logical_size()));
            }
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
                self.observations.insert(self.serial,LayoutSubscription::new(instance,kind));
                V::Number(self.serial.into())
            }
            W::Unobserve(id)=>V::Bool(self.observations.get(&id).is_some_and(|s|s.instance==instance)&&self.observations.remove(&id).is_some()),
            W::ReadObservation(id)=>self.observations.get_mut(&id).filter(|s|s.instance==instance)
                .and_then(|s|s.pending.take()).map(V::Layout).unwrap_or(V::Missing),
            W::Animate(frames,duration,scope)=>{
                if frames.iter().any(|k|!(0.0..=1.0).contains(&k.opacity)){return V::Missing}
                let track=ui::MotionTrack{property:ui::MotionProperty::Opacity,frames:frames.into_iter().enumerate().map(|(i,k)|
                    ui::MotionKey{offset:i as _,value:ui::MotionValue::Scalar(k.opacity),easing:ui::Easing::Linear}).collect()};
                let timing=ui::MotionTiming{duration:std::time::Duration::from_millis(duration.into()),fill:ui::MotionFill::None,layer:(1<<31)+1+self.serial%0x3fff_ffff,..Default::default()};
                let Ok(clock)=scene.play_motion(h,&[track],timing) else{return V::Missing};
                self.animations.insert(self.serial,(instance,clock,scope));
                V::Number(self.serial.into())
            }
            W::PauseAnimation(id,paused)=>V::Bool(self.animations.get(&id).is_some_and(|&(owner,clock,_)|owner==instance&&scene.pause_motion(clock,paused).is_ok())),
            W::CancelAnimation(id)=>{
                let Some(&(owner,clock,_))=self.animations.get(&id) else{return V::Bool(false)};
                if owner!=instance{return V::Bool(false)}
                self.animations.remove(&id);
                V::Bool(scene.cancel_motion(clock,ui::MotionCancel::Restore))
            }
            _=>unreachable!()
        }
    }
}
