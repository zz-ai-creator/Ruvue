#[derive(Default)]
struct NativeEvents {
    tree:std::rc::Rc<standard_input::InputTree>,
    bound:BTreeMap<Key,(Handle,u64,ViewTable<(&'static str,&'static str,Option<&'static str>)>,Vec<Option<String>>,Vec<ui::ListenerId>)>,
    ready:bool,
    selection_configured:bool,
    motions:standard_input::MotionQueue,
    toggles:standard_input::ToggleQueue,
    disclosures:std::collections::HashMap<ruvue_runtime::events::Element,bool>,
}
impl Live {
    fn before_toggle(&self,target:Handle,opening:bool,source:Option<Handle>)->bool {
        standard_input::ToggleQueue::before(&self.native_events.tree,target,opening,source)
    }
    fn queue_toggle(&self,target:Handle,opening:bool,source:Option<Handle>) {
        self.native_events.toggles.push(&self.native_events.tree,target,opening,source);
    }
    fn sync_standard(&mut self,scene:&mut Scene)->Result<(),String>{
        use ruvue_runtime::events::{Data,Handler,Kind,Site,event_binding};
        use ruvue_runtime::Value as V;
        let needs_input=self.needs_standard_input();
        let state=&mut self.native_events;
        if !state.ready && !needs_input{return Ok(())}
        let tree=&state.tree;
        if !state.ready {
            tree.install(scene);
            let dismissal=self.light_dismiss.clone();
            tree.observe_raw(move |_,event,reply|{
                use ui::{PointerPhase,RawInput};
                let mut state=dismissal.borrow_mut();
                if state.stack.is_empty(){return}
                match event {
                    RawInput::Key{event,..} if event.pressed && event.key=="Escape" && !reply.prevent_default=>{
                        let target=*state.stack.last().unwrap();
                        state.queue.push((target,true));
                        reply.prevent_default=true;
                    }
                    RawInput::Pointer{hit,contact,buttons,..}=>{
                        let owner=hit.and_then(|h|state.owners.get(&h).copied());
                        match contact.phase {
                            PointerPhase::Start if buttons.count_ones()==1=>state.start=Some((contact.id,owner)),
                            PointerPhase::End if *buttons==0=>{
                                if state.start.take()==Some((contact.id,owner)){
                                    let close:Vec<_>=state.stack.iter().rev().copied().take_while(|h|Some(*h)!=owner).collect();
                                    state.queue.extend(close.into_iter().map(|h|(h,false)));
                                }
                            }
                            PointerPhase::Cancel=>state.start=None,
                            _=>{}
                        }
                    }
                    _=>{}
                }
            });
            tree.install_editor(scene);
            // @install_clipboard
            state.ready=true;
        }
        if !state.selection_configured {
            // @install_selection
            state.selection_configured=true;
        }
        state.bound.retain(|key,(h,id,old,versions,tokens)|{
            if self.mounted.get(key).is_some_and(|m|m.handle==*h && m.instance==*id && m.versions==*versions && self.specs[key.0].standard[..]==old[..]){return true}
            for token in tokens.drain(..){scene.unlisten(token);}
            tree.remove(*h);
            false
        });
        state.disclosures.retain(|el,_| tree.router.mounted(*el));
        for key in &self.order{
            let Some(m)=self.mounted.get(key) else{continue};
            let h=m.handle;
            if self.specs[key.0].source_tag=="summary"
                && let Some(parent)=m.parent.as_ref()
                && self.specs[parent.0].source_tag=="details"
                && let Some(owner)=self.mounted.get(parent)
                && let Some(el)=tree.element(owner.handle)
                && let Some(open)=m.semantics.expanded
                && state.disclosures.insert(el,open).unwrap_or(false)!=open
            {
                state.toggles.push(tree,owner.handle,open,None);
            }
            let spec=&self.specs[key.0];
            let checkbox=spec.source_tag=="input" && spec.role==Some("checkbox");
            let radio=spec.source_tag=="input" && spec.role==Some("radio");
            let sync_choice=|el|->Result<(),String>{
                if radio {
                    let name=spec.radio_group.ok_or("Missing radio group")?;
                    let mut owner=m.parent.as_ref();
                    let mut form=None;
                    while let Some(pk)=owner {
                        let p=&self.mounted[pk];
                        if self.specs[pk.0].role==Some("form"){form=Some(p.handle);break;}
                        owner=p.parent.as_ref();
                    }
                    let group=format!("{:?}",(name,radio_owner(name,&key.1)?,form));
                    tree.router.set_radio(el,group.into(),m.state)
                } else {
                    tree.router.set_checkbox(el,ruvue_runtime::events::CheckboxState{
                        checked:m.state,indeterminate:m.semantics.mixed,
                    })
                }.map_err(|e|format!("Choice state: {e:?}"))
            };
            if state.bound.contains_key(key) && let Some(el)=tree.element(h){
                if checkbox || radio {sync_choice(el)?;}
                continue
            }
            if let Some((_,_,_,_,tokens))=state.bound.remove(key){for token in tokens{scene.unlisten(token);}}
            let parent=m.parent.as_ref().and_then(|k|self.mounted.get(k)).and_then(|m|tree.element(m.handle));
            if matches!(spec.source_tag,"$details-content"|"$progress-track"|"$progress-value") {
                tree.project_box(h,parent.ok_or("Missing anonymous box event owner")?);
                state.bound.insert(key.clone(),(h,m.instance,spec.standard.clone(),m.versions.clone(),Vec::new()));
                continue;
            }
            let el=tree.mount(h,parent).map_err(|e|format!("Event tree: {e:?}"))?;
            if checkbox || radio {
                sync_choice(el)?;
                // Vue installs the choice model on change, ahead of user bubble listeners.
                if let Some(action)=spec.event {
                    let queue=self.keys.clone();
                    let row=key.1.clone();
                    let version=m.generation.clone();
                    tree.router.listen(el,Kind::Change,Default::default(),move|_,ctx|{
                        if ctx.target()==el {
                            queue.borrow_mut().push(RoutedCall::Key(action,row.clone(),version.clone()));
                        }
                    }).map_err(|e|format!("Choice model: {e:?}"))?;
                }
            }
            // @seed_selection
            let mut ids=Vec::new();
            let mut scroll=false;
            let mut drop_target=false;
            for (index,&(name,event,_)) in spec.standard.iter().enumerate(){
                let version=m.versions[spec.keys.len()+index].clone();
                let plan=event_binding::lower(&format!("@{name}"),Handler::Any,0).map_err(|e|e.reason.to_string())?;
                if plan.kind==Kind::Change && spec.editor.is_some(){tree.watch_change(el);}
                // @check_node_parent
                // @check_clipboard
                scroll |= matches!(plan.kind,Kind::Scroll|Kind::Scrollend);
                drop_target |= matches!(plan.kind,Kind::Dragenter|Kind::Dragleave|Kind::Dragover|Kind::Drop);
                let row=key.1.clone();
                let queue=self.keys.clone();
                let input_tree=(plan.kind==Kind::Input && spec.lazy_editor).then(||std::rc::Rc::downgrade(tree));
                let mut site=Site::default();
                site.install(&tree.router,el,plan,move|router,ctx|{
                    let mut values=Vec::new();
                    if let Some(version)=&version{values.extend([V::String(version.clone()),V::String(row.clone())]);}
                    match ctx.event.data(){
                        Data::Toggle{old_state,new_state,..}=>{
                            for state in [old_state,new_state] {
                                values.push(V::String(if *state==ruvue_runtime::events::ToggleState::Open {"open"}else{"closed"}.into()));
                            }
                        }
                        Data::Transition{property_name:name,elapsed_time,pseudo_element}|Data::Animation{animation_name:name,elapsed_time,pseudo_element}=>values.extend([V::String(name.clone()),V::Number(*elapsed_time),V::String(pseudo_element.clone())]),
                        Data::Mouse(p)=>{
                            values.extend([p.client_x,p.client_y,p.button as f64,p.buttons as f64].map(V::Number));
                            values.extend([p.modifiers.shift_key,p.modifiers.ctrl_key,p.modifiers.alt_key,p.modifiers.meta_key].map(V::Bool));
                            values.push(V::Number(p.detail as f64));
                        }
                        Data::Keyboard(k)=>{
                            values.extend([V::String(k.key.clone()),V::String(k.code.clone())]);
                            values.extend([k.repeat,k.is_composing,k.modifiers.shift_key,k.modifiers.ctrl_key,k.modifiers.alt_key,k.modifiers.meta_key].map(V::Bool));
                        }
                        Data::Pointer(p)=>{
                            values.extend([p.client_x,p.client_y,p.pointer_id as f64,p.button as f64,p.buttons as f64].map(V::Number));
                            values.extend([p.modifiers.shift_key,p.modifiers.ctrl_key,p.modifiers.alt_key,p.modifiers.meta_key].map(V::Bool));
                            values.extend([V::String(p.pointer_type.into()),V::Bool(p.is_primary),V::Number(p.pressure as f64),V::Number(p.detail as f64)]);
                        }
                        Data::Wheel{mouse,delta,mode}=>values.extend([mouse.client_x,mouse.client_y,delta[0],delta[1],*mode as u8 as f64].map(V::Number)),
                        Data::Input{..} if input_tree.is_some()=>{
                            let Some(value)=input_tree.as_ref().and_then(|t|t.upgrade()).and_then(|t|t.edited_value(ctx.target())) else{return};
                            values.push(V::String(value));
                        }
                        Data::Input{input_type,is_composing,..}=>values.extend([V::String(input_type.clone()),V::Bool(*is_composing)]),
                        Data::TextCommit(text)=>values.push(V::String(text.clone())),
                        Data::Composition(text)=>values.push(V::String(text.clone())),
                        Data::Drag{mouse,..}=>values.extend([mouse.client_x,mouse.client_y].map(V::Number)),
                        _=>{}
                    }
                    if matches!(ctx.event.kind(),Kind::Click|Kind::Input|Kind::Change) {
                        if let Some(state)=router.checkbox(ctx.target()){
                            values.extend([V::Bool(state.checked),V::Bool(state.indeterminate)]);
                        }else if let Some(checked)=router.radio_checked(ctx.target()){
                            values.extend([V::Bool(checked),V::Bool(false)]);
                        }
                    }
                    queue.borrow_mut().push(RoutedCall::Standard(event,row.clone(),name,values));
                }).map_err(|e|format!("Listener: {e:?}"))?;
            }
            if scroll {ids.extend(tree.observe_scroll(scene,h).map_err(|e|format!("Scroll: {e:?}"))?)}
            if drop_target {ids.push(tree.observe_drop(scene,h).map_err(|e|format!("Drop: {e:?}"))?)}
            state.bound.insert(key.clone(),(h,m.instance,spec.standard.clone(),m.versions.clone(),ids));
        }
        for (&h,clocks) in &self.css_clocks{
            let (Some(el),Some(plan))=(tree.element(h),&clocks.previous) else{continue};
            for (&id,a) in clocks.players.iter().zip(&plan.animations){
                state.motions.track(id,el,a.timing.name.to_string(),false);
            }
            for (prop,transition) in &clocks.running {
                if let Some((key,_))=plan.base.iter().find(|(k,_)|css_property(k)==*prop){
                    state.motions.track(transition.id,el,key.to_string(),true);
                }
            }
        }
        state.motions.flush(tree);
        tree.sync_focus(scene);
        Ok(())
    }
}
