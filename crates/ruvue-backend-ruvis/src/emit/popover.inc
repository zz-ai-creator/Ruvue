// Logical ancestry is stored in Mounted::parent, independently of the viewport
// parent used for layout. Closed popovers retain their instance and listeners.
#[derive(Default)]
struct HtmlPopovers {
    open: Vec<(Key,Handle,Handle)>,
    pending: Vec<(Handle,bool,Handle)>,
}
impl Live {
    // Replaced by the standard event pipeline on integration.
    fn before_toggle(&self,_target:Handle,_opening:bool,_source:Option<Handle>)->bool {true}
    fn queue_toggle(&self,_target:Handle,_opening:bool,_source:Option<Handle>) {}

    fn html_open(&self,key:&Key)->bool {
        self.html_popovers.borrow().open.iter().any(|(k,_,_)| k==key)
    }
    fn invoke_popover(&self, source:&Key) {
        let Some([_,id,action])=self.specs[source.0].popover else{return};
        if id.is_empty() || self.form_owner(source).is_some() && self.specs[source.0].button_action!=Some("button"){return}
        let Some((key,node))=self.mounted.iter().find(|(_,m)|m.semantics.element_id.as_deref()==Some(id)) else{return};
        if !self.specs[key.0].popover.is_some_and(|info|!info[0].is_empty()){return}
        let was=self.html_open(key);
        let open=match action {"show"=>true,"hide"=>false,_=>!was};
        if open==was{return}
        let invoker=self.mounted[source].handle;
        if !self.before_toggle(node.handle,open,Some(invoker)) && open {return}
        let mut state=self.html_popovers.borrow_mut();
        if open {
            state.open.push((key.clone(),node.handle,invoker));
        } else {
            state.open.retain(|(k,_,_)|k!=key);
        }
        state.pending.push((node.handle,open,invoker));
    }

    // Only a newly opened scope with an explicit autofocus candidate transfers
    // focus. Manual popovers neither trap Tab nor close on Escape.
    fn popover_autofocus(&self,scene:&mut Scene)->Result<(),String>{
        let state=self.html_popovers.borrow();
        let Some(&(target,true,_))=state.pending.last() else {return Ok(())};
        for key in &self.order {
            if !self.specs[key.0].autofocus {continue}
            let item=&self.mounted[key];
            if item.disabled || item.hidden {continue}
            let mut node=Some(item);
            while let Some(ancestor)=node {
                if ancestor.hidden {break}
                if ancestor.handle==target {
                    return scene.focus_preserving_modality(item.handle).map_err(|e|format!("Popover autofocus: {e:?}"));
                }
                node=ancestor.parent.as_ref().and_then(|k| self.mounted.get(k));
            }
        }
        Ok(())
    }
    fn commit_popovers(&self,scene:&mut Scene)->Result<(),String>{
        let mut state=self.html_popovers.borrow_mut();
        if state.open.is_empty() && state.pending.is_empty(){return Ok(())}
        // Reordering can rebuild a native subtree without changing its logical key.
        state.open.retain_mut(|(k,h,_)| {
            let Some(node)=self.mounted.get(k) else {return false};
            *h=node.handle;
            true
        });
        // Root-level portal boxes stack in opening order above ordinary root children.
        // Descendant z-indices remain local to the projected subtree.
        let base=self.mounted.iter().filter_map(|(key,node)|{
            let t=&self.specs[key.0];
            if t.popover.is_some_and(|p|!p[0].is_empty()) || node.parent.as_ref().is_none_or(|k|k.0!=0){return None}
            Some((t.effects)(node.variant).z)
        }).max().unwrap_or(0).max(0);
        for (index,(_,h,_)) in state.open.iter().enumerate(){
            let z=base.checked_add(index as i32+1).ok_or("No available stacking level for popover")?;
            scene.set_z_index(*h,z).map_err(|e|format!("Popover stacking: {e:?}"))?;
        }
        let events=std::mem::take(&mut state.pending);
        drop(state);
        for (target,open,source) in events {
            if self.mounted.values().any(|m|m.handle==target) {
                self.queue_toggle(target,open,Some(source));
            }
        }
        Ok(())
    }
}
