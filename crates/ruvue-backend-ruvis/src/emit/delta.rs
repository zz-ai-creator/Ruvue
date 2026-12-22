//! Watch retains the compiler's own binding table and compact equivalence data.
//! A style-only revision never builds binding JSON or an RVUI node array.
use super::{Link, Program, WatchRevision};
use crate::watch_wire::StyleEdit;
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct WatchState {
    structure: Vec<u8>,
    links: Vec<Link>,
    paints: Vec<Arc<str>>,
    size: usize,
}

pub struct WatchFrame {
    program: Program,
    structure: Vec<u8>,
    paints: Vec<Arc<str>>,
}
impl Program {
    pub fn watch_frame(
        self,
        engine: &str,
        renderer: &str,
        revision: &mut WatchRevision,
    ) -> Result<WatchFrame, String> {
        let mut structure = serde_json::to_vec(&self.document_header(engine, renderer, "desktop"))
            .map_err(|e| e.to_string())?;
        let mut paints = Vec::new();
        self.walk_paints(8 * 1024 * 1024, Some((revision, &mut paints)), |row, _| {
            serde_json::to_writer(&mut structure, &row).map_err(|e| e.to_string())
        })?;
        Ok(WatchFrame {
            program: self,
            structure,
            paints,
        })
    }
}

impl WatchFrame {
    pub fn program(&self) -> &Program {
        &self.program
    }
    pub fn accept(self, size: usize) -> WatchState {
        WatchState {
            structure: self.structure,
            links: self.program.links,
            paints: self.paints,
            size,
        }
    }
    /// None requires the original snapshot transaction. Empty means no wire change.
    pub fn changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        if old.structure != self.structure
            || old.links != self.program.links
            || old.paints.len() != self.paints.len()
        {
            return None;
        }
        let mut size = old.size;
        let mut edits = Vec::new();
        for (slot, (a, b)) in old.paints.iter().zip(&self.paints).enumerate() {
            if a != b {
                size = size.checked_sub(a.len())?.checked_add(b.len())?;
                edits.push(edit(slot, a, b)?);
            }
        }
        if edits.is_empty() {
            return Some((Vec::new(), size));
        }
        let mut bytes = vec![b'!'];
        serde_json::to_writer(&mut bytes, &edits).ok()?;
        (bytes.len() < size && bytes.len() - 1 <= 1 << 20).then_some((bytes, size))
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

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
    #[test]
    fn compiler_changes_agree_with_full_wire_across_accept_and_reject() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("watch-direct-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("App.rv");
        let css = root.join("style.css");
        let source = r#"<template><window width="300px" height="260px"><div class="row"><button class="a" @click="step">A {{ n }}</button><button class="b">B</button><span>Other</span></div></window></template>
<script setup lang="ts">const n=ref(0)
function step(){n.value+=1}</script>
<style src="./style.css"></style>"#;
        for engine in ["quickjs", "v8"] {
            let mut prior = WatchRevision::default();
            let mut state = None;
            let mut old = Vec::new();
            let mut host = None;
            let mut reused = 0;
            let mut patches = 0;
            for (i, style) in [
                ".a{margin-left:1px}",
                ".a{margin-left:200px}",
                ".a{margin-left:9px}",
                ".a{margin-left:200px}",
                ".a:hover{padding:2px}",
                ".a:hover{padding:3px}",
                ".a,.b{padding:3px}",
                ".a{padding:3px}.b{padding:10px}",
                ".row{color:red}",
                ".row{color:blue}",
                "@media (min-width:200px){.b{padding:3px}}",
                ".a{margin-left:1px}",
                ".a{margin-left:2px}",
                ".a{margin-left:3px}",
                ".a{margin-left:4px}",
                ".a{padding:1px}.b{padding:2px}",
                ".a{padding:2px}.b{padding:2px}",
                ".a{padding:3px}.b{padding:2px}",
                ".a{padding:3px}.b{padding:3px}",
            ]
            .iter()
            .enumerate()
            {
                let app = match i {
                    12 => source.replace("Other", "Changed"),
                    13 => source.replace("n.value+=1", "n.value+=2"),
                    14 => source.replace("class=\"a\"", "class=\"b\""),
                    _ => source.to_owned(),
                };
                fs::write(&path, app).unwrap();
                fs::write(&css, style).unwrap();
                let (program, mut next) = prior.compile(&path, None, Default::default()).unwrap();
                let full = crate::compile_watch(&path, None).unwrap();
                let bytes = serde_json::to_vec(
                    &full.development_ir(engine, "software", "desktop").unwrap(),
                )
                .unwrap();
                let behavior = program.watch_behavior(engine).unwrap();
                let generated = program.development_host(engine, "software", "desktop", "");
                if let Some((key, body)) = &host
                    && key == &behavior
                {
                    assert!(&generated == body);
                }
                host = Some((behavior, generated));
                let frame = program.watch_frame(engine, "software", &mut next).unwrap();
                next.assert_canonical_paints(&frame.paints);
                reused += next.timings.reused_paints;
                if let Some(base) = &state {
                    let diff = frame.changes(base);
                    let expected = if bytes == old {
                        Some(vec![])
                    } else {
                        patch(&old, &bytes)
                    };
                    assert_eq!(
                        diff.as_ref().map(|d| &d.0),
                        expected.as_ref(),
                        "revision {i}"
                    );
                    if let Some((data, size)) = diff {
                        assert_eq!(size, bytes.len());
                        patches += usize::from(!data.is_empty());
                    }
                }
                if i != 2 {
                    old = bytes;
                    state = Some(frame.accept(old.len()));
                    prior = next;
                }
            }
            assert!(patches >= 3 && reused > 0);
        }
        fs::remove_dir_all(root).unwrap();
    }
}
