if let W::Subscribe(ref name,capture,once,id)=op{
    let Some(kind)=ruvue_runtime::events::Kind::parse(name) else{return V::Failure(ruvue_runtime::app::WebError::UnsupportedEvent)};
    let Some(h)=live.by_instance(instance).map(|(_,m)|m.handle) else{return V::Bool(false)};
    if !live.native_events.ready{
        live.native_events.dynamic=true;
        live.native_events.motions.install(scene);
        if live.sync_standard(scene).is_err(){return V::Bool(false)}
    }
    let state=&mut live.native_events;
    let Some(el)=state.tree.element(h) else{return V::Bool(false)};
    if state.subscriptions.len()>=256 || state.subscriptions.contains_key(&id){return V::Failure(ruvue_runtime::app::WebError::ListenerLimit)}
    let mut registration=self.app.registration(id,instance,kind,capture,once);
    if !registration.bind(&state.tree.router,Some(el)){return V::Bool(false)}
    state.subscriptions.insert(id,registration);
    return V::Bool(true)
}
