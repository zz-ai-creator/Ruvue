static DOCUMENT: OnceLock<std::sync::RwLock<Arc<Document>>> = OnceLock::new();
thread_local! {static CANDIDATE:std::cell::RefCell<Option<Arc<Document>>>=const{std::cell::RefCell::new(None)};}
fn document() -> Arc<Document> {
    CANDIDATE
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(|| DOCUMENT.get().unwrap().read().unwrap().clone())
}
fn candidate<T>(doc: Arc<Document>, read: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            CANDIDATE.with(|cell| cell.take());
        }
    }
    CANDIDATE.with(|cell| cell.replace(Some(doc)));
    let _reset = Reset;
    read()
}
fn store_document(doc: Document) -> Result<(), ()> {
    let doc = Arc::new(doc);
    DOCUMENT.set(std::sync::RwLock::new(doc)).map_err(|_| ())
}
// One newline-delimited document per save. Only the development CLI enables
// this stream. Coalesce obsolete work and never touch the window off-thread.
static INITIAL_BYTES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
struct ViewUpdates {
    paint_bound: usize,
    probe: Rc<RefCell<Option<Box<TextProbe>>>>,
    expiry: Option<ui::ClockId>,
    pending: Arc<std::sync::Mutex<Option<String>>>,
    revisions: u64,
    audit_present: Option<u64>,
    snapshot_required: bool,
    session: String,
    last: Option<String>,
}
impl ViewUpdates {
    fn take_probe(&mut self,scene:&mut Scene)->Option<Box<TextProbe>>{
        if let Some(id)=self.expiry.take(){scene.stop(id);}
        self.probe.take()
    }
    fn keep_probe(&mut self,scene:&mut Scene,probe:Box<TextProbe>){
        // Keep one probe for a burst of saves. No repeating wake or live-window ownership.
        let weak=Rc::downgrade(&self.probe);
        if let Ok(id)=scene.timer(scene.root(),Duration::from_secs(3),false,move |_,_|{
            if let Some(cell)=weak.upgrade(){cell.take();}
        }){
            self.expiry=Some(id);
            self.probe.replace(Some(probe));
        }
    }
    // Report the first completed Ruvis presentation, never a receipt or a redraw request.
    fn presented(&mut self, stats: &ui::Stats) {
        if stats.present_time.is_some()
            && let Some(last) = &mut self.audit_present
            && *last != self.revisions
            && let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        {
            *last = self.revisions;
            let line=format!("ruvue-present {} {} {}\n", std::process::id(), self.revisions, now.as_nanos());
            let _=std::io::Write::write_all(&mut std::io::stderr(), line.as_bytes());
        }
    }
    fn new(wake: Arc<OnceLock<desktop::Wake>>) -> Option<Self> {
        if std::env::var_os("RUVUE_VIEW_WATCH").is_none() {
            return None;
        }
        let pending = Arc::new(std::sync::Mutex::new(None));
        let next = pending.clone();
        let signal = wake.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                *next.lock().unwrap() = Some(line);
                if let Some(w) = signal.get() {
                    w.update(Vec::new);
                }
            }
        });
        Some(Self {
            pending,
            paint_bound: INITIAL_BYTES.get().copied().unwrap_or(rvui::LIMIT),
            probe:Default::default(),expiry:None,
            revisions: 0,
            audit_present: std::env::var_os("RUVUE_WATCH_PRESENT").map(|_| u64::MAX),
            snapshot_required: false,
            last: None,
            session: std::env::var("RUVUE_WATCH_SESSION").ok()?,
        })
    }
}
// No trial Live, document, application model or task handles survive.
struct TextProbe {
    scene:Scene,
    labels:Vec<(Handle,usize)>,
    backgrounds:Vec<(Handle,usize,bool)>,
}
impl TextProbe {
    fn capture(scene:Scene,live:&Live,doc:&Document,active:&Live)->Option<Box<Self>>{
        if scene.pixel_bytes()>8<<20 || live.mounted.len()!=doc.nodes.len(){return None;}
        let mut labels=Vec::new();
        let mut backgrounds=Vec::new();
        let slots:HashMap<_,_>=doc.slots.iter().enumerate().map(|(i,s)|(*s,i)).collect();
        for (key,m) in live.mounted.iter(){
            if let Some(name)=live.specs[key.0].text {
                let (Visual::Text(value,..),_)=scene.properties(m.handle).ok()? else{return None};
                if Some(value.as_str())!=m.text.as_deref(){return None;}
                labels.push((m.handle,*slots.get(name)?));
            }
            let id=paint_slot(doc,key.0,m.variant);
            if doc.styles[id].background.is_some(){backgrounds.push((m.handle,id,active.style_edits.get(&id).is_some_and(|e|e.background.is_some())));}
        }
        Some(Box::new(Self{scene,labels,backgrounds}))
    }
    fn refresh(&mut self,scene:&Scene,live:&Live,patch:&[(usize,u64,Value)])->Option<()>{
        if self.scene.physical_size()!=scene.physical_size() || self.scene.scale_factor()!=scene.scale_factor()
            || self.scene.appearance()!=scene.appearance(){return None;}
        let mut changes=Vec::new();
        for &(h,i) in &self.labels {
            let Value::String(s)=&patch.get(i)?.2 else{return None};
            let (Visual::Text(old,size,weight,ink),_)=self.scene.properties(h).ok()? else{return None};
            if old!=s{changes.push(Change::Visual(h,Visual::Text(s.clone(),*size,*weight,*ink)));}
        }
        for &mut (h,id,ref mut overridden) in &mut self.backgrounds {
            let current=live.style_edits.get(&id).and_then(|e|e.background);
            // A parked trial can outlive a complete edit/revert cycle. Only
            // previously overridden opaque panels need their base RGB restored.
            if *overridden || current.is_some(){
                let rgb=current.or_else(||document().styles[id].background)?;
                *overridden=current.is_some();
                let (Visual::Panel(_,radius),_)=self.scene.properties(h).ok()? else{return None};
                changes.push(Change::Visual(h,Visual::Panel(ui::Ink::Rgb(rgb),*radius)));
            }
        }
        self.scene.apply(changes).ok()?;
        self.scene.render().ok()?;
        Some(())
    }
}
impl WindowState {
    fn reload(&mut self, scene: &mut Scene) -> Result<(), String> {
        if self.bridge.session.worker.busy() || self.bridge.session.worker.queued() != 0 {
            return Ok(());
        }
        let Some(watch) = &mut self.watch else {
            return Ok(());
        };
        // Keep the pending snapshot intact until the drag or composition ends.
        if scene.captured().is_some()
            || scene.pressed_node().is_some()
            || scene
                .focused()
                .and_then(|h| scene.editor(h))
                .is_some_and(|e| e.composing())
        {
            return Ok(());
        }
        let Some(input) = watch.pending.lock().unwrap().take() else {
            return Ok(());
        };
        let (frame, input) = input.split_once(' ').unwrap_or_default();
        let revision = watch.revisions + 1;
        let expected =
            watch_wire::header(&watch.session, watch.revisions, revision, input.as_bytes());
        if watch.last.as_deref() == Some(frame)
            && frame
                == watch_wire::header(
                    &watch.session,
                    watch.revisions - 1,
                    watch.revisions,
                    input.as_bytes(),
                )
        {
            println!("\n@ruvue-watch {} {} ok", watch.session, frame);
            return Ok(());
        }
        let result = if expected == frame {
            if let Some(body) = input.strip_prefix('%') {
                let start = std::time::Instant::now();
                // Conservative upper bound for the retained pool. A complete
                // snapshot resets the bound. Never amplify a long delta chain.
                if input.len() > rvui::LIMIT.saturating_sub(watch.paint_bound) {
                    watch.snapshot_required=true;
                    println!("\n@ruvue-watch {} {} snapshot", watch.session, frame);
                    return Ok(());
                }
                let parsed = serde_json::from_str::<(Vec<usize>,Vec<(usize,usize)>,Wire)>(body);
                let current = document();
                let candidate = parsed.ok().and_then(|(keep,rows,mut wire)| {
                    let total=wire.nodes.len().checked_add(rows.len())?;
                    let count = wire.styles.len().checked_add(keep.len())?;
                    if total>65536 || watch.snapshot_required || (keep.is_empty() && rows.is_empty())
                        || rows.windows(2).any(|p|p[0].0>=p[1].0)
                        || rows.iter().any(|&(i,_)|i>=total || i>=current.nodes.len())
                        || keep.windows(2).any(|p|p[0]>=p[1])
                        || keep.iter().any(|&i|i>=count || i>=current.styles.len() || self.live.style_edits.contains_key(&i)) {
                        return None;
                    }
                    let mut rows=rows.into_iter().peekable();
                    let mut changed=wire.nodes.into_iter();
                    wire.nodes=(0..total).map(|i| {
                        if let Some((_,byte))=rows.next_if(|r|r.0==i) {
                            let mut node=(*current.nodes[i]).clone();
                            node.bindings.byte=byte;
                            node
                        } else {changed.next().unwrap()}
                    }).collect();
                    let mut keep=keep.into_iter().peekable();
                    let mut changed=wire.styles.into_iter();
                    wire.styles=(0..count).map(|i| {
                        if keep.next_if_eq(&i).is_some() {Arc::clone(&current.styles[i])}
                        else {changed.next().unwrap()}
                    }).collect();
                    Some(wire)
                });
                drop(current);
                let Some(wire)=candidate else {
                    watch.snapshot_required=true;
                    println!("\n@ruvue-watch {} {} snapshot", watch.session, frame);
                    return Ok(());
                };
                watch.take_probe(scene);
                self.apply_wire(scene,wire,input.len(),start)
            } else if let Some(delta) = input.strip_prefix(['~','+','^','=',':']) {
                if watch.snapshot_required {
                    println!("\n@ruvue-watch {} {} snapshot", watch.session, frame);
                    return Ok(());
                }
                let applied=if input.starts_with(['=',':']){
                    watch.take_probe(scene);
                    self.apply_inline(scene,delta,input.starts_with(':'))
                }else if input.starts_with('+'){
                    watch.take_probe(scene);
                    self.apply_run(scene,delta)
                }else{
                    self.apply_text_edits(scene,delta,input.starts_with('^'))
                };
                match applied {
                    Ok(false) => {
                        let watch = self.watch.as_mut().unwrap();
                        watch.snapshot_required=true;
                        println!("\n@ruvue-watch {} {} snapshot", watch.session, frame);
                        return Ok(());
                    }
                    Ok(true) => Ok(()),
                    Err(e) => Err(e),
                }
            } else if let Some(delta) = input.strip_prefix('!') {
                // Web animations can apply compositor state outside the CSS variant.
                let animated_wrapper=self.bridge.effects.borrow().animations.values().any(|animation| {
                    self.live.by_instance(animation.instance).is_some_and(|(key,_)| self.live.document_wrapper(key.0))
                });
                if watch.snapshot_required || animated_wrapper || !self.live.apply_style_edits(scene,delta,32_000_000.) {
                    watch.snapshot_required = true;
                    // Refusal is side-effect free. Retry this same revision as a snapshot.
                    println!("\n@ruvue-watch {} {} snapshot", watch.session, frame);
                    return Ok(());
                }
                if std::env::var("RUVUE_INSTANCE_AUDIT").as_deref() == Ok("1")
                    && let Err(e)=self.bridge.session.worker.audit_style_commit() {
                    eprintln!("Watch instance audit failed: {e}");
                }
                Ok(())
            } else {
                watch.take_probe(scene);
                self.apply_update(scene, input)
            }
        } else {
            Err("Stale or damaged view update".into())
        };
        let watch = self.watch.as_mut().unwrap();
        if result.is_ok() {
            if input.starts_with('+') {
                // Repeated leaves share Arc nodes. Before a subsequent deep copy
                // require a fully budgeted snapshot, including every new leaf.
                watch.paint_bound=rvui::LIMIT;
            } else if input.starts_with(['%','=',':']) {
                watch.paint_bound += Self::inline_charge(input.len(),input.starts_with(':'));
            } else if !input.starts_with(['!','~','+','^']) {
                watch.paint_bound = input.len();
            }
            watch.snapshot_required = false;
            watch.revisions = revision;
            watch.last = Some(frame.to_owned());
            eprintln!("Ruvue applied view revision {revision}");
        }
        println!(
            "\n@ruvue-watch {} {} {}",
            watch.session,
            frame,
            if result.is_ok() { "ok" } else { "reject" }
        );
        result
    }
    fn validate_view(effects:&WebEffects,scene:&mut Scene,trial:&mut Live,model:&Model)->WorkerResult<Scene>{
        let [w, h] = scene.physical_size();
        let scale = scene.scale_factor();
        let mut probe = Scene::new(w, h, scale)
            .map_err(|e| WorkerError::Script(format!("Candidate scene: {e:?}")))?;
        probe.set_appearance(scene.appearance());
        for (face,tf) in &effects.fonts {
            probe.register_font(face.family(),tf).map_err(|e|WorkerError::Script(format!("Candidate font: {e:?}")))?;
        }
        trial.images.validate_only=true;
        trial
            .sync(&mut probe, model)
            .map_err(WorkerError::Script)?;
        probe
            .render()
            .map_err(|e| WorkerError::Script(format!("Candidate render: {e:?}")))?;
        Ok(probe)
    }
    // Pure literal replacement keeps the accepted plan, bindings and paints.
    // Trial the same slots and overlays before publishing the new string table.
    // Compact span edits expand to run metadata in the mounted document.
    fn inline_charge(bytes:usize, wrappers:bool)->usize {
        if wrappers { bytes.saturating_mul(8) } else { bytes }
    }

