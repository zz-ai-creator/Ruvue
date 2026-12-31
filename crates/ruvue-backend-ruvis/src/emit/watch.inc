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
struct ViewUpdates {
    pending: Arc<std::sync::Mutex<Option<String>>>,
    revisions: u64,
    audit_present: Option<u64>,
    snapshot_required: bool,
    session: String,
    last: Option<String>,
}
impl ViewUpdates {
    // Report the first completed Ruvis presentation, never a receipt or a redraw request.
    fn presented(&mut self, stats: &ui::Stats) {
        if stats.present_time.is_some()
            && let Some(last) = &mut self.audit_present
            && *last != self.revisions
            && let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        {
            *last = self.revisions;
            eprintln!("ruvue-present {} {} {}", std::process::id(), self.revisions, now.as_nanos());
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
            revisions: 0,
            audit_present: std::env::var_os("RUVUE_WATCH_PRESENT").map(|_| u64::MAX),
            snapshot_required: false,
            last: None,
            session: std::env::var("RUVUE_WATCH_SESSION").ok()?,
        })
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
            if let Some(delta) = input.strip_prefix(['~','+']) {
                if watch.snapshot_required {
                    println!("\n@ruvue-watch {} {} snapshot", watch.session, frame);
                    return Ok(());
                }
                let applied=if input.starts_with('+'){self.apply_tail(scene,delta)}else{self.apply_text_edits(scene,delta)};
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
                if watch.snapshot_required || !self.live.apply_style_edits(scene,delta,32_000_000.) {
                    // A timeout duplicate must not commit after fallback was requested.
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
                self.apply_update(scene, input)
            }
        } else {
            Err("Stale or damaged view update".into())
        };
        let watch = self.watch.as_mut().unwrap();
        if result.is_ok() {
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
    fn validate_view(scene:&mut Scene,trial:&mut Live,model:&Model)->WorkerResult<()>{
        let [w, h] = scene.physical_size();
        let scale = scene.scale_factor();
        let mut probe = Scene::new(w, h, scale)
            .map_err(|e| WorkerError::Script(format!("Candidate scene: {e:?}")))?;
        probe.set_appearance(scene.appearance());
        trial
            .sync(&mut probe, model)
            .map_err(WorkerError::Script)?;
        probe
            .render()
            .map_err(|e| WorkerError::Script(format!("Candidate render: {e:?}")))?;
        Ok(())
    }
    fn apply_text_edits(&mut self,scene:&mut Scene,body:&str)->Result<bool,String>{
        use ruvue_runtime::view::{Expr,Scalar};
        let start=std::time::Instant::now();
        if body.len()>1<<20 || self.live.window_parent.is_some() || self.live.window_id.is_some()
            || !self.bridge.slots.borrow().dirty.is_empty() {return Ok(false);}
        let Ok(edits)=serde_json::from_str::<Vec<(usize,usize,String)>>(body) else{return Ok(false)};
        let doc=document();
        if edits.is_empty() || doc.plan.sites.len()!=1 || !doc.arrays.is_empty() || !doc.flags.is_empty()
            || doc.plan.slots.iter().any(|s|s.write.is_some() || s.each.is_some() || s.guard.is_some()
                || s.mount.is_some() || s.ty!=ruvue_runtime::view::Type::String) {return Ok(false);}
        let mut plan=doc.plan.clone();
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
            let mut model=Model{graphics:self.bridge.tasks.graphics().clone(),..Default::default()};
            let slots=Slots{values:patch.iter().map(|(_,_,v)|v.clone()).collect(),dirty:Default::default()};
            Bridge::project(&mut model,&mut Default::default(),&slots,(0..kinds.len()).collect())?;
            let mut trial=Live::with_specs(self.live.specs.clone());
            trial.style_edits=std::mem::take(&mut self.live.style_edits);
            let checked=Self::validate_view(scene,&mut trial,&model);
            self.live.style_edits=trial.style_edits;
            checked?;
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
        let mut guard=lease.unwrap();
        Arc::get_mut(&mut guard).unwrap().plan=plan;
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
            eprintln!("watch bytes={} decode_us={} trial_us={} apply_us={} prior_refs=0 reused={} mounted={} clocks={} text_writes={}",
                body.len()+1,decoded.as_micros(),(validated-decoded).as_micros(),(start.elapsed()-validated).as_micros(),
                self.live.mounted.len(),self.live.mounted.len(),self.bridge.routes.deadlines.len(),writes);
        }
        if let Some(reason)=&self.failure{return Err(reason.clone());}
        Ok(true)
    }
    fn apply_tail(&mut self,scene:&mut Scene,body:&str)->Result<bool,String>{
        let start=std::time::Instant::now();
        if body.len()>64 || !self.live.style_edits.is_empty() || self.live.window_parent.is_some()
            || self.live.window_id.is_some(){return Ok(false);}
        let Ok((base,count))=serde_json::from_str::<(usize,usize)>(body) else{return Ok(false)};
        let old=document();
        let kept=base.min(count);
        if base!=old.nodes.len() || count==base || kept<2 || count>65536 || base.abs_diff(count)>256{return Ok(false);}
        let leaf=&old.nodes[kept-1];
        if leaf.tag!="div" || leaf.source_tag!="div" || leaf.parent!=Some(0) || leaf.literal.is_some()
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
        if old.nodes[kept..].iter().any(|n|signature(n).as_ref()!=Some(&key)){return Ok(false);}
        let mut next=(*old).clone();
        next.nodes.resize(count,leaf.clone());
        let mut tags=old.tags[..kept].to_vec();
        tags.resize(count,old.tags[kept-1]);
        next.tags=tags.into();
        drop(old);
        let doc=Arc::new(next);
        let live=candidate(doc.clone(),Live::new);
        self.commit_view(scene,doc,live,start,body.len()+1,true)?;
        Ok(true)
    }
    fn apply_update(&mut self, scene: &mut Scene, input: &str) -> Result<(), String> {
        if input.len() > 128 << 20 {
            return Err("View exceeds 128 MiB.".into());
        }

        let start = std::time::Instant::now();
        let wire = serde_json::from_str(input).map_err(|e| e.to_string())?;
        let (doc, next) = std::panic::catch_unwind(|| -> Result<_, String> {
            let doc = Arc::new(decode_document(wire)?);
            let live = candidate(doc.clone(), Live::new);
            Ok((doc, live))
        })
        .map_err(|_| "Invalid view data or binding symbol budget exceeded".to_string())??;
        self.commit_view(scene,doc,next,start,input.len(),false)
    }
    fn commit_view(&mut self,scene:&mut Scene,doc:Arc<Document>,next:Live,start:std::time::Instant,bytes:usize,tail:bool)->Result<(),String>{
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
                    Self::validate_view(scene,&mut Live::with_specs(next.specs.clone()),&model)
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
        let mapping = if tail {
            // The compiler proved that the common prefix is unchanged and
            // every unswitched root div has empty bindings. As in template_mapping,
            // a changed sibling count invalidates that whole group and its children.
            let mut retained=BTreeMap::new();
            for (i,n) in old.nodes.iter().take(doc.nodes.len()).enumerate(){
                if n.parent==Some(0) && n.tag=="div" && n.source_tag=="div" && n.switch.is_none(){continue;}
                if n.parent.is_none_or(|p|retained.contains_key(&p)){retained.insert(i,i);}
            }
            retained
        } else { template_mapping(&old, &doc) };
        *DOCUMENT.get().unwrap().write().unwrap() = doc;
        self.bridge.slots = RefCell::new(slots);
        // @surface_commit
        self.bridge.model = model;
        self.bridge.tasks.update_routes(&mut self.bridge.routes);
        self.bridge.mounted = true;
        if let Err(reason)=self.live.revise(scene, next, &mapping) {
            self.fail(&reason);
            return Err(reason);
        }
        self.sync(scene);
        let retained = self.live.prior.len();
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
                for k in ["byte", "text", "inline", "runs", "fragments", "language"] {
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
        map: &BTreeMap<usize, usize>,
    ) -> Result<(), String> {
        let translate = |key: &Key| -> Option<Key> {
            let mut k = key.clone();
            k.0 = *map.get(&k.0)?;
            Some(k)
        };
        self.remove_graphics(scene, |k| !map.contains_key(&k.0))?;
        self.graphics = std::mem::take(&mut self.graphics)
            .into_iter()
            .filter_map(|(k, g)| Some((translate(&k)?, g)))
            .collect();
        self.images.slots = std::mem::take(&mut self.images.slots)
            .into_iter()
            .filter_map(|(k, mut slot)| {
                let key = translate(&k)?;
                slot.spec = next.specs[key.0].image.clone()?;
                slot.variant = usize::MAX;
                Some((key, slot))
            })
            .collect();
        let mut retained = MountTable::default();
        for k in self.order.iter().rev() {
            let mut m = self.mounted.remove(k).unwrap();
            if let Some(key) = translate(k) {
                let spec = &self.specs[k.0];
                self.prior.insert(
                    m.handle,
                    (
                        (spec.effects)(m.variant),
                        !spec.inset_shadows[m.variant].is_empty(),
                    ),
                );
                m.parent = m.parent.as_ref().and_then(translate);
                // A projected/flattened node may have distinct logical and layout parents.
                if let Some(parent) = &mut m.projected_parent {
                    **parent = parent.as_ref().as_ref().and_then(translate);
                }
                retained.insert(key, m);
            } else if m.handle != scene.root() && scene.properties(m.handle).is_ok() {
                scene
                    .remove(m.handle)
                    .map_err(|e| format!("Retire view: {e:?}"))?;
            }
        }
        // Filtering translated keys can shift every retained instance's position.
        self.positions.take();
        self.order = self.order.iter().filter_map(translate).collect();
        self.popups = self.popups.iter().filter_map(translate).collect();
        self.mounted = retained;
        self.watched = self.order.clone();
        self.window_parent = next.specs.iter().position(|t|t.windowed);
        self.parked_focus = None;
        self.parked_selection = None;
        self.row_window = None;
        self.style_edits.clear();
        self.specs = next.specs;
        // @selection_config_changed
        self.reduce_motion = next.reduce_motion;
        self.flat = None;
        self.fixed = None;
        self.interaction = None;
        // Force a full rematch even when old and new variant indices agree.
        self.viewport = [0.; 2];
        Ok(())
    }
}
