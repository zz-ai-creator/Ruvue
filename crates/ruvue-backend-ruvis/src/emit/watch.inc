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
            if let Some(delta) = input.strip_prefix('!') {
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
                    let [w, h] = scene.physical_size();
                    let scale = scene.scale_factor();
                    let mut probe = Scene::new(w, h, scale)
                        .map_err(|e| WorkerError::Script(format!("Candidate scene: {e:?}")))?;
                    probe.set_appearance(scene.appearance());
                    Live::with_specs(next.specs.clone())
                        .sync(&mut probe, &model)
                        .map_err(WorkerError::Script)?;
                    probe
                        .render()
                        .map_err(|e| WorkerError::Script(format!("Candidate render: {e:?}")))?;
                    Ok(())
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
        let mapping = template_mapping(&old, &doc);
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
                input.len(),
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
