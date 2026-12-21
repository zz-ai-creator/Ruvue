//! The public scalar ABI stays unchanged. A flat native list slot carries either
//! a snapshot array or a delta against the last batch delivered to the UI.
use super::*;
type Cells = BTreeMap<String, String>;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Delta {
    base: u64,
    revision: u64,
    len: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    remove: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    insert: Vec<(usize, Cells)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    moves: Vec<(usize, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    columns: Vec<(usize, String, Cells)>,
}
// Account for escaped UTF-8 and JSON punctuation exactly, including control
// characters. Count into a sink instead of allocating a second row payload.
pub(super) fn row_bytes(row: &Cells) -> Result<usize> {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    serde_json::to_writer(&mut count, row).map_err(|e| error(&e.to_string()))?;
    Ok(count.0)
}
fn json(v: &impl serde::Serialize) -> Result<String> {
    // The worker charges retained capacity, including spare space from serde's
    // geometric growth. Release it before a large snapshot enters the queue.
    let mut raw = serde_json::to_string(v).map_err(|e| error(&e.to_string()))?;
    if raw.capacity() >= crate::MAX_BYTES / 2 {
        raw.shrink_to_fit();
    }
    Ok(raw)
}
// Private Rust window snapshots share column names across all rows.
// Keep the scalar transport bound, including separators and escaped values.
fn compact_size(table: &Table) -> Result<usize> {
    let schema = table
        .order
        .first()
        .ok_or(Error::Busy)
        .map(|k| &table.keyed[k].cells)?;
    if schema.contains_key("rvParent") || !schema.contains_key("rvKey") {
        return Err(Error::Busy);
    }
    let header = json(&schema.keys().collect::<Vec<_>>())?.len();
    // Each omitted quoted field name and colon saves header - 1 bytes per row.
    table.order.iter().try_fold(header + 2, |sum, key| {
        let row = &table.keyed[key];
        if !row.cells.keys().eq(schema.keys()) {
            return Err(Error::Busy);
        }
        let values = row.bytes.checked_sub(header - 1).ok_or(Error::Busy)?;
        sum.checked_add(values)
            .and_then(|s| s.checked_add(1))
            .filter(|s| *s <= crate::MAX_BYTES)
            .ok_or(Error::Busy)
    })
}

fn compact(table: &Table, size: usize) -> Result<String> {
    let schema = &table.keyed[&table.order[0]].cells;
    let mut buf = Vec::with_capacity(size);
    buf.push(b'!');
    use serde::Serializer;
    serde_json::Serializer::new(&mut buf)
        .collect_seq(schema.keys())
        .map_err(|_| Error::Busy)?;
    buf.push(b'\n');
    for key in &table.order {
        let row = &table.keyed[key].cells;
        serde_json::Serializer::new(&mut buf)
            .collect_seq(row.values())
            .map_err(|_| Error::Busy)?;
        buf.push(b'\n');
        if buf.len() > crate::MAX_BYTES {
            return Err(Error::Busy);
        }
    }
    if buf.len() != size {
        return Err(Error::Busy);
    }
    String::from_utf8(buf).map_err(|_| Error::Busy)
}

#[doc(hidden)]
pub fn unpack_window(raw: &str) -> Result<Vec<Cells>> {
    let rows = ListRows::packed(raw.to_owned())?;
    Ok(rows.iter().cloned().collect())
}

// Share the schema and allocate the keyed binding map only on first access.
// Validate every payload up front, including rows outside the visible window.
#[derive(Default)]
pub struct ListRows {
    page: Option<(usize, usize)>,
    dense: Vec<Cells>,
    packed: Option<Packed>,
}
struct Packed {
    raw: String,
    keys: Vec<String>,
    rows: Vec<(std::ops::Range<usize>, std::cell::OnceCell<Cells>)>,
}
impl From<Vec<Cells>> for ListRows {
    fn from(dense: Vec<Cells>) -> Self {
        Self {
            dense,
            page: None,
            packed: None,
        }
    }
}
impl ListRows {
    pub fn packed(raw: String) -> Result<Self> {
        if raw.len() > crate::MAX_BYTES {
            return Err(Error::Busy);
        }
        let mut lines = raw.strip_prefix('!').ok_or(Error::Closed)?.lines();
        let keys: Vec<String> =
            serde_json::from_str(lines.next().ok_or(Error::Closed)?).map_err(|_| Error::Closed)?;
        if !keys.windows(2).all(|p| p[0] < p[1])
            || !keys.iter().any(|k| k == "rvKey")
            || keys.iter().any(|k| k == "rvParent")
        {
            return Err(Error::Closed);
        }

        let mut rows = Vec::new();
        for line in lines {
            let fields: Vec<std::borrow::Cow<'_, str>> =
                serde_json::from_str(line).map_err(|_| Error::Closed)?;
            if fields.len() != keys.len() {
                return Err(Error::Closed);
            }
            let start = line.as_ptr() as usize - raw.as_ptr() as usize;
            rows.push((start..start + line.len(), std::cell::OnceCell::new()));
        }
        Ok(Self {
            dense: vec![],
            page: None,
            packed: Some(Packed { raw, keys, rows }),
        })
    }
    pub fn page(raw: &str) -> Result<Self> {
        let (start, len, dense): (usize, usize, Vec<Cells>) =
            serde_json::from_str(raw).map_err(|_| Error::Closed)?;
        if start > len
            || dense.len() > len - start
            || dense.iter().any(|r| !r.contains_key("rvKey"))
        {
            return Err(Error::Closed);
        }
        Ok(Self {
            page: Some((start, len)),
            dense,
            packed: None,
        })
    }
    pub fn covers(&self, start: usize, end: usize) -> bool {
        self.page
            .is_none_or(|(i, _)| start >= i && end <= i + self.dense.len())
    }
    pub fn len(&self) -> usize {
        if let Some((_, len)) = self.page {
            return len;
        }
        self.packed
            .as_ref()
            .map_or(self.dense.len(), |p| p.rows.len())
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn get(&self, i: usize) -> Option<&Cells> {
        let Some(p) = &self.packed else {
            return self.dense.get(i.checked_sub(self.page.map_or(0, |p| p.0))?);
        };
        let (range, cell) = p.rows.get(i)?;
        Some(cell.get_or_init(|| {
            let values: Vec<String> =
                serde_json::from_str(&p.raw[range.clone()]).expect("validated binding row");
            p.keys.iter().cloned().zip(values).collect()
        }))
    }
    pub fn iter(&self) -> impl Iterator<Item = &Cells> {
        let range = self
            .page
            .map_or(0..self.len(), |(i, _)| i..i + self.dense.len());
        range.map(|i| &self[i])
    }
    pub fn push(&mut self, row: Cells) {
        self.materialize();
        self.dense.push(row);
    }
    fn materialize(&mut self) {
        if self.packed.is_some() {
            self.dense = self.iter().cloned().collect();
            self.packed = None;
        }
    }
    pub fn patch(&mut self, raw: &str, revision: &mut u64) -> Result<Option<Vec<usize>>> {
        if let Some((start, _)) = self.page {
            // Delta indices are local to the worker snapshot. Scene invalidation
            // consumes absolute list indices, including after a jump.
            let delta: Delta = serde_json::from_str(raw).map_err(|_| Error::Closed)?;
            if delta.structural() {
                return Err(Error::Closed);
            }
            return apply(raw, revision, &mut self.dense).map(|changed| {
                changed.map(|indices| indices.into_iter().map(|i| start + i).collect())
            });
        }
        if self.packed.is_none() {
            return apply(raw, revision, &mut self.dense);
        }
        let delta: Delta = serde_json::from_str(raw).map_err(|e| error(&e.to_string()))?;
        if delta.structural() {
            self.materialize();
            return apply(raw, revision, &mut self.dense);
        }
        if *revision != delta.base || delta.revision <= delta.base || self.len() != delta.len {
            return Err(error("Stale native list delta"));
        }
        let changed = validate_columns(&delta, |i| self.get(i))?;
        let p = self.packed.as_mut().unwrap();
        for (i, _, values) in delta.columns {
            p.rows[i].1.get_mut().expect("validated row").extend(values);
        }
        *revision = delta.revision;
        Ok(Some(changed))
    }
}
impl std::ops::Index<usize> for ListRows {
    type Output = Cells;
    fn index(&self, i: usize) -> &Cells {
        self.get(i).expect("row index")
    }
}

impl Table {
    fn difference(&self, old: &Self, revision: u64) -> Option<Delta> {
        let mut changes = Delta {
            base: old.revision,
            revision,
            len: old.order.len(),
            ..Default::default()
        };
        for key in &old.order {
            if !self.keyed.contains_key(key) {
                changes.remove.push(key.clone());
            }
        }
        for (i, key) in self.order.iter().enumerate() {
            let row = &self.keyed[key];
            let Some(previous) = old.keyed.get(key) else {
                changes.insert.push((i, (*row.cells).clone()));
                continue;
            };
            if row.born != previous.born {
                // Identity changes require a snapshot even if all columns match.
                return None;
            }
            if old.order.get(i) != Some(key) {
                changes.moves.push((i, key.clone()));
            }
            if Arc::ptr_eq(&row.cells, &previous.cells) {
                continue;
            }
            let columns: Cells = row
                .cells
                .iter()
                .filter(|(name, v)| previous.cells.get(*name) != Some(*v))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if !columns.is_empty() {
                changes.columns.push((i, key.clone(), columns));
            }
        }
        Some(changes)
    }
    pub(super) fn encode(
        &mut self,
        old: Option<&Self>,
        revision: u64,
        delta: bool,
        compact_supported: bool,
    ) -> Result<Option<String>> {
        if let Some((start, len)) = self.page {
            let rows: Vec<_> = self
                .order
                .iter()
                .map(|key| self.keyed[key].cells.as_ref())
                .collect();
            let raw = format!("~{}", json(&(start, len, rows))?);
            if raw.len() > crate::MAX_BYTES {
                return Err(Error::Busy);
            }
            self.snapshot_bytes = raw.len();
            self.revision = 0;
            return Ok(Some(raw));
        }
        // Keep the complete table within the same limit after any number of additions.
        let bytes = 2
            + self.keyed.values().map(|r| r.bytes).sum::<usize>()
            + self.order.len().saturating_sub(1);
        // Public fixed windows and the comparison harness share the native list decoder.
        let packed = bytes > crate::MAX_BYTES && compact_supported;
        let bytes = if packed { compact_size(self)? } else { bytes };
        if bytes > crate::MAX_BYTES {
            if std::env::var("RUVUE_TRACE").as_deref() == Ok("1") {
                eprintln!(
                    "Ruvue native list rejected: {} rows, {bytes} bytes, limit {}",
                    self.order.len(),
                    crate::MAX_BYTES
                );
            }
            return Err(Error::Busy);
        }
        self.snapshot_bytes = bytes;
        if delta
            && let Some(old) = old
            && let Some(change) = self.difference(old, revision)
        {
            self.revision = old.revision;
            if !change.structural() && change.columns.is_empty() {
                return Ok(None);
            }
            let raw = json(&change)?;
            if raw.len() < bytes {
                self.revision = revision;
                return Ok(Some(raw));
            }
        }
        // Preserve the accepted revision when recreating the old private cache
        // after a rejected view. New views start with no previous table.
        if delta || old.is_none() {
            self.revision = 0;
        }
        if packed {
            return compact(self, bytes).map(Some);
        }
        let items: Vec<_> = self
            .order
            .iter()
            .map(|k| self.keyed[k].cells.as_ref())
            .collect();
        Ok(Some(json(&items)?))
    }
}
impl NativeView {
    // A leaf component with unchanged inputs cannot change its siblings or the
    // list order. Keep the committed active set and update its row in place.
    // Structural dependencies, references and speculative revisions use project().
    pub(super) fn stable_row_patch(&mut self, publish: bool) -> Result<Option<Patch>> {
        if self.full
            || !self.deltas
            || self.last.is_empty()
            || self.previous.is_some()
            || self.has_refs
            || !self.refs.is_empty()
            || self.scripts.is_some()
            || self.audit_instances
            || !self.pending.is_empty()
            || self.dirty.instances.len() != 1
            || !self.dirty.lists.is_empty()
            || self.dirty.sites.len() != 1
        {
            return Ok(None);
        }
        let plan = self.plan.clone();
        let mut affected = self.deps.iter().enumerate().filter(|(_, dep)| {
            dep.source.affected(&self.dirty) || dep.columns.affected(&self.dirty)
        });
        let Some((list, dependency)) = affected.next() else {
            return Ok(None);
        };
        if affected.next().is_some() || dependency.source.affected(&self.dirty) {
            return Ok(None);
        }
        let slot = &plan.slots[list];
        let Some(each) = &slot.each else {
            return Ok(None);
        };
        let site = *self.dirty.sites.first().unwrap();
        if slot.guard.is_some()
            || each.parent.is_some()
            || slot.site != 0
            || plan.sites[site].depth != 1
            || plan
                .slots
                .iter()
                .any(|s| s.each.as_ref().is_some_and(|e| e.parent == Some(list)))
            || each.columns.iter().any(|c| {
                c.guard.is_some()
                    || c.each.is_some()
                    || c.mount.is_some_and(|child| {
                        plan.sites[child].parent != 0 || !plan.sites[child].context.is_empty()
                    })
            })
        {
            return Ok(None);
        }
        let instance = self.dirty.instances.first().unwrap();
        let key = instance.1.clone();
        let Some(table) = self.rows.get(&list) else {
            return Ok(None);
        };
        let Some(prev) = table.keyed.get(&key).cloned() else {
            return Ok(None);
        };
        if !prev.mounted.contains(instance)
            || prev.recreated
            || prev
                .mounted
                .iter()
                .any(|k| self.instances.get(k).is_none_or(|i| i.restore_props))
        {
            return Ok(None);
        }
        let Some(Scalar::Int(index)) = prev.locals.last() else {
            return Ok(None);
        };
        let Some(index) = (*index as usize).checked_sub(table.page.map_or(0, |p| p.0)) else {
            return Ok(None);
        };
        if table.order.get(index) != Some(&key) {
            return Ok(None);
        }
        // No structural or parent input can change here. Keep dirtiness until
        // publication so further events cannot overwrite an earlier row delta.
        if !publish {
            return Ok(Some(Patch::default()));
        }
        let mut delta = Delta {
            base: table.revision,
            revision: self.serial,
            len: table.order.len(),
            ..Default::default()
        };
        let snapshot_bytes = table.snapshot_bytes;
        let mut row = (*prev).clone();
        let mut changed = Cells::new();
        for (j, v) in self
            .evaluate(&each.columns, &row, &row.locals)?
            .into_iter()
            .enumerate()
        {
            row.flags[j] = matches!(v, Scalar::Bool(true));
            let name = format!("v{j}");
            let text = v.text();
            if row.cells.get(&name) != Some(&text) {
                Arc::make_mut(&mut row.cells).insert(name.clone(), text.clone());
                changed.insert(name, text);
            }
        }
        row.bytes = row_bytes(&row.cells)?;
        // A fixed schema saves the same number of bytes on every version of
        // this row. Both snapshot formats escape the values identically.
        let Some(size) = snapshot_bytes
            .checked_sub(prev.bytes)
            .and_then(|b| b.checked_add(row.bytes))
            .filter(|&n| n <= crate::MAX_BYTES)
        else {
            return Ok(None);
        };
        let mut patch = Patch::default();
        if !changed.is_empty() {
            delta.columns.push((index, key.clone(), changed));
            let raw = json(&delta)?;
            if raw.len() > crate::MAX_BYTES {
                return Ok(None);
            }
            self.profile.record(|p| {
                p.list_deltas += 1;
                p.encoded_bytes += raw.len()
            });
            patch.entries.push((list, Value::String(raw)));
            let table = self.rows.get_mut(&list).unwrap();
            table.snapshot_bytes = size;
            table.keyed.insert(key, Arc::new(row));
            table.revision = self.serial;
        }
        self.profile.record(|p| {
            p.instance_visits += 1;
            p.rows += 1;
            p.reused_rows += delta.len - 1
        });
        self.dirty = Changes::default();
        Ok(Some(patch))
    }
}

impl Delta {
    fn structural(&self) -> bool {
        !(self.insert.is_empty() && self.moves.is_empty() && self.remove.is_empty())
    }
    fn reorder(&self, rows: &[Cells]) -> Result<Vec<Cells>> {
        let mut indexes = BTreeMap::new();
        for (i, row) in rows.iter().enumerate() {
            let key = row.get("rvKey").ok_or(Error::Closed)?;
            if key.is_empty() || indexes.insert(key, i).is_some() {
                return Err(error("Invalid list keys"));
            }
        }
        let mut ordered: Vec<_> = rows.iter().map(Some).collect();
        for key in &self.remove {
            let i = indexes.remove(key).ok_or(Error::Closed)?;
            ordered[i] = None;
        }
        let len = indexes.len() + self.insert.len();
        for (_, key) in &self.moves {
            let i = *indexes.get(key).ok_or(Error::Closed)?;
            ordered[i] = None;
        }
        if ordered.iter().skip(len).any(Option::is_some) {
            return Err(error("Incomplete list moves"));
        }
        ordered.resize(len, None);
        for (i, key) in &self.moves {
            let source = indexes.remove(key).ok_or(Error::Closed)?;
            if ordered
                .get_mut(*i)
                .ok_or(Error::Closed)?
                .replace(&rows[source])
                .is_some()
            {
                return Err(error("Duplicate list position"));
            }
        }
        for (i, row) in &self.insert {
            if ordered
                .get_mut(*i)
                .ok_or(Error::Closed)?
                .replace(row)
                .is_some()
            {
                return Err(error("Duplicate list insertion"));
            }
        }
        let mut keys = BTreeSet::new();
        ordered
            .into_iter()
            .map(|entry| {
                let row = entry.ok_or(Error::Closed)?;
                let key = row.get("rvKey").ok_or(Error::Closed)?;
                if key.is_empty() || !keys.insert(key) {
                    return Err(error("Duplicate list key"));
                }
                Ok(row.clone())
            })
            .collect()
    }
}

fn validate_columns<'a>(
    delta: &Delta,
    get: impl Fn(usize) -> Option<&'a Cells>,
) -> Result<Vec<usize>> {
    let mut changed = BTreeSet::new();
    for (i, key, values) in &delta.columns {
        let row = get(*i).ok_or(Error::Closed)?;
        if !changed.insert(*i)
            || row.get("rvKey") != Some(key)
            || values
                .keys()
                .any(|k| !k.starts_with('v') || !row.contains_key(k))
        {
            return Err(error("Invalid list column update"));
        }
    }
    Ok(changed.into_iter().collect())
}
/// A changed order requires structural planning. Otherwise the returned indices
/// identify the only rows whose columns changed. Validate before mutating.
pub fn apply(raw: &str, revision: &mut u64, rows: &mut Vec<Cells>) -> Result<Option<Vec<usize>>> {
    let delta: Delta = serde_json::from_str(raw).map_err(|e| error(&e.to_string()))?;
    if *revision != delta.base || delta.revision <= delta.base || rows.len() != delta.len {
        return Err(error("Stale native list delta"));
    }
    let mut reordered = delta
        .structural()
        .then(|| delta.reorder(rows))
        .transpose()?;
    let target = reordered.as_mut().unwrap_or(rows);
    let changed = validate_columns(&delta, |i| target.get(i))?;
    for (i, _, values) in delta.columns {
        target[i].extend(values);
    }
    *revision = delta.revision;
    if let Some(new_rows) = reordered {
        *rows = new_rows;
        Ok(None)
    } else {
        Ok(Some(changed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_changes_use_absolute_scene_indices() {
        let mut rows = ListRows::page(r#"[999999,1000000,[{"rvKey":"a","v0":"0"}]]"#).unwrap();
        assert_eq!(rows.len(), 1000000);
        assert!(rows.get(0).is_none());
        assert!(rows.covers(999999, 1000000));
        assert!(!rows.covers(999998, 1000000));
        let mut rev = 0;
        let update = r#"{"base":0,"revision":1,"len":1,"columns":[[0,"a",{"v0":"1"}]]}"#;
        assert_eq!(rows.patch(update, &mut rev).unwrap(), Some(vec![999999]));
        assert_eq!(rows[999999]["v0"], "1");
        assert!(rows.patch(update, &mut rev).is_err());
        assert!(ListRows::page("[2,1,[]]").is_err());
    }
    #[test]
    fn packed_bindings_decode_only_touched_rows_and_preserve_edits_on_reorder() {
        let mut rows =
            ListRows::packed("![\"rvKey\",\"v0\"]\n[\"a\",\"一\"]\n[\"b\",\"two\"]\n".into())
                .unwrap();
        let mut rev = 0;
        let update = r#"{"base":0,"revision":1,"len":2,"columns":[[1,"b",{"v0":"updated"}]]}"#;
        assert_eq!(rows.patch(update, &mut rev).unwrap(), Some(vec![1]));
        assert!(rows.packed.as_ref().unwrap().rows[0].1.get().is_none());
        assert_eq!(rows[1]["v0"], "updated");
        assert!(rows.patch(update, &mut rev).is_err());
        let bad = r#"{"base":1,"revision":2,"len":2,"columns":[[1,"b",{"v0":"lost"}],[0,"bad",{"v0":"bad"}]]}"#;
        assert!(rows.patch(bad, &mut rev).is_err());
        assert_eq!(rev, 1);
        let swap = r#"{"base":1,"revision":2,"len":2,"moves":[[0,"b"],[1,"a"]]}"#;
        assert_eq!(rows.patch(swap, &mut rev).unwrap(), None);
        assert_eq!((&rows[0]["v0"][..], &rows[1]["v0"][..]), ("updated", "一"));
        assert!(ListRows::packed("![\"rvKey\"]\n[\"ok\"]\n[42]".into()).is_err());
    }
    #[test]
    fn large_json_releases_spare_capacity_without_truncating() {
        let value = "x".repeat(crate::MAX_BYTES / 2 + 1);
        let raw = json(&value).unwrap();
        assert_eq!(raw.len(), value.len() + 2);
        assert!(raw.capacity() < crate::MAX_BYTES);
        assert_eq!(serde_json::from_str::<String>(&raw).unwrap(), value);
    }

    fn table(order: &[&str]) -> Table {
        let mut out = Table::default();
        for &key in order {
            let cells = Cells::from([
                ("rvKey".into(), key.to_owned()),
                ("v0".into(), "中\\\n".repeat(48)),
                ("v1".into(), "0".into()),
            ]);
            let bytes = row_bytes(&cells).unwrap();
            assert_eq!(bytes, json(&cells).unwrap().len());
            out.keyed.insert(
                key.into(),
                Arc::new(Row {
                    cells: Arc::new(cells),
                    bytes,
                    ..Default::default()
                }),
            );
            out.order.push(key.into());
        }
        out
    }
    #[test]
    fn shared_schema_preserves_escapes_and_rejects_corruption() {
        let t = table(&["abc", "def"]);
        let raw = compact(&t, compact_size(&t).unwrap()).unwrap();
        assert_eq!(unpack_window(&raw).unwrap(), snapshot(&t));
        assert!(unpack_window(&(raw + "[]")).is_err());
        assert!(unpack_window("![\"rvKey\",\"rvKey\"]").is_err());
    }
    fn snapshot(t: &Table) -> Vec<Cells> {
        t.order
            .iter()
            .map(|key| (*t.keyed[key].cells).clone())
            .collect()
    }
    #[test]
    fn edits_reorder_delete_and_insert_are_relative_to_last_publication() {
        let original = table(&["a", "b", "c", "d"]);
        let mut rows = snapshot(&original);
        let mut revision = 0;
        let mut next = table(&["c", "a", "d", "e"]);
        Arc::make_mut(
            &mut Arc::get_mut(next.keyed.get_mut("c").unwrap())
                .unwrap()
                .cells,
        )
        .insert("v1".into(), "1".into());
        let raw = next
            .encode(Some(&original), 7, true, false)
            .unwrap()
            .unwrap();
        assert!(raw.starts_with('{'));
        assert_eq!(apply(&raw, &mut revision, &mut rows).unwrap(), None);
        assert_eq!(rows, snapshot(&next));
        assert_eq!(revision, 7);
        assert!(apply(&raw, &mut revision, &mut rows).is_err());
        let mut last = table(&["c", "a", "d", "e"]);
        let raw = last.encode(Some(&next), 12, true, false).unwrap().unwrap();
        assert!(!raw.contains("v0"));
        assert_eq!(
            apply(&raw, &mut revision, &mut rows).unwrap(),
            Some(vec![0])
        );
        assert_eq!(rows, snapshot(&last));
        assert_eq!(
            table(&["c", "a", "d", "e"])
                .encode(Some(&last), 13, true, false)
                .unwrap(),
            None
        );
        assert_eq!(
            Table::default()
                .encode(Some(&last), 14, true, false)
                .unwrap()
                .as_deref(),
            Some("[]")
        );
    }
    #[test]
    fn reject_wrong_base_duplicate_move_and_late_bad_cell_atomically() {
        let original = snapshot(&table(&["a", "b"]));
        for raw in [
            r#"{"base":2,"revision":4,"len":2,"moves":[[0,"b"],[1,"b"]]}"#,
            r#"{"base":2,"revision":4,"len":2,"columns":[[0,"a",{"v1":"new"}],[1,"z",{"v1":"bad"}]]}"#,
            r#"{"base":2,"revision":4,"len":2,"columns":[[1,"b",{"rvKey":"x"}]]}"#,
            r#"{"base":2,"revision":4,"len":2,"remove":["b"],"insert":[[1,{"rvKey":"a"}]]}"#,
            r#"{"base":2,"revision":4,"len":1,"remove":["a"]}"#,
            r#"{"base":1,"revision":4,"len":2}"#,
        ] {
            let mut rows = original.clone();
            let mut revision = 2;
            assert!(apply(raw, &mut revision, &mut rows).is_err(), "{raw}");
            assert_eq!(revision, 2);
            assert_eq!(rows, original);
        }
    }
    #[test]
    fn native_flat_snapshot_uses_shared_schema_without_experimental_switch() {
        let keys: Vec<_> = (0..100_000).map(|n| n.to_string()).collect();
        let mut rows = Table::default();
        for key in keys {
            let cells = Cells::from([
                ("rvKey".into(), key.clone()),
                ("v0".into(), format!("item-{key:0>6}.txt")),
                ("v1".into(), key.clone()),
            ]);
            let bytes = row_bytes(&cells).unwrap();
            rows.order.push(key.clone());
            rows.keyed.insert(
                key,
                Arc::new(Row {
                    cells: Arc::new(cells),
                    bytes,
                    ..Default::default()
                }),
            );
        }
        assert_eq!(rows.encode(None, 1, false, false), Err(Error::Busy));
        let raw = rows.encode(None, 1, false, true).unwrap().unwrap();
        assert!(raw.len() <= crate::MAX_BYTES);
        assert_eq!(unpack_window(&raw).unwrap().len(), 100_000);
    }
    #[test]
    fn list_growth_cannot_bypass_snapshot_limit() {
        let mut next = table(&["a", "b"]);
        Arc::get_mut(next.keyed.get_mut("a").unwrap())
            .unwrap()
            .bytes = crate::MAX_BYTES;
        assert_eq!(
            next.encode(Some(&table(&["a"])), 2, true, false),
            Err(Error::Busy)
        );
    }
}
