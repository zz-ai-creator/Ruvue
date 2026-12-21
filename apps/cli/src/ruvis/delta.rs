//! Compare the actual canonical wire bytes, including every future top-level
//! field. Only parse changed paint rows. Keep no second tree or hash identity.
use ruvue_backend_ruvis::watch_wire::StyleEdit;
use serde_json::value::RawValue;
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
struct Pool<'a> {
    #[serde(borrow)]
    styles: &'a RawValue,
}

fn split(bytes: &[u8]) -> Option<(&[u8], &[u8], &str)> {
    let pool = serde_json::from_slice::<Pool>(bytes).ok()?.styles.get();
    let offset = pool.as_ptr() as usize - bytes.as_ptr() as usize;
    Some((&bytes[..offset], &bytes[offset + pool.len()..], pool))
}

type Fields<'a> = BTreeMap<String, &'a RawValue>;

fn edit(slot: usize, old: &str, new: &str) -> Option<StyleEdit> {
    let a: Fields = serde_json::from_str(old).ok()?;
    let b: Fields = serde_json::from_str(new).ok()?;
    let mut change = StyleEdit {
        slot,
        edges: BTreeMap::new(),
        background: None,
    };
    if !a.keys().eq(b.keys()) {
        return None;
    }
    for (k, v) in a {
        let next = b[&k].get();
        if v.get() == next {
            continue;
        }
        match k.as_str() {
            "background" => {
                serde_json::from_str::<u32>(v.get()).ok()?;
                change.background = Some(serde_json::from_str(next).ok()?);
            }
            "layout" => {
                let x: Fields = serde_json::from_str(v.get()).ok()?;
                let y: Fields = serde_json::from_str(next).ok()?;
                for name in x.keys().chain(y.keys()) {
                    let left = x.get(name).map(|v| v.get());
                    let right = y.get(name).map(|v| v.get());
                    if left != right {
                        change.edges.insert(
                            name.clone(),
                            right.map(serde_json::from_str).transpose().ok()?,
                        );
                    }
                }
            }
            _ => return None,
        }
    }
    change.valid().then_some(change)
}

pub(super) fn patch(old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let (prefix, suffix, from) = split(old)?;
    let (before, after, to) = split(new)?;
    if prefix != before || suffix != after {
        return None;
    }
    let a: Vec<&RawValue> = serde_json::from_str(from).ok()?;
    let b: Vec<&RawValue> = serde_json::from_str(to).ok()?;
    if a.len() != b.len() {
        return None;
    }
    let edits = a
        .iter()
        .zip(b)
        .enumerate()
        .filter(|(_, (l, r))| l.get() != r.get())
        .map(|(slot, (l, r))| edit(slot, l.get(), r.get()))
        .collect::<Option<Vec<_>>>()?;
    if edits.is_empty() {
        return None;
    }
    let mut bytes = vec![b'!'];
    serde_json::to_writer(&mut bytes, &edits).ok()?;
    (bytes.len() < new.len() && bytes.len() - 1 <= 1 << 20).then_some(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn view() -> Value {
        json!({"nodes":[{"styleOwner":0,"styles":[0],"bindings":{"click":"run"}}],
        "bridge":{"plan":[1,2]},"strings":["a"],"styles":[{"layout":{"margin.left":"length(1.0)"},"background":42,"opacity":1.0}],
        "switches":0, "unknown":{"extra":0}})
    }
    fn diff(v: &Value) -> Option<Vec<u8>> {
        patch(
            &serde_json::to_vec(&view()).unwrap(),
            &serde_json::to_vec(v).unwrap(),
        )
    }
    #[test]
    fn watch_style_scalar_and_removal() {
        let mut v = view();
        v["styles"][0]["layout"] = json!({"gap.width":"length(3.0)","padding.top":"length(1)"});
        v["styles"][0]["background"] = json!(123);
        let bytes = diff(&v).unwrap();
        assert_eq!(bytes[0], b'!');
        let edits: Vec<StyleEdit> = serde_json::from_slice(&bytes[1..]).unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].edges["margin.left"], None);
        assert_eq!(edits[0].edges["gap.width"].as_deref(), Some("length(3.0)"));
        assert_eq!(edits[0].background, Some(123));
    }

    #[test]
    fn watch_style_requires_identical_structure_and_resources() {
        assert!(diff(&view()).is_none());
        let mut v = view();
        v["styles"][0]["background"] = json!(1);
        for pointer in [
            "/nodes/0/styles/0",
            "/nodes/0/styleOwner",
            "/nodes/0/bindings/click",
            "/bridge/plan/1",
            "/strings/0",
            "/switches",
            "/unknown/extra",
            "/styles/0/opacity",
        ] {
            let mut w = v.clone();
            *w.pointer_mut(pointer).unwrap() = json!(7);
            assert!(diff(&w).is_none(), "{pointer}");
        }
        let mut w = v.clone();
        w["styles"].as_array_mut().unwrap().push(json!({}));
        assert!(diff(&w).is_none());
        for bad in [
            "length(500000)",
            "length(-2)",
            "length(NaN)",
            "percent(0.9)",
            "auto()",
        ] {
            v["styles"][0]["layout"]["margin.left"] = json!(bad);
            assert!(diff(&v).is_none());
        }
    }
}
