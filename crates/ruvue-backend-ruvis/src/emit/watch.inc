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
        let patch=self.bridge.session.worker.reproject(&doc.plan,doc.kinds).map_err(|e|e.to_string())?;
        *DOCUMENT.get().unwrap().write().unwrap()=doc;
        self.bridge.slots=RefCell::new(Slots{values:vec![Value::Undefined;doc.kinds.len()],dirty:BTreeSet::new()});
        self.bridge.model=Model::default();
        self.bridge.observed_focus=None;
        self.bridge.observed_hover.clear();
        self.bridge.mounted=false;
        self.bridge.publish(patch).map_err(|e|e.to_string())?;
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
