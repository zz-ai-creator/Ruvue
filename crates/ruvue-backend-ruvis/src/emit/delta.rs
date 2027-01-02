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
    links: Arc<Vec<Link>>,
    paints: Vec<Arc<str>>,
    size: usize,
}

impl WatchState {
    /// Shared canonical bytes of an accepted watch paint, for tracking
    /// reversible overlays across acknowledged edits.
    pub fn paint(&self, slot: usize) -> Option<&Arc<str>> {
        self.paints.get(slot)
    }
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
        revision.finish_frame();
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

fn adjust_offsets(mut size: usize, left: &[Link], right: &[Link]) -> Option<usize> {
    if left.len() != right.len() {
        return None;
    }
    let digits = |n: usize| n.max(1).ilog10() as usize + 1;
    // Byte positions are source diagnostics. Account for their exact
    // encoded length without invalidating unchanged sibling bindings.
    for (a, b) in left.iter().zip(right) {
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
            .checked_sub(digits(a.byte))?
            .checked_add(digits(b.byte))?;
    }
    Some(size)
}

// Descend only through the named field. All other fields and their
// serialized order must agree, without cloning either binding plan.
fn descend<'a>(
    a: &'a serde_json::Value,
    b: &'a serde_json::Value,
    key: &str,
) -> Option<(&'a serde_json::Value, &'a serde_json::Value)> {
    let (a, b) = (a.as_object()?, b.as_object()?);
    if a.len() != b.len()
        || !a
            .iter()
            .zip(b)
            .all(|((k, v), (l, w))| k == l && (k == key || same_header(v, w)))
    {
        return None;
    }
    Some((a.get(key)?, b.get(key)?))
}

