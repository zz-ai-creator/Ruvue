// UI-thread view over existing mounts. Neither projection nor retained node cache.
struct WebTree<'a> {
    live: &'a Live,
    switches: usize,
}
impl WebTree<'_> {
    fn classes<'a>(&'a self, key:&Key) -> impl Iterator<Item=&'static str> + 'a {
        let local=self.live.mounted[key].classes;
        self.live.specs[key.0].query_classes.iter().filter_map(move |&(name,g,l)|
            ((g==0 || self.switches & g != 0) && (l==0 || local & l != 0)).then_some(name))
    }
    fn descendant(&self,key:&Key,root:u64)->bool{
        let mut parent=self.live.mounted[key].parent.as_ref();
        while let Some(m)=parent.and_then(|p|self.live.mounted.get(p)){
            if m.instance==root{return true}
            parent=m.parent.as_ref();
        }
        false
    }
}
impl ruvue_runtime::app::Tree for WebTree<'_> {
    type Key=Key;
    fn parent(&self,key:&Key)->Option<&Key>{self.live.mounted.get(key)?.parent.as_ref()}
    fn tag(&self,key:&Key)->&str{self.live.specs[key.0].source_tag}
    fn id(&self,key:&Key)->Option<&str>{self.live.mounted.get(key)?.semantics.element_id.as_deref()}
    fn has_class(&self,key:&Key,name:&str)->bool{self.classes(key).any(|c|c==name)}
}
impl Bridge {
    fn service_web(&self,live:&mut Live,scene:&mut Scene)->bool{
        // @prune_subscriptions
        self.app.service_web(|instance,op| {
            use ruvue_runtime::app::{WebOp as W,WebValue as V,Tree,Selector,DomRect,LayoutObservation,StyleSnapshot,byte_offset};
            // @web_listeners
            if matches!(op,W::Subscribe(..)){return V::Failure(ruvue_runtime::app::WebError::UnsupportedEvent)}
            if let W::Disconnected(tokens)=op{
                return V::Nodes(tokens.iter().filter_map(|s|s.parse().ok()).filter(|&id|live.by_instance(id).is_none()).collect())
            }
            let tree=WebTree{live,switches:self.model.switches};
            let one=|m:&Mounted|V::Nodes(vec![m.instance]);
            let selector=match &op {
                W::First(s)|W::All(s)|W::Matches(s)|W::Closest(s)=>match Selector::parse(s){
                    Ok(selector)=>Some(selector),Err(_)=>return V::InvalidSelector
                },
                _=>None,
            };
            match &op {
                W::First(_)|W::All(_)|W::ById(_)|W::Active=>{
                    let mut ids=vec![];
                    for key in &live.order{
                        let Some(m)=live.mounted.get(key) else {continue};
                        if instance!=0 && !tree.descendant(key,instance){continue}
                        let hit=match &op{
                            W::ById(id)=>!id.is_empty() && tree.id(key)==Some(id.as_str()),
                            W::Active=>scene.focused()==Some(m.handle),
                            _=>selector.as_ref().unwrap().matches(&tree,key)
                        };
                        if hit{ids.push(m.instance);if !matches!(op,W::All(_)){break}}
                    }
                    return V::Nodes(ids)
                }
                _=>{}
            }
            let Some((key,node))=live.by_instance(instance) else{return V::Missing};
            let h=node.handle;
            match &op{
                W::Connected=>return V::Bool(true),
                W::Matches(_)=>return V::Bool(selector.unwrap().matches(&tree,key)),
                W::Closest(_)|W::Parent=>{
                    let mut next=if matches!(op,W::Parent){tree.parent(key)}else{Some(key)};
                    while let Some(at)=next{
                        if selector.as_ref().is_none_or(|s|s.matches(&tree,at)){
                            return live.mounted.get(at).map(one).unwrap_or(V::Missing)
                        }
                        next=tree.parent(at);
                    }
                    return V::Nodes(vec![])
                }
                W::Classes=>{
                    let mut names=vec![];
                    for name in tree.classes(key){if !names.iter().any(|c|c==name){names.push(name.to_owned())}}
                    return V::Classes(names)
                }
                W::Style=>{
                    let fx=(live.specs[key.0].effects)(node.variant);
                    return V::Style(StyleSnapshot{opacity:fx.opacity,z_index:fx.z})
                }
                W::Rect|W::Layout=>{
                    let Some(bounds)=scene.layout_bounds(h).ok().flatten() else{return V::Missing};
                    let [x,y,w,height]=bounds.map(f64::from);
                    let rect=DomRect::new(x,y,w,height);
                    return if matches!(op,W::Rect){V::Rect(rect)}else{
                        V::Layout(LayoutObservation::clipped(rect,scene.logical_size()))
                    }
                }
                W::ScrollTop=>return V::Number(scene.scroll_range(h).map_or(0.,|r|r.0)),
                W::ScrollLeft=>return V::Number(scene.horizontal_range(h).map_or(0.,|r|r.0)),
                W::ReadOnly=>return V::Bool(scene.editor(h).is_some_and(ui::Editor::is_read_only)),
                W::SelectedText|W::Selection=>{
                    let Some(editor)=scene.editor(h).filter(|e|!e.is_password()) else{return V::Missing};
                    if matches!(op,W::SelectedText){return V::Text(editor.selected().into())}
                    let mut offsets=editor.selection_offsets().map(|i|editor.text()[..i].encode_utf16().count());
                    offsets.sort();
                    return V::Selection(offsets)
                }
                _=>{}
            }
            if Self::host_flags(live,node)!=(false,false)||scene.editor(h).is_some_and(ui::Editor::composing){return V::Bool(false)}
            let applied=match op {
                W::CanUse=>return V::Bool(true),
                W::Focus=>scene.focus_preserving_modality(h).is_ok() && scene.focused()==Some(h),
                W::ScrollTo([x,y])|W::ScrollBy([x,y]) if x.is_finite()&&y.is_finite()=>{
                    let (dx,dy)=if matches!(op,W::ScrollBy(_)){(scene.horizontal_range(h).map_or(0.,|r|r.0),scene.scroll_range(h).map_or(0.,|r|r.0))}else{(0.,0.)};
                    scene.scroll_xy(h,x+dx,y+dy).is_ok()
                }
                W::ScrollIntoView=>{
                    let mut next=tree.parent(key);
                    let mut found=false;
                    while let Some(at)=next{
                        let p=live.mounted[at].handle;
                        if scene.scroll_range(p).is_some(){found|=scene.reveal(p,h).is_ok();}
                        next=tree.parent(at);
                    }
                    found
                }
                W::Select|W::SetSelectionRange(_)=>{
                    let Some(editor)=scene.editor(h).filter(|e|!e.is_password()) else{return V::Bool(false)};
                    let text=editor.text();
                    let len=text.encode_utf16().count();
                    let [a,b]=if let W::SetSelectionRange([a,b])=op{[a.min(b).min(len),b.min(len)]}else{[0,len]};
                    let (Some(start),Some(end))=(byte_offset(text,a),byte_offset(text,b)) else{return V::Bool(false)};
                    scene.set_editor_selection(h,start,end).is_ok()
                }
                W::Undo|W::InsertText(_) if scene.focused()==Some(h) && scene.editor(h).is_some_and(|e|!e.is_read_only())=>{
                    if let W::InsertText(text)=op{ text.len()<=65536 && scene.edit(ui::Edit::Commit(text)) }
                    else{scene.edit(ui::Edit::Undo)}
                }
                _=>false
            };
            if applied { self.web_dirty.set(true); }
            V::Bool(applied)
        })
    }
}
