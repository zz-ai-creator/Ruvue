// A bounded overlay on the immutable snapshot, indexed by paint slot.
// The same values are used on later mounts and variant switches.
#[derive(Default,Clone)]
struct StyleOverride {
    edges: BTreeMap<&'static str, (&'static str, UsedScalar)>,
    background: Option<u32>,
}

impl StyleOverride {
    fn compatible(&self,key:&str)->bool {
        if self.background.is_some(){return false}
        matches!(key,"opacity"|"padding") || inline_properties::inline_sides("padding").contains(&key)
    }
    // HMR changes the underlying sheet, never the mounted binding. On a
    // remount the normal cascade applies all bindings after this overlay.
    fn apply_layout(&self,layout:&mut Style,bindings:&[Inline]){
        for &(name,value) in self.edges.values() {
            if !bindings.iter().any(|item|item.name()==Some(name)){
                Inline::apply_measure(layout,name,value);
            }
        }
    }
}

fn paint_slot(doc: &Document, index: usize, variant: usize) -> usize {
    let node = &doc.nodes[index];
    doc.nodes[node.style_owner.unwrap_or(index)].styles[variant]
}

#[derive(Default)]
struct PaintUsers {
    nodes:std::sync::Weak<Vec<Arc<rvui::Node>>>,
    heads:Vec<u32>,
    refs:Vec<(u32,u32)>,
}
impl PaintUsers{
    fn targets(&mut self,doc:&Document,specs:&[Template],updates:&BTreeMap<usize,Rc<StyleOverride>>)->Option<Vec<usize>>{
        let nodes=&doc.nodes;
        let identity=Arc::downgrade(nodes);
        if !self.nodes.ptr_eq(&identity) || (!self.heads.is_empty() && self.heads.len()!=doc.styles.len()){
            *self=Self::default();
            // Small edits are cheaper to scan. Bound the index even for
            // documents where many nodes reuse the same owner's variants.
            if updates.len()>16 {
                self.nodes=identity;
                let count=nodes.iter().enumerate().try_fold(0usize,|n,(i,node)|
                    n.checked_add(nodes[node.style_owner.unwrap_or(i)].styles.len()));
                if let Some(count)=count.filter(|&n|n<=65536)
                    && nodes.len()<=65536 && doc.styles.len()<=65536 {
                    self.heads=vec![u32::MAX;doc.styles.len()];
                    self.refs=Vec::with_capacity(count);
                    for (i,node) in nodes.iter().enumerate(){
                        for &slot in &nodes[node.style_owner.unwrap_or(i)].styles{
                            let head=&mut self.heads[slot];
                            self.refs.push((i as u32,*head));
                            *head=self.refs.len() as u32-1;
                        }
                    }
                }
            }
        }
        let mut touched=Vec::new();
        let mut check=|i:usize,edit:&StyleOverride|{
            let t=&specs[i];
            if i==0 || t.contents || t.image.is_some() || t.popup.is_some()
                || t.editor.is_some() || t.measures.iter().any(|row|!row.is_empty())
                || t.inline.iter().any(|(key,_)|!edit.compatible(key))
                || edit.background.is_some() && (nodes[i].literal.is_some() || t.native_choice){
                return None
            }
            if touched.last()!=Some(&i){touched.push(i);}
            Some(())
        };
        if !self.heads.is_empty(){
            for (&slot,edit) in updates{
                let mut head=self.heads[slot];
                while head!=u32::MAX{
                    let (i,next)=self.refs[head as usize];
                    check(i as usize,edit)?;
                    head=next;
                }
            }
            touched.sort_unstable();
            touched.dedup();
        }else{
            for (i,node) in nodes.iter().enumerate(){
                for id in &nodes[node.style_owner.unwrap_or(i)].styles{
                    if let Some(edit)=updates.get(id){check(i,edit)?;}
                }
            }
        }
        Some(touched)
    }
}

