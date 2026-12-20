#[derive(Default)]
struct NativeEvents {
    tree:std::rc::Rc<standard_input::InputTree>,
    bound:BTreeMap<Key,(Handle,u64,ViewTable<(&'static str,&'static str,Option<&'static str>)>,std::rc::Rc<[Option<String>]>,Vec<ui::ListenerId>,Option<bool>)>,
    ready:bool,
    dynamic:bool,
    hooks:WebHooks,
    subscriptions:BTreeMap<u64,ruvue_runtime::app::Registration>,
    // @dialog_state
    proposals:std::collections::HashMap<ruvue_runtime::events::Element,String>,
    selection_configured:bool,
    motions:standard_input::MotionQueue,
    toggles:standard_input::ToggleQueue,
    disclosures:std::collections::HashMap<ruvue_runtime::events::Element,bool>,
}
// Only dynamic subscriptions without a corresponding template hook own
// extra Ruvis tokens. Scroll and scrollend share a single native observer.
#[derive(Default)]
struct WebHooks(std::collections::HashMap<(ruvue_runtime::events::Element,bool),(u64,Vec<ui::ListenerId>)>);
impl WebHooks {
    fn group(kind:ruvue_runtime::events::Kind)->Option<bool>{
        use ruvue_runtime::events::Kind::*;
        match kind { Scroll|Scrollend=>Some(true),Dragenter|Dragleave|Dragover|Drop=>Some(false),_=>None }
    }
    fn ensure(&mut self,tree:&std::rc::Rc<standard_input::InputTree>,scene:&mut Scene,m:&Mounted,
        spec:&Template,kind:ruvue_runtime::events::Kind)->Result<(),String>{
        use ruvue_runtime::events::Kind;
        let el=tree.element(m.handle).ok_or("Missing Router element")?;
        if kind==Kind::Change && spec.editor.is_some(){tree.watch_change(el);}
        let Some(scroll)=Self::group(kind) else{return Ok(())};
        if self.0.contains_key(&(el,scroll)) || spec.standard.iter().any(|(name,_,_)|
            Kind::parse(name.split('.').next().unwrap_or_default()).and_then(Self::group)==Some(scroll)){
            return Ok(())
        }
        let ids=if scroll{
            tree.observe_scroll(scene,m.handle).map_err(|e|format!("Scroll: {e:?}"))?.to_vec()
        }else{
            vec![tree.observe_drop(scene,m.handle).map_err(|e|format!("Drop: {e:?}"))?]
        };
        self.0.insert((el,scroll),(m.instance,ids));
        Ok(())
    }
    fn prune(&mut self,scene:&mut Scene,tree:&standard_input::InputTree,subs:&BTreeMap<u64,ruvue_runtime::app::Registration>){
        self.0.retain(|&(el,scroll),(id,tokens)|{
            if tree.router.mounted(el) && subs.values().any(|reg|reg.instance==*id && Self::group(reg.kind)==Some(scroll)){return true}
            for token in tokens.drain(..){scene.unlisten(token);}
            false
        });
    }
}
impl Live {
    fn form_event(&self,h:Handle,kind:ruvue_runtime::events::Kind,submitter:Option<Handle>)->bool{
        use ruvue_runtime::events::{Kind,Event,Data};
        let tree=&self.native_events.tree;
        if !self.native_events.ready{return false}
        let Some(el)=tree.element(h) else{return true};
        let data=if kind==Kind::Submit{
            Data::Submit{submitter:submitter.and_then(|handle|tree.element(handle))}
        }else{Data::Base};
        let event=Event::new(kind,data,kind!=Kind::Invalid,true).expect("form event flags");
        !tree.router.dispatch(el,&event).is_ok_and(|o|o.target_alive&&!o.default_prevented)
    }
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
            // @drag_install
            // @dialog_install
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
        state.bound.retain(|key,(h,id,old,versions,tokens,drag_mode)|{
            if self.mounted.get(key).is_some_and(|m|m.handle==*h && m.instance==*id && m.versions==*versions && self.specs[key.0].standard[..]==old[..] && self.specs[key.0].draggable==*drag_mode){return true}
            for token in tokens.drain(..){scene.unlisten(token);}
            tree.remove(*h);
            false
        });
        state.proposals.retain(|el,_|tree.router.mounted(*el));
        let mut selected=Vec::new();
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
                    let form=Self::owner_key(&self.specs,&self.order,&self.mounted,key).map(|k|self.mounted[k].handle);
                    let group=format!("{:?}",(name,radio_owner(name,&key.1)?,form));
                    tree.router.set_radio(el,group.into(),m.state)
                } else {
                    tree.router.set_checkbox(el,ruvue_runtime::events::CheckboxState{
                        checked:m.state,indeterminate:m.semantics.mixed,
                    })
                }.map_err(|e|format!("Choice state: {e:?}"))
            };
            if state.bound.contains_key(key) && let Some(el)=tree.element(h){
                tree.router.set_id(el,m.semantics.element_id.as_deref()).map_err(|e|format!("Element id: {e:?}"))?;
                if checkbox || radio {sync_choice(el)?;}
                continue
            }
            let fresh=tree.element(h).is_none();
            if let Some((_,_,_,_,tokens,_))=state.bound.remove(key){for token in tokens{scene.unlisten(token);}}
            let parent=m.parent.as_ref().and_then(|k|self.mounted.get(k)).and_then(|m|tree.element(m.handle));
            // @dialog_register
            let el=tree.mount(h,parent).map_err(|e|format!("Event tree: {e:?}"))?;
            tree.router.set_id(el,m.semantics.element_id.as_deref()).map_err(|e|format!("Element id: {e:?}"))?;
            if checkbox || radio {
                sync_choice(el)?;
                // Vue installs the choice model on change, ahead of user bubble listeners.
                if let Some(action)=spec.event {
                    let queue=self.keys.clone();
                    let at=key.clone();
                    let version=m.generation.clone();
                    tree.router.listen(el,Kind::Change,Default::default(),move|router,ctx|{
                        if ctx.target()==el {
                            let checked=router.checkbox(el).is_none_or(|state|state.checked);
                            queue.borrow_mut().push(RoutedCall::Choice(action,at.clone(),h,version.clone(),checked));
                        }
                    }).map_err(|e|format!("Choice model: {e:?}"))?;
                }
            }
            if let Some([_,accept,_])=spec.selection {
                let queue=self.keys.clone();
                let row=key.1.clone();
                let version=m.generation.clone();
                tree.router.listen(el,Kind::Change,Default::default(),move|_,ctx|{
                    if ctx.target()==el && matches!(ctx.event.data(),Data::SelectValue(_)){
                        queue.borrow_mut().push(RoutedCall::Key(accept,row.clone(),version.clone()));
                    }
                }).map_err(|e|format!("Select model: {e:?}"))?;
            }
            // @seed_selection
            let mut ids=Vec::new();
            let mut scroll=false;
            let mut drop_target=false;
            // @drag_source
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
                    if let Data::Pointer(p)=ctx.event.data(){
                        match event {
                            "@setPointerCapture"=>{let _=router.set_pointer_capture(ctx.current_target,p.pointer_id);return;}
                            "@releasePointerCapture"=>{let _=router.release_pointer_capture(ctx.current_target,p.pointer_id);return;}
                            _=>{}
                        }
                    }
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
                        Data::FormData(data)=>values.push(V::String(data.event_json())),
                        Data::Submit{submitter:Some(el)}=>values.push(V::String(router.id(*el).unwrap_or_default())),
                        Data::Base if ctx.event.kind()==Kind::Invalid=>values.push(V::String(router.id(ctx.target()).unwrap_or_default())),
                        Data::SelectValue(text)|Data::TextCommit(text)=>values.push(V::String(text.clone())),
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
            if fresh && spec.popup.is_some_and(|(..,anchored)|anchored) && spec.close.is_none(){
                state.toggles.push(tree,h,true,None);
            }
            state.bound.insert(key.clone(),(h,m.instance,spec.standard.clone(),m.versions.clone(),ids,spec.draggable));
        }
        let registrations=&mut state.subscriptions;
        registrations.retain(|_,registration|{
            let target=Self::lookup_instance(&self.positions,&self.order,&self.mounted,registration.instance).map(|(_,m)|m)
                .and_then(|m|tree.element(m.handle));
            registration.bind(&tree.router,target)
        });
        state.hooks.prune(scene,tree,registrations);
        for reg in registrations.values(){
            if let Some((key,m))=Self::lookup_instance(&self.positions,&self.order,&self.mounted,reg.instance){
                state.hooks.ensure(tree,scene,m,&self.specs[key.0],reg.kind)?;
            }
        }
        // Finish mounting the path before publishing the two independent events.
        for key in &self.order {
            let Some([_,accept,discard])=self.specs[key.0].selection else{continue};
            let Some(m)=self.mounted.get(key) else{continue};
            let Some(el)=tree.element(m.handle) else{continue};
            if let Some(text)=m.semantics.proposal.as_deref().and_then(|s|s.strip_prefix('+')){
                if !state.proposals.get(&el).is_some_and(|old|old==text){
                    state.proposals.insert(el,text.into());
                    selected.push((key,m,el,text,accept,discard));
                }
            }else{state.proposals.remove(&el);}
        }
        for (key,m,el,text,accept,discard) in selected {
            let begin=self.keys.borrow().len();
            for kind in [Kind::Input,Kind::Change] {
                if !tree.router.mounted(el){break;}
                let event=ruvue_runtime::events::Event::new(kind,Data::SelectValue(text.into()),true,false)
                    .map_err(|e|format!("Select event: {e:?}"))?;
                tree.router.dispatch(el,&event).map_err(|e|format!("Select dispatch: {e:?}"))?;
            }
            let mut queue=self.keys.borrow_mut();
            if !queue[begin..].iter().any(|r|matches!(r,RoutedCall::Key(id,_,_) if *id==accept)) {
                queue.push(RoutedCall::Key(discard,key.1.clone(),m.generation.clone()));
            }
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
