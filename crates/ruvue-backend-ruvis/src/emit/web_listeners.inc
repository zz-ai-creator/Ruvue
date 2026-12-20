if let W::Subscribe(ref name,capture,once,id)=op{
    use ruvue_runtime::events::{Kind,Options};
    let Some(kind)=Kind::parse(name) else{return V::Bool(false)};
    let Some(h)=live.mounted.values().find(|m|m.instance==instance).map(|m|m.handle) else{return V::Bool(false)};
    if !live.native_events.ready{
        live.native_events.dynamic=true;
        live.native_events.motions.install(scene);
        if live.sync_standard(scene).is_err(){return V::Bool(false)}
    }
    let state=&mut live.native_events;
    let Some(el)=state.tree.element(h) else{return V::Bool(false)};
    state.subscriptions.retain(|_,(_,_,done)|!done.get());
    if state.subscriptions.len()>=256 || state.subscriptions.contains_key(&id){return V::Bool(false)}
    let done=std::rc::Rc::new(std::cell::Cell::new(false));
    let fired=done.clone();
    let host=self.app.clone();
    let registration=host.registration(id);
    let Ok(token)=state.tree.router.listen(el,kind,Options{capture,once,passive:true},move|router,ctx|{
        let _keep=&registration;
        fired.set(once);
        host.notify_event(id,instance,kind,ctx.phase,router.id(ctx.target()));
    }) else{return V::Bool(false)};
    state.subscriptions.insert(id,(el,token,done));
    return V::Bool(true)
}
if let W::Unsubscribe(id)=op{
    let state=&mut live.native_events;
    let Some((el,token,_))=state.subscriptions.remove(&id) else{return V::Bool(false)};
    return V::Bool(state.tree.router.remove(el,token))
}