impl Live {
    fn override_style(
        &self,
        index: usize,
        variant: usize,
        layout: &mut Style,
        visual: &mut Visual,
    ) {
        if let Some(edit) = self
            .style_edits
            .get(&paint_slot(&document(), index, variant))
        {
            edit.apply_layout(layout,&[]);
            if let (Some(rgb), Visual::Panel(ink, _)) = (edit.background, visual) {
                *ink = ui::Ink::Rgb(rgb);
            }
        }
    }

    fn document_wrapper(&self, index: usize) -> bool {
        matches!(self.specs[index].source_tag, "html" | "body")
    }

    fn layout_fits(&self, scene: &mut Scene, pixel_limit: f64) -> bool {
        if scene.resolved_width(scene.root()).is_err() {
            return false;
        }
        let scale = f64::from(scene.scale_factor());
        let doc=document();
        self.mounted.iter().all(|(key,m)| match scene.layout_boxes(m.handle) {
                Ok(Some(b)) => {
                    let [w, h] = b.border_size.map(|d| (f64::from(d) * scale).ceil() + 2.);
                    let fits = w >= 2. && h >= 2. && w * h <= pixel_limit;
                    if fits { return true; }
                    let n=&doc.nodes[key.0];
                    let p=&doc.styles[paint_slot(&doc,key.0,m.variant)];
                    let empty=matches!(scene.properties(m.handle),Ok((Visual::Empty,_)));
                    // The document's layout-only wrappers have no raster of
                    // their own. Bound the full physical viewport (including
                    // the same rounding guard), and still check every child.
                    let [vw,vh]=scene.physical_size().map(|x| f64::from(x)+2.);
                    let visible=w.is_finite() && h.is_finite() && w>=2. && h>=2.
                        && vw*vh<=pixel_limit && empty
                        && self.document_wrapper(key.0)
                        && !self.animations.keys().any(|(handle,_)| *handle==m.handle)
                        && m.inline.is_empty() && !m.css_scroll
                        && !self.css_clocks.contains_key(&m.handle)
                        && plain_paint_variant(&self.specs[key.0],m.variant)
                        && p.background.is_none() && !p.compositing_hint
                        && p.shadows.is_empty() && p.border.is_none()
                        && p.sides.iter().all(Option::is_none)
                        && p.inset_outline.is_none() && p.outer_outline.is_none();
                    if std::env::var_os("RUVUE_WATCH_AUDIT").is_some() {
                        eprintln!("watch raster tag={} width={w} height={h} empty={empty} visible_only={visible}",n.source_tag);
                    }
                    visible
                }
                Ok(None) => true,
                Err(_) => false,
            })
    }