    fn apply_inline(&mut self,scene:&mut Scene,body:&str,wrappers:bool)->Result<bool,String>{
        if body.len()>1<<20 || self.live.window_parent.is_some() || self.live.window_id.is_some()
            || !self.bridge.slots.borrow().dirty.is_empty()
            || Self::inline_charge(body.len()+1,wrappers)>rvui::LIMIT.saturating_sub(self.watch.as_ref().unwrap().paint_bound){return Ok(false)}
        let old=document();
        if !old.arrays.is_empty(){return Ok(false)}
        let mut nodes=(*old.nodes).clone();
        let mut last=None;
        if wrappers {
            let Ok(edits)=serde_json::from_str::<Vec<(usize,Option<String>,Option<String>)>>(body) else{return Ok(false)};
            for (i,prior,wrap) in edits {
                if last>=Some((i,0)){return Ok(false)}
                let Some(node)=nodes.get_mut(i) else{return Ok(false)};
                let b=&mut Arc::make_mut(node).bindings;
                let len=b.runs.len();
                if len==0{return Ok(false)}
                match b.run_ids.as_slice(){
                    [] if prior.is_none()=>{},
                    [(0,n,false,name,0,class)] if *n as usize==len && name.is_empty() && prior.as_ref()==Some(class)=>{},
                    _=>return Ok(false),
                }
                if prior==wrap{return Ok(false)}
                b.run_ids.clear();
                if let Some(classes)=wrap{
                    b.run_ids.push((0,len as u32,false,String::new(),0,classes));
                }
                last=Some((i,0));
            }
        }else{
        let Ok(edits)=serde_json::from_str::<Vec<(usize,usize,String)>>(body) else{return Ok(false)};
        for (i,j,text) in edits {
            if last>=Some((i,j)){return Ok(false)}
            let Some(node)=nodes.get_mut(i) else{return Ok(false)};
            let Some((0,value))=Arc::make_mut(node).bindings.runs.get_mut(j) else{return Ok(false)};
            if *value==text{return Ok(false)}
            *value=text;
            last=Some((i,j));
        }
        }
        let Some((last_node,_))=last else{return Ok(false)};
        let doc=Arc::new(Document{nodes:Arc::new(nodes),..(*old).clone()});
        // Only run bindings changed. Rebind against the accepted immutable
        // blocks; the trial and published templates share the same table.
        let specs=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||candidate(doc.clone(),||
            table(doc.nodes.iter().zip(old.nodes.iter()).zip(self.live.specs.iter()).map(|((node,prior),t)|{
                let mut updated=t.clone();
                if !Arc::ptr_eq(node,prior) {
                    let b=&node.bindings;
                    if wrappers {
                        updated.run_ids=table(b.run_ids.iter().map(|(at,len,bound,name,parent,class)|(*at,*len,*bound,name.bind(),*parent,class.bind())));
                    }else{
                        updated.runs=table(b.runs.iter().map(Bind::bind));
                    }
                }
                updated
            }))
        )))
            .map_err(|_|"Invalid literal binding or symbol budget exceeded".to_owned())?;
        let mut trial=Live::with_specs(specs.clone());
        trial.style_edits=std::mem::take(&mut self.live.style_edits);
        let valid=candidate(doc.clone(),||{
            let mut model=Model{graphics:self.bridge.tasks.graphics().clone(),..Default::default()};
            Bridge::project(&mut model,&mut Default::default(),&self.bridge.slots.borrow(),(0..doc.kinds.len()).collect())?;
            Self::validate_view(&self.bridge.effects.borrow(),scene,&mut trial,&model).map(drop)
        });
        self.live.style_edits=std::mem::take(&mut trial.style_edits);
        valid.map_err(|e|e.to_string())?;
        *DOCUMENT.get().unwrap().write().unwrap()=doc;
        self.live.specs=specs;
        self.live.invalidate_templates();
        self.sync(scene);
        if std::env::var_os("RUVUE_WATCH_AUDIT").is_some(){
            let i=last_node;
            for (k,m) in self.live.mounted.iter(){
                if k.0==i && wrappers {
                    eprintln!("watch span_count={} {}",m.spans.len(),watch_wire::checksum(self.live.specs[i].run_ids.first().map_or("",|r|r.5.as_ref()).as_bytes()));
                }
                else if k.0==i{eprintln!("watch run_hash={:016x}",watch_wire::checksum(m.sections.concat().as_bytes()));}
            }
        }
        if let Some(reason)=&self.failure{return Err(reason.clone())}
        Ok(true)
    }
    fn apply_text_edits(&mut self,scene:&mut Scene,body:&str,plain:bool)->Result<bool,String>{
        use ruvue_runtime::view::{Expr,Scalar};
        let start=std::time::Instant::now();
        if body.len()>1<<20 || self.live.window_parent.is_some() || self.live.window_id.is_some()
            || !self.bridge.slots.borrow().dirty.is_empty() {return Ok(false);}
        let Ok(edits)=serde_json::from_str::<Vec<(usize,usize,String)>>(body) else{return Ok(false)};
        let doc=document();
        if edits.is_empty() || doc.plan.sites.len()!=1 || !doc.arrays.is_empty() || !doc.flags.is_empty()
            || doc.plan.slots.iter().any(|s|s.write.is_some() || s.each.is_some() || s.guard.is_some()
                || s.mount.is_some() || s.ty!=ruvue_runtime::view::Type::String) {return Ok(false);}
        let mut plan=(*doc.plan).clone();
        let mut prev=None;
        for (i,j,text) in edits {
            if prev>=Some((i,j)) {return Ok(false);}
            prev=Some((i,j));
            let Some(slot)=plan.slots.get_mut(i) else{return Ok(false)};
            let Expr::Text(parts)=&mut slot.expr else{return Ok(false)};
            let Some(Expr::Const(Scalar::String(value)))=parts.get_mut(j) else{return Ok(false)};
            if *value==text || !doc.nodes.iter().any(|n|n.bindings.text.as_deref()==Some(doc.slots[i])) {
                return Ok(false);
            }
            *value=text;
        }
        let cacheable=self.bridge.effects.borrow().fonts.is_empty() && self.live.specs[0].fonts.is_empty() && plain && doc.nodes.len()<=4096 && doc.nodes.iter().all(|n|
            n.classes.is_empty() && n.text_case.iter().all(|v|*v==0) && n.switch.is_none() && n.mask==0 && n.relations.is_empty())
            && doc.styles.iter().all(|p|p.transition==0 && p.effects.motion.is_none()
                && p.scroll==[false,false] && p.runs.is_empty() && p.svg.is_none())
            && self.live.style_edits.values().all(|s|s.edges.is_empty());
        let mut probe=self.watch.as_mut().unwrap().take_probe(scene).filter(|_|cacheable);
        let mut hit=false;
        let kinds=doc.kinds.clone();
        drop(doc);
        let decoded=start.elapsed();
        // Claim exclusive ownership only while the worker waits for its
        // decision. A shared snapshot forces the regular transaction.
        let mut lease=None;
        let result=self.bridge.session.worker.try_reproject(&plan,&kinds,|patch|{
            if patch.len()!=kinds.len() || patch.iter().enumerate().any(|(i,(k,_,v))|i!=*k || !matches!(v,Value::String(_))){
                return Err(WorkerError::Busy);
            }
            hit=probe.as_mut().is_some_and(|p|p.refresh(scene,&self.live,patch).is_some());
            if !hit || std::env::var_os("RUVUE_VERIFY_PROBE").is_some(){
                if !hit{probe=None;}
                let doc=document();
                let mut model=Model{graphics:self.bridge.tasks.graphics().clone(),..Default::default()};
                for (i,_,value) in patch {
                    let Value::String(text)=value else{return Err(WorkerError::Busy)};
                    if doc.slots[*i]=="__rvSchedule"{return Err(WorkerError::Busy);}
                    model.set_scalar(doc.slots[*i],text.clone());
                }
                let mut trial=Live::with_specs(self.live.specs.clone());
                trial.style_edits=std::mem::take(&mut self.live.style_edits);
                let checked=Self::validate_view(&self.bridge.effects.borrow(),scene,&mut trial,&model);
                self.live.style_edits=std::mem::take(&mut trial.style_edits);
                let fresh=checked?;
                if hit {
                    if fresh.pixels()!=probe.as_ref().unwrap().scene.pixels(){
                        return Err(WorkerError::Script("Cached probe differs from fresh render".into()));
                    }
                }else if cacheable{
                    probe=TextProbe::capture(fresh,&trial,&doc,&self.live);
                }
            }
            let mut guard=DOCUMENT.get().unwrap().try_write().map_err(|_|WorkerError::Busy)?;
            Arc::get_mut(&mut guard).ok_or(WorkerError::Busy)?;
            lease=Some(guard);
            Ok(())
        });
        let patch=match result {
            Ok(p)=>p,
            Err(WorkerError::Busy)=>return Ok(false),
            Err(e)=>{
                if self.bridge.session.worker.instance().is_closed(){self.failure=Some(e.to_string());}
                return Err(e.to_string());
            }
        };
        if let Some(mut probe)=probe.filter(|p|p.scene.pixel_bytes()<=8<<20) {
            // Validation is complete. Keep layout and handles, release the
            // readback buffer and derived rasters before parking the scene.
            let before=probe.scene.pixel_bytes();
            probe.scene.trim_window_caches();
            probe.scene.set_direct_present(false);
            probe.scene.set_direct_present(true);
            if std::env::var_os("RUVUE_WATCH_PRESENT").is_some(){
                eprintln!("watch probe_bytes={} parked={}",before,probe.scene.pixel_bytes());
            }
            self.watch.as_mut().unwrap().keep_probe(scene,probe);
        }
        let mut guard=lease.unwrap();
        Arc::get_mut(&mut guard).unwrap().plan=Arc::new(plan);
        drop(guard);
        let validated=start.elapsed();
        let changed=patch.into_iter().filter(|(i,_,v)|self.bridge.slots.borrow().values[*i]!=*v).collect::<Vec<_>>();
        let writes=changed.len();
        if let Err(e)=self.bridge.publish(changed){self.fail(e.to_string());return Err(e.to_string());}
        self.sync(scene);
        if std::env::var_os("RUVUE_WATCH_AUDIT").is_some(){
            if std::env::var_os("RUVUE_WATCH_PRESENT").is_some(){
                for m in self.live.mounted.values(){
                    if let Some(text)=m.text.as_deref(){
                        eprintln!("watch text_hash={:016x}",watch_wire::checksum(text.as_bytes()));
                    }
                }
            }
            eprintln!("watch bytes={} decode_us={} trial_us={} apply_us={} prior_refs=0 reused={} mounted={} clocks={} text_writes={} probe_hit={hit}",
                body.len()+1,decoded.as_micros(),(validated-decoded).as_micros(),(start.elapsed()-validated).as_micros(),
                self.live.mounted.len(),self.live.mounted.len(),self.bridge.routes.deadlines.len(),writes);
        }
        if let Some(reason)=&self.failure{return Err(reason.clone());}
        Ok(true)
    }
    fn apply_run(&mut self,scene:&mut Scene,body:&str)->Result<bool,String>{
        let start=std::time::Instant::now();
        if body.len()>64 || !self.live.style_edits.is_empty() || self.live.window_parent.is_some()
            || self.live.window_id.is_some(){return Ok(false);}
        let Ok((base,count,kept))=serde_json::from_str::<(usize,usize,usize)>(body) else{return Ok(false)};
        let old=document();
        let Some(suffix)=base.min(count).checked_sub(kept) else{return Ok(false)};
        if base!=old.nodes.len() || count==base || kept<2 || count>65536 || base.abs_diff(count)>256{return Ok(false);}
        let leaf=&old.nodes[kept-1];
        if leaf.tag!="div" || leaf.source_tag!="div" || !leaf.parent.is_some_and(|p|p<kept-1) || leaf.literal.is_some()
            || leaf.switch.is_some() || !leaf.relations.is_empty()
            || !leaf.style_owner.is_some_and(|i|i<kept-1){return Ok(false);}
        let signature=|n:&rvui::Node|{
            let mut value=serde_json::to_value(n).ok()?;
            let b=value.get_mut("bindings")?.as_object_mut()?;
            b.remove("byte");
            if b.values().any(|x|!x.is_null() && x!=false && !x.as_array().is_some_and(Vec::is_empty)){return None;}
            Some(value)
        };
        let Some(key)=signature(leaf) else{return Ok(false)};
        if old.nodes[kept..base-suffix].iter().any(|n|signature(n).as_ref()!=Some(&key)){return Ok(false);}
        if old.nodes[base-suffix..].iter().any(|n|
            n.parent.is_none_or(|p|p>=kept) || n.style_owner.is_some_and(|p|p>=kept)
            || !n.relations.is_empty()){return Ok(false);}
        let parent=leaf.parent.unwrap();
        let mut next=(*old).clone();
        let mut tags=Vec::with_capacity(count);
        tags.extend_from_slice(&old.tags[..kept]);
        tags.resize(count-suffix,old.tags[kept-1]);
        tags.extend_from_slice(&old.tags[base-suffix..]);
        let mut nodes=Vec::with_capacity(count);
        nodes.extend_from_slice(&old.nodes[..kept]);
        nodes.resize(count-suffix,leaf.clone());
        nodes.extend_from_slice(&old.nodes[base-suffix..]);
        next.nodes=Arc::new(nodes);
        next.tags=tags.into();
        drop(old);
        let doc=Arc::new(next);
        let live=candidate(doc.clone(),Live::new);
        self.commit_view(scene,doc,live,start,body.len()+1,Some((parent,kept,suffix)))?;
        Ok(true)
    }
    fn apply_update(&mut self, scene: &mut Scene, input: &str) -> Result<(), String> {
        if input.len() > 128 << 20 {
            return Err("View exceeds 128 MiB.".into());
        }

        let start = std::time::Instant::now();
        let wire = serde_json::from_str(input).map_err(|e| e.to_string())?;
        self.apply_wire(scene,wire,input.len(),start)
    }
    fn apply_wire(&mut self,scene:&mut Scene,wire:Wire,len:usize,start:std::time::Instant)->Result<(),String>{
        let (doc, next) = std::panic::catch_unwind(|| -> Result<_, String> {
            let doc = Arc::new(decode_document(wire)?);
            let live = candidate(doc.clone(), Live::new);
            Ok((doc, live))
        })
        .map_err(|_| "Invalid view data or binding symbol budget exceeded".to_string())??;
        self.commit_view(scene,doc,next,start,len,None)
    }
    fn commit_view(&mut self,scene:&mut Scene,doc:Arc<Document>,next:Live,start:std::time::Instant,bytes:usize,run:Option<(usize,usize,usize)>)->Result<(),String>{
        if self.bridge.effects.borrow().fonts.len()+next.specs[0].fonts.len()>ruvue_runtime::web::FontFaceSet::CAPACITY{
            return Err("CSS and document fonts exceed the face limit".into())
        }
        if self.bridge.effects.borrow().fonts.iter().any(|(f,_)|css_font_declared(&next.specs,f.family())){
            return Err("CSS font family conflicts with a document font".into())
        }
        // Check the same slots, native bindings and layout in an isolated scene.
        // Keep both the old handles and the worker's old instances until it succeeds.
        let mut slots = Slots {
            values: vec![Value::Undefined; doc.kinds.len()],
            dirty: BTreeSet::new(),
        };
        let mut model = Model {
            graphics: self.bridge.tasks.graphics().clone(),
            ..Default::default()
        };
        let mut routes = Default::default();
        let decoded = start.elapsed();
        self.bridge
            .session
            .worker
            .try_reproject(&doc.plan, &doc.kinds, |patch| {
                for (i, _, v) in patch {
                    slots.values[*i] = v.clone();
                }
                candidate(doc.clone(), || {
                    Bridge::project(
                        &mut model,
                        &mut routes,
                        &slots,
                        (0..doc.kinds.len()).collect(),
                    )?;
                    Self::validate_view(&self.bridge.effects.borrow(),scene,&mut Live::with_specs(next.specs.clone()),&model).map(drop)
                })
            })
            .inspect_err(|e| {
                if self.bridge.session.worker.instance().is_closed() {
                    self.failure=Some(e.to_string());
                }
            })
            .map_err(|e| e.to_string())?;
        let validated = start.elapsed();
        let old = document();
        // Only a proved splice has positional identity. Do not infer it for
        // arbitrary snapshots with a different count of equivalent siblings.
        let total=doc.nodes.len();
        let mapping=run.is_none().then(||template_mapping(&old,&doc));
        let translate=|i:usize| match run{
            Some((_,kept,_)) if i<kept => Some(i),
            Some((_,_,suffix)) if i>=old.nodes.len()-suffix => Some(total-(old.nodes.len()-i)),
            Some(_) => None,
            None => mapping.as_ref()?.get(&i).copied(),
        };
        let audit=run.is_some() && std::env::var_os("RUVUE_WATCH_PRESENT").is_some();
        let expected=audit.then(||self.live.mounted.iter().filter_map(|(k,m)|{
            Some((Key(translate(k.0)?,k.1.clone()),m.handle))
        }).collect::<Vec<_>>());
        let suffix_check=run.filter(|(_,_,n)|*n>0 && std::env::var_os("RUVUE_WATCH_PRESENT").is_some()).and_then(|_|{
            let before=Key(old.nodes.len()-1,None);
            self.live.mounted.get(&before).map(|m|(Key(doc.nodes.len()-1,None),m.handle))
        });
        *DOCUMENT.get().unwrap().write().unwrap() = doc;
        self.bridge.slots = RefCell::new(slots);
        // @surface_commit
        self.bridge.model = model;
        self.bridge.tasks.update_routes(&mut self.bridge.routes);
        self.bridge.mounted = true;
        if let Err(reason)=self.live.revise(scene, next, translate,run.map(|(_,kept,_)|kept)) {
            self.fail(&reason);
            return Err(reason);
        }
        let before_sync=self.live.mounted.len();
        self.sync(scene);
        if let Some((key,handle))=suffix_check{
            eprintln!("watch suffix_retained={}",self.live.mounted.get(&key).is_some_and(|m|m.handle==handle));
        }
        let retained=if let Some(keys)=expected{
            let matched=keys.iter().filter(|(k,h)|self.live.mounted.get(k).is_some_and(|m|m.handle==*h)).count();
            eprintln!("watch identity={} expected={}",matched,keys.len());
            matched
        }else if run.is_some(){before_sync}else{self.live.prior.len()};
        self.live.prior.clear();
        if std::env::var_os("RUVUE_WATCH_AUDIT").is_some() {
            let prior = Arc::downgrade(&old);
            drop(old);
            eprintln!(
                "watch bytes={} decode_us={} trial_us={} apply_us={} prior_refs={} reused={} mounted={} clocks={}",
                bytes,
                decoded.as_micros(),
                (validated - decoded).as_micros(),
                (start.elapsed() - validated).as_micros(),
                prior.strong_count(),
                retained,
                self.live.mounted.len(),
                self.bridge.routes.deadlines.len()
            );
        }
        if let Some(reason) = &self.failure {
            return Err(reason.clone());
        }
        Ok(())
    }
}