impl WatchFrame {
    // Keep the normal document transaction for arbitrary structural edits.
    // Refer only to identical slots of the accepted revision. Each old paint
    // can be referenced at most once, with no persistent second dictionary.
    pub fn paint_delta(
        &self,
        old: &WatchState,
        overlays: &std::collections::BTreeSet<usize>,
        version: impl FnOnce(&mut serde_json::Value),
    ) -> Option<(Vec<u8>, usize)> {
        let mut retained = Vec::new();
        let mut changed = Vec::new();
        let mut saved = 0;
        for (i, paint) in self.paints.iter().enumerate() {
            if !overlays.contains(&i) && old.paints.get(i) == Some(paint) {
                retained.push(i);
                saved += paint.len();
            } else {
                changed.push(serde_json::from_str::<&RawValue>(paint).ok()?);
            }
        }
        let mut header = self.structure.header.clone();
        header["strings"] = serde_json::json!(self.program.ui.resources);
        let rows = self
            .structure
            .runs
            .iter()
            .flat_map(|(n, row)| std::iter::repeat_n(row.as_ref(), *n));
        let nodes = rows
            .zip(self.program.links.iter())
            .map(|(row, link)| Program::node_record(row, link))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if nodes.len() != self.program.ui.nodes.len() {
            return None;
        }
        header["nodes"] = nodes.into();
        version(&mut header);
        // A retained row always refers to the same absolute index. Rebind
        // source offsets even after a compact text or repeated-leaf update.
        let nodes = header["nodes"].as_array_mut()?;
        let mut retained_nodes = Vec::new();
        let mut previous = old
            .structure
            .runs
            .iter()
            .flat_map(|(n, row)| std::iter::repeat_n(row.as_ref(), *n));
        let mut current = self
            .structure
            .runs
            .iter()
            .flat_map(|(n, row)| std::iter::repeat_n(row.as_ref(), *n));
        let mut out = 0;
        for i in 0..nodes.len() {
            let link = &self.program.links[i];
            let row = current.next()?;
            if previous.next() == Some(row)
                && link.image.is_none()
                && link.background_image.is_none()
                && link.fonts.is_empty()
                && let Some(prior) = old.links.get(i)
                && (link == prior || {
                    let mut bindings = serde_json::to_value(prior).ok()?;
                    bindings["byte"] = link.byte.into();
                    bindings == nodes[i]["bindings"]
                })
            {
                saved += serde_json::to_vec(&nodes[i]).ok()?.len();
                retained_nodes.push((i, link.byte));
            } else {
                nodes.swap(i, out);
                out += 1;
            }
        }
        nodes.truncate(out);
        if saved < 4096 {
            return None;
        }
        let node_commas = retained_nodes.len().saturating_sub(usize::from(out == 0));
        #[derive(serde::Serialize)]
        struct PartialView<'a> {
            #[serde(flatten)]
            header: serde_json::Value,
            styles: Vec<&'a RawValue>,
        }
        let commas = retained
            .len()
            .saturating_sub(usize::from(changed.is_empty()))
            + node_commas;
        let mut bytes = b"%[".to_vec();
        serde_json::to_writer(&mut bytes, &retained).ok()?;
        bytes.push(b',');
        serde_json::to_writer(&mut bytes, &retained_nodes).ok()?;
        bytes.push(b',');
        let start = bytes.len();
        serde_json::to_writer(
            &mut bytes,
            &PartialView {
                header,
                styles: changed,
            },
        )
        .ok()?;
        let size = bytes.len() - start + saved + commas;
        bytes.push(b']');
        (bytes.len() < size).then_some((bytes, size))
    }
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
    // Projected slot text lives in run bindings, not the worker plan.
    // Permit a single unnamed, unstyled wrapper over the complete run list
    // only after the resulting plan, selectors and paint dictionary agree.
    fn inline_changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        if self.structure != old.structure || self.paints != old.paints {
            return None;
        }
        let mut size = old.size;
        let mut edits = Vec::new();
        let mut wrappers = Vec::new();
        for (i, (a, b)) in old.links.iter().zip(self.program.links.iter()).enumerate() {
            if a.runs == b.runs && a.run_ids == b.run_ids {
                size = adjust_offsets(size, std::slice::from_ref(a), std::slice::from_ref(b))?;
                continue;
            }
            if a.runs.len() != b.runs.len()
                || a.image != b.image
                || a.background_image != b.background_image
            {
                return None;
            }
            let mut left = serde_json::to_value(a).ok()?;
            let right = serde_json::to_value(b).ok()?;
            if a.run_ids != b.run_ids {
                // Static classes are span metadata. Keep the full paint and
                // run comparisons above and below, including state variants.
                let wrapper = |link: &Link| matches!(link.run_ids.as_slice(),[(0,len,false,name,0,_)] if *len as usize==link.runs.len() && name.is_empty());
                if a.runs != b.runs
                    || a.runs.is_empty()
                    || !(a.run_ids.is_empty() || wrapper(a))
                    || !(b.run_ids.is_empty() || wrapper(b))
                {
                    return None;
                }
                wrappers.push((
                    i,
                    a.run_ids.first().map(|row| row.5.as_str()),
                    b.run_ids.first().map(|row| row.5.as_str()),
                ));
                left["run_ids"] = right["run_ids"].clone();
            }
            left["runs"] = right["runs"].clone();
            left["byte"] = b.byte.into();
            if !same_header(&left, &right) {
                return None;
            }
            size = size
                .checked_sub(serde_json::to_vec(a).ok()?.len())?
                .checked_add(serde_json::to_vec(b).ok()?.len())?;
            for (j, (x, y)) in a.runs.iter().zip(&b.runs).enumerate() {
                if x != y {
                    if x.0 != 0 || y.0 != 0 {
                        return None;
                    }
                    edits.push((i, j, &y.1))
                }
            }
        }
        if !wrappers.is_empty() {
            if !edits.is_empty() {
                return None;
            }
            let mut bytes = vec![b':'];
            serde_json::to_writer(&mut bytes, &wrappers).ok()?;
            return (bytes.len() < size && bytes.len() <= 1 << 20).then_some((bytes, size));
        }
        if edits.is_empty() {
            return None;
        }
        let mut bytes = vec![b'='];
        serde_json::to_writer(&mut bytes, &edits).ok()?;
        (bytes.len() < size && bytes.len() <= 1 << 20).then_some((bytes, size))
    }

    // Only replace string leaves of existing interpolation expressions.
    fn text_changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        if self.structure.runs != old.structure.runs || self.paints != old.paints {
            return None;
        }
        let (a, b) = descend(&old.structure.header, &self.structure.header, "bridge")?;
        let (a, b) = descend(a, b, "plan")?;
        if a["sites"].as_array()?.len() != 1 {
            return None;
        }
        let (a, b) = descend(a, b, "slots")?;
        let (a, b) = (a.as_array()?, b.as_array()?);
        if a.len() != b.len() {
            return None;
        }
        let mut edits = Vec::new();
        let mut size = old.size;
        for (i, (slot, next)) in a.iter().zip(b).enumerate() {
            if slot["ty"] != "String"
                || ["write", "each", "guard", "mount"]
                    .iter()
                    .any(|k| !slot[*k].is_null())
            {
                return None;
            }
            if same_header(slot, next) {
                continue;
            }
            let (a, b) = descend(slot, next, "expr")?;
            let (a, b) = descend(a, b, "Text")?;
            let (a, b) = (a.as_array()?, b.as_array()?);
            if a.len() != b.len() {
                return None;
            }
            for (j, (left, right)) in a.iter().zip(b).enumerate() {
                if same_header(left, right) {
                    continue;
                }
                let (a, b) = descend(left, right, "Const")?;
                let (a, b) = descend(a, b, "String")?;
                let (was, text) = (a.as_str()?, b.as_str()?);
                size = size
                    .checked_sub(serde_json::to_vec(was).ok()?.len())?
                    .checked_add(serde_json::to_vec(text).ok()?.len())?;
                edits.push((i, j, text));
            }
        }
        if edits.is_empty() {
            return None;
        }
        size = adjust_offsets(size, &old.links, &self.program.links)?;
        // Plain text has no other binding consumers or lifecycle side effects.
        let plain = self
            .program
            .ui
            .nodes
            .iter()
            .zip(self.program.links.iter())
            .all(|(node, link)| {
                matches!(node.primitive.as_str(), "$document" | "div" | "text")
                    && *link
                        == Link {
                            byte: link.byte,
                            text: link.text.clone(),
                            ..Default::default()
                        }
            });
        let mut bytes = vec![if plain { b'^' } else { b'~' }];
        serde_json::to_writer(&mut bytes, &edits).ok()?;
        (bytes.len() < size && bytes.len() - 1 <= 1 << 20).then_some((bytes, size))
    }
    // One contiguous repeated leaf run may change length. All surviving
    // rows, including the suffix, must retain their original reference IDs.
    fn run_changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        let a = &old.links;
        let b = &self.program.links;
        let before = &old.structure.runs;
        let after = &self.structure.runs;
        if before.len() != after.len()
            || a.len().abs_diff(b.len()) > 256
            || b.len() > 65536
            || self.paints != old.paints
            || !same_header(&old.structure.header, &self.structure.header)
        {
            return None;
        }
        let index = before.iter().zip(after).position(|(x, y)| x != y)?;
        let (old_count, row) = &before[index];
        let (new_count, new_row) = &after[index];
        if row != new_row || before[index + 1..] != after[index + 1..] {
            return None;
        }
        let start = before[..index].iter().map(|r| r.0).sum::<usize>();
        let kept = start + old_count.min(new_count);
        let suffix = a.len() - (start + old_count);
        if kept < 2 || a[..kept] != b[..kept] {
            return None;
        }
        let mut row = serde_json::to_value(row.as_ref()).ok()?;
        let parent = row["parent"].as_u64()? as usize;
        if parent >= kept - 1
            || row["tag"] != "div"
            || row["source_tag"] != "div"
            || !row["literal"].is_null()
            || !row["switch"].is_null()
            || row["styleOwner"].as_u64()? >= (kept - 1) as u64
            || !row["relations"].as_array()?.is_empty()
        {
            return None;
        }
        // Only the spliced leaves need to be inert. Prefix and suffix
        // bindings have already been matched exactly (apart from diagnostics).
        let longer = if a.len() > b.len() { a } else { b };
        let mut size = adjust_offsets(old.size, &a[a.len() - suffix..], &b[b.len() - suffix..])?;
        for (i, link) in longer[..longer.len() - suffix]
            .iter()
            .enumerate()
            .skip(kept - 1)
        {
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
        serde_json::to_writer(&mut bytes, &(a.len(), b.len(), kept)).ok()?;
        Some((bytes, size))
    }
    /// None requires the original snapshot transaction. Empty means no wire change.
    pub fn changes(&self, old: &WatchState) -> Option<(Vec<u8>, usize)> {
        if old.resources != self.program.ui.resources || old.paints.len() != self.paints.len() {
            return None;
        }
        if old.links.len() != self.program.links.len() {
            return self.run_changes(old);
        }
        if !Arc::ptr_eq(&old.structure, &self.structure) && *old.structure != *self.structure {
            return self.text_changes(old);
        }
        if !Arc::ptr_eq(&old.links, &self.program.links) && old.links != self.program.links {
            return self.inline_changes(old);
        }
        let mut size = old.size;
        let mut edits: Vec<StyleEdit> = Vec::new();
        for (slot, (a, b)) in old.paints.iter().zip(&self.paints).enumerate() {
            if a != b {
                size = size.checked_sub(a.len())?.checked_add(b.len())?;
                let change = edit(slot, a, b)?;
                if let Some(last) = edits.last_mut()
                    && last.edges == change.edges
                    && last.background == change.background
                {
                    last.slots.push(slot);
                } else {
                    edits.push(change);
                }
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

#[cfg(test)]
thread_local! {static FULL_PARSES:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};static FIELD_COPIES:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};}
type Fields<'a> = BTreeMap<&'a str, &'a RawValue>;
fn fields(json: &str) -> Option<Fields<'_>> {
    let map: Fields = serde_json::from_str(json).ok()?;
    #[cfg(test)]
    FIELD_COPIES.with(|c| {
        c.set(
            c.get()
                + map
                    .keys()
                    .filter(|k| !json.as_bytes().as_ptr_range().contains(&k.as_ptr()))
                    .count(),
        )
    });
    Some(map)
}

