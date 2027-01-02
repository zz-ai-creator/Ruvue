// UI-thread view over existing mounts. Neither projection nor retained node cache.
struct WebTree<'a> {
    live: &'a Live,
    switches: usize,
}
impl WebTree<'_> {
    fn classes<'a>(&'a self, key:&Key) -> impl Iterator<Item=&'static str> + 'a {
        let local=self.live.mounted[key].classes;
        self.live.specs[key.0].query_classes.iter().map(query_class_entry).filter_map(move |(name,g,l)|
            ((g==0 || self.switches & g != 0) && (l==0 || local & l != 0)).then_some(name))
    }
    fn descendant(&self,key:&Key,root:u64)->bool{
        let mounts=&self.live.mounted;
        std::iter::successors(mounts[key].logical_parent(mounts,&self.live.specs),|(_,m)|m.logical_parent(mounts,&self.live.specs))
            .any(|(_,m)|m.instance==root)
    }
}
impl ruvue_runtime::app::Tree for WebTree<'_> {
    type Key=Key;
    fn parent(&self,key:&Key)->Option<&Key>{
        let mounts=&self.live.mounted;
        let (parent,_)=mounts.get(key)?.logical_parent(mounts,&self.live.specs)?;
        self.live.specs[parent.0].source_element().then_some(parent)
    }
    fn attribute(&self,key:&Key,name:&str)->Option<&str>{
        let node=&self.live.mounted.get(key)?.semantics;
        if name.eq_ignore_ascii_case("id"){return self.id(key)}
        if name.eq_ignore_ascii_case("role"){return node.bound_role.or(self.live.specs[key.0].authored_role)}
        node.data_attrs.as_deref()?.iter().find(|(n,_)|n.eq_ignore_ascii_case(name)).map(|(_,v)|v.as_str())
    }
