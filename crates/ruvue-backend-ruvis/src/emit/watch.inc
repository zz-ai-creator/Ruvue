static INITIAL: OnceLock<Option<String>> = OnceLock::new();
static DOCUMENT: OnceLock<std::sync::RwLock<Arc<Document>>> = OnceLock::new();
fn initial_adapter() -> Option<&'static str> {
    INITIAL.get().unwrap().as_deref()
}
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
    INITIAL.set(doc.adapter.clone()).map_err(|_| ())?;
    DOCUMENT.set(std::sync::RwLock::new(doc)).map_err(|_| ())
}
// One newline-delimited document per save. Only the development CLI enables
// this stream. Coalesce obsolete work and never touch the window off-thread.
struct ViewUpdates {
    pending: Arc<std::sync::Mutex<Option<String>>>,
    revisions: u64,
    session: String,
    last: Option<String>,

    wake: Arc<OnceLock<desktop::Wake>>,
}
impl ViewUpdates {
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
            last: None,
            session: std::env::var("RUVUE_WATCH_SESSION").ok()?,
            wake,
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
            self.apply_update(scene, input)
        } else {
            Err("Stale or damaged view update".into())
        };
        let watch = self.watch.as_mut().unwrap();
        if result.is_ok() {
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

        let wire = serde_json::from_str(input).map_err(|e| e.to_string())?;
        let (doc, next) = std::panic::catch_unwind(|| -> Result<_, String> {
            let doc = Arc::new(decode_document(wire)?);
            let live = candidate(doc.clone(), Live::new);
            Ok((doc, live))
        })
        .map_err(|_| "Invalid view data or binding symbol budget exceeded".to_string())??;
        if doc.adapter != document().adapter {
            return Err("Component script changed. Restart the development host.".into());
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
        let mut timers = BTreeMap::new();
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
                        &mut timers,
                        &slots,
                        (0..doc.kinds.len()).collect(),
                    )?;
                    let [w, h] = scene.physical_size();
                    let scale = w as f32 / scene.logical_size()[0];
                    let mut probe = Scene::new(w, h, scale)
                        .map_err(|e| ScriptError::Script(format!("Candidate scene: {e:?}")))?;
                    probe.set_appearance(scene.appearance());
                    Live::with_specs(next.specs.clone())
                        .sync(&mut probe, &model)
                        .map_err(ScriptError::Script)?;
                    probe
                        .render()
                        .map_err(|e| ScriptError::Script(format!("Candidate render: {e:?}")))?;
                    Ok(())
                })
            })
            .map_err(|e| e.to_string())?;
        *DOCUMENT.get().unwrap().write().unwrap() = doc.clone();
        self.bridge.slots = RefCell::new(slots);
        self.bridge.model = model;
        // Native and mixed components use task clocks. Existing timers keep their
        // deadlines across view edits. Retired scopes remove their own clocks.
        self.bridge.tasks.update_clocks(&mut self.bridge.timers);
        self.bridge.observed_focus = None;
        self.bridge.observed_hover.clear();
        self.bridge.mounted = true;
        self.live.remove_graphics(scene, |_| true)?;
        for key in self.live.order.iter().rev() {
            let h = self.live.mounted[key].handle;
            if h != scene.root() && scene.properties(h).is_ok() {
                scene
                    .remove(h)
                    .map_err(|e| format!("Remove stale view: {e:?}"))?;
            }
        }
        self.live = next;
        let signal = self.watch.as_ref().unwrap().wake.clone();
        self.live.images.wake(move || {
            if let Some(w) = signal.get() {
                w.update(Vec::new);
            }
        });
        self.sync(scene);
        if let Some(reason) = &self.failure {
            return Err(reason.clone());
        }
        Ok(())
    }
}
