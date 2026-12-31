// A local launcher supplies a one-use, random pipe name. Never print the endpoint.
fn start_provider(scene:&mut Scene)->bool {
    #[cfg(windows)] {
        use std::{io::Write, os::windows::fs::OpenOptionsExt};
        let Ok(nonce)=std::env::var("RUVUE_INSPECTOR_PIPE") else{return false};
        if nonce.len()!=32 || !nonce.bytes().all(|b|b.is_ascii_hexdigit()){return false}
        let Ok(mut pipe)=std::fs::OpenOptions::new().write(true).security_qos_flags(0)
            .open(format!(r"\\.\pipe\ruvue-inspector-{nonce}")) else{return false};
        let Ok(key)=scene.start_inspector() else{return false};
        if writeln!(pipe,"{key}").is_ok(){return true}
        scene.stop_inspector();
    }
    false
}

#[derive(Default)]
struct ProviderHistory {
    sequence:u64,
    latest:std::collections::BTreeMap<String,serde_json::Value>,
}
fn publish_provider(scene:&mut Scene,live:&mut Live,history:&mut ProviderHistory) {
    use serde_json::{Value as Json,json as report};
    static SCHEMA:std::sync::OnceLock<Json>=std::sync::OnceLock::new();
    let schema=SCHEMA.get_or_init(||serde_json::from_str(/* @schema */).unwrap());
    let nodes=schema["nodes"].as_array().filter(|v|v.len()==live.specs.len()
        && v.iter().zip(live.specs.iter()).all(|(n,t)|n["tag"]==t.source_tag));
    let sites=schema["sites"].as_array().filter(|_|nodes.is_some());
    let changes=live.provider_changes.replace(Default::default()).unwrap_or_default();
    let mut updates=std::collections::BTreeMap::<usize,std::collections::BTreeSet<&str>>::new();
    let mut components=Vec::new();
    if let Some(root)=sites.and_then(|v|v.first()){
        let mut c=root.clone();
        c["id"]=report!("c0");
        c["parent"]=Json::Null;
        c["nativeNodes"]=report!([]);
        components.push(c);
    }
    let mut rows:Vec<Json>=Vec::new();
    let mut owners:Vec<Option<usize>>=Vec::new();
    let mut index=std::collections::BTreeMap::new();
    for key in &live.order {
        let Some(m)=live.mounted.get(key) else{continue};
        let spec=&live.specs[key.0];
        let mut parent=m.parent.as_ref();
        let mut owner=None;
        while let Some(p)=parent {
            if let Some(&i)=index.get(p){owner=Some(i);break}
            parent=live.mounted.get(p).and_then(|a|a.parent.as_ref());
        }
        let native=scene.inspect_id(m.handle).ok();
        if spec.source_element(){
            let id=format!("e{}",m.instance);
            let parent_id=owner.map(|i:usize|rows[i]["id"].clone());
            let mut component=owner.and_then(|i|owners[i]).or_else(||(!components.is_empty()).then_some(0));
            let mut styles=Vec::new();
            if let Some(meta)=nodes.and_then(|ns|ns.get(key.0)){
                if let Some(rules)=meta["rules"].get(m.variant).and_then(Json::as_array){styles.extend(rules.iter().cloned());}
                for root in meta["roots"].as_array().into_iter().flatten(){
                    let Some(mut c)=sites.and_then(|a|a.get(root.as_u64()? as usize)).cloned() else{continue};
                    let Some(parent)=component.filter(|&i|components[i]["site"]==c["parentSite"]) else{component=None;break};
                    c["id"]=report!(format!("c{}-{}",m.instance,root));
                    c["parent"]=components[parent]["id"].clone();
                    c["nativeNodes"]=report!([]);
                    component=Some(components.len());
                    components.push(c);
                }
                if let Some(fields)=meta["styles"].get(m.variant).filter(|v|v.as_array().is_some_and(|a|!a.is_empty())){
                    styles.push(report!({"origin":"lowered-layout","properties":fields}));
                }
            }
            if let Some(i)=component {
                if let Some(n)=&native {components[i]["nativeNodes"].as_array_mut().unwrap().push(report!(n));}
            }
            let effects=(spec.effects)(m.variant);
            let mut computed=report!({"opacity":effects.opacity,"z-index":effects.z.unwrap_or_default()});
            for inline in &m.inline {
                let name=match inline {
                    Inline::Measure(key,..)|Inline::Paint(key,..)=>*key,
                    Inline::Variable(i,_)=>spec.inline[*i].0,
                    Inline::AutoSize(k)=>*k,
                    Inline::Hidden=>"display",
                    Inline::Transform(_)=>"transform",
                    Inline::Durations(_)=>"animation-duration",
                    Inline::BackgroundImage(_)=>"background-image",
                };
                styles.push(report!({"origin":"inline","property":name}));
                computed.as_object_mut().unwrap().remove(name);
            }
            // Report the inherited edge only when no anonymous intermediary or
            // inline paint obscures the declaring element.
            let mut inherited=report!({});
            if !spec.local_colors[m.variant] && !m.inline.iter().any(|v|matches!(v,Inline::Paint("color",..)))
                && let Some(i)=m.parent.as_ref().and_then(|p|index.get(p)){
                inherited["color"]=report!({"from":rows[*i]["id"]});
            }
            index.insert(key,rows.len());
            owners.push(component);
            rows.push(report!({"id":id,"parent":parent_id,"name":spec.source_tag,
                "nativeNodes":native.into_iter().collect::<Vec<_>>(),
                "component":component.map(|i|&components[i]["id"]),
                "attributes":{"disabled":m.disabled,"readonly":m.readonly},
                "styles":styles,"computed":computed,"inherited":inherited}));
            if let Some(src)=nodes.and_then(|ns|ns.get(key.0)).and_then(|n|n.get("source")){
                rows.last_mut().unwrap()["source"]=src.clone();
            }
        }else if let (Some(i),Some(n))=(owner,native){
            rows[i]["nativeNodes"].as_array_mut().unwrap().push(n.into());
        }
        if let Some(fields)=changes.get(key)
            && let Some(i)=index.get(key).copied().or(owner).and_then(|o|owners[o]){
            updates.entry(i).or_default().extend(fields.iter().copied());
        }
    }
    let mut latest=std::collections::BTreeMap::new();
    if !updates.is_empty(){history.sequence+=1;}
    for (i,c) in components.iter_mut().enumerate(){
        let id=c["id"].as_str().unwrap().to_owned();
        let change=if let Some(fields)=updates.remove(&i){
            Some(report!([{"reason":"projection","fields":fields,"sequence":history.sequence}]))
        }else{history.latest.remove(&id)};
        if let Some(change)=change{
            c["updates"]=change.clone();
            latest.insert(id,change);
        }
    }
    history.latest=latest;
    let mut caps=vec!["elements","computed"];
    if rows.iter().any(|e|e["styles"].as_array().is_some_and(|a|!a.is_empty())){caps.push("styles")}
    if !components.is_empty(){caps.push("components")}
    for key in ["props","state","dependencies"]{
        if components.iter().any(|c|c[key].as_object().is_some_and(|o|!o.is_empty())||c[key].as_array().is_some_and(|a|!a.is_empty())){caps.push(key)}
    }
    let data=report!({"version":1,"capabilities":caps,"components":components,"elements":rows});
    if scene.set_inspector_provider("ruvue",Some(data)).is_err(){
        let _=scene.set_inspector_provider("ruvue",None);
        eprintln!("Ruvue inspector report rejected");
    }
}