// Both inputs are canonical compiler paints, never untrusted wire input.
// Their single top-level layout object is always present. Reject nested or
// escaped layout data and any ambiguous marker, then prove that every byte
// outside the scalar substitutions is unchanged.
fn flat_layout(paint: &str) -> Option<(&str, &str, &str)> {
    let marker = r#""layout":{"#;
    let (pre, rest) = paint.split_once(marker)?;
    let (edges, post) = rest.split_once('}')?;
    if rest.contains(marker) || edges.contains(['{', '[', '\\']) {
        return None;
    }
    Some((pre, edges, post))
}

fn scalar_edit(slot: usize, old: &str, new: &str) -> Option<StyleEdit> {
    let (pre, a, post) = flat_layout(old)?;
    let (start, b, end) = flat_layout(new)?;
    if pre != start || post != end || a == b {
        return None;
    }
    let mut edges = BTreeMap::new();
    let mut next = b.split(',');
    for left in a.split(',') {
        let right = next.next()?;
        if left == right {
            continue;
        }
        let (name, before) = left.split_once(':')?;
        let (key, after) = right.split_once(':')?;
        if name != key || !before.starts_with("\"length(") {
            return None;
        }
        let key = key.strip_prefix('"')?.strip_suffix('"')?;
        let value = after.strip_prefix('"')?.strip_suffix('"')?;
        edges.insert(key.to_owned(), Some(value.to_owned()));
    }
    if next.next().is_some() {
        return None;
    }
    let change = StyleEdit {
        slots: vec![slot],
        edges,
        background: None,
    };
    change.valid().then_some(change)
}

