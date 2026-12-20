impl Bridge {
    fn capture_host(&self, live: &Live, scene: &Scene,stats:&ui::Stats,present:Option<std::time::Duration>) {
        use ruvue_runtime::app::{Element, Viewport};
        let mut nodes = BTreeMap::new();
        if !self.app.tracking() {
            return;
        }
        self.ports.borrow_mut().sample(scene,stats,live,present);
        let mut index=Vec::new();
        let mut duplicates = BTreeSet::new();
        for key in &live.order {
            let Some(n) = live.mounted.get(key) else {
                continue;
            };
            let alias=live.specs[key.0].native_ref;
            let h = n.handle;
            let editor = scene.editor(h);
            let selection = editor.filter(|e| !e.is_password()).map(|e| {
                e.selection_offsets()
                    .map(|i| e.text()[..i].encode_utf16().count())
            });
            let (hidden, disabled) = Self::host_flags(live, n);
            let drawing = false /* @host_drawing */;
            let node = Element {
                instance: n.instance,
                drawing:drawing || live.specs[key.0].source_tag=="drawing",
                canvas:live.specs[key.0].source_tag=="canvas",
                editor: editor.is_some(),
                bounds: scene.layout_bounds(h).ok().flatten(),
                focused: scene.focused() == Some(h),
                disabled,
                hidden,
                selection,
                composing: editor.is_some_and(ui::Editor::composing),
                read_only: editor.is_some_and(ui::Editor::is_read_only),
                horizontal: scene.horizontal_range(h),
                hovered: scene.hovered_node()==Some(h),
                pressed: scene.pressed_node()==Some(h),
                invalid: n.invalid,
                caret: if scene.focused()==Some(h) && selection.is_some(){scene.caret_area()}else{None},
                scroll: scene.scroll_range(h),
            };
            let mut parents=Vec::new();
            let mut next=n.parent.as_ref();
            while let Some(p)=next.and_then(|key|live.mounted.get(key)) {
                parents.push(p.instance);
                next=p.parent.as_ref();
            }
            if let Some(id)=alias && n.semantics.element_id.as_deref()!=Some(id){
                index.push(ruvue_runtime::app::MountedElement{tag:String::new(),classes:vec![],style:None,is_alias:true,id:id.to_owned(),node:node.clone(),parents:parents.clone()});
            }
            let spec=&live.specs[key.0];
            let fx=(spec.effects)(n.variant);
            let style=Some(ruvue_runtime::app::StyleSnapshot{opacity:fx.opacity,z_index:fx.z});
            let classes=spec.query_classes.iter()
                .filter(|&&(_,global,local)| (global==0 || self.model.switches & global != 0)
                    && (local==0 || n.classes & local != 0))
                .map(|&(name,_,_)| name.to_owned()).collect();
            index.push(ruvue_runtime::app::MountedElement{
                tag:spec.source_tag.to_owned(),classes,style,is_alias:false,
                id:n.semantics.element_id.clone().unwrap_or_default(),node:node.clone(),parents
            });
            let Some(id)=n.semantics.element_id.as_ref() else {continue};
            if nodes.insert(id.clone(), node).is_some() {
                duplicates.insert(id.clone());
            }
        }
        for id in duplicates {
            nodes.remove(&id);
        }
        self.ports.borrow_mut().presented(&index,&self.app);
        self.app.publish_frame(
            Viewport {
                logical: scene.logical_size(),
                physical: scene.physical_size(),
                dark: scene.appearance() == ui::Appearance::Dark,
                reduced_motion: live.reduce_motion,
                mounted: live.mounted.len(),
            },
            nodes,index,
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
    fn apply_host(&self, live: &Live, scene: &mut Scene, mut clipboard:impl FnMut(ruvue_runtime::app::Clipboard)->Result<Option<String>,String>) -> bool {
        use ruvue_runtime::app::{Action as A, byte_offset};
        let mut changed = false;
        use ruvue_runtime::app::{Reply as R,Clipboard as C};
        let mut ports=self.ports.borrow_mut();
        ports.resize(scene);
        let batch=self.app.drain();
        if batch.is_empty(){return false}
        css_batch(scene, |scene|{
        for (id, instance, op,ticket) in batch {
            let mut deferred=false;
            let result=(|| -> Option<R>{
            let Some((_key, n)) = live.mounted.iter().find(|(key, n)| {
                n.instance == instance && (n.semantics.element_id.as_deref().unwrap_or_default() == id.as_str()||live.specs[key.0].native_ref==Some(id.as_str()))
            }) else {
                return Some(R::Cancelled);
            };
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
                A::FirstFocus=>{scene.focus_first_descendant(h).ok()??;true},
                A::Top|A::Bottom=>scene.scroll_to(h,if matches!(op,A::Bottom){scene.scroll_range(h)?.1}else{0.}).ok()?,
                A::ScrollBy([x,y])=>scene.scroll_xy(h,scene.horizontal_range(h)?.0+x,scene.scroll_range(h)?.0+y).ok()?,
                A::Smooth(to,ms)=>{scene.smooth_scroll(h,to,[0.,0.],std::time::Duration::from_millis(ms.into())).ok()?;true}
                A::StopScroll=>scene.stop_scroll(h),
                A::Reveal=>{
                    let mut parent=n.parent.as_ref();
                    let mut did=None;
                    while let Some(p)=parent.and_then(|k|live.mounted.get(k)){
                        if scene.scroll_range(p.handle).is_some(){
                            did=Some(scene.reveal(p.handle,h).ok()?||did.unwrap_or(false));
                        }
                        parent=p.parent.as_ref();
                    }
                    did?
                }
                A::Local([x,y])=>return Some(R::Point(scene.local_point(h,x,y)?)),
                A::Measure(width)=>{let m=scene.text_metrics(h,width).ok()?;return Some(R::Metrics([m.width,m.height,m.baseline]))}
                A::Announce(text,urgent)=>{scene.announce(text,urgent);true}
                A::SelectText([a,b])=>{
                    let text=n.text.as_deref()?;
                    scene.select_text((h,byte_offset(text,a)?),(h,byte_offset(text,b)?)).ok()?;true
                }
                A::SelectionText=>return Some(R::Text(scene.selected_text("\n"))),
                A::ClearSelection=>{scene.clear_text_selection();true}
                A::Selected=>return Some(R::Text(editor.filter(|e|!e.is_password())?.selected().into())),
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
                A::Focus => {scene.focus_preserving_modality(h).ok()?;true}
                A::Pick(_position) => {
                    if let Some(pick)=ports.pick(scene,instance,_position){
                        self.app.picked(&id,instance,pick);
                        return Some(R::Applied);
                    }
                    // @host_pick
                    return Some(R::Unsupported);
                }
                A::Scroll([x,y])=>scene.scroll_xy(h,x,y).ok()?,
                A::Select([a,b])=>{
                    let t=editor.filter(|e|!e.is_password())?.text();
                    scene.set_editor_selection(h,byte_offset(t,a)?,byte_offset(t,b)?).ok()?;true
                }
                _ if !focused || editor.is_none()=>return None,
                A::PlaceCaret([x,y],extend)=>{scene.place_caret_at(x,y,extend);true}
                edit => scene.edit(match edit {
                    A::Type(t)=>ui::Edit::Type(t),
                    A::ExtendLeft=>ui::Edit::Left(true),
                    A::ExtendRight=>ui::Edit::Right(true),
                    A::ExtendHome=>ui::Edit::Home(true),
                    A::ExtendEnd=>ui::Edit::End(true),
                    A::ExtendUp=>ui::Edit::Up(true),
                    A::ExtendDown=>ui::Edit::Down(true),
                    A::SelectAll => ui::Edit::All,
                    A::Insert(t) => ui::Edit::Commit(t),
                    A::Undo => ui::Edit::Undo,
                    A::Redo => ui::Edit::Redo,
                    A::Backspace => ui::Edit::Backspace,
                    A::Delete => ui::Edit::Delete,
                    A::Home => ui::Edit::Home(false),
                    A::End => ui::Edit::End(false),
                    A::Left => ui::Edit::Left(false),
                    A::Right => ui::Edit::Right(false),
                    A::Up => ui::Edit::Up(false),
                    A::Down => ui::Edit::Down(false),
                    _ => unreachable!(),
                }),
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
