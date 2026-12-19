static DOCUMENT: std::sync::OnceLock<std::sync::RwLock<&'static Document>> = std::sync::OnceLock::new();
fn document() -> &'static Document {
    DOCUMENT.get().unwrap().read().unwrap().to_owned()
}
fn store_document(doc: Document) -> Result<(), std::sync::RwLock<&'static Document>> {
    DOCUMENT.set(std::sync::RwLock::new(Box::leak(Box::new(doc))))
}
// One newline-delimited document per save. Only the development CLI enables
// this stream. Coalesce obsolete work and never touch the window off-thread.
struct ViewUpdates {
    pending: Arc<std::sync::Mutex<Option<String>>>,
    revisions: usize,
    bytes: usize,
    wake: Arc<OnceLock<desktop::Wake>>,
}
impl ViewUpdates {
    fn new(wake: Arc<OnceLock<desktop::Wake>>)->Option<Self>{
        if std::env::var_os("RUVUE_VIEW_WATCH").is_none(){return None}
        let pending=Arc::new(std::sync::Mutex::new(None));
        let next=pending.clone();
        let signal=wake.clone();
        std::thread::spawn(move||{
            use std::io::BufRead;
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                *next.lock().unwrap()=Some(line);
                if let Some(w)=signal.get(){w.update(Vec::new);}
            }
        });
        Some(Self{pending,revisions:0,bytes:0,wake})
    }
}
impl WindowState{
    fn reload(&mut self,scene:&mut Scene)->Result<(),String>{
        if self.bridge.session.worker.busy() || self.bridge.session.worker.queued()!=0{return Ok(())}
        let Some(watch)=&mut self.watch else{return Ok(())};
        let Some(input)=watch.pending.lock().unwrap().take() else{return Ok(())};
        if watch.revisions>=256 || watch.bytes+input.len()>128<<20{
            return Err("View reload budget reached. Restart the development host.".into())
        }
        watch.bytes+=input.len();
        watch.revisions+=1;
        let doc=Box::leak(Box::new(decode_document(serde_json::from_str(&input).map_err(|e|e.to_string())?)?));
        if doc.adapter!=document().adapter{return Err("Component script changed. Restart the development host.".into())}
        // Check the same slots, native bindings and layout in an isolated scene.
        // Keep both the old handles and the worker's old instances until it succeeds.
        let mut slots=Slots{values:vec![Value::Undefined;doc.kinds.len()],dirty:BTreeSet::new()};
        let mut model=Model{graphics:self.bridge.tasks.graphics().clone(),..Default::default()};
        let mut timers=BTreeMap::new();
        self.bridge.session.worker.try_reproject(&doc.plan,doc.kinds,|patch|{
            for (i,_,v) in patch {slots.values[*i]=v.clone();}
            let old=document();
            *DOCUMENT.get().unwrap().write().unwrap()=doc;
            let result=(||{
                Bridge::project(&mut model,&mut timers,&slots,(0..doc.kinds.len()).collect())?;
                let [w,h]=scene.physical_size();
                let scale=w as f32/scene.logical_size()[0];
                let mut probe=Scene::new(w,h,scale).map_err(|e|ScriptError::Script(format!("Candidate scene: {e:?}")))?;
                probe.set_appearance(scene.appearance());
                Live::new().sync(&mut probe,&model).map_err(ScriptError::Script)?;
                probe.render().map_err(|e|ScriptError::Script(format!("Candidate render: {e:?}")))?;
                Ok(())
            })();
            *DOCUMENT.get().unwrap().write().unwrap()=old;
            result
        }).map_err(|e|e.to_string())?;
        *DOCUMENT.get().unwrap().write().unwrap()=doc;
        self.bridge.slots=RefCell::new(slots);
        self.bridge.model=model;
        // Native and mixed components use task clocks. Existing timers keep their
        // deadlines across view edits. Retired scopes remove their own clocks.
        self.bridge.tasks.update_clocks(&mut self.bridge.timers);
        self.bridge.observed_focus=None;
        self.bridge.observed_hover.clear();
        self.bridge.mounted=true;
        self.live.remove_graphics(scene, |_|true)?;
        for key in self.live.order.iter().rev(){
            let h=self.live.mounted[key].handle;
            if h!=scene.root() && scene.properties(h).is_ok(){
                scene.remove(h).map_err(|e|format!("Remove stale view: {e:?}"))?;
            }
        }
        self.live=Live::new();
        let signal=watch.wake.clone();
        self.live.images.wake(move ||{if let Some(w)=signal.get(){w.update(Vec::new);}});
        let revision=watch.revisions;
        self.sync(scene);
        eprintln!("Ruvue applied view revision {revision}");
        Ok(())
    }
}
