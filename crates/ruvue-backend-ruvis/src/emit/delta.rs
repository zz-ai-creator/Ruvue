//! Watch retains the compiler's own binding table and compact equivalence data.
//! A style-only revision never builds binding JSON or an RVUI node array.
use super::{Link, Program, WatchRevision, development::NodeFields};
use crate::watch_wire::StyleEdit;
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::sync::Arc;

// Exact, ordered runs of the same fields used to write RVUI. No hash equality,
// no second DOM. Links and resource strings move from Program on acceptance.
#[derive(Default)]
pub(in crate::emit) struct Structure {
    header: serde_json::Value,
    runs: Vec<(usize, Arc<NodeFields<'static>>)>,
}

// Keep wire-size accounting exact even for signed zero and ordered maps.
fn same_header(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value::*;
    match (a, b) {
        (Object(x), Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((k, v), (l, w))| k == l && same_header(v, w))
        }
        (Array(x), Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_header(v, w))
        }
        (Number(x), Number(y)) => {
            x == y && x.as_f64().map(f64::to_bits) == y.as_f64().map(f64::to_bits)
        }
        _ => a == b,
    }
}

impl PartialEq for Structure {
    fn eq(&self, other: &Self) -> bool {
        self.runs == other.runs && same_header(&self.header, &other.header)
    }
}

impl Structure {
    fn push(&mut self, row: NodeFields<'_>, prior: &Self) {
        if let Some((count, last)) = self.runs.last_mut()
            && **last == row
        {
            *count += 1;
            return;
        }
        let shared = prior
            .runs
            .get(self.runs.len())
            .filter(|(_, old)| **old == row)
            // Repeated components often interleave several different rows.
            // Bound the search on a cold revision or a structural miss.
            .or_else(|| {
                self.runs
                    .iter()
                    .rev()
                    .skip(1)
                    .take(8)
                    .find(|(_, old)| **old == row)
            });
        let fields = match shared {
            Some((_, old)) => old.clone(),
            None => Arc::new(row.retain()),
        };
        self.runs.push((1, fields));
    }
}

pub struct WatchState {
    resources: Vec<String>,
    structure: Arc<Structure>,
    links: Vec<Link>,
    paints: Vec<Arc<str>>,
    size: usize,
}