// Template indices are addresses within one document only. Match children
// under their already matched parent. The runtime Key still carries the
// complete row key and component epoch. Never guess across a changed count
// of indistinguishable siblings.
fn template_mapping(old: &Document, new: &Document) -> BTreeMap<usize, usize> {
    fn groups(doc: &Document) -> BTreeMap<Option<usize>, BTreeMap<String, Vec<usize>>> {
        let mut result: BTreeMap<_, BTreeMap<_, Vec<_>>> = BTreeMap::new();
        let slots: HashMap<_, _> = doc.slots.iter().copied().zip(&doc.plan.slots).collect();
        for (i, n) in doc.nodes.iter().enumerate() {
            let mut bindings = serde_json::to_value(&n.bindings).expect("serializable bindings");
            if let Some(obj) = bindings.as_object_mut() {
                // Content and inline styling are projected anew. Preserve
                // editor identity and listener installation requirements.
                for k in ["byte", "text", "inline", "runs", "fragments", "language", "fonts", "font_masks"] {
                    obj.remove(k);
                }
                // Slot numbers shift when an earlier expression is inserted.
                // Match direct model and label bindings by owner and program.
                for field in [
                    "editor",
                    "label_field",
                    "condition",
                    "generation",
                    "disabled",
                    "list",
                    "key",
                ] {
                    if let Some(value) = obj.get_mut(field)
                        && let Some(slot) = value.as_str().and_then(|id| slots.get(id))
                        && let Some(site) = doc.plan.sites.get(slot.site)
                    {
                        *value = serde_json::json!([site.identity, slot.ty, slot.write, slot.expr]);
                    }
                }
                if obj.get("click").is_some_and(|v| !v.is_null()) {
                    obj.insert("click".into(), serde_json::Value::Bool(true));
                }
            }
            let identity =
                serde_json::to_string(&(&n.tag, &n.source_tag, &n.switch, bindings))
                    .unwrap();
            let parent: Option<usize> = n.parent;
            result
                .entry(parent)
                .or_default()
                .entry(identity)
                .or_default()
                .push(i)
        }
        result
    }
    let mut result = BTreeMap::new();
    let next = groups(new);
    for (parent, siblings) in groups(old) {
        let parent = match parent {
            None => None,
            Some(i) => {
                let Some(&j) = result.get(&i) else { continue };
                Some(j)
            }
        };
        let Some(target) = next.get(&parent) else {
            continue;
        };
        for (key, indices) in siblings {
            if let Some(ids) = target.get(&key)
                && ids.len() == indices.len()
            {
                result.extend(indices.into_iter().zip(ids.iter().copied()));
            }
        }
    }
    result
}
impl Live {
    fn revise(
        &mut self,
        scene: &mut Scene,
        next: Self,
        index: impl Fn(usize)->Option<usize>,
        stable_prefix: Option<usize>,
    ) -> Result<(), String> {
        let translate = |key: &Key| -> Option<Key> {
            let mut k = key.clone();
            k.0 = index(k.0)?;
            Some(k)
        };
        self.remove_graphics(scene, |k| index(k.0).is_none())?;
        self.graphics = std::mem::take(&mut self.graphics)
            .into_iter()
            .filter_map(|(k, g)| Some((translate(&k)?, g)))
            .collect();
        for (k,mut slot) in std::mem::take(&mut self.images.backgrounds){
            let Some(key)=translate(&k) else{continue};
            if let Some(spec)=&next.specs[key.0].background_image {
                let request=ResourceRequest::new(spec,&slot.request.authored);
                if slot.request.key()==request.key(){
                    slot.request.file=request.file;
                    self.images.backgrounds.insert(key,slot);
                    continue
                }
            }
            paint_background(scene,slot.handle,None)?;
        }
        self.images.slots = std::mem::take(&mut self.images.slots)
            .into_iter()
            .filter_map(|(k, mut slot)| {
                let key = translate(&k)?;
                let spec=next.specs[key.0].image.as_ref()?;
                let request=ResourceRequest::new(spec,&slot.request.authored);
                if slot.request.key()!=request.key(){return None}
                slot.request.file=request.file;
                slot.variant = usize::MAX;
                Some((key, slot))
            })
            .collect();
        // Preserve the row key (including its generation) and move only the
        // suffix. Stage moved entries until all old indices have been vacated.
        let mut moved=Vec::new();
        for k in self.order.iter().rev() {
            if stable_prefix.is_some_and(|p|k.0<p){continue;}
            let mut m = self.mounted.remove(k).unwrap();
            if let Some(key) = translate(k) {
                if stable_prefix.is_none(){
                let spec = &self.specs[k.0];
                self.prior.insert(
                    m.handle,
                    (
                        (spec.effects)(m.variant),
                        !spec.inset_shadows[m.variant].is_empty(),
                    ),
                );
                }
                m.parent = m.parent.as_ref().and_then(translate);
                // A projected/flattened node may have distinct logical and layout parents.
                if let Some(parent) = &mut m.projected_parent {
                    **parent = parent.as_ref().as_ref().and_then(translate);
                }
                moved.push((key,m));
            } else if m.handle != scene.root() && scene.properties(m.handle).is_ok() {
                scene
                    .remove(m.handle)
                    .map_err(|e| format!("Retire view: {e:?}"))?;
            }
        }
        // Filtering translated keys can shift every retained instance's position.
        self.positions.take();
        if let MountTable::Indexed{slots,..}=&mut self.mounted{
            slots.truncate(stable_prefix.unwrap_or(0));
            if stable_prefix.is_some() && !moved.is_empty(){
                for i in slots.len()..next.specs.len(){slots.push((Key(i,None),None));}
            }
        }
        for (key,m) in moved.into_iter().rev(){self.mounted.insert(key,m);}
        let remap=|k:&mut Key|{
            if let Some(i)=index(k.0){k.0=i;true}else{false}
        };
        self.order.retain_mut(remap);
        self.popups.retain_mut(remap);
        self.editors.retain_mut(remap);
        self.watched.clone_from(&self.order);
        self.window_parent = next.specs.iter().position(|t|t.windowed);
        self.parked_focus = None;
        self.parked_selection = None;
        self.row_window = None;
        // A replacement template can reuse an index for a different class binding.
        // Drop instance-local script declarations at this ownership boundary.
        self.declarations.clear();
        self.style_edits.clear();
        self.specs = next.specs;
        // @selection_config_changed
        self.reduce_motion = next.reduce_motion;
        self.invalidate_templates();
        Ok(())
    }
    fn invalidate_templates(&mut self){
        self.flat = None;
        self.fixed = None;
        self.interaction = None;
        // Force a full rematch even when old and new variant indices agree.
        self.viewport = [0.; 2];
    }
}
