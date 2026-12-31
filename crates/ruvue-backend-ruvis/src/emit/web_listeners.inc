if matches!(op,W::FormActivation|W::FormFinish(_)|W::FormReport(_)){
    return script_form_action(&live.native_events.forms,&live.navigation,instance,&op)
}
if matches!(op,W::SetPointerCapture(_)|W::HasPointerCapture(_)|W::ReleasePointerCapture(_)){
    let state=&live.native_events;
    let Some(el)=live.by_instance(instance).and_then(|(_,m)|state.tree.element(m.handle)) else{return V::Bool(false)};
    return V::Bool(pointer_capture_action(&state.tree.router,el,&op))
}
if let W::Subscribe(ref name,capture,once,id)=op{
    let kind=ruvue_runtime::events::Kind::parse(name).unwrap_or(ruvue_runtime::events::Kind::Custom);
    if live.by_instance(instance).is_none(){return V::Bool(false)}
    if !live.native_events.ready{
        live.native_events.dynamic=true;
        live.native_events.motions.install(scene);
        if live.sync_standard(scene,&self.model).is_err(){return V::Bool(false)}
    }
    let state=&mut live.native_events;
    let mut subscriptions=state.subscriptions.borrow_mut();if subscriptions.len()>=256 || subscriptions.contains_key(&id){return V::Failure(ruvue_runtime::app::WebError::ListenerLimit)}
    let el={
        let Some((key,m))=Live::lookup_instance(&live.positions,&live.order,&live.mounted,instance) else{return V::Bool(false)};
        let Some(el)=state.tree.element(m.handle) else{return V::Bool(false)};
        if state.hooks.ensure(&state.tree,scene,m,&live.specs[key.0],kind).is_err(){
            return V::Failure(ruvue_runtime::app::WebError::UnsupportedEvent)
        }
        el
    };
    let mut registration=self.app.registration(id,instance,name.as_str(),capture,once);
    if !registration.bind(&state.tree.router,Some(el)){return V::Bool(false)}
    subscriptions.insert(id,registration);
    return V::Bool(true)
}
