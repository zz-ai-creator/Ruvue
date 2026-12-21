// The serial shell holds the only strong document reference between calls.
// A leaked reader or failed close poisons the process, never the next case.
type Owner = std::sync::Arc<Document>;
static DOCUMENT: std::sync::Mutex<Option<Owner>> = std::sync::Mutex::new(None);
fn document() -> Owner {
    DOCUMENT.lock().unwrap().as_ref().expect("no mounted document").clone()
}
fn store_document(doc: Document) -> Result<(), ()> {
    let mut slot=DOCUMENT.lock().unwrap();
    if slot.is_some(){return Err(())}
    *slot=Some(Owner::new(doc));
    Ok(())
}
fn offline_batch() -> Check<()> {
    const OFFLINE_HOST:&str=/* @offline_host */"";
    if OFFLINE_HOST.is_empty(){return Err("Offline host is not sealed".into())}
    use std::io::{BufRead,Read,Write};
    let stdin=std::io::stdin();
    for generation in 1u64.. {
        let mut line=Vec::new();
        if stdin.lock().by_ref().take((rvui::LIMIT+2) as u64).read_until(b'\n',&mut line).map_err(|e|e.to_string())?==0{return Ok(())}
        if line.pop()!=Some(b'\n') || line.len()>rvui::LIMIT{return Err("Missing delimiter or frame exceeds 128 MiB".into())}
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Frame{generation:u64,host:String,options:Json,view:Wire}
        let Frame{generation:id,host,options,view}=serde_json::from_slice(&line).map_err(|e|format!("frame {generation}: {e}"))?;
        drop(line);
        if host!=OFFLINE_HOST{return Err(format!("Incompatible offline host at {generation}"))}
        if generation!=id || !matches!(options["command"].as_str(),Some("test"|"tree"|"render")) {
            return Err(format!("Invalid generation or operation at {generation}"))
        }
        let start=std::time::Instant::now();
        store_document(decode_document(view)?).map_err(|_|"Already mounted")?;
        let loaded=start.elapsed();
        let mut closing=None;
        let result=ruvue_runtime::teardown::scoped(std::time::Duration::from_secs(2),||{
            let result=execute_options(options,&mut closing);
            if let Ok(v)=&result && v["ok"]==false{return Err(v.to_string())}
            result
        });
        let doc=DOCUMENT.lock().unwrap().take().ok_or("Document lost")?;
        let (value,metrics)=result.map_err(|e|format!("generation {generation}: {e}"))?;
        drop(Owner::try_unwrap(doc).map_err(|_|"Outstanding document reader")?);
        let ended=closing.ok_or("Missing close receipt")?;
        let record=json!({"generation":generation,"pid":std::process::id(),"engine":HOST.1,"result":value,
            "decodeUs":loaded.as_micros(),"closeUs":ended.elapsed().as_micros(),"closed":true,"resources":metrics});
        let mut output=std::io::stdout().lock();
        writeln!(output,"{record}").and_then(|_|output.flush()).map_err(|e|e.to_string())?;
    }
    Ok(())
}
