// Resolve the runtime beside ui in the host. Prepared Cargo apps can
// import both through ruvue instead of having direct dependencies.
use ruvue_runtime::events;

// Static listeners and script listeners bound by name share one payload order.
// Rust dynamic listeners can only refer to common Event fields.
fn project_native_fields(
    router:&ruvue_runtime::events::Router, ctx:&ruvue_runtime::events::Context<'_>,
    handler:&str,
    values:&mut Vec<ruvue_runtime::Value>,
)->bool {
    use ruvue_runtime::{Value as V,events::{Data,Kind}};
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
        Data::Wheel{mouse,delta,mode}=>{
            values.extend([mouse.client_x,mouse.client_y,delta[0],delta[1],*mode as u8 as f64,delta[2]].map(V::Number));
            values.extend([mouse.modifiers.shift_key,mouse.modifiers.ctrl_key,mouse.modifiers.alt_key,mouse.modifiers.meta_key].map(V::Bool));
        }
        Data::Input{target_value,input_type,is_composing,data}=>{
            if target_value.is_none() && ctx.event.kind()==Kind::Input{return false}
            values.extend([V::String(target_value.as_deref().unwrap_or_default().to_owned()),V::String(input_type.clone()),V::Bool(*is_composing),
                data.clone().map_or_else(||/* @missing_target */V::Null,V::String)]);
        }
        Data::FormData(data)=>values.push(V::String(data.event_json())),
        Data::Submit{submitter}=>values.push(submitter.map_or_else(||/* @missing_target */V::Null,|el|V::String(router.id(el).unwrap_or_default()))),
        Data::Base if matches!(ctx.event.kind(),Kind::Scroll|Kind::Scrollend)=>{
            for node in [ctx.target(),ctx.current_target]{
                values.extend(router.scroll_offset(node).unwrap_or_default().map(V::Number));
                values.push(V::String(router.id(node).unwrap_or_default()));
            }
        }
        Data::Base if matches!(ctx.event.kind(),Kind::Invalid|Kind::Load|Kind::Error|Kind::Abort)=>values.push(V::String(router.id(ctx.target()).unwrap_or_default())),
        Data::SelectValue(text)|Data::TextCommit(text)=>values.push(V::String(text.clone())),
        Data::Composition(text)=>values.push(V::String(text.clone())),
        Data::Drag{mouse,..}=>{
            let Some(store)=ctx.data_transfer() else{return false};
            values.extend([mouse.client_x,mouse.client_y].map(V::Number));
            values.extend([V::String(store.event_json()),V::String(store.effect_allowed().into()),V::String(store.drop_effect().into())]);
            values.extend([mouse.modifiers.shift_key,mouse.modifiers.ctrl_key,mouse.modifiers.alt_key,mouse.modifiers.meta_key].map(V::Bool));
            values.extend([mouse.button as f64,mouse.buttons as f64,mouse.detail as f64].map(V::Number));
        }
        _=>{}
    }
    // A select or choice produces Event, not InputEvent. Rust still needs
    // fixed scalar offsets before the common event fields.
    let choice_value=if matches!(ctx.event.kind(),Kind::Click|Kind::Input|Kind::Change){
        router.choice_value(ctx.target())
    }else{None};
    if !(/* @script_payload */true) && ctx.target()!=ctx.current_target {
        let abi=handler.strip_prefix("rvOnLive").or_else(||handler.strip_prefix("rvOnScalar")).or_else(||handler.strip_prefix("rvOn")).unwrap_or("");
        if (abi.starts_with("Editor") || abi.starts_with("Value")) && let Some(value)=choice_value.as_deref() {
            values.push(V::String(value.into()));
        }
        if abi.starts_with("Editor") && !matches!(ctx.event.data(),Data::Input{..}){
            values.extend([V::String(String::new()),V::Bool(false),V::String(String::new())]);
        }
    }
    let reference=match ctx.event.data(){
        Data::Pointer(p)|Data::Mouse(p)=>Some(p.related_target),
        Data::Focus{related_target}=>Some(*related_target),
        Data::Toggle{source,..}=>Some(*source),
        _=>None,
    };
    if let Some(other)=reference{
        values.push(other.map_or_else(||/* @missing_target */V::Null,|el|V::String(router.id(el).unwrap_or_default())));
    }
    if let Data::Pointer(p)|Data::Mouse(p)=ctx.event.data(){
        values.extend([p.movement_x,p.movement_y].map(V::Number));
    }
    // Only choice elements reserve these Rust scalar slots. Script listeners
    // also observe a descendant's checked state via the event target.
    if (/* @script_payload */true || ctx.target()==ctx.current_target)
        && matches!(ctx.event.kind(),Kind::Click|Kind::Input|Kind::Change) {
        if let Some(state)=router.checkbox(ctx.target()){
            values.extend([V::Bool(state.checked),V::Bool(state.indeterminate)]);
        }else if let Some(checked)=router.radio_checked(ctx.target()){
            values.extend([V::Bool(checked),V::Bool(false)]);
        }
        if let Some(value)=choice_value{
            values.push(V::String(value.into()));
            if /* @script_payload */true {
                let kind=if router.checkbox(ctx.target()).is_some(){"checkbox"}else{"radio"};
                values.push(V::String(kind.into()));
            }
        }
    }
    true
}
fn dispatch_model(router:&ruvue_runtime::events::Router,ctx:&ruvue_runtime::events::Context<'_>,queue:&std::cell::RefCell<Vec<RoutedCall>>,port:&ruvue_runtime::ListenerPort,event:&str,row:&str,version:Option<&str>){
    use ruvue_runtime::Value as V;
    let args=if let Some(g)=version {vec![V::String(row.into()),V::String(g.into())]}
        else if !row.is_empty() && event.starts_with("__rvRowExpr"){vec![V::String(row.into())]}
        else {vec![]};
    let result=port.invoke(router.listener_frame(ctx),handler(event),args);
    queue.borrow_mut().push(RoutedCall::Listener(result.map(|_|())));
}
fn register_script(reg:&mut ruvue_runtime::app::Registration,passive:bool,id:u64,
    bridge:std::rc::Weak<std::cell::RefCell<Option<ruvue_runtime::ListenerPort>>>,
    queue:std::rc::Weak<std::cell::RefCell<Vec<RoutedCall>>>) {
    reg.script_listener(passive,move|router,ctx|{
        let (Some(port),Some(queue))=(bridge.upgrade().and_then(|p|p.borrow().clone()),queue.upgrade()) else{return};
        let mut args=vec![ruvue_runtime::Value::String(id.to_string())];
        if !project_native_fields(router,ctx,"",&mut args){return}
        router.project_script_listener(ctx,&mut args,true);
        let result=port.invoke(router.listener_frame(ctx),"__rvWebEvent",args);
        if let Ok(decision)=&result{decision.apply(ctx);}
        queue.borrow_mut().push(RoutedCall::Listener(result.map(|_|())));
    });
}
fn dispatch_listener(router:&ruvue_runtime::events::Router,ctx:&ruvue_runtime::events::Context<'_>,queue:&std::cell::RefCell<Vec<RoutedCall>>,port:Option<&ruvue_runtime::ListenerPort>,event:&str,row:&str,notification:bool,mut values:Vec<ruvue_runtime::Value>){
    use ruvue_runtime::Value as V;
    let active=event.starts_with("rvOnLive");
    router./* @projection */project_listener(ctx,&mut values,!active && !event.starts_with("rvOnScalar"));
    if active { values.push(V::String(String::new())); }
    if let Some(port)=port {
        let (method,mut args)=/* @dom_method */("__rvStandard",vec![V::String(event.into()),V::String(row.into())]);
        args.extend(values);
        if notification && (ctx.event.kind()==ruvue_runtime::events::Kind::Click || port.serving_request()) && ctx.target()==ctx.current_target && router.only_listener(ctx) {
            queue.borrow_mut().push(RoutedCall::Notification(method.into(),args,Box::new(router.listener_frame(ctx))));
            return;
        }
        let result=port.invoke(router.listener_frame(ctx),method,args);
        if let Ok(decision)=&result {decision.apply(ctx);}
        queue.borrow_mut().push(RoutedCall::Listener(result.map(|_|())));
    } else {
        queue.borrow_mut().push(RoutedCall::Listener(Err(ruvue_runtime::Error::Closed)));
    }
}
#[derive(Default)]
struct NativeEvents {
    // @range_state
    focus_requests:std::rc::Rc<std::cell::RefCell<Vec<(u64,ruvue_runtime::events::Element)>>>,
    document:std::rc::Rc<std::cell::RefCell<ruvue_runtime::app::ListenerDocument>>,
    port:Option<ruvue_runtime::ListenerPort>,
    web_port:std::rc::Rc<std::cell::RefCell<Option<ruvue_runtime::ListenerPort>>>,
    tree:std::rc::Rc<standard_input::InputTree>,
    dynamic:bool,
    hooks:WebHooks,
    subscriptions:std::rc::Rc<std::cell::RefCell<BTreeMap<u64,ruvue_runtime::app::Registration>>>,
    bound:BTreeMap<Key,(Handle,u64,Vec<(String,String,Option<String>)>,std::rc::Rc<[Option<String>]>)>,
    dynamic_names:std::collections::HashMap<(Handle,usize),(String,ruvue_runtime::events::Site)>,
    sources:std::collections::HashMap<Handle,ui::ListenerId>,
    ready:bool,
    resize:Option<(ruvue_runtime::events::Element,Option<[f32;2]>)>,
    // @dialog_state
    proposals:std::collections::HashMap<ruvue_runtime::events::Element,String>,
    selection_configured:bool,
    accepted_select:std::rc::Rc<std::cell::Cell<Option<ruvue_runtime::events::Element>>>,
    motions:standard_input::MotionQueue,
    pseudo_origins:std::collections::HashMap<Handle,(ruvue_runtime::events::Element,&'static str)>,
    toggles:standard_input::ToggleQueue,
    disclosures:std::collections::HashMap<ruvue_runtime::events::Element,bool>,
}
// Template and Web listeners share one native slot per element and event group.
#[derive(Default)]
struct WebHooks(std::collections::HashMap<(ruvue_runtime::events::Element,bool),(u64,bool,Vec<ui::ListenerId>)>);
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
        self.attach(tree,scene,m,el,scroll,false)
    }
    fn template(&mut self,tree:&std::rc::Rc<standard_input::InputTree>,scene:&mut Scene,m:&Mounted,
        el:ruvue_runtime::events::Element,scroll:bool,enabled:bool)->Result<(),String>{
        if enabled{return self.attach(tree,scene,m,el,scroll,true)}
        if let Some((_,needed,_))=self.0.get_mut(&(el,scroll)){*needed=false;}
        Ok(())
    }
    fn attach(&mut self,tree:&std::rc::Rc<standard_input::InputTree>,scene:&mut Scene,m:&Mounted,
        el:ruvue_runtime::events::Element,scroll:bool,template:bool)->Result<(),String>{
        if let Some((_,needed,_))=self.0.get_mut(&(el,scroll)){
            *needed|=template;
            return Ok(())
        }
        let ids=if scroll{
            tree.observe_scroll(scene,m.handle).map_err(|e|format!("Scroll: {e:?}"))?.to_vec()
        }else{
            vec![tree.observe_drop(scene,m.handle).map_err(|e|format!("Drop: {e:?}"))?]
        };
        self.0.insert((el,scroll),(m.instance,template,ids));
        Ok(())
    }
    fn prune(&mut self,scene:&mut Scene,tree:&standard_input::InputTree,subs:&BTreeMap<u64,ruvue_runtime::app::Registration>){
        self.0.retain(|&(el,scroll),(id,template,tokens)|{
            if tree.router.mounted(el) && (*template || subs.values().any(|reg|reg.instance==*id && Self::group(reg.kind)==Some(scroll))){return true}
            for token in tokens.drain(..){scene.unlisten(token);}
            false
        });
    }
}
impl NativeEvents {
    fn sample_window_size(&mut self, scene:&Scene) {
        use ruvue_runtime::events::{Kind,Data,Event};
        let Some((el,previous))=&mut self.resize else{return};
        if !self.tree.router.mounted(*el){self.resize=None;return}
        let size=scene.logical_size();
        if previous.replace(size).is_some_and(|old|old!=size) {
            let event=Event::new(Kind::Resize,Data::Base,false,false).expect("resize flags");
            let _=self.tree.router.dispatch(*el,&event);
        }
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
    fn sync_standard(&mut self,scene:&mut Scene,switches:usize)->Result<(),String>{
        use ruvue_runtime::events::{Data,Handler,Kind,Site,event_binding};
        use ruvue_runtime::Value as V;
        let needs_input=self.needs_standard_input() || self.native_events.dynamic;
        let state=&mut self.native_events;
        if !state.ready && !needs_input{return Ok(())}
        let tree=&state.tree;
        if !state.ready {
            tree.install(scene);
            // @drag_install
            // @dialog_install
            let dismissal=self.light_dismiss.clone();
            // @range_init
            tree.observe_raw(move |scene,event,reply|{
                use ui::{PointerPhase,RawInput};
                // @range_raw
                let mut state=dismissal.borrow_mut();
                if let RawInput::Key{event,..}=event && event.pressed && event.key=="Tab"
                    && !reply.prevent_default && !event.ctrl && !event.alt && !event.meta
                    && !state.order.is_empty() && scene.active_popup().is_none()
                    && let Some(at)=state.order.iter().position(|h|Some(*h)==scene.focused()){
                    let n=state.order.len();
                    let limit=if state.cycle {n}else if event.shift {at}else{n-at-1};
                    let next=(1..=limit).map(|delta|if event.shift {(at+n-delta)%n}else{(at+delta)%n})
                        .find(|i|!state.excluded.contains(&state.order[*i]));
                    if let Some(i)=next {
                        state.tab=Some(state.order[i]);
                        reply.prevent_default=true;
                    }
                }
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
        state.motions.flush_removed(tree,scene);
        state.bound.retain(|key,(h,id,old,versions)|{
            if self.mounted.get(key).is_some_and(|m|m.handle==*h && m.instance==*id && m.versions.starts_with(versions) && self.specs[key.0].standard.iter().copied().eq(old.iter().map(|(n,e,g)|(n.as_str(),e.as_str(),g.as_deref())))){return true}
            if let Some(token)=state.sources.remove(h){scene.unlisten(token);tree.drag_defaults_remove(*h);}
            state.pseudo_origins.remove(h);
            state.dynamic_names.retain(|(owner,_),_|owner!=h);
            tree.remove(*h);
            false
        });
        state.proposals.retain(|el,_|tree.router.mounted(*el));
        let captures_scroll=self.specs.iter().any(|s|s.standard.iter().any(|(name,_,_)|{
            let mut parts=name.split('.');
            (name.starts_with('[') || matches!(parts.next(),Some("scroll"|"scrollend")))&&parts.any(|p|p=="capture")
        }));
        // A sibling editor may observe edits requested by the terminal click.
        // Its input listeners still run synchronously during the edit.
        let notifications=!state.dynamic && self.specs.iter().all(|s|
            s.standard.iter().all(|(name,_,_)|*name=="click" || (s.editor.is_some() && *name=="input")) &&
            !matches!(s.source_tag,"form"|"details"|"dialog"|"a"|"label") &&
            s.popover.is_none() && s.popup.is_none() && s.href.is_none() && s.href_field.is_none());
        let mut selected=Vec::new();
        {
            let mut document=state.document.borrow_mut();
            document.begin();
            for key in &self.order {
                let spec=&self.specs[key.0];
                let Some(m)=self.mounted.get(key) else{continue};
                let parent=m.logical_parent(&self.mounted,&self.specs)
                    .filter(|(k,_)|self.specs[k.0].source_element()).map(|(_,m)|m.instance);
                if !spec.source_element(){
                    if spec.source_tag.is_empty() && let Some(owner)=parent {
                        m.with_source_text(spec,|text|document.append_text(owner,text));
                    }
                    continue
                }
                document.push(m.instance,parent,spec.source_tag,m.semantics.element_id.as_deref(),m.semantics.bound_role.or(spec.authored_role),
                    spec.query_classes.iter().filter_map(|&(name,g,l)|
                        ((g==0 || switches & g != 0) && (l==0 || m.classes & l != 0)).then_some(name)));
                document.set_html_rtl(m.instance,spec.html_rtl);
                if let Some(attrs)=m.semantics.button_attrs.as_ref(){document.button_attributes(m.instance,attrs);}
                m.with_source_text(spec,|text|document.append_text(m.instance,text));
            }
            document.finish();
        }
        // @range_cleanup
        state.disclosures.retain(|el,_| tree.router.mounted(*el));
        for key in &self.order{
            let Some(m)=self.mounted.get(key) else{continue};
            let h=m.handle;
            if self.specs[key.0].source_tag=="summary"
                && let Some((parent,owner))=m.logical_parent(&self.mounted,&self.specs)
                && self.specs[parent.0].source_tag=="details"
                && let Some(el)=tree.element(owner.handle)
                && let Some(open)=m.semantics.expanded
                && state.disclosures.insert(el,open).unwrap_or(false)!=open
            {
                state.toggles.push(tree,owner.handle,open,None);
            }
            let spec=&self.specs[key.0];
            // @range_register
            let checkbox=spec.source_tag=="input" && matches!(spec.role,Some("checkbox"|"switch"));
            let radio=spec.source_tag=="input" && spec.role==Some("radio");
            let blocked=m.semantics.inert || m.hidden || (m.disabled && !m.semantics.focusable_disabled) || /* @focus_blocked */ false;
            let associate=|el|{
                state.document.borrow_mut().associate(m.instance,el,blocked);
            };
            let sync_disabled=|el|tree.router.set_disabled_control(el,m.disabled && !m.semantics.focusable_disabled && matches!(spec.source_tag,"button"|"input"|"select"|"textarea"|"option"|"optgroup")).map_err(|e|format!("Disabled state: {e:?}"));
            let sync_choice=|el|->Result<(),String>{
                let fields=m.semantics.choice.as_ref().ok_or("Missing choice fields")?;
                tree.router.set_choice_value(el,&fields.value).map_err(|e|format!("Choice value: {e:?}"))?;
                if radio {
                    let name=m.semantics.radio_group().ok_or("Missing radio group")?;
                    let form=Self::owner_key(&self.specs,&self.order,&self.mounted,key).map(|k|self.mounted[k].handle);
                    let group=format!("{:?}",(name,radio_owner(name,&key.1)?,form));
                    tree.router.set_radio(el,group.into(),m.state)
                } else {
                    tree.router.set_checkbox(el,ruvue_runtime::events::CheckboxState{
                        checked:m.state,indeterminate:m.semantics.mixed,
                    })
                }.map_err(|e|format!("Choice state: {e:?}"))
            };
            // @drag_source
            // A capture listener needs the descendant's native notification even
            // when no handler is declared on that scroller. Recheck changing CSS axes.
            let dynamic=&m.versions[spec.keys.len()+spec.standard.len()..];
            let observe_scroll=dynamic.iter().any(|name|matches!(name.as_deref(),Some("scroll"|"scrollend"))) || spec.standard.iter().any(|(name,_,_)| matches!(name.split('.').next(),Some("scroll"|"scrollend")))
                || captures_scroll && (m.css_scroll || spec.editor.is_some() || m.semantics.element_id.is_some());
            if state.bound.contains_key(key) && let Some(el)=tree.element(h){
                associate(el);
                sync_disabled(el)?;
                tree.router.set_instance(el,m.instance).map_err(|e|format!("Element instance: {e:?}"))?;
            tree.router.set_id(el,m.semantics.element_id.as_deref()).map_err(|e|format!("Element id: {e:?}"))?;
                state.hooks.template(tree,scene,m,el,true,observe_scroll)?;
                if checkbox || radio {sync_choice(el)?;}
                continue
            }
            let fresh=tree.element(h).is_none();
            state.bound.remove(key);
            let parent=m.logical_parent(&self.mounted,&self.specs).and_then(|(_,parent)|tree.element(parent.handle));
            // @dialog_register
            let el=tree.mount(h,parent).map_err(|e|format!("Event tree: {e:?}"))?;
            associate(el);
            sync_disabled(el)?;
            if let Some(parent)=parent {
                if !spec.source_element(){tree.retarget_input(h,parent);}
                match spec.source_tag {
                    "$before"=>{state.pseudo_origins.insert(h,(parent,"::before"));},
                    "$after"=>{state.pseudo_origins.insert(h,(parent,"::after"));},
                    _=>{}
                }
            }
            tree.router.set_instance(el,m.instance).map_err(|e|format!("Element instance: {e:?}"))?;
            tree.router.set_id(el,m.semantics.element_id.as_deref()).map_err(|e|format!("Element id: {e:?}"))?;
            if checkbox || radio {
                sync_choice(el)?;

                if state.port.is_some() {
                    let model=spec.event.map(|name|handler(name).to_string()).unwrap_or_default();
                    state.document.borrow_mut().register_choice(m.instance,tree.router.script_choice(el,&model,&key.1));
                }
                // Vue installs the choice model on change, ahead of user bubble listeners.
                if let Some(action)=spec.event {
                    let action=action.to_owned();
                    let queue=self.keys.clone();
                    let at=key.clone();
                    let version=m.generation.clone();
                    let port=state.port.clone();
                    let resets=self.reset_choices.clone();
                    tree.router.listen(el,Kind::Change,Default::default(),move|router,ctx|{
                        if ctx.target()==el {
                            let checked=router.checkbox(el).is_none_or(|state|state.checked);
                            // Make the model visible to subsequent synchronous change listeners.
                            if let Some(port)=&port && resets.borrow().is_empty() {
                                dispatch_model(router,ctx,&queue,port,&action,&at.1,version.as_deref());
                                return;
                            }
                            queue.borrow_mut().push(RoutedCall::Choice(action.clone(),at.clone(),h,version.clone(),checked));
                        }
                    }).map_err(|e|format!("Choice model: {e:?}"))?;
                }
            }
            if let Some([_,accept,_])=spec.selection {
                let accept=accept.to_owned();
                let queue=self.keys.clone();
                let row=key.1.clone();
                let version=m.generation.clone();
                let port=state.port.clone();
                let accepted=state.accepted_select.clone();
                tree.router.listen(el,Kind::Change,Default::default(),move|router,ctx|{
                    if ctx.target()==el && matches!(ctx.event.data(),Data::SelectValue(_)){
                        if let Some(port)=&port {
                            dispatch_model(router,ctx,&queue,port,&accept,&row,version.as_deref());
                            accepted.set(Some(el));
                        }
                    }
                }).map_err(|e|format!("Select model: {e:?}"))?;
            }
            // @seed_selection
            state.hooks.template(tree,scene,m,el,true,observe_scroll)?;
            let mut drop_target=false;
            for (index,&(name,event,_)) in spec.standard.iter().enumerate(){
                if name.starts_with('['){continue}
                let version=m.versions[spec.keys.len()+index].clone();
                let plan=event_binding::lower(&format!("@{name}"),Handler::Any,0).map_err(|e|e.reason.to_string())?;
                if matches!(plan.kind,Kind::Change|Kind::Input) && spec.editor.is_some(){tree.watch_change(el);}
                if plan.kind==Kind::Resize {
                    if spec.source_tag!="window"{return Err("resize targets window only".into())}
                    state.resize=Some((el,None));
                }
                // @check_node_parent
                // @check_clipboard
                drop_target |= matches!(plan.kind,Kind::Dragenter|Kind::Dragleave|Kind::Dragover|Kind::Drop);
                let row=key.1.clone();
                let queue=self.keys.clone();
                let input_tree=matches!(plan.kind,Kind::Click|Kind::Input|Kind::Change).then(||std::rc::Rc::downgrade(tree));
                let mut site=Site::default();
                let notification=notifications && ((name=="click" && matches!(spec.source_tag,"button"|"div"|"span"))
                    || (name=="input" && spec.editor.is_some()))
                    && spec.event.is_none() && spec.switch.is_none() && spec.close.is_none()
                    && spec.selection.is_none() && !event.starts_with("rvOnLive");
                let action=event.to_owned();
                let port=state.port.clone();
                // @static_script_binding
                site.install(&tree.router,el,plan,move|router,ctx|{
                    let event=action.as_str();
                    if router.apply_template_action(ctx,event){return}
                    if let Data::Pointer(p)=ctx.event.data(){
                        match event {
                            "@setPointerCapture"=>{let _=router.set_pointer_capture(ctx.current_target,p.pointer_id);return;}
                            "@releasePointerCapture"=>{let _=router.release_pointer_capture(ctx.current_target,p.pointer_id);return;}
                            _=>{}
                        }
                    }
                    if let Some(cmd)=event.strip_prefix("@drag/"){
                        if let Some(store)=ctx.data_transfer(){
                            if let Some(v)=cmd.strip_prefix("effectAllowed:"){store.set_effect_allowed(v);}
                            else if let Some(v)=cmd.strip_prefix("dropEffect:"){store.set_drop_effect(v);}
                            else if let Some((ty,v))=cmd.strip_prefix("set:").and_then(|s|s.split_once('\0')){store.set_data(ty,v);}
                            else if cmd=="clear"{store.clear_data(None);}
                            else if let Some(ty)=cmd.strip_prefix("clear:"){store.clear_data(Some(ty));}
                        }
                        return
                    }
                    let mut values=Vec::new();
                    if let Some(version)=&version{values.extend([V::String(version.clone()),V::String(row.clone())]);}
                    if !project_native_fields(router,ctx,event,&mut values){return}
                    if ctx.target()==el && ctx.event.kind()==Kind::Input && let Some(tree)=input_tree.as_ref().and_then(|t|t.upgrade()){tree.handled_edit(ctx.target());}
                    dispatch_listener(router,ctx,&queue,port.as_ref(),event,&row,notification,values);
                }).map_err(|e|format!("Listener: {e:?}"))?;
                // @script_site
            }
            state.hooks.template(tree,scene,m,el,false,drop_target)?;
            if fresh && spec.popup.is_some_and(|(..,anchored)|anchored) && spec.close.is_none(){
                state.toggles.push(tree,h,true,None);
            }
            state.bound.insert(key.clone(),(h,m.instance,spec.standard.iter().map(|&(n,e,g)|(n.to_owned(),e.to_owned(),g.map(str::to_owned))).collect(),if dynamic.is_empty(){m.versions.clone()}else{m.versions[..spec.keys.len()+spec.standard.len()].into()}));
        }
        for key in &self.order{
            let Some(m)=self.mounted.get(key) else{continue};
            let spec=&self.specs[key.0];
            if m.versions.len()==spec.keys.len()+spec.standard.len(){continue}
            let Some(el)=tree.element(m.handle) else{continue};
            let mut names=m.versions[spec.keys.len()+spec.standard.len()..].iter().flatten();
            let mut drop_target=false;
            for (i,&(name,event,_)) in spec.standard.iter().enumerate(){
                let Some((_,byte,mods))=event_binding::dynamic_parts(name) else{
                    drop_target|=matches!(name.split('.').next(),Some("dragover"|"dragenter"|"dragleave"|"drop"));
                    continue
                };
                let ty=names.next().ok_or("Missing dynamic event binding")?;
                drop_target|=matches!(ty.as_str(),"dragover"|"dragenter"|"dragleave"|"drop");
                let (previous,site)=state.dynamic_names.entry((m.handle,i)).or_default();
                if ty==previous{continue}
                // Never leave a stale callback or a false cache hit after a failed rebind.
                site.clear(&tree.router);
                previous.clear();
                if ty.is_empty(){continue}
                let kind=Kind::parse(ty).ok_or_else(||format!("Unknown dynamic event {ty} at byte {byte}"))?;
                if kind==Kind::Resize && spec.source_tag!="window"{return Err(format!("resize targets window only at byte {byte}"))}
                let queue=self.keys.clone();
                let row=key.1.clone();
                let version=m.versions[spec.keys.len()+i].clone();
                if matches!(kind,Kind::Change|Kind::Input) && spec.editor.is_some(){tree.watch_change(el);}

                let action=event.to_owned();
                let port=state.port.clone();
                site.bind(&tree.router,el,&format!("@{ty}{mods}"),Handler::Any,byte,move|router,ctx|{
                    let event=action.as_str();
                    if router.apply_template_action(ctx,event){return}
                    let mut values=Vec::new();
                    if let Some(version)=&version{values.extend([V::String(version.clone()),V::String(row.clone())]);}
                    if /* @script_payload */true && !project_native_fields(router,ctx,event,&mut values){return}
                    dispatch_listener(router,ctx,&queue,port.as_ref(),event,&row,false,values);
                }).map_err(|e|format!("Dynamic listener at byte {}: {}",e.byte,e.reason))?;
                if kind==Kind::Resize && state.resize.is_none(){state.resize=Some((el,None));}
                // @dynamic_script_binding
                // @script_site
                previous.clone_from(ty);
            }
            state.hooks.template(tree,scene,m,el,false,drop_target)?;
        }
        let mut subscriptions=state.subscriptions.borrow_mut();let registrations=&mut *subscriptions;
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
            let Some([_,_,discard])=self.specs[key.0].selection else{continue};
            let Some(m)=self.mounted.get(key) else{continue};
            let Some(el)=tree.element(m.handle) else{continue};
            if let Some(text)=m.semantics.proposal.as_deref().and_then(|s|s.strip_prefix('+')){
                if !state.proposals.get(&el).is_some_and(|old|old==text){
                    state.proposals.insert(el,text.into());
                    selected.push((key,m,el,text,discard));
                }
            }else{state.proposals.remove(&el);}
        }
        for (key,m,el,text,discard) in selected {
            state.accepted_select.set(None);
            for kind in [Kind::Input,Kind::Change] {
                if !tree.router.mounted(el){break;}
                let event=ruvue_runtime::events::Event::new(kind,Data::SelectValue(text.into()),true,false)
                    .map_err(|e|format!("Select event: {e:?}"))?;
                tree.router.dispatch(el,&event).map_err(|e|format!("Select dispatch: {e:?}"))?;
            }
            let mut queue=self.keys.borrow_mut();
            if state.accepted_select.take()!=Some(el) {
                queue.push(RoutedCall::Key(discard.to_owned(),key.1.clone(),m.generation.clone()));
            }
        }
        for (&h,clocks) in &self.css_clocks{
            let (Some(el),Some(plan))=(tree.element(h),&clocks.previous) else{continue};
            let origin=state.pseudo_origins.get(&h).copied();
            for (&id,a) in clocks.players.iter().zip(&plan.animations){
                state.motions.track_origin(id,el,a.timing.name.to_string(),false,origin);
            }
            for (prop,transition) in &clocks.running {
                if let Some((key,_))=plan.base.iter().find(|(k,_)|css_property(k)==*prop){
                    state.motions.track_origin(transition.id,el,key.to_string(),true,origin);
                }
            }
        }
        state.motions.flush(tree);
        tree.sync_focus(scene);
        Ok(())
    }
}
