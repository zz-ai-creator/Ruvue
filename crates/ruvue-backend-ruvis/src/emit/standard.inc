#[derive(Default)]
struct NativeEvents {
    tree:std::rc::Rc<standard_input::InputTree>,
    bound:BTreeMap<Key,(Handle,u64,ViewTable<(&'static str,&'static str)>,Vec<ui::ListenerId>)>,
    ready:bool,
}
impl Live {
    fn sync_standard(&mut self,scene:&mut Scene)->Result<(),String>{
        use ruvue_runtime::events::{Data,Handler,Kind,Site,event_binding};
        use ruvue_runtime::Value as V;
        let state=&mut self.native_events;
        if !state.ready && !self.specs.iter().any(|s|!s.standard.is_empty()){return Ok(())}
        let tree=&state.tree;
        if !state.ready {
            tree.install(scene);
            tree.install_editor(scene);
            state.ready=true;
        }
        state.bound.retain(|key,(h,id,old,tokens)|{
            if self.mounted.get(key).is_some_and(|m|m.handle==*h && m.instance==*id && self.specs[key.0].standard[..]==old[..]){return true}
            for token in tokens.drain(..){scene.unlisten(token);}
            tree.remove(*h);
            false
        });
        for key in &self.order{
            let Some(m)=self.mounted.get(key) else{continue};
            let h=m.handle;
            if state.bound.contains_key(key) && tree.element(h).is_some(){continue}
            if let Some((_,_,_,tokens))=state.bound.remove(key){for token in tokens{scene.unlisten(token);}}
            let parent=m.parent.as_ref().and_then(|k|self.mounted.get(k)).and_then(|m|tree.element(m.handle));
            let el=tree.mount(h,parent).map_err(|e|format!("Event tree: {e:?}"))?;
            let mut ids=Vec::new();
            let mut scroll=false;
            let mut drop_target=false;
            let spec=&self.specs[key.0];
            for &(name,event) in spec.standard.iter(){
                let plan=event_binding::lower(&format!("@{name}"),Handler::Any,0).map_err(|e|e.reason.to_string())?;
                scroll |= matches!(plan.kind,Kind::Scroll|Kind::Scrollend);
                drop_target |= matches!(plan.kind,Kind::Dragenter|Kind::Dragleave|Kind::Dragover|Kind::Drop);
                let row=key.1.clone();
                let queue=self.keys.clone();
                let mut site=Site::default();
                site.install(&tree.router,el,plan,move|_,ctx|{
                    let mut values=Vec::new();
                    match ctx.event.data(){
                        Data::Pointer(p)=>{
                            values.extend([p.client_x,p.client_y,p.pointer_id as f64,p.button as f64,p.buttons as f64].map(V::Number));
                            values.extend([p.modifiers.shift_key,p.modifiers.ctrl_key,p.modifiers.alt_key,p.modifiers.meta_key].map(V::Bool));
                            values.extend([V::String(p.pointer_type.into()),V::Bool(p.is_primary),V::Number(p.pressure as f64)]);
                        }
                        Data::Wheel{mouse,delta,mode}=>values.extend([mouse.client_x,mouse.client_y,delta[0],delta[1],*mode as u8 as f64].map(V::Number)),
                        Data::Input{input_type,is_composing,..}=>values.extend([V::String(input_type.clone()),V::Bool(*is_composing)]),
                        Data::Composition(text)=>values.push(V::String(text.clone())),
                        Data::Drag{mouse,..}=>values.extend([mouse.client_x,mouse.client_y].map(V::Number)),
                        _=>{}
                    }
                    queue.borrow_mut().push(RoutedCall::Standard(event,row.clone(),name,values));
                }).map_err(|e|format!("Listener: {e:?}"))?;
            }
            if scroll {ids.extend(tree.observe_scroll(scene,h).map_err(|e|format!("Scroll: {e:?}"))?)}
            if drop_target {ids.push(tree.observe_drop(scene,h).map_err(|e|format!("Drop: {e:?}"))?)}
            state.bound.insert(key.clone(),(h,m.instance,spec.standard.clone(),ids));
        }
        tree.sync_focus(scene);
        Ok(())
    }
}
