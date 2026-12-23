if matches!(op,W::FormActivation|W::FormFinish(_)|W::FormReport(_)){
    return script_form_action(&live.native_events.forms,&live.navigation,instance,&op)
}
if matches!(op,W::ChoiceBegin|W::ChoiceFinish(_)|W::ChoiceState|W::TemplatePhase(..)|W::TemplateClaim(..)){
    return live.native_events.document.borrow().query(instance,op)
}
if let W::SetPointerCapture(id)|W::HasPointerCapture(id)|W::ReleasePointerCapture(id)=op{
    let state=&live.native_events;
    let Some(el)=live.by_instance(instance).and_then(|(_,m)|state.tree.element(m.handle)) else{return V::Bool(false)};
    let router=&state.tree.router;
    return V::Bool(match op{
        W::SetPointerCapture(_)=>router.set_pointer_capture(el,id).is_ok(),
        W::ReleasePointerCapture(_)=>router.release_pointer_capture(el,id).is_ok(),
        _=>router.has_pointer_capture(el,id)
    })
}
if let W::Subscribe(ref name,capture,once,id)|W::SubscribeScript(ref name,capture,once,id,_)|W::SubscribeEnvironment(ref name,capture,once,id,_,_)=op{
    let kind=ruvue_runtime::events::Kind::parse(name).unwrap_or(ruvue_runtime::events::Kind::Custom);
    if !matches!(op,W::SubscribeEnvironment(..)) && live.by_instance(instance).is_none(){return V::Bool(false)}
    if !live.native_events.ready{
        live.native_events.dynamic=true;
        live.native_events.motions.install(scene);
        if live.sync_standard(scene,&self.model).is_err(){return V::Bool(false)}
    }
    let state=&mut live.native_events;
    let mut subscriptions=state.subscriptions.borrow_mut();if subscriptions.len()>=256 || subscriptions.contains_key(&id){return V::Failure(ruvue_runtime::app::WebError::ListenerLimit)}
    let el=if let W::SubscribeEnvironment(_,_,_,_,_,window)=op {
        state.tree.router.environment_target(window)
    }else{
        let Some((key,m))=Live::lookup_instance(&live.positions,&live.order,&live.mounted,instance) else{return V::Bool(false)};
        let Some(el)=state.tree.element(m.handle) else{return V::Bool(false)};
        if state.hooks.ensure(&state.tree,scene,m,&live.specs[key.0],kind).is_err(){
            return V::Failure(ruvue_runtime::app::WebError::UnsupportedEvent)
        }
        el
    };
    let mut registration=self.app.registration(id,instance,kind,capture,once);
    if let W::SubscribeScript(_,_,_,_,passive)|W::SubscribeEnvironment(_,_,_,_,passive,_)=op{
        register_script(&mut registration,passive,id,std::rc::Rc::downgrade(&state.web_port),std::rc::Rc::downgrade(&live.keys));
    }
    if !registration.bind(&state.tree.router,Some(el)){return V::Bool(false)}
    let result=if matches!(op,W::SubscribeScript(..)|W::SubscribeEnvironment(..)){V::Text(registration.script_order())}else{V::Bool(true)};
    subscriptions.insert(id,registration);
    return result
}