pub struct WatchFrame {
    program: Program,
    structure: Arc<Structure>,
    paints: Vec<Arc<str>>,
}
impl Program {
    pub fn watch_frame(
        self,
        renderer: &str,
        revision: &mut WatchRevision,
    ) -> Result<WatchFrame, String> {
        let prior = revision.structure.clone();
        let mut candidate = Structure {
            header: self.document_header(renderer, "desktop", &[]),
            runs: Vec::with_capacity(prior.runs.len()),
        };
        let mut paints = Vec::new();
        self.walk_paints(8 * 1024 * 1024, Some((revision, &mut paints)), |row, _| {
            candidate.push(row, &prior);
            Ok(())
        })?;
        let structure = if candidate == *prior {
            prior
        } else {
            Arc::new(candidate)
        };
        revision.structure = structure.clone();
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
            resources: self.program.ui.resources,
            links: self.program.links,
            paints: self.paints,
            size,
        }
    }
    // Only replace string leaves of existing interpolation expressions.
    // Reconstruct the candidate header from the accepted header and prove
    // every field (including event routes and binding order) still matches.
    fn text_changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        if self.structure.runs != old.structure.runs || self.paints != old.paints {
            return None;
        }
        old.structure
            .header
            .get("bridge")?
            .get("plan")?
            .get("slots")?;
        let mut header = old.structure.header.clone();
        let plan = &mut header["bridge"]["plan"];
        if plan["sites"].as_array()?.len() != 1 {
            return None;
        }
        let mut edits = Vec::new();
        let next = &self.structure.header["bridge"]["plan"]["slots"];
        for (i, slot) in plan["slots"].as_array_mut()?.iter_mut().enumerate() {
            if slot["ty"] != "String"
                || ["write", "each", "guard", "mount"]
                    .iter()
                    .any(|k| !slot[*k].is_null())
            {
                return None;
            }
            let Some(parts) = slot["expr"].get_mut("Text").and_then(|v| v.as_array_mut()) else {
                continue;
            };
            for (j, part) in parts.iter_mut().enumerate() {
                if part["Const"]["String"].is_string() {
                    let text = next[i]["expr"]["Text"][j]["Const"]["String"].as_str()?;
                    if part["Const"]["String"] != text {
                        edits.push((i, j, text));
                        part["Const"]["String"] = text.into();
                    }
                }
            }
        }
        if edits.is_empty() || !same_header(&header, &self.structure.header) {
            return None;
        }
        let mut size = old
            .size
            .checked_sub(serde_json::to_vec(&old.structure.header).ok()?.len())?
            .checked_add(serde_json::to_vec(&header).ok()?.len())?;
        // Byte positions are source diagnostics. Account for their exact
        // encoded length without invalidating unchanged sibling bindings.
        for (a, b) in old.links.iter().zip(&self.program.links) {
            if a == b {
                continue;
            }
            if a.byte == b.byte || a.image != b.image || a.background_image != b.background_image {
                return None;
            }
            if *a
                != (Link {
                    byte: a.byte,
                    ..Default::default()
                })
                || *b
                    != (Link {
                        byte: b.byte,
                        ..Default::default()
                    })
            {
                let mut before = serde_json::to_value(a).ok()?;
                before["byte"] = b.byte.into();
                if !same_header(&before, &serde_json::to_value(b).ok()?) {
                    return None;
                }
            }
            size = size
                .checked_sub(a.byte.to_string().len())?
                .checked_add(b.byte.to_string().len())?;
        }
        let mut bytes = vec![b'~'];
        serde_json::to_writer(&mut bytes, &edits).ok()?;
        (bytes.len() < size && bytes.len() - 1 <= 1 << 20).then_some((bytes, size))
    }
    // Grow/shrink the final run by reference. Require one retained source
    // occurrence, identical parent and style owner, and no per-node behavior.
    fn tail_changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        let a = &old.links;
        let b = &self.program.links;
        let kept = a.len().min(b.len());
        let (old_run, old_prefix) = old.structure.runs.split_last()?;
        let (new_run, new_prefix) = self.structure.runs.split_last()?;
        if kept < 2
            || a.len().abs_diff(b.len()) > 256
            || b.len() > 65536
            || a[..kept] != b[..kept]
            || old_prefix != new_prefix
            || old_run.1 != new_run.1
            || self.paints != old.paints
            || !same_header(&old.structure.header, &self.structure.header)
        {
            return None;
        }
        // In this protocol every root-level div without a switch belongs
        // to the same identity group. The host retires that entire group.
        for (node, link) in self.program.ui.nodes.iter().zip(b) {
            if node.parent == Some(0)
                && node.source_tag == "div"
                && node.primitive == "div"
                && *link
                    != (Link {
                        byte: link.byte,
                        ..Default::default()
                    })
            {
                return None;
            }
        }
        let mut row = serde_json::to_value(new_run.1.as_ref()).ok()?;
        if row["parent"] != 0
            || row["tag"] != "div"
            || row["source_tag"] != "div"
            || !row["literal"].is_null()
            || !row["switch"].is_null()
            || row["styleOwner"].as_u64()? >= (kept - 1) as u64
            || !row["relations"].as_array()?.is_empty()
        {
            return None;
        }
        let longer = if a.len() > b.len() { a } else { b };
        let mut size = old.size;
        for (i, link) in longer.iter().enumerate().skip(kept - 1) {
            if *link
                != (Link {
                    byte: link.byte,
                    ..Default::default()
                })
            {
                return None;
            }
            if i == kept - 1 {
                continue;
            }
            row["bindings"] = serde_json::to_value(link).ok()?;
            let len = serde_json::to_vec(&row).ok()?.len() + 1;
            size = if a.len() > b.len() {
                size.checked_sub(len)?
            } else {
                size.checked_add(len)?
            };
        }
        let mut bytes = vec![b'+'];
        serde_json::to_writer(&mut bytes, &(a.len(), b.len())).ok()?;
        Some((bytes, size))
    }
    /// None requires the original snapshot transaction. Empty means no wire change.
    pub fn changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        if old.resources != self.program.ui.resources || old.paints.len() != self.paints.len() {
            return None;
        }
        if old.links.len() != self.program.links.len() {
            return self.tail_changes(old);
        }
        if !Arc::ptr_eq(&old.structure, &self.structure) && *old.structure != *self.structure {
            return self.text_changes(old);
        }
        if old.links != self.program.links {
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
    fn header_keeps_wire_distinctions() {
        assert!(!same_header(&json!({"a":[0.0]}), &json!({"a":[-0.0]})));
        assert!(!same_header(&json!({"a":1}), &json!({"a":1.0})));
    }

    #[test]
    #[ignore = "run with tools/watch-increment.py"]
    fn watch_increment_benchmark() {
        use std::{fs, time::Instant};
        let count = std::env::var("RUVUE_BENCH_NODES")
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let root = std::env::temp_dir().join(format!("ruvue-watch-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("App.rv");
        let css = root.join("style.css");
        let alternating = std::env::var_os("RUVUE_BENCH_ALTERNATE").is_some();
        let siblings = (1..count)
            .map(|i| {
                if alternating && i % 2 == 0 {
                    r#"<div class="other"></div>"#
                } else {
                    r#"<div class="cold"></div>"#
                }
            })
            .collect::<String>();
        fs::write(&path,format!(r#"<template><window width="800px" height="600px"><div class="hot"></div>{}</window></template>
<script lang="rust">type State=i32;</script>
<style src="./style.css"></style>"#,siblings)).unwrap();
        let mut prior = WatchRevision::default();
        let mut state = None;
        for i in 0..9 {
            let color = if i % 2 == 0 { "#123456" } else { "#654321" };
            fs::write(&css,format!(".cold{{width:4px;height:4px}}.other{{width:5px;height:6px}}.hot{{width:8px;height:8px;background-color:{color}}}")).unwrap();
            super::super::development::NODE_ENCODINGS.with(|n| n.set(0));
            let start = Instant::now();
            let (program, mut next) = prior.compile(&path, None, Default::default()).unwrap();
            let compiled = start.elapsed();
            let frame = program.watch_frame("software", &mut next).unwrap();
            let prepared = start.elapsed();
            if alternating && count >= 10 {
                let runs = &frame.structure.runs;
                let end = runs.len();
                assert!(Arc::ptr_eq(&runs[end - 1].1, &runs[end - 3].1));
            }
            let size = if let Some(base) = &state {
                let (bytes, size) = frame.changes(base).expect("expected local patch");
                let elapsed = start.elapsed();
                assert_eq!(bytes.first(), Some(&b'!'));
                let encoded = super::super::development::NODE_ENCODINGS.with(|n| n.get());
                assert_eq!(encoded, 0);
                assert!(Arc::ptr_eq(&prior.structure, &frame.structure));
                if i >= 2 {
                    println!(
                        "BENCH2 {} {} {} {} {} {}",
                        compiled.as_micros(),
                        (prepared - compiled).as_micros(),
                        elapsed.as_micros(),
                        bytes.len(),
                        encoded,
                        next.timings.reused_paints
                    );
                }
                size
            } else {
                serde_json::to_vec(
                    &frame
                        .program()
                        .development_ir("software", "desktop")
                        .unwrap(),
                )
                .unwrap()
                .len()
            };
            state = Some(frame.accept(size));
            prior = next;
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn watch_template_deltas_preserve_exact_sizes_and_reject_mixed_changes() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("watch-template-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("App.rv");
        let mut revision = WatchRevision::default();
        let mut state = None;
        for (word, n, expected) in [
            ("9", 999, None),
            ("10", 999, Some(b'~')),
            ("中文 \"hi\"", 999, Some(b'~')),
            ("中文 \"hi\"", 1000, Some(b'+')),
            ("中文 \"hi\"", 999, Some(b'+')),
            ("new", 998, None),
        ] {
            let siblings = r#"<div class="cold"/>"#.repeat(n);
            fs::write(&path,format!(r#"<template><window><div class="hot">Revision {word} {{{{ state }}}}</div>{siblings}</window></template>
<script lang="rust">type State=i32; fn init()->State{{0}}</script>
<style>.cold{{width:4px;height:4px}}.hot{{width:200px;height:48px}}</style>"#)).unwrap();
            let (p, mut next) = revision.compile(&path, None, Default::default()).unwrap();
            let frame = p.watch_frame("software", &mut next).unwrap();
            let count = &super::super::development::NODE_ENCODINGS;
            count.with(|c| c.set(0));
            let delta = state.as_ref().and_then(|s| frame.changes(s));
            assert_eq!(delta.as_ref().map(|d| d.0[0]), expected);
            let encoded = count.with(|c| c.replace(0));
            let full = serde_json::to_vec(
                &frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(count.with(|c| c.get()), n + 3);
            if let Some((_, size)) = delta {
                assert_eq!(size, full.len());
                assert_eq!(encoded, usize::from(expected == Some(b'+')));
            }
            state = Some(frame.accept(full.len()));
            revision = next;
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn compiler_changes_agree_with_full_wire_across_accept_and_reject() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("watch-direct-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("App.rv");
        let css = root.join("style.css");
        let source = r#"<template><window width="300px" height="260px"><div class="row"><button class="a" @click="step()">A {{ state }}</button><button class="b">B</button><span>Other</span></div></window></template>
<script lang="rust">type State=i32;
fn step(n:&mut State){*n+=1;}</script>
<style src="./style.css"></style>"#;
        {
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
                    13 => source.replace("*n+=1", "*n+=2"),
                    14 => source.replace("class=\"a\"", "class=\"b\""),
                    _ => source.to_owned(),
                };
                fs::write(&path, app).unwrap();
                fs::write(&css, style).unwrap();
                let (program, mut next) = prior.compile(&path, None, Default::default()).unwrap();
                let full = crate::compile_watch(&path, None).unwrap();
                let bytes =
                    serde_json::to_vec(&full.development_ir("software", "desktop").unwrap())
                        .unwrap();
                let behavior = program.watch_behavior().unwrap();
                let generated = program.development_host("software", "desktop", "");
                if let Some((key, body)) = &host
                    && key == &behavior
                {
                    assert!(&generated == body);
                }
                host = Some((behavior, generated));
                super::super::development::NODE_ENCODINGS.with(|n| n.set(0));
                let frame = program.watch_frame("software", &mut next).unwrap();
                assert_eq!(
                    super::super::development::NODE_ENCODINGS.with(|n| n.get()),
                    0
                );
                if i == 1 {
                    assert!(Arc::ptr_eq(&prior.structure, &next.structure));
                }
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