    fn apply_style_edits(&mut self, scene: &mut Scene, body: &str, pixel_limit: f64) -> bool {
        let start = std::time::Instant::now();
        if body.len() > 1 << 20 || self.window_parent.is_some() || self.window_id.is_some() {
            return false;
        }
        let Ok(edits) = serde_json::from_str::<Vec<watch_wire::StyleEdit>>(body) else {
            return false;
        };
        let doc = document();
        let mut updates = BTreeMap::new();
        let mut remaining=1usize<<20;
        for edit in edits {
            let mut edges=BTreeMap::new();
            if !edit.visit_edges(|path,name,n|{edges.insert(path,(name,UsedScalar::Px(n)));}){return false}
            // Bound expansion of repeated layout values before allocating overrides.
            let cost=edit.edges.iter().map(|(k,v)|k.len()+v.as_ref().map_or(0,String::len)+16).sum::<usize>()+24;
            let Some(left)=remaining.checked_sub(cost.saturating_mul(edit.slots.len())) else{return false};
            remaining=left;
            for &slot in &edit.slots {
            let Some(paint) = doc.styles.get(slot) else {
                return false;
            };
            if updates.contains_key(&slot)
                || paint.effects.motion.is_some()
                || paint.transition != 0
                || paint.svg.is_some()
                || paint.propagate_body
                || edit.background.is_some()
                    && (paint.background.is_none()
                        || paint.alpha.is_some()
                        || paint.effects.layer_background.is_some()
                        || !paint.effects.underlays.is_empty()
                        || paint.effects.gradient.is_some()
                        || paint.effects.overlay.is_some())
            {
                return false;
            }
            }
            let patch=Rc::new(StyleOverride{edges,background:edit.background});
            for slot in edit.slots {
                if updates.insert(slot,patch.clone()).is_some(){return false}
            }
        }
        if updates.is_empty() {
            return false;
        }
        let decoded = start.elapsed();
        // Resolve dormant and active templates alike. No mounted handle is cached.
        let Some(touched)=self.paint_users.targets(&doc,&self.specs,&updates) else{return false};
        let mut changes = Vec::new();
        let mut inks = Vec::new();
        let mut undo = Vec::new();
        // StyleEdit::valid admits margin, padding, gap and minimum sizes. Keep these
        // Copy fields for rollback; clone the complete Taffy style once on
        // success, and reconstruct it from the committed state on failure.
        let mut old_edges = Vec::new();
        let mut reapply = Vec::new();
        // Indexed slots are in template order. Resolve fresh handles after every
        // remount. A keyed template may own multiple instances, so scan those.
        let targets:Box<dyn Iterator<Item=(&Key,&Mounted)>+'_>=match &self.mounted {
            MountTable::Indexed{..} if touched.len()*2<self.mounted.len() =>
                Box::new(touched.iter().filter_map(|&i|self.mounted.get_key_value(&Key(i,None)))),
            _=>Box::new(self.mounted.iter())
        };
        // A shared ancestor may grow on partial removal even when each
        // occurrence alone is safe. Compare directions across the transaction.
        let mut grows=false;
        let mut shrinks=false;
        for (key, m) in targets {
            let Some(edit) = updates.get(&paint_slot(&doc, key.0, m.variant)) else {
                continue;
            };
            if m.inline.iter().any(|v|!v.name().is_some_and(|name| edit.compatible(name)))
                || m.handle == scene.root()
                || self.animations.contains_key(&(m.handle, 0))
                || self.css_clocks.contains_key(&m.handle)
            {
                return false;
            }
            let Ok((visual, layout)) = scene.properties(m.handle) else {
                return false;
            };
            if !edit.edges.is_empty() {
                let current=layout;
                let mut sheet=current.clone();
                // Only padding bindings can mask an edge on this path. Recover
                // the original sheet, including sides untouched by this edit.
                let bound=m.inline.iter().any(|item|item.name()!=Some("opacity"));
                if bound {
                    sheet.padding=(self.specs[key.0].style)(m.variant,scene.logical_size()).0.padding;
                    if let Some(prior)=self.style_edits.get(&paint_slot(&doc,key.0,m.variant)) {
                        prior.apply_layout(&mut sheet,&[]);
                    }
                }
                edit.apply_layout(&mut sheet,&[]);
                let effective=if bound {
                    let mut active=current.clone();
                    edit.apply_layout(&mut active,&m.inline);
                    (active!=sheet).then_some(active)
                } else {None};
                // If the two states grow on opposite sides, partial removal
                // could be larger than both. Decline mixed or relative cases.
                let scale=f64::from(scene.scale_factor());
                let pads=|s:&Style| {
                    let p=s.padding;
                    [p.left,p.right,p.top,p.bottom].map(|v|match v.expand(){
                        ui::taffy::style::ExpandedLengthPercentage::Length(px)=>Some(f64::from(px)),
                        _=>None,
                    })
                };
                let mut upper=pads(&sheet);
                if let Some(active)=&effective {
                    for (base,value) in upper.iter_mut().zip(pads(active)) {
                        let (Some(a),Some(b))=(*base,value) else{return false};
                        grows|=a<b;
                        shrinks|=a>b;
                        if grows && shrinks {return false}
                        *base=Some(a.max(b));
                    }
                }
                let [l,r,t,b]=upper.map(|v|v.unwrap_or_default());
                if (((l+r)*scale).ceil()+2.) * (((t+b)*scale).ceil()+2.) > pixel_limit {
                    return false;
                }
                let masked=effective.is_some();
                if let Some(bound)=effective {
                    queue_layout(&mut reapply,m.handle,bound,Some(&sheet));
                }
                if queue_layout(&mut changes,m.handle,sheet,Some(current)) || masked {
                    old_edges.push((m.handle,current.margin,current.padding,current.gap,current.min_size));
                }
            }
            if let Some(rgb) = edit.background {
                let Visual::Panel(ink, radius) = visual else {
                    return false;
                };
                undo.push(Change::Visual(m.handle, Visual::Panel(*ink, *radius)));
                changes.push(Change::Visual(
                    m.handle,
                    Visual::Panel(ui::Ink::Rgb(rgb), *radius),
                ));
                inks.push((key.clone(), rgb));
            }
        }
        // Resolving a candidate can clamp either axis. Undoing a layout does
        // not restore scroll state, so keep those trials in the isolated scene.
        if !old_edges.is_empty()
            && self
                .mounted
                .values()
                .any(|m| m.css_scroll || scene.scroll_range(m.handle).is_some())
        {
            if std::env::var_os("RUVUE_WATCH_AUDIT").is_some() {
                eprintln!("watch snapshot_reason=scroll");
            }
            return false;
        }
        let writes = changes.len()+reapply.len();
        let focused = scene.focused();
        let checked = start.elapsed();
        // Ruvis validates the entire batch before its first write. Commit the
        // future-mount state only after the native transaction succeeds.
        if !changes.is_empty() && scene.apply(changes).is_err() {
            return false;
        }
        // Batch validation does not check raster sizes. Resolve without consuming
        // paint damage. Even an untouched descendant may now exceed a surface limit.
        let fits=old_edges.is_empty() || self.layout_fits(scene,pixel_limit);
        // No presentation or model callback between these synchronous batches.
        // A transient loss of focus must take the same rollback path.
        if !fits || !reapply.is_empty() && (scene.focused()!=focused
            || scene.apply(reapply).is_err() || !self.layout_fits(scene,pixel_limit)) {
            for (handle, margin, padding, gap, min_size) in old_edges {
                let mut layout = scene.properties(handle).expect("synchronous layout undo").1.clone();
                layout.margin = margin;
                layout.padding = padding;
                layout.gap = gap;
                layout.min_size = min_size;
                undo.push(Change::Layout(handle, Box::new(layout)));
            }
            scene
                .apply(undo)
                .expect("only validated handles in synchronous undo");
            let _ = scene.resolved_width(scene.root());
            // Resolving an oversized candidate can move focus away from a
            // clipped editor. Restore it after its original geometry is valid.
            if scene.focused() != focused {
                if let Some(handle) = focused {
                    let _ = scene.focus_preserving_modality(handle);
                } else if let Some(handle) = scene.focused() {
                    let _ = scene.blur_if_focused(handle);
                }
            }
            return false;
        }
        for (key, rgb) in inks {
            self.mounted.get_mut(&key).unwrap().paint_targets[0] = Some(ui::Ink::Rgb(rgb));
        }
        for (id, edit) in updates {
            let row = self.style_edits.entry(id).or_default();
            let edit=Rc::unwrap_or_clone(edit);
            row.edges.extend(edit.edges);
            if edit.background.is_some() {
                row.background = edit.background;
            }
            // Compare against the immutable document, including dormant slots.
            // Omitted edges decode to the same zero used for removal above.
            let base=&doc.styles[id];
            row.edges.retain(|path,(_,value)|match base.layout.get(*path){
                Some(rvui::LayoutValue::Literal(a))=>watch_wire::pixels(a).map(UsedScalar::Px)!=Some(*value),
                None=>*value!=UsedScalar::Px(0.) || path.starts_with("min_size."),
                _=>true,
            });
            if row.background==base.background{row.background=None;}
            if row.edges.is_empty() && row.background.is_none(){self.style_edits.remove(&id);}
        }
        if std::env::var_os("RUVUE_WATCH_AUDIT").is_some() {
            eprintln!(
                "watch bytes={} decode_us={} trial_us={} apply_us={} prior_refs=0 reused={} mounted={} clocks={} local_writes={}",
                body.len() + 1,
                decoded.as_micros(),
                (checked - decoded).as_micros(),
                (start.elapsed() - checked).as_micros(),
                self.mounted.len(),
                self.mounted.len(),
                self.motion.len(),
                writes
            );
        }
        true
    }
}