fn edge_delta(change: &mut StyleEdit, old: &str, new: &str) -> Option<()> {
    let x = fields(old)?;
    let y = fields(new)?;
    for &name in x.keys().chain(y.keys().filter(|k| !x.contains_key(**k))) {
        let left = x.get(name).map(|v| v.get());
        let right = y.get(name).map(|v| v.get());
        if left == right {
            continue;
        }
        if name.starts_with("min_size.") && !left.is_some_and(|s| s.starts_with("\"length(")) {
            return None;
        }
        change.edges.insert(
            name.to_owned(),
            right.map(serde_json::from_str).transpose().ok()?,
        );
    }
    Some(())
}

fn edit(slot: usize, old: &str, new: &str) -> Option<StyleEdit> {
    let mut change = StyleEdit {
        slots: vec![slot],
        edges: BTreeMap::new(),
        background: None,
    };
    if let Some(direct) = scalar_edit(slot, old, new) {
        return Some(direct);
    }
    #[cfg(test)]
    FULL_PARSES.with(|c| c.set(c.get() + 2));
    {
        let a = fields(old)?;
        let b = fields(new)?;
        if !a.keys().eq(b.keys()) {
            return None;
        }
        for (key, v) in a {
            let next = b[key].get();
            if v.get() == next {
                continue;
            }
            match key {
                "background" => {
                    serde_json::from_str::<u32>(v.get()).ok()?;
                    change.background = Some(serde_json::from_str(next).ok()?);
                }
                "layout" => edge_delta(&mut change, v.get(), next)?,
                _ => return None,
            }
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
        let mut edits = a
            .iter()
            .zip(b)
            .enumerate()
            .filter(|(_, (l, r))| l.get() != r.get())
            .map(|(slot, (l, r))| edit(slot, l.get(), r.get()))
            .collect::<Option<Vec<_>>>()?;
        edits.dedup_by(|next, prev| {
            if next.edges == prev.edges && next.background == prev.background {
                prev.slots.append(&mut next.slots);
                true
            } else {
                false
            }
        });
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
    fn watch_direct_layout_proof() {
        let old = r#"{"background":5,"layout":{"padding.top":"length(2)","padding.bottom":"length(2)"},"opacity":1}"#;
        let new = old.replace("length(2)", "length(3)");
        let delta = scalar_edit(1, old, &new).unwrap();
        assert_eq!(delta.edges.len(), 2);
        for bad in [
            new.replace("opacity\":1", "opacity\":0"),
            new.replace("length(3)", "length(6000)"),
            new.replace("padding.top", "margin.top"),
            new.replace("length(3)", "percent(0.3)"),
        ] {
            assert!(scalar_edit(1, old, &bad).is_none());
        }
    }

    #[test]
    fn watch_layout_targets_are_unique_typed_longhands() {
        use ruvue_css::properties::{Impact, inline_property, inline_sides};
        let mut paths = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        for &(path, name) in crate::watch_wire::LAYOUT_EDGES {
            assert!(paths.insert(path) && names.insert(name));
            let target = inline_property(name).unwrap();
            assert_eq!(target.name, name);
            assert_eq!(target.impact, Impact::Layout);
            assert!(inline_sides(name).is_empty());
            assert_eq!(target.scalar("12px"), Some((12., false)));
            let mut edit = StyleEdit {
                slots: vec![1],
                edges: Default::default(),
                background: None,
            };
            for raw in ["length(-1)", "length(4097)", "length(NaN)", "percent(1)"] {
                edit.edges.insert(path.into(), Some(raw.into()));
                assert!(!edit.valid());
            }
            edit.edges.insert(path.into(), None);
            assert_eq!(edit.valid(), !path.starts_with("min_size."));
        }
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
        let workload = std::env::var("RUVUE_BENCH_STYLE").unwrap_or_default();
        let siblings = (1..count)
            .map(|i| {
                if !workload.is_empty() && i % 10 == 0 {
                    r#"<div class="hot"></div>"#
                } else if alternating && i % 2 == 0 {
                    r#"<div class="other"></div>"#
                } else {
                    r#"<div class="cold"></div>"#
                }
            })
            .collect::<String>();
        fs::write(
            &path,
            format!(
                r#"<template width="800px" height="600px"><div class="hot"></div>{}</template>
<script lang="rust">type State=i32;</script>
<style src="./style.css"></style>"#,
                siblings
            ),
        )
        .unwrap();
        let mut prior = WatchRevision::default();
        let mut state = None;
        for i in 0..9 {
            let color = if i % 2 == 0 { "#123456" } else { "#654321" };
            let n = 5 + i % 2;
            let declaration = match workload.as_str() {
                "padding" => format!("--gap:2px;padding:{n}px var(--gap)"),
                "minimum" => format!("min-width:{n}px"),
                _ => format!("background-color:{color}"),
            };
            fs::write(&css,format!(".cold{{width:4px;height:4px}}.other{{width:5px;height:6px}}.hot{{width:8px;height:8px;{declaration}}}")).unwrap();
            super::super::development::NODE_ENCODINGS.with(|n| n.set(0));
            FULL_PARSES.with(|c| c.set(0));
            FIELD_COPIES.with(|c| c.set(0));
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
                    if !workload.is_empty() {
                        println!("RA9 {}", serde_json::to_string(&next.timings).unwrap());
                        println!("FULL_PARSES {}", FULL_PARSES.with(|c| c.get()));
                        println!(
                            "STYLE {} {} {} {} {} {}",
                            next.timings.reused_matches,
                            next.timings.cascades,
                            next.timings.computed,
                            FIELD_COPIES.with(|c| c.replace(0)),
                            elapsed.as_micros(),
                            bytes.len()
                        );
                    }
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
    fn external_layout_replay_matches_clean_and_survives_rejection() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-replay-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("App.rv");
        let css = dir.join("layout.css");
        let source = r#"<template><div class="a"></div><div class="b"></div><div class="a"></div><div class="b"><div class="a"></div></div></template>
<script lang="rust">type State=i32;</script>
<style src="./layout.css"></style>"#;
        fs::write(&path, source).unwrap();
        let mut prior = WatchRevision::default();
        let mut accepted = None;
        for (index, (width, gap, expected)) in [
            (5, 2, false),
            (16, 2, true),
            (16, 2, true),
            (5, 2, true),
            (5, 3, false),
            (7, 3, true),
            (8, 3, false),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 2 {
                fs::remove_file(&css).unwrap();
                assert!(prior.compile(&path, None, Default::default()).is_err());
            }
            if index == 6 {
                fs::write(&path, source.replace("class=\"a\"", "class=\"b\"")).unwrap();
            }
            fs::write(&css,format!(".a{{--gap:{gap}px;min-width:{width}px;padding:{width}px var(--gap)}}.b{{height:7px}}")).unwrap();
            let (p, mut next) = prior.compile(&path, None, Default::default()).unwrap();
            assert_eq!(next.timings.reused_frontend, expected, "{index}");
            assert_eq!(next.timings.reused_tree_index, expected);
            assert_eq!(next.timings.shared_leaves, usize::from(expected));
            let frame = p.watch_frame("software", &mut next).unwrap();
            let cold = crate::compile_watch(&path, None).unwrap();
            assert_eq!(
                frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
                cold.development_ir("software", "desktop").unwrap()
            );
            assert_eq!(frame.program().sources, cold.sources);
            let full = cold.development_ir("software", "desktop").unwrap();
            let size = serde_json::to_vec(&full).unwrap().len();
            assert!(
                frame.paints.iter().map(|p| p.as_ref()).eq(full["styles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.to_string()))
            );
            if expected {
                let (payload, measured) = frame.changes(accepted.as_ref().unwrap()).unwrap();
                assert_eq!(measured, size);
                assert_eq!(payload.first(), Some(&b'!'));
            }
            if index != 1 {
                accepted = Some(frame.accept(size));
                prior = next;
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watch_minimum_dependencies_match_clean_paints() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-min-deps-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("App.rv");
        for rule in [
            "min-width:inherit",
            "min-width:var(--missing, inherit)",
            "padding:inherit",
            "padding:5px var(--gap)",
        ] {
            let mut prior = WatchRevision::default();
            for w in [30, 32, 30] {
                fs::write(&path,format!(r#"<template><div class="parent"><span class="child">Text</span></div></template>
<script lang="rust">type State=i32;</script>
<style>.parent{{min-width:{w}px;padding:4px;--gap:{w}px}}.child{{{rule}}}</style>"#)).unwrap();
                let (p, mut next) = prior.compile(&path, None, Default::default()).unwrap();
                let frame = p.watch_frame("software", &mut next).unwrap();
                let clean = crate::compile_watch(&path, None)
                    .unwrap()
                    .development_ir("software", "desktop")
                    .unwrap();
                assert_eq!(
                    frame
                        .program()
                        .development_ir("software", "desktop")
                        .unwrap(),
                    clean
                );
                assert!(
                    frame.paints.iter().map(|p| p.as_ref()).eq(clean["styles"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.to_string()))
                );
                prior = next;
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watch_inline_literal_size_and_mixed_binding_fallback() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-runs-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("App.rv");
        let mut prior = WatchRevision::default();
        let mut state = None;
        for (word, id, expected) in [
            ("A", "same", false),
            ("Alpha", "same", true),
            ("中文", "same", true),
            ("B", "other", false),
        ] {
            fs::write(&path,format!(r#"<template><div>Before <span>{word}</span> after</div><button id="{id}">OK</button></template>
<script lang="rust">type State=i32;</script>"#)).unwrap();
            let (p, mut next) = prior.compile(&path, None, Default::default()).unwrap();
            let frame = p.watch_frame("software", &mut next).unwrap();
            let size = serde_json::to_vec(
                &frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
            )
            .unwrap()
            .len();
            let delta = state.as_ref().and_then(|s| frame.changes(s));
            assert_eq!(
                delta
                    .as_ref()
                    .is_some_and(|(bytes, _)| bytes.starts_with(b"=")),
                expected
            );
            if let Some((_, n)) = delta {
                assert_eq!(size, n)
            }
            state = Some(frame.accept(size));
            prior = next;
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watch_moved_rows_and_inline_sharing_match_fresh_lowering() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-moved-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("App.rv");
        let mut prior = WatchRevision::default();
        let mut state = None;
        fs::write(dir.join("warn.css"), ".warn{min-width:10px}").unwrap();
        for (round, (first, second, wrap)) in [
            ("a", "b", ""),
            ("b", "a", ""),
            ("b", "a", "plain"),
            ("b", "a", ""),
            ("b", "a", "inert"),
            ("b", "a", "plain"),
            ("b", "a", ""),
            ("b", "a", "named"),
            ("b", "a", "warn"),
            ("b", "a", "warn"),
            ("b", "a", ""),
        ]
        .into_iter()
        .enumerate()
        {
            let caption = |s: &str| match wrap {
                "plain" => format!("<span>{s}</span>"),
                "inert" => format!("<span class=\"quiet muted\">{s}</span>"),
                "warn" => format!("<span class=\"warn\">{s}</span>"),
                "named" => format!("<span class=\"hot\">{s}</span>"),
                _ => s.to_owned(),
            };
            let left = caption("Alpha");
            let right = caption("Beta");
            fs::write(&path,format!(r#"<template><div class="outer"><div class="{first}"/><div class="{second}"/><span class="caption">{left}</span><span class="caption">{right}</span></div></template>
<script lang="rust">type State=i32;</script>
<style>.outer{{--ink:#123456}}.a{{color:var(--ink)}}.b{{color:#223344}}.hot{{color:#334455}}.caption:hover{{color:#ff0000}}</style><style src="./warn.css"></style>"#)).unwrap();
            let (program, mut next) = prior.compile(&path, None, Default::default()).unwrap();
            assert_eq!(next.timings.css_warnings, wrap == "warn");
            if round == 1 {
                assert!(next.timings.moved_matches >= 2, "{:?}", next.timings);
                assert!(next.timings.moved_tables >= 2, "{:?}", next.timings);
            }
            if round == 2 {
                assert!(next.timings.shared_inline > 0);
            }
            let frame = program.watch_frame("software", &mut next).unwrap();
            let clean = crate::compile_watch(&path, None)
                .unwrap()
                .development_ir("software", "desktop")
                .unwrap();
            assert_eq!(
                frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
                clean
            );
            assert!(
                frame.paints.iter().map(|p| p.as_ref()).eq(clean["styles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.to_string()))
            );
            let bytes = serde_json::to_vec(&clean).unwrap().len();
            let delta = state.as_ref().and_then(|old| frame.changes(old));
            assert_eq!(
                delta.as_ref().is_some_and(|(v, _)| v.starts_with(b":")),
                matches!(round, 2..=6 | 10),
                "round {round}"
            );
            if let Some((_, n)) = delta {
                assert_eq!(n, bytes);
            }
            state = Some(frame.accept(bytes));
            prior = next;
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watch_reuses_only_unaffected_sibling_subtrees() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-sibling-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("App.rv");
        let mut prior = WatchRevision::default();
        for (extra, reuse) in [
            ("", false),
            ("<span>more</span>", true),
            ("<span class=\"new\">more</span>", false),
        ] {
            fs::write(&path,format!(r#"<template><div class="a"><button>stable</button></div><div class="b">body{extra}</div></template>
<script lang="rust">type State=i32;</script>
<style>.a{{color:#223344}}.b{{padding:2px}}</style>"#)).unwrap();
            let (program, mut next) = prior.compile(&path, None, Default::default()).unwrap();
            assert_eq!(next.timings.reused_matches > 0, reuse, "{extra}");
            if reuse {
                assert!(next.timings.reused_matches < program.ui.nodes.len())
            }
            let frame = program.watch_frame("software", &mut next).unwrap();
            let clean = crate::compile_watch(&path, None)
                .unwrap()
                .development_ir("software", "desktop")
                .unwrap();
            assert_eq!(
                frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
                clean
            );
            assert!(
                frame.paints.iter().map(|p| p.as_ref()).eq(clean["styles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.to_string()))
            );
            prior = next;
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watch_analysis_reuses_only_valid_dependencies() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-analysis-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("App.rv");
        let mut revision = WatchRevision::default();
        for (class, selector, value, color, reuse) in [
            ("a", "a", "12px", "#112233", false),
            ("a", "a", "14px", "#112233", true),
            ("a", "a", "14px", "#334455", true),
            ("a", "a", "14.5px", "#334455", true),
            ("a", "a", "5px var(--gap, 2px)", "#334455", false),
            ("a", "a", "6px var(--gap, 2px)", "#334455", true),
            ("a", "a", "6px var(--gap, 3px)", "#334455", false),
            ("a", "a", "7px var(--other, 3px)", "#334455", false),
            ("a", "a", "7px var(--other, 3px) 4px", "#334455", false),
            ("a", "a", "var(--pad, 14px)", "#334455", false),
            ("a", "b", "var(--pad, 14px)", "#334455", false),
            ("b", "b", "var(--pad, 14px)", "#334455", false),
            ("b", "b", "inherit", "#334455", false),
        ] {
            fs::write(&path,format!(r#"<template><div class="{class}"><span>Child</span></div><div>Other</div></template>
<script lang="rust">type State=i32;</script>
<style>.{selector}{{padding:{value};color:{color}}}</style>"#)).unwrap();
            let (program, mut next) = revision.compile(&path, None, Default::default()).unwrap();
            assert_eq!(next.timings.reused_matches > 0, reuse, "{selector} {value}");
            assert_eq!(next.timings.reused_projections > 0, reuse);
            let frame = program.watch_frame("software", &mut next).unwrap();
            let clean = crate::compile_watch(&path, None)
                .unwrap()
                .development_ir("software", "desktop")
                .unwrap();
            assert_eq!(
                frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
                clean
            );
            revision = next;
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn watch_literal_minima_and_inline_content_match_clean_cascades() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-minimum-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("App.rv");
        let mut revision = WatchRevision::default();
        for (width, hover, text, expected) in [
            ("30px", "40px", "A", false),
            ("32px", "40px", "A", true),
            ("40px", "40px", "A", false),
            ("31px", "40px", "A", false),
            ("31px", "40px", "Longer", false),
            ("31px", "var(--w, 40px)", "Longer", false),
            ("32px", "var(--w, 40px)", "Longer", false),
        ] {
            fs::write(&path,format!(r#"<template><button>Button</button><div>Before <span>{text}</span> after</div></template>
<script lang="rust">type State=i32;</script>
<style>button{{min-width:{width}}}button:hover{{min-width:{hover}}}</style>"#)).unwrap();
            let (p, mut next) = revision.compile(&path, None, Default::default()).unwrap();
            assert_eq!(
                next.timings.patched_variants > 0,
                expected,
                "{width} {hover}"
            );
            let frame = p.watch_frame("software", &mut next).unwrap();
            let clean = crate::compile_watch(&path, None)
                .unwrap()
                .development_ir("software", "desktop")
                .unwrap();
            assert_eq!(
                frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
                clean
            );
            let paints = clean["styles"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>();
            assert!(
                frame
                    .paints
                    .iter()
                    .map(|p| p.as_ref())
                    .eq(paints.iter().map(String::as_str))
            );
            revision = next;
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn watch_shifted_source_keeps_background_origin() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("watch-background-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("art")).unwrap();
        let path = dir.join("App.rv");
        fs::write(dir.join("art/picture.css"),".photo{background-image:url('./local.png');background-size:cover;background-repeat:no-repeat}").unwrap();
        fs::write(dir.join("art/local.png"), b"image").unwrap();
        let mut revision = WatchRevision::default();
        for text in [
            "A",
            "a much longer string that changes the base of the imported declarations by many bytes",
        ] {
            fs::write(
                &path,
                format!(
                    r#"<template><div>{text}</div><div class="photo"/></template>
<script lang="rust">type State=i32;</script>
<style src="./art/picture.css"></style>"#
                ),
            )
            .unwrap();
            let (p, next) = revision.compile(&path, None, Default::default()).unwrap();
            let full = crate::compile_watch(&path, None).unwrap();
            assert_eq!(
                p.development_ir("software", "desktop").unwrap(),
                full.development_ir("software", "desktop").unwrap()
            );
            if text != "A" {
                assert!(next.timings.misses.contains_key("source"));
            }
            revision = next;
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watch_paint_delta_reconstructs_full_view_after_edits() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("paint-delta-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("App.rv");
        let siblings = (1..20)
            .map(|i| format!(r#"<div style="width:{i}px"></div>"#))
            .collect::<String>();
        let mut revision = WatchRevision::default();
        let mut state = None;
        for (gap, word) in [
            (1, "A"),
            (2, "A"),
            (1, "A"),
            (1, "Alpha"),
            (1, "<span>Alpha</span>"),
        ] {
            fs::write(
                &path,
                format!(
                    r#"<template><div class="row"><div>{word}</div>{siblings}</div></template>
<script lang="rust">type State=i32;</script>
<style>.row{{gap:{gap}px}}</style>"#
                ),
            )
            .unwrap();
            let (p, mut next) = revision.compile(&path, None, Default::default()).unwrap();
            let frame = p.watch_frame("software", &mut next).unwrap();
            let full = crate::compile_watch(&path, None)
                .unwrap()
                .development_ir("software", "desktop")
                .unwrap();
            let size = serde_json::to_vec(&full).unwrap().len();
            if let Some(old) = &state {
                let (body, n) = frame.paint_delta(old, &[0].into(), |_| {}).unwrap();
                assert_eq!(size, n);
                let (slots, rows, mut doc): (Vec<usize>, Vec<(usize, usize)>, Value) =
                    serde_json::from_slice(&body[1..]).unwrap();
                assert!(!slots.contains(&0));
                assert!(!rows.is_empty());
                for (i, offset) in rows {
                    let row = old
                        .structure
                        .runs
                        .iter()
                        .flat_map(|(n, row)| std::iter::repeat_n(row.as_ref(), *n))
                        .nth(i)
                        .unwrap();
                    let mut node = Program::node_record(row, &old.links[i]).unwrap();
                    node["bindings"]["byte"] = offset.into();
                    doc["nodes"].as_array_mut().unwrap().insert(i, node);
                }
                for i in slots {
                    doc["styles"]
                        .as_array_mut()
                        .unwrap()
                        .insert(i, serde_json::from_str(&old.paints[i]).unwrap());
                }
                assert_eq!(doc, full);
            }
            revision = next;
            state = Some(frame.accept(size));
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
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
            ("10", 999, Some(b'^')),
            ("中文 \"hi\"", 999, Some(b'^')),
            ("中文 \"hi\"", 1000, Some(b'+')),
            ("中文 \"hi\"", 999, Some(b'+')),
            ("new", 998, None),
        ] {
            let siblings = r#"<div class="cold"/>"#.repeat(n);
            fs::write(&path,format!(r#"<template><div class="hot">Revision {word} {{{{ state }}}}</div>{siblings}</template>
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
            assert_eq!(count.with(|c| c.get()), n + 5);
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
    fn watch_nested_run_preserves_suffix_and_rejects_mixed_bindings() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("watch-nested-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("App.rv");
        let mut revision = WatchRevision::default();
        let mut state = None;
        for (n, id, local) in [
            (999, "keep", false),
            (1000, "keep", true),
            (999, "keep", true),
            (1000, "change", false),
        ] {
            let siblings = r#"<div class="cold"/>"#.repeat(n);
            fs::write(&path,format!(r#"<template><div class="hot">Revision 0 {{{{ state }}}}</div><div>{siblings}</div><button id="{id}" aria-label="End"/></template>
<script lang="rust">type State=i32; fn init()->State{{0}}</script>
<style>.cold{{width:4px;height:4px}}</style>"#)).unwrap();
            let (p, mut next) = revision.compile(&path, None, Default::default()).unwrap();
            let frame = p.watch_frame("software", &mut next).unwrap();
            let count = &super::super::development::NODE_ENCODINGS;
            count.with(|c| c.set(0));
            let delta = state.as_ref().and_then(|s| frame.changes(s));
            let encoded = count.with(|c| c.replace(0));
            let full = serde_json::to_vec(
                &frame
                    .program()
                    .development_ir("software", "desktop")
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(count.with(|c| c.get()), n + 7);
            if local {
                assert_eq!(encoded, 1);
            }
            assert_eq!(delta.is_some(), local, "n={n} id={id}");
            if let Some((data, size)) = delta {
                assert_eq!(size, full.len());
                assert_eq!(data[0], b'+');
                let (base, total, kept): (usize, usize, usize) =
                    serde_json::from_slice(&data[1..]).unwrap();
                assert_eq!(kept, base.min(total) - 1);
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
        let source = r#"<template width="300px" height="260px"><div class="row"><button class="a" @click="step()">A {{ state }}</button><button class="b">B</button><span>Other</span></div></template>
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