fn html_rtl(&self,key:&Key)->bool{self.live.mounted.get(key).is_some_and(|m|self.live.specs[key.0].html_rtl[m.variant])}
    fn tag(&self,key:&Key)->&str{self.live.specs[key.0].source_tag}
    fn id(&self,key:&Key)->Option<&str>{self.live.mounted.get(key)?.semantics.element_id.as_deref()}
    fn has_class(&self,key:&Key,name:&str)->bool{self.classes(key).any(|c|c==name)}
}
type WebFrames=std::rc::Rc<RefCell<BTreeMap<u32,(u64,Result<f64,ui::FrameId>)>>>;
fn request_web_frame(scene:&mut Scene,frames:WebFrames,id:u32,app:ruvue_runtime::app::Host)->Result<ui::FrameId,ui::Error>{
    let requested=scene.clock_time();
    scene.request_frame(scene.root(),move |scene,time|{
        // Offline layout may render repeatedly without advancing the synthetic clock.
        if requested==Some(time){
            match request_web_frame(scene,frames.clone(),id,app){
                Ok(handle)=>if let Some((_,slot))=frames.borrow_mut().get_mut(&id){*slot=Err(handle)},
                Err(_)=>{frames.borrow_mut().remove(&id);}
            }
        }else if let Some((_,slot))=frames.borrow_mut().get_mut(&id){
            *slot=Ok(app.frame_timestamp(time));
            app.mark_web_ready(ruvue_runtime::app::WebChanges::FRAME);
        }
    })
}
fn web_preedit_selection(editor:&ui::Editor)->Option<[usize;2]> {
    let state:Option<([usize;2],Option<[usize;2]>)>=/* @web_preedit */None;
    let (range,cursor)=state?;
    Some(cursor.unwrap_or([range[1];2]))
}
impl Bridge {
    fn validate_view(effects:&WebEffects,scene:&mut Scene,trial:&mut Live,model:&Model,source:Option<&Live>)->WorkerResult<Scene>{
        let [w, h] = scene.physical_size();
        let scale = scene.scale_factor();
        let mut probe = Scene::new(w, h, scale)
            .map_err(|e| WorkerError::Script(format!("Candidate scene: {e:?}")))?;
        probe.set_appearance(scene.appearance());
        for (face,tf) in &effects.fonts {
            probe.register_font(face.family(),tf).map_err(|e|WorkerError::Script(format!("Candidate font: {e:?}")))?;
        }
        trial.images.validate_only=true;
        css_batch(&mut probe,|probe|trial.sync_batch(probe,model,None,source.map(|live|(live,&*scene))))
            .map_err(WorkerError::Script)?;
        probe
            .render()
            .map_err(|e| WorkerError::Script(format!("Candidate render: {e:?}")))?;
        Ok(probe)
    }
    // Validate every variant locally only when a leaf has no dependent selectors.
    // Keep normal reconciliation for inheritance and listener documents.
    fn isolated_ink(&self,live:&Live,scene:&Scene,key:&Key,node:&Mounted)->bool{
        let t=&live.specs[key.0];
        if live.force_full || live.row_window.is_some() || !FixedPaint::eligible(t)
            || !Inline::opacity_only(&node.inline) || node.hidden
            || t.important.iter().any(|keys|keys.contains(&"opacity"))
            || live.css_clocks.contains_key(&node.handle) || live.motion.contains_key(&(node.handle,0))
            || t.measures.iter().any(|v|!v.is_empty()) || live.needs_refresh(scene,&self.model)
            || live.specs.iter().any(|s|s.parent==Some(key.0))
            || (live.specs.iter().any(|s|!s.relations.is_empty())
                && !live.flat.as_ref().is_some_and(|flat|flat.handles.contains_key(&node.handle)
                    && live.row_selectors_local(flat)))
            /* @ink_overlays */ {return false}
        let pending=self.model.changes.borrow();
        !pending.structural && pending.indices.is_empty() && pending.scalars.is_empty()
            && pending.fields.is_empty()
            && matches!((t.text.is_some(),FixedPaint::verify_style(t,scene.logical_size(),t.text.is_some(),|_|{})),
                (true,Some(PaintKind::Text(..))) | (false,Some(PaintKind::Panel(..))))
    }
    // General class/effect changes can fail after detaching mounts. Validate
    // them on the same isolated path as a template replacement. Lend sparse
    // overlays; the validation pass never expires accepted declarations.
    fn validate_declarations(&self,live:&mut Live,scene:&mut Scene)->bool{
        let mut trial=Live::with_specs(Clone::clone(&live.specs));
        let pending=self.model.changes.take();
        std::mem::swap(&mut trial.declarations,&mut live.declarations);
        // @trial_overlays
        let valid=Self::validate_view(&self.effects.borrow(),scene,&mut trial,&self.model,Some(live)).is_ok();
        // @trial_overlays
        std::mem::swap(&mut trial.declarations,&mut live.declarations);
        self.model.changes.replace(pending);
        valid
    }
    // @editor_assign_api
    fn service_web(&self,live:&mut Live,scene:&mut Scene)->bool{
        self.effects.borrow_mut().animations.retain(|_,a|{
            if live.by_instance(a.instance).is_none()||scene.sample_motion(a.clock).is_none_or(|s|a.replay.is_none()&&s.phase==ui::MotionPhase::After){
                scene.cancel_motion(a.clock,ui::MotionCancel::Restore);
                return false
            }
            true
        });
        // @prune_subscriptions
        self.app.service_web(|instance,op| {
            use ruvue_runtime::app::{WebOp as W,WebValue as V,Tree,Selector,DomRect,StyleSnapshot,byte_offset};
            if let W::AddFont(face)|W::HasFont(face)|W::DeleteFont(face)=&op {
                use ruvue_runtime::app::WebError;
                let mut effects=self.effects.borrow_mut();
                let fonts=&mut effects.fonts;
                let found=fonts.iter().position(|(f,_)|f==face);
                if matches!(op,W::HasFont(_)){return V::Bool(found.is_some())}
                if matches!(op,W::DeleteFont(_)){
                    let Some(i)=found else{return V::Bool(false)};
                    if !matches!(scene.unregister_font(face.family(),&fonts[i].1),Ok(true)){return V::Failure(WebError::InvalidFont)}
                    fonts.remove(i);
                }else{
                    if found.is_some(){return V::Bool(true)}
                    if fonts.len()+live.specs[0].fonts.len()>=ruvue_runtime::web::FontFaceSet::CAPACITY{return V::Failure(WebError::ResourceLimit)}
                    if css_font_declared(&live.specs,face.family()) || fonts.iter().any(|(f,_)|f.family().eq_ignore_ascii_case(face.family())){return V::Failure(WebError::FontFamilyConflict)}
                    let Ok(tf)=ui::Typeface::from_bytes(face.source()) else{return V::Failure(WebError::InvalidFont)};
                    if scene.register_font(face.family(),&tf).is_err(){return V::Failure(WebError::InvalidFont)}
                    fonts.push((face.clone(),tf));
                }
                self.web_dirty.set(true);
                return V::Bool(true)
            }
            // @web_listeners
            if matches!(op,W::Subscribe(..)|W::SetPointerCapture(_)|W::ReleasePointerCapture(_)|W::HasPointerCapture(_)){return V::Failure(ruvue_runtime::app::WebError::UnsupportedEvent)}
            if let W::Disconnected(tokens)=op{
                return V::Nodes(tokens.iter().filter_map(|s|s.parse().ok()).filter(|&id|live.by_instance(id).is_none()).collect())
            }
            match &op {
                W::NewPath=>{
                    let mut effects=self.effects.borrow_mut();
                    if effects.paths.len()>=256||effects.path_id==u32::MAX{return V::Missing}
                    effects.path_id+=1;
                    let id=effects.path_id;
                    effects.paths.insert(id,ui::canvas::PathBuilder::new());
                    return V::Number(id.into())
                }
                W::DropPath(id)=>return V::Bool(self.effects.borrow_mut().paths.remove(id).is_some()),
                W::PathCommand(id,command)=>{
                    use ruvue_runtime::app::Paint::*;
                    let mut effects=self.effects.borrow_mut();
                    let Some(path)=effects.paths.get_mut(id) else{return V::Bool(false)};
                    // A segment after close can inject an implicit move.
                    let cost=match command{Rect(_)=>6,Line(_)|Quadratic(..)|Cubic(..)=>2,_=>1};
                    if path.len()+cost>4096||!command.validate(&mut 0,&mut 0){return V::Bool(false)}
                    match *command{
                        Rect([x,y,w,h])=>{
                            let (u,v)=(x+w,y+h);
                            if !u.is_finite()||!v.is_finite(){return V::Bool(false)}
                            path.move_to(x,y);
                            path.line_to(u,y);
                            path.line_to(u,v);
                            path.line_to(x,v);
                            path.close();
                            path.move_to(x,y);
                        }
                        Move([x,y])=>path.move_to(x,y),
                        Line([x,y]) if path.is_empty()=>path.move_to(x,y),
                        Line([x,y])=>path.line_to(x,y),
                        Close=>path.close(),
                        Quadratic([x,y],[u,v])=>{if path.is_empty(){path.move_to(x,y)}path.quad_to(x,y,u,v)},
                        Cubic([x,y],[u,v],[a,b])=>{if path.is_empty(){path.move_to(x,y)}path.cubic_to(x,y,u,v,a,b)},
                        _=>return V::Bool(false)
                    }
                    return V::Bool(true)
                }
                W::ReleaseAnimations(owner)=>{
                    self.effects.borrow_mut().animations.retain(|_,a|{
                        if a.scope!=*owner||*owner==0{return true}
                        scene.cancel_motion(a.clock,ui::MotionCancel::Restore);
                        self.web_dirty.set(true);
                        false
                    });
                    return V::Bool(true)
                }
                W::Drain(owner) if *owner!=0=>{
                    let mut times=Vec::new();
                    self.web_frames.borrow_mut().retain(|&id,(route,value)|{
                        if route==owner && let Ok(time)=value {times.push((id,*time));return false}
                        true
                    });
                    let mut records=Vec::new();
                    self.effects.borrow_mut().observations.retain(|&id,(route,sub)|{
                        if route!=owner{return true}
                        if live.by_instance(sub.instance).is_none(){records.push((id,None));return false}
                        if let Some(value)=sub.pending.take(){records.push((id,Some(value)))}
                        true
                    });
                    return V::Batch((times,records))
                }
                W::RequestFrame(owner)=>{
                    let frames=self.web_frames.clone();
                    if frames.borrow().len()>=ruvue_runtime::app::WebChanges::MAX_FRAMES{return V::Failure(ruvue_runtime::app::WebError::FrameLimit)}
                    let mut id=self.frame_serial.get().wrapping_add(1).max(1);
                    while frames.borrow().contains_key(&id){id=id.wrapping_add(1).max(1)}
                    self.frame_serial.set(id);
                    let Ok(handle)=request_web_frame(scene,frames,id,self.app.clone()) else{return V::Missing};
                    self.web_frames.borrow_mut().insert(id,(*owner,Err(handle)));
                    self.web_dirty.set(true);
                    return V::Number(id.into())
                }
                W::CancelFrame(id)=>return V::Bool(match self.web_frames.borrow_mut().remove(id){
                    Some((_,Err(handle)))=>scene.cancel_frame(handle),Some((_,Ok(_)))=>true,None=>false
                }),
                W::TakeFrame(id)=>{
                    let mut frames=self.web_frames.borrow_mut();
                    if let Some(&(_,Ok(time)))=frames.get(id){frames.remove(id);return V::Number(time)}
                    return V::Missing
                }
                _=>{}
            }
            if matches!(op,W::Width|W::Height){return V::Number(scene.logical_size()[usize::from(matches!(op,W::Height))].trunc() as f64)}
            if let W::Attribute(name)=&op && name.eq_ignore_ascii_case("aria-valuenow"){
                return live.by_instance(instance).and_then(|(_,m)|m.spin_attr.as_ref()?.raw.borrow().clone()).map_or(V::Missing,V::Text)
            }
            // @inline_query
            let tree=WebTree{live,switches:self.model.switches};
            let one=|m:&Mounted|V::Nodes(vec![m.instance]);
            let selector=match &op {
                W::First(s)|W::All(s)|W::Matches(s)|W::Closest(s)=>match Selector::parse(s){
                    Ok(selector)=>Some(selector),Err(_)=>return V::InvalidSelector
                },
                _=>None,
            };
            match &op {
                W::First(_)|W::All(_)|W::ById(_)|W::Active=>{
                    let mut ids=vec![];
                    for key in &live.order{
                        let Some(m)=live.mounted.get(key) else {continue};
                        if !live.specs[key.0].source_element(){continue}
                        if instance!=0 && !tree.descendant(key,instance){continue}
                        let hit=match &op{
                            W::ById(id)=>!id.is_empty() && tree.id(key)==Some(id.as_str()),
                            W::Active=>scene.focused()==Some(m.handle),
                            _=>selector.as_ref().unwrap().matches(&tree,key)
                        };
                        if hit{ids.push(m.instance);if !matches!(op,W::All(_)){break}}
                    }
                    return V::Nodes(ids)
                }
                _=>{}
            }
            if let W::Unobserve(id)=op{
                let mut effects=self.effects.borrow_mut();
                return V::Bool(effects.observations.get(&id).is_some_and(|(_,s)|s.instance==instance)&&effects.observations.remove(&id).is_some())
            }
            let Some((key,node))=live.by_instance(instance) else{
                return if matches!(op,W::ReadObservation(_)){V::Bool(false)}else{V::Missing}
            };
            let h=node.handle;
            if matches!(&op,W::ToggleClass(..)|W::InlineOpacity(..)){
                use ruvue_runtime::app::WebError;
                let t=&live.specs[key.0];
                let prior=live.declarations.get(key).copied().unwrap_or_default();
                let mut next=prior;
                let reply=match op{
                    W::ToggleClass(name,force)=>{
                        let present=tree.classes(key).any(|n|n==name);
                        let enabled=force.unwrap_or(!present);
                        if enabled==present{return V::Bool(enabled)}
                        // Only one independent local token, following all literal tokens.
                        let mut entries=t.query_classes.iter().map(query_class_entry);
                        let Some((token,0,bit))=entries.next_back() else{return V::Failure(WebError::NotSupportedError)};
                        if token!=name || bit!=1<<13 || t.class_fields.len()!=1 ||
                            entries.any(|(n,g,l)|n==name||g!=0||l!=0) || t.class_fields[0].starts_with('$'){
                            return V::Failure(WebError::NotSupportedError)
                        }
                        next.class=if prior.class.is_some(){None}else{Some((node.classes&bit,bit))};
                        V::Bool(enabled)
                    }
                    W::InlineOpacity(write,priority)=>{
                        if t.inline.iter().any(|&(k,_)|matches!(k,"opacity"|"$css")){
                            return V::Failure(WebError::NotSupportedError)
                        }
                        let old=V::Text(match prior.opacity{
                            Some((_,true)) if priority=>"important".into(),
                            Some((v,_)) if !priority=>v.to_string(),
                            _=>String::new(),
                        });
                        let Some((value,important))=write else{return old};
                        next.opacity=if value.is_empty(){None}else{
                            let Ok(Some(Inline::Measure("opacity",UsedScalar::Number(v))))=Inline::parse("opacity",&value) else{return old};
                            Some((v,important))
                        };
                        old
                    }
                    _=>unreachable!(),
                };
                if next!=prior{
                    let key=key.clone();
                    if next.class==prior.class
                        && Inline::opacity(&node.inline)==prior.opacity_value(t,node.variant)
                        && t.measures[node.variant].is_empty()
                    {
                        match live.apply_opacity(scene,&key,node,next.opacity_value(t,node.variant)){
                            Ok(true)=>{
                                let variant=node.variant;
                                let mounted=live.mounted.get_mut(&key).expect("current opacity instance");
                                let items=mounted.inline_mut(&live.empty_content);
                                items.retain(|item|item.name()!=Some("opacity"));
                                next.project_opacity(t,variant,items);
                                live.commit_declarations(key,next);
                                self.web_dirty.set(true);
                                return reply
                            }
                            Ok(false)=>{}
                            Err(_)=>return V::Failure(WebError::NotSupportedError),
                        }
                    }
                    let ink=next.class!=prior.class && self.isolated_ink(live,scene,&key,node);
                    // The flat index already maps native handles to list
                    // positions. Never retain another reverse map for classes.
                    let row=ink.then(||live.flat.as_ref()?.handles.get(&node.handle).copied()).flatten();
                    live.commit_declarations(key.clone(),next);
                    if !ink && !self.validate_declarations(live,scene){
                        live.commit_declarations(key,prior);
                        return V::Failure(WebError::NotSupportedError)
                    }
                    let focused=scene.focused();
                    if let Some((list,index))=row{
                        self.model.changes.borrow_mut().indices.entry(list.into()).or_default().insert(index);
                    }else{
                        live.declaration_edit=Some(key.0);
                    }
                    let result=live.sync(scene,&self.model);
                    live.declaration_edit=None;
                    if result.is_err(){
                        // A native fault can still differ from validation. Do
                        // not retry a failed projection in the web callback.
                        live.commit_declarations(key,prior);
                        if row.is_some(){self.model.changes.borrow_mut().indices.clear();}
                        self.model.changes.borrow_mut().structural=true;
                        restore_focus(scene,focused);
                        return V::Failure(WebError::NotSupportedError)
                    }
                    self.web_dirty.set(true);
                }
                return reply
            }
            // @set_editor_value
            if let W::SetAriaValueNow(value)=op{
                let Some(a)=&node.spin_attr else{return V::Bool(false)};
                a.reflect(value);
                self.web_dirty.set(true);
                return V::Bool(node.apply_spin(scene))
            }
            if let W::PaintPath(id,command)=op{
                let effects=self.effects.borrow();
                let Some(path)=effects.paths.get(&id).and_then(|p|p.clone().finish())else{return V::Bool(false)};
                let ok=self.ports.borrow_mut().paint_path(scene,instance,&path,command).is_some();
                if ok{self.web_dirty.set(true)}
                return V::Bool(ok)
            }
            if matches!(op,W::TextAlign|W::SetTextAlign(_)|W::TextBaseline|W::SetTextBaseline(_)|W::Font|W::SetFont(_)
                |W::CreateGradient(_)|W::ColorStop(..)|W::SetGradient(..)|W::ExportCanvas(..)
                |W::GetTransform|W::LineCap|W::SetLineCap(_)|W::LineJoin|W::SetLineJoin(_)|W::GlobalCompositeOperation|W::SetGlobalCompositeOperation(_)|W::ImageSmoothingEnabled|W::SetImageSmoothingEnabled(_)|W::MiterLimit|W::SetMiterLimit(_)|W::ShadowBlur|W::SetShadowBlur(_)|W::ShadowOffsetX|W::SetShadowOffsetX(_)|W::ShadowOffsetY|W::SetShadowOffsetY(_)|W::ShadowColor|W::SetShadowColor(_)|W::IsPointInStroke(_)|W::IsPointInPath(..)|W::MeasureText(_)|W::LineDashOffset|W::SetLineDashOffset(_)|W::GetLineDash|W::GetImageData(..)|W::PutImageData(..)|W::DrawImage(..)){
                if let W::DrawImage(source,..)=&op && live.by_instance(*source).is_none(){return V::Missing}
                let paint=matches!(op,W::PutImageData(..)|W::DrawImage(..));
                let result=self.ports.borrow_mut().canvas_operation(scene,instance,op).unwrap_or(V::Missing);
                if paint&&matches!(result,V::Bool(true)){self.web_dirty.set(true)}
                return result
            }
            if matches!(op,W::FillStyle|W::StrokeStyle|W::GlobalAlpha|W::LineWidth){return self.ports.borrow().canvas_state(instance,op).unwrap_or(V::Missing)}
            if matches!(op,W::Context(_)|W::ContextBatch(_)){
                let spec=&live.specs[key.0];
                if spec.source_tag!="canvas"||spec.graphics.is_some(){return V::Bool(false)}
                let mut ports=self.ports.borrow_mut();
                let ok=ports.context(scene,h,instance,op).is_some();
                if ok{self.web_dirty.set(true)}
                return V::Bool(ok)
            }
            if matches!(op,W::Observe(..)|W::ReadObservation(_)|W::AnimationTime(_)|W::AnimationPaused(_)|W::AnimationState(_)|W::Animate(..)|W::AnimateWithOptions(..)|W::FinishAnimation(_)|W::PauseAnimation(..)|W::CancelAnimation(_)){
                let read=matches!(op,W::AnimationTime(_)|W::AnimationPaused(_)|W::AnimationState(_)|W::ReadObservation(_));
                let result=self.effects.borrow_mut().apply(instance,h,scene,op);
                if !read&&matches!(result,V::Number(_)|V::Bool(true)){self.web_dirty.set(true)}
                return result
            }
            match &op{
                W::Children|W::ChildCount|W::ChildAt(_)|W::NamedItem(_)|W::LastChild|W::Next|W::Previous=>{
                    // by_instance above resolves this position in the existing Live index.
                    let Some(&index)=live.positions.get().and_then(|map|map.get(&instance)) else{return V::Missing};
                    let element=|k:&Key|if live.specs[k.0].source_element(){live.mounted.get(k)}else{None};
                    let parent=|m:&Mounted|m.logical_parent(&live.mounted,&live.specs).map(|(k,_)|k);
                    let after=live.order[index+1..].iter().filter_map(element);
                    if matches!(op,W::Previous|W::Next){
                        let owner=parent(node);
                        let sibling=|m:&&Mounted|parent(m)==owner;
                        let before=live.order[..index].iter().rev().filter_map(element);
                        return if matches!(op,W::Previous){before.into_iter().find(sibling)}else{after.into_iter().find(sibling)}.map(one).unwrap_or(V::Missing)
                    }
                    let mut children=after.filter(|m|parent(m)==Some(key));
                    return match op{
                        W::ChildCount=>V::Number(children.count() as f64),
                        W::NamedItem(name)=>children.find(|m|!name.is_empty()&&m.semantics.element_id.as_deref()==Some(name.as_str())).map(one).unwrap_or(V::Missing),
                        W::ChildAt(i)=>children.nth(i).map(one).unwrap_or(V::Missing),
                        W::LastChild=>children.next_back().map(one).unwrap_or(V::Missing),
                        _=>V::Nodes(children.map(|m|m.instance).collect())
                    }
                }
                W::Contains(id)=>return V::Bool(live.by_instance(*id).is_some_and(|(k,_)|k==key||tree.descendant(k,instance))),
                W::TextContent=>{
                    let mut text=String::new();
                    for k in &live.order {
                        let Some(m)=live.mounted.get(k) else {continue};
                        if k==key || tree.descendant(k,instance){m.with_source_text(&live.specs[k.0],|part|text.push_str(part));}
                    }
                    return V::Text(text)
                }
                W::LocalName=>return V::Text(tree.tag(key).to_ascii_lowercase()),
                W::Attribute(name)=>return match name.to_ascii_lowercase().as_str(){
                    "aria-selected"=>node.aria_selected(&live.specs[key.0]).map(|v|V::Text(v.to_string())).unwrap_or(V::Missing),
                    "aria-valuetext" if live.specs[key.0].value_text.is_some()=>node.value_text.clone().map(V::Text).unwrap_or(V::Missing),
                    "aria-hidden" if live.specs[key.0].aria_hidden.is_some()=>V::Text(node.semantics.aria_hidden.to_string()),
                    "aria-owns"=>node.semantics.owns.clone().map(V::Text).unwrap_or(V::Missing),
                    "aria-activedescendant"=>node.semantics.active_descendant.clone().map(V::Text).unwrap_or(V::Missing),
                    "aria-expanded"=>node.semantics.expanded.map(|v|V::Text(v.to_string())).unwrap_or(V::Missing),
                    "aria-checked" if node.semantics.tree_checked.is_some()=>V::Text(node.semantics.tree_checked.flatten().map(|v|v.to_string()).unwrap_or_else(||"mixed".into())),
                    attr if matches!(attr,"type"|"aria-roledescription"|"aria-level"|"aria-posinset"|"aria-setsize"|"aria-orientation") || attr.starts_with("data-")=>node.semantics.data_attrs.as_deref().unwrap_or_default().iter()
                        .find(|(key,_)|key.eq_ignore_ascii_case(attr)).map(|(_,v)|V::Text(v.clone())).unwrap_or(V::Missing),
                    "href"=>node.semantics.href.clone().map(V::Text).unwrap_or(V::Missing),
                    "disabled" if node.html_disabled(live.specs[key.0].source_tag)=>V::Text(String::new()),
                    "tabindex"=>node.semantics.index.map(|i|V::Text(i.to_string())).unwrap_or(V::Missing),
                    "id"=>tree.id(key).map(|s|V::Text(s.into())).unwrap_or(V::Missing),
                    "class"=>{let value=tree.classes(key).collect::<Vec<_>>().join(" ");if value.is_empty(){V::Missing}else{V::Text(value)}},
                    "name"|"value"=>node.semantics.button_attrs.as_ref().and_then(|attrs|attrs[usize::from(name.eq_ignore_ascii_case("value"))].clone()).map(V::Text).unwrap_or(V::Missing),
                    "role"=>node.semantics.bound_role.or(live.specs[key.0].authored_role).map(|s|V::Text(s.into())).unwrap_or(V::Missing),
                    "placeholder"=>node.placeholder.clone().map(V::Text).unwrap_or(V::Missing),
                    _=>V::Missing
                },
                W::Checked if matches!(live.specs[key.0].role,Some("radio"|"checkbox"|"switch"))=>return V::Bool(node.state),
                W::Indeterminate if live.specs[key.0].role==Some("checkbox")=>return V::Bool(node.semantics.mixed),
                W::Checked|W::Indeterminate=>return V::Missing,
                W::Required=>return V::Bool(node.constraint_required),
                W::Disabled=>return V::Bool(node.html_disabled(live.specs[key.0].source_tag)),
                W::Placeholder=>return if scene.editor(h).is_some(){V::Text(node.placeholder.clone().unwrap_or_default())}else{V::Missing},
                W::Value|W::TextLength|W::Direction=>{
                    let Some(editor)=scene.editor(h).filter(|e|!e.is_password()) else{return V::Missing};
                    return match op{
                        W::Value=>V::Text(editor.display_text()),
                        W::TextLength=>V::Number(editor.display_text().encode_utf16().count() as f64),
                        _=>{
                            use ruvue_runtime::app::SelectionDirection::*;
                            if let Some([a,b])=web_preedit_selection(editor){
                                return V::Direction(if a>b{Backward}else if a<b{Forward}else{None})
                            }
                            let [a,b]=editor.selection_offsets();
                            let mut effects=self.effects.borrow_mut();
                            let direction=match effects.directions.get(&instance){
                                Some((offsets,d)) if *offsets==[a,b]=>*d,
                                _=>{effects.directions.remove(&instance);if a>b{Backward}else if a<b{Forward}else{None}}
                            };
                            V::Direction(direction)
                        }
                    }
                }
                W::Connected=>return V::Bool(true),
                W::Matches(_)=>return V::Bool(selector.unwrap().matches(&tree,key)),
                W::EventPath(bubbles,name,interface)=>{
                    let path=std::iter::successors(Some(key),|at|tree.parent(at))
                        .map_while(|at|live.mounted.get(at).map(|m|m.instance)).collect();
                    return V::event_path(path,*bubbles,name,interface)
                }
                W::Closest(_)|W::Parent=>{
                    let mut next=if matches!(op,W::Parent){tree.parent(key)}else{Some(key)};
                    while let Some(at)=next{
                        if selector.as_ref().is_none_or(|s|s.matches(&tree,at)){
                            return live.mounted.get(at).map(one).unwrap_or(V::Missing)
                        }
                        next=tree.parent(at);
                    }
                    return V::Nodes(vec![])
                }
                W::Classes=>{
                    let mut names=vec![];
                    for name in tree.classes(key){if !names.iter().any(|c|c==name){names.push(name.to_owned())}}
                    return V::Classes(names)
                }
                W::Style=>{
                    let fx=(live.specs[key.0].effects)(node.variant);
                    let size=scene.layout_boxes(h).ok().flatten().and_then(|b| {
                        let (_,style)=scene.properties(h).ok()?;
                        Some(if style.box_sizing==ui::taffy::BoxSizing::ContentBox {
                            [b.content_rect[2],b.content_rect[3]]
                        } else { b.border_size })
                    });
                    return V::Style(StyleSnapshot{
                        width:size.map(|v|v[0]),height:size.map(|v|v[1]),
                        opacity:Inline::opacity(&node.inline).unwrap_or(fx.opacity),z_index:fx.z.unwrap_or_default(),z_index_auto:fx.z.is_none()
                    })
                }
                W::ClientWidth|W::ClientHeight|W::OffsetWidth|W::OffsetHeight=>{
                    let Some(size)=css_box_size(scene,h,matches!(op,W::ClientWidth|W::ClientHeight)) else{return V::Missing};
                    return V::Number(size[usize::from(matches!(op,W::ClientHeight|W::OffsetHeight))].round().into())
                }
                W::OverlayGeometry=>return placed_overlay(scene,h).map_or(V::Missing,V::Geometry),
                W::SelectedOverlayCandidate=>return chosen_overlay(scene,h).map_or(V::Missing,V::Overlay),
                W::Rect=>{
                    // Mounted elements without a CSS box have an empty rect.
                    // Retired instances and pending layout keep Missing.
                    let Some(bounds)=client_bounds(scene,h,node.hidden || live.specs[key.0].contents) else{return V::Missing};
                    let [x,y,w,height]=bounds.map(f64::from);
                    return V::Rect(DomRect::new(x,y,w,height))
                }
                W::ScrollWidth=>return css_scroll_width(scene,h).map_or(V::Missing,V::Number),
                W::ScrollHeight=>return css_scroll_height(scene,h).map_or(V::Missing,V::Number),
                W::ScrollTop=>return V::Number(scene.scroll_range(h).map_or(0.,|r|r.0)),
                W::ScrollLeft=>return V::Number(scene.horizontal_range(h).map_or(0.,|r|r.0)),
                W::ReadOnly=>return V::Bool(scene.editor(h).is_some_and(ui::Editor::is_read_only)),
                W::SelectedText|W::Selection=>{
                    let Some(editor)=scene.editor(h).filter(|e|!e.is_password()) else{return V::Missing};
                    if let Some(mut offsets)=web_preedit_selection(editor){
                        let display=editor.display_text();
                        offsets.sort();
                        if matches!(op,W::SelectedText){return V::Text(display[offsets[0]..offsets[1]].to_owned())}
                        return V::Selection(offsets.map(|i|display[..i].encode_utf16().count()))
                    }
                    if matches!(op,W::SelectedText){return V::Text(editor.selected().into())}
                    let mut offsets=editor.selection_offsets().map(|i|editor.text()[..i].encode_utf16().count());
                    offsets.sort();
                    return V::Selection(offsets)
                }
                _=>{}
            }
            // Blur is owner-checked by Scene and cancels preedit. Other
            // mutations must not displace the IME-owned selection.
            if !matches!(op,W::Blur) && (Self::host_flags(live,node)!=(false,false)||scene.editor(h).is_some_and(ui::Editor::composing)){return V::Bool(false)}
            let applied=match op {
                W::CanUse=>return V::Bool(true),
                W::Blur=>/* @web_element_blur */ false,
                W::Focus=>scene.focus_preserving_modality(h).is_ok() && scene.focused()==Some(h),
                W::ScrollTo(options)|W::ScrollBy(options)=>{
                    use ruvue_runtime::app::ScrollBehavior;
                    let by=matches!(op,W::ScrollBy(_));
                    let position=|opt:Option<f64>,range:Option<(f64,f64)>|{
                        let current=range.map_or(0.,|r|r.0);
                        opt.map_or(current,|v|if by{current+v}else{v})
                    };
                    let x=position(options.left,scene.horizontal_range(h));
                    let y=position(options.top,scene.scroll_range(h));
                    if !x.is_finite()||!y.is_finite(){return V::Bool(false)}
                    self.effects.borrow_mut().scroll_origins.entry(instance).or_insert_with(||[
                        scene.horizontal_range(h).map_or(0.,|r|r.0),scene.scroll_range(h).map_or(0.,|r|r.0)
                    ]);
                    scene.stop_scroll(h);
                    if options.behavior==ScrollBehavior::Smooth&&!live.reduce_motion{
                        scene.smooth_scroll(h,[x,y],[0.,0.],std::time::Duration::from_millis(250)).is_ok()
                    }else{scene.scroll_xy(h,x,y).is_ok()}
                }
                W::ScrollIntoView(options)=>{
                    let smooth=options.behavior==ruvue_runtime::app::ScrollBehavior::Smooth&&!live.reduce_motion;
                    let mut next=tree.parent(key);
                    let mut found=false;
                    let mut child=h;
                    let mut bounds=scene.layout_bounds(h).ok().flatten();
                    while let Some(at)=next{
                        let p=live.mounted[at].handle;
                        if let Some((y,_))=scene.scroll_range(p){
                            scene.stop_scroll(p);
                            let x=scene.horizontal_range(p).map_or(0.,|range|range.0);
                            let [ox,oy]=*self.effects.borrow_mut().scroll_origins.entry(live.mounted[at].instance).or_insert([x,y]);
                            let mut movement=None;
                            let result=if let (Some([l,t,w,height]),Ok(Some([px,py,pw,ph])))=(bounds,scene.layout_bounds(p)){
                                let tx=(x+options.inline.distance(l-px+(ox-x) as f32,w,pw)).clamp(0.,scene.horizontal_range(p).map_or(0.,|r|r.1.max(0.)));
                                let ty=(y+options.block.distance(t-py+(oy-y) as f32,height,ph)).clamp(0.,scene.scroll_range(p).unwrap().1.max(0.));
                                if smooth{
                                    movement=Some([tx-ox,ty-oy]);
                                    scene.smooth_scroll(p,[tx,ty],[0.,0.],std::time::Duration::from_millis(250)).map(|_|true)
                                }else{scene.scroll_xy(p,tx,ty)}
                            }else if smooth||options.block==ruvue_runtime::app::ScrollAlignment::Center||options.block==ruvue_runtime::app::ScrollAlignment::End||options.inline!=ruvue_runtime::app::ScrollAlignment::Nearest{
                                return V::Bool(false)
                            }else{scene.reveal(p,child)};
                            if result.is_err(){return V::Bool(false)}
                            found=true;
                            if let Some(rect)=bounds.as_mut(){
                                let [dx,dy]=movement.unwrap_or_else(||[scene.horizontal_range(p).map_or(0.,|r|r.0)-ox,scene.scroll_range(p).map_or(0.,|r|r.0)-oy]);
                                rect[0]-=dx as f32;
                                rect[1]-=dy as f32;
                            }else{bounds=scene.layout_bounds(p).ok().flatten();}
                            child=p;
                        }
                        next=tree.parent(at);
                    }
                    found
                }
                W::Select|W::SetSelectionRange(..)=>{
                    let Some(editor)=scene.editor(h).filter(|e|!e.is_password()) else{return V::Bool(false)};
                    let text=editor.text();
                    let len=text.encode_utf16().count();
                    let [a,b]=if let W::SetSelectionRange(a,b,_)=op{[a.min(b).min(len),b.min(len)]}else{[0,len]};
                    let (Some(start),Some(end))=(byte_offset(text,a),byte_offset(text,b)) else{return V::Bool(false)};
                    let backward=matches!(op,W::SetSelectionRange(_,_,ruvue_runtime::app::SelectionDirection::Backward));
                    let offsets=if backward{[end,start]}else{[start,end]};
                    if scene.set_editor_selection(h,offsets[0],offsets[1]).is_err(){return V::Bool(false)}
                    let mut effects=self.effects.borrow_mut();
                    if let W::SetSelectionRange(_,_,direction)=op{
                        effects.directions.insert(instance,(offsets,direction));
                    }else{effects.directions.remove(&instance);}
                    true
                }
                W::Undo|W::InsertText(_) if scene.focused()==Some(h) && scene.editor(h).is_some_and(|e|!e.is_read_only())=>{
                    if let W::InsertText(text)=op{ text.len()<=65536 && scene.edit(ui::Edit::Commit(text)) }
                    else{scene.edit(ui::Edit::Undo)}
                }
                _=>false
            };
            if applied { self.web_dirty.set(true); }
            V::Bool(applied)
        })
    }
}
