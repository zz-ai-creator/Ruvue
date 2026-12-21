// Logical ancestry is stored in Mounted::parent, independently of the viewport
// parent used for layout. Closed popovers retain their instance and listeners.
#[derive(Default)]
struct LightDismiss {
    cycle:bool,
    excluded:std::collections::HashSet<Handle>,
    order:Vec<Handle>,
    tab:Option<Handle>,
    stack:Vec<Handle>,
    owners:std::collections::HashMap<Handle,Handle>,
    start:Option<(u64,Option<Handle>)>,
    queue:Vec<(Handle,bool)>,
}
#[derive(Default)]
struct HtmlPopovers {
    sources:BTreeMap<Key,Key>,
    open: Vec<(Key,Handle,Option<Handle>)>,
    restore: Option<(Handle,Handle)>,
    pending: Vec<(Handle,bool,Option<Handle>)>,
}
// Only compile dispatch sites when the host installs the standard event tree.
// Auto and hint modes are rejected by needs_standard_input without that tree.
macro_rules! with_popover_events {
    ($($body:tt)*) => { /* @popover_listener_body */ };
}
impl Live {
    fn html_open(&self,key:&Key)->bool {
        self.html_popovers.borrow().open.iter().any(|(k,_,_)| k==key)
    }
    // Invoker ownership for light dismissal includes external triggers.
    // Focus restoration instead tests actual logical containment.
    fn restore_popover_focus(&self, scene:&mut Scene, target:Handle, opener:Handle) {
        let Some(focus)=scene.focused() else {return};
        let mut cursor=self.mounted.values().find(|m|m.handle==focus);
        while let Some(item)=cursor {
            if item.handle==target {
                let _=scene.focus_preserving_modality(opener);
                break;
            }
            cursor=item.parent.as_ref().and_then(|k|self.mounted.get(k));
        }
    }
    fn dismiss_popovers(&self,scene:&mut Scene){
        // Dispatch has no mutable scene. Restore before hiding the focused subtree.
        let tab=self.light_dismiss.borrow_mut().tab.take();
        if let Some(h)=tab && scene.properties(h).is_ok(){scene.dispatch(ui::Input::Focus(h));}
        let restore=self.html_popovers.borrow_mut().restore.take();
        if let Some((target,opener))=restore {
            self.restore_popover_focus(scene,target,opener);
        }
        let queue=std::mem::take(&mut self.light_dismiss.borrow_mut().queue);
        for (target,restore) in queue {
            let entry=self.html_popovers.borrow().open.iter().find(|x|x.1==target).cloned();
            let Some((_,_,opener))=entry else {continue};
            with_popover_events! { self.before_toggle(target,false,None); }
            let mut state=self.html_popovers.borrow_mut();
            state.open.retain(|x|x.1!=target);
            state.pending.push((target,false,None));
            drop(state);
            if restore {if let Some(opener)=opener {self.restore_popover_focus(scene,target,opener);}}
        }
    }
    // A nested light-dismiss scope or a manual popover has no saved focus.
    // Clear only focus that is still inside a closing subtree, before layout.
    fn blur_closed_popover(&self,scene:&mut Scene)->Result<(),String>{
        let state=self.html_popovers.borrow();
        if state.pending.is_empty(){return Ok(())}
        let Some(focus)=scene.focused() else{return Ok(())};
        let mut cursor=self.mounted.values().find(|m|m.handle==focus);
        while let Some(m)=cursor {
            if state.pending.iter().any(|(target,open,_)|!open && *target==m.handle) &&
                !state.open.iter().any(|(_,owner,_)|*owner==m.handle) {
                // @blur_closing_focus
                break;
            }
            cursor=m.parent.as_ref().and_then(|k|self.mounted.get(k));
        }
        Ok(())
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
        with_popover_events! {
            if !self.before_toggle(node.handle,open,Some(invoker)) && open {return}
        }
        let mode=self.specs[key.0].popover.unwrap()[0];
        if mode!="manual" {
            let light=self.light_dismiss.borrow();
            let owner=light.owners.get(&invoker).copied().or_else(|| light.owners.get(&node.handle).copied());
            let closing:Vec<_>=self.html_popovers.borrow().open.iter().rev()
                .take_while(|(_,h,_)|if open {Some(*h)!=owner} else {*h!=node.handle})
                .filter(|(k,_,_)| {
                    let kind=self.specs[k.0].popover.unwrap()[0];
                    kind!="manual" && !(open && mode=="hint" && kind=="auto")
                }).map(|x|x.1).collect();
            drop(light);
            for h in closing {
                with_popover_events! { self.before_toggle(h,false,None); }
                let mut state=self.html_popovers.borrow_mut();
                state.open.retain(|x|x.1!=h);
                state.pending.push((h,false,None));
            }
        }
        let mut state=self.html_popovers.borrow_mut();
        if open {
            // Only the first popover in a light-dismiss stack saves focus.
            // Manual popovers neither participate in nor start that stack.
            let save=mode!="manual" && !state.open.iter().any(|(k,_,_)|self.specs[k.0].popover.unwrap()[0]!="manual");
            state.sources.insert(key.clone(),source.clone());
            state.open.push((key.clone(),node.handle,save.then_some(invoker)));
        } else {
            if mode!="manual" {
                state.restore=state.open.iter().find(|(k,_,_)|k==key).and_then(|(_,h,opener)|opener.map(|o|(*h,o)));
            }
            state.open.retain(|(k,_,_)|k!=key);
        }
        state.pending.push((node.handle,open,Some(invoker)));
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
        let mut light=self.light_dismiss.borrow_mut();
        // Sequential focus uses the invoker's position, independent of the
        // viewport portal's paint order. Nest scopes without duplicating stops.
        light.order.clear();
        let HtmlPopovers{sources,open,..}=&mut *state;
        sources.retain(|target,_|open.iter().any(|(k,_,_)|k==target));
        if !sources.is_empty(){
            let mut scopes:BTreeMap<Option<&Key>,Vec<&Key>>=BTreeMap::new();
            for key in &self.order {
                let node=&self.mounted[key];
                let t=&self.specs[key.0];
                let mut owner=None;
                let mut cursor=Some(key);
                let mut hidden=false;
                while let Some(k)=cursor {
                    let ancestor=&self.mounted[k];
                    if ancestor.hidden {hidden=true;break}
                    if let Some(source)=sources.get(k) {owner=Some(source);break}
                    cursor=ancestor.parent.as_ref();
                }
                if hidden {continue}
                let stop=node.semantics.index==Some(0) || t.editor.is_some() || t.switch.is_some()
                    || t.source_tag!="div" && (matches!(t.role,Some("button"|"link"|"combobox"|"option"|"checkbox"|"radio"|"switch"|"tab"|"menuitem"|"menuitemcheckbox"|"menuitemradio")) || t.has_activation() && t.role!=Some("group"));
                // A negative tabindex still anchors the invoker's scope after a click.
                if (stop || node.semantics.index.is_some()) && (!node.disabled || node.semantics.focusable_disabled) {
                    scopes.entry(owner).or_default().push(key);
                }
            }
            let mut pending=scopes.remove(&None).unwrap_or_default();
            pending.reverse();
            while let Some(key)=pending.pop(){
                light.order.push(self.mounted[key].handle);
                if let Some(children)=scopes.remove(&Some(key)){pending.extend(children.into_iter().rev());}
            }
        }
        light.stack.clear();
        light.owners.clear();
        for (k,h,_) in &state.open {
            if self.specs[k.0].popover.unwrap()[0]=="manual"{continue}
            light.stack.push(*h);
        }
        if light.stack.is_empty(){light.start=None;}
        else {
            for (key,m) in &self.mounted {
                let mut cursor=Some(key);
                while let Some(k)=cursor {
                    let n=&self.mounted[k];
                    let id=self.specs[k.0].popover.map(|p|p[1]).unwrap_or("");
                    let owner=state.open.iter().rev().find(|(other,h,_)|light.stack.contains(h) &&
                        (other==k || !id.is_empty() && self.mounted[other].semantics.element_id.as_deref()==Some(id)));
                    if let Some((_,h,_))=owner {light.owners.insert(m.handle,*h);break}
                    cursor=n.parent.as_ref();
                }
            }
        }
        drop(light);
        let _events=std::mem::take(&mut state.pending);
        drop(state);
        with_popover_events! {
            for (target,open,source) in _events {
                if self.mounted.values().any(|m|m.handle==target) {
                    self.queue_toggle(target,open,source);
                }
            }
        }
        Ok(())
    }
}
