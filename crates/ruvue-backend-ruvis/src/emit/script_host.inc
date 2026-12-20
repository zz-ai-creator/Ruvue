impl Bridge {
    fn capture_host(&self, live: &Live, scene: &Scene,stats:&ui::Stats,present:Option<std::time::Duration>) {
        use ruvue_runtime::app::Viewport;
        self.ports.borrow_mut().sample(scene,stats,live,present);
        self.ports.borrow_mut().presented(live,&self.app);
        self.app.present(
            Viewport {
                logical: scene.logical_size(),
                physical: scene.physical_size(),
                dark: scene.appearance() == ui::Appearance::Dark,
                reduced_motion: live.reduce_motion,
                mounted: live.mounted.len(),
            },
            |id,instance|live.mounted.values().any(|m|m.instance==instance && m.semantics.element_id.as_deref()==Some(id)),
        );
    }
    fn host_flags(live: &Live, n: &Mounted) -> (bool, bool) {
        let (mut hidden, mut disabled) = (n.hidden, n.disabled);
        let mut parent = n.parent.as_ref();
        while let Some(p) = parent.and_then(|k| live.mounted.get(k)) {
            hidden |= p.hidden;
            disabled |= p.disabled;
            parent = p.parent.as_ref();
        }
        (hidden, disabled)
    }
    fn apply_host(&self, live: &mut Live, scene: &mut Scene, mut clipboard:impl FnMut(ruvue_runtime::app::Clipboard)->Result<Option<String>,String>) -> bool {
        use ruvue_runtime::app::NativeOp as A;
        self.service_web(live,scene);
        let mut changed = self.web_dirty.replace(false);
        use ruvue_runtime::app::{Reply as R,Clipboard as C};
        let mut ports=self.ports.borrow_mut();
        ports.resize(scene);
        let batch=self.app.drain_native();
        if batch.is_empty(){return changed}
        css_batch(scene, |scene|{
        for (instance,op,ticket) in batch {
            let mut deferred=false;
            let result=(|| -> Option<R>{
            let Some((_key,n))=live.mounted.iter().find(|(_,m)|m.instance==instance) else{return Some(R::Cancelled)};
            let h=n.handle;
            let editor=scene.editor(h);
            if Self::host_flags(live,n)!=(false,false)||editor.is_some_and(ui::Editor::composing){return None}
            let focused=scene.focused()==Some(h);
            if matches!(op,A::Collection(_)) && live.specs.iter().any(|t|t.parent==Some(_key.0)){return None}
            let dirty=match op {
                A::NextFrame=>{ports.wait(instance,ticket);deferred=true;true}
                A::Collection(_) | A::Profile(_) | A::Report | A::Listen(_) | A::Canvas(_) | A::Drawing(_) | A::Motion(_)=>{
                    let (reply,dirty)=ports.execute(scene,h,instance,&live.specs[_key.0],live.reduce_motion,op,ticket)?;
                    changed|=dirty;
                    return Some(reply)
                }
                A::Measure(width)=>{let m=scene.text_metrics(h,width).ok()?;return Some(R::Metrics([m.width,m.height,m.baseline]))}
                A::Announce(text,urgent)=>{scene.announce(text,urgent);true}
                A::Copy|A::Cut=>{
                    if matches!(op,A::Cut) && (!focused||editor?.is_read_only()){return None}
                    let text=editor?.clipboard_text()?.to_owned();
                    if text.len()>1048576{return None}
                    if clipboard(C::Write(text)).is_err(){return Some(R::Unsupported)}
                    if matches!(op,A::Copy){return Some(R::Applied)}
                    scene.edit(ui::Edit::Cut)
                }
                A::Paste=>{
                    if !focused || editor?.is_read_only(){return None}
                    let Ok(Some(t))=clipboard(C::Read) else{return Some(R::Unsupported)};
                    if t.len()>1048576{return None}
                    scene.edit(ui::Edit::Paste(t))
                }
                A::Pick(_position) => {
                    let id=n.semantics.element_id.as_deref()?;
                    if let Some(pick)=ports.pick(scene,instance,_position){
                        self.app.picked(&id,instance,pick);
                        return Some(R::Applied);
                    }
                    // @host_pick
                    return Some(R::Unsupported);
                }
            };
            changed|=dirty;
            Some(if dirty{R::Applied}else{R::Unchanged})
            })();
            if !deferred {
                let reply=result.unwrap_or(R::Rejected);
                ports.record(&reply);
                self.app.finish(ticket,reply);
            }
        }
        });
        changed
    }
}
