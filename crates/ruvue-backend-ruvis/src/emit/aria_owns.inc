// Resolve references only after every target has a mounted handle. A target
// moving between owners must be released before any new edge is installed.
let mut ownership = Vec::new();
for key in &self.order {
    if self.specs[key.0].owns_binding().is_none() { continue; }
    let owner=&self.mounted[key];
    let mut targets=Vec::new();
    for id in owner.semantics.owns.as_deref().unwrap_or_default().split_ascii_whitespace() {
        if let Some(key)=ids.get(id) {
            let h=self.mounted[key].handle;
            if !targets.contains(&h) { targets.push(h); }
        }
    }
    if scene.aria_owns(owner.handle)!=targets.as_slice() {
        ownership.push((owner.handle,targets));
    }
}
for (owner,_) in &ownership {
    scene.set_aria_owns(*owner,&[]).map_err(|e|format!("Clear aria-owns: {e:?}"))?;
}
for (owner,targets) in ownership {
    scene.set_aria_owns(owner,&targets).map_err(|e|format!("Set aria-owns: {e:?}"))?;
}
