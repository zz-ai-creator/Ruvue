use super::*;

pub(super) fn read(path: &Path, defaults: &Value) -> Result<Vec<(String, Value)>> {
    let items: Vec<Value> = serde_json::from_slice(&fs::read(path)?)?;
    if items.is_empty() {
        return Err("Empty test matrix".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut cases = Vec::with_capacity(items.len());
    for item in &items {
        let id = item["id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("Each case needs an id")?;
        if !ids.insert(id) {
            return Err(format!("Duplicate test id {id}").into());
        }
        let mut preview = defaults.clone();
        for (key, v) in item.as_object().ok_or("Expected a test case object")? {
            match key.as_str() {
                "id" => continue,
                "theme" if matches!(v.as_str(), Some("light" | "dark" | "system")) => {}
                "motion" if matches!(v.as_str(), Some("reduce" | "no-preference" | "system")) => {}
                "pixelGrid" if matches!(v.as_str(), Some("logical" | "device")) => {}
                "width" | "height" | "scale"
                    if v.as_f64().is_some_and(|n| {
                        n > 0. && n <= if key == "scale" { 8. } else { 16384. }
                    }) => {}
                "scenario" if v.as_str().is_some_and(|s| !s.is_empty()) => {}
                _ => return Err(format!("Invalid test option {key} in {id}").into()),
            }
            preview[key] = v.clone();
        }
        if !preview["scenario"].is_string() {
            return Err(format!("Missing scenario in {id}").into());
        }
        cases.push((id.to_owned(), preview));
    }
    Ok(cases)
}
