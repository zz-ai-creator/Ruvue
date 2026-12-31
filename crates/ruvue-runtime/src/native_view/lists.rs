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
    // One insertion or deletion shifts a stable suffix implicitly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    splice: Option<usize>,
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
        if self.order.len().abs_diff(old.order.len()) == 1 {
            let adding = self.order.len() > old.order.len();
            let (long, short) = if adding { (self, old) } else { (old, self) };
            let at = long
                .order
                .iter()
                .zip(&short.order)
                .take_while(|(a, b)| a == b)
                .count();
            let key = &long.order[at];
            if !short.keyed.contains_key(key)
                && short.order.iter().enumerate().all(|(i, k)| {
                    let row = &short.keyed[k];
                    long.order[i + usize::from(i >= at)] == *k
                        && long.keyed.get(k).is_some_and(|other| {
                            row.born == other.born && Arc::ptr_eq(&row.cells, &other.cells)
                        })
                })
            {
                changes.splice = Some(at);
                if adding {
                    changes.insert.push((at, (*self.keyed[key].cells).clone()));
                } else {
                    changes.remove.push(key.clone());
                }
                return Some(changes);
            }
        }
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
    // A bare string field and its single-part interpolation have identical
    // text. Guarded, computed and non-string outputs still use evaluate().
    fn string_locals(slots: &[Slot]) -> Option<Vec<usize>> {
        slots
            .iter()
            .map(|slot| {
                if slot.guard.is_some() || slot.ty != Type::String {
                    return None;
                }
                let expr = match &slot.expr {
                    Expr::Text(parts) if parts.len() == 1 => &parts[0],
                    expr => expr,
                };
                match expr {
                    Expr::Local(index, Type::String) => Some(*index),
                    _ => None,
                }
            })
            .collect()
    }

    // A root Vec may be mutated anywhere in user code. Check every key and
    // local against the last publication, but keep the table and unchanged
    // rows in place. Structural edits still go through the normal reconciler.
    fn stable_source_patch(
        &mut self,
        list: usize,
        publish: bool,
        mixed: bool,
    ) -> Result<Option<Patch>> {
        let plan = self.plan.clone();
        let slot = &plan.slots[list];
        let Some(each) = &slot.each else {
            return Ok(None);
        };
        let ListSource::Field(field) = each.source else {
            return Ok(None);
        };
        if slot.site != 0
            || slot.guard.is_some()
            || each.parent.is_some()
            || each.parent_guard.is_some()
            || self.demand.is_some()
            || (!publish
                && (plan.events.values().any(|e| e.list == Some(list))
                    || each.columns.iter().any(|c| c.write.is_some())))
            || each
                .columns
                .iter()
                .any(|c| c.site != 0 || c.mount.is_some() || c.each.is_some())
            || plan
                .slots
                .iter()
                .any(|s| s.each.as_ref().is_some_and(|e| e.parent == Some(list)))
        {
            return Ok(None);
        }
        let Some(table) = self.rows.get(&list) else {
            return Ok(None);
        };
        let root = self.key(0, &Row::default())?;
        let instance = self.instances.get_mut(&root).ok_or(Error::Closed)?;
        if table.page.is_some() {
            return Ok(None);
        }
        let len = table.order.len();
        // An arbitrary Rust action can write any element. Compare plain
        // borrowed fields, then materialize only the changed rows.
        let sparse = if len >= 8 && Self::string_locals(&each.columns).is_some() {
            let mut locals = table.order.iter().map(|k| {
                let row = &table.keyed[k];
                if row.recreated {
                    &[][..]
                } else {
                    row.locals.as_slice()
                }
            });
            instance.component.sparse_rows(field, each.key, &mut locals)
        } else {
            None
        };
        // Only a complete comparison proves that the pending publication is
        // clean. The legacy intermediate loop below compares keys alone.
        let unchanged = sparse.as_ref().is_some_and(Vec::is_empty);
        let mut windows = BTreeMap::new();
        let (source, edits) = if let Some(edits) = sparse {
            if publish {
                for &i in &edits {
                    if i >= len {
                        return Ok(None);
                    }
                    let Some((n, Scalar::Rows(one))) =
                        instance
                            .component
                            .window_rows(field, each.key, i..i + 1, false)?
                    else {
                        return Ok(None);
                    };
                    let prev = &table.keyed[&table.order[i]];
                    if n != len
                        || one.len() != 1
                        || prev.locals.len() != one[0].len() + 1
                        || prev.locals.get(each.key) != one[0].get(each.key)
                        || windows.insert(i, one).is_some()
                    {
                        return Ok(None);
                    }
                }
            }
            (None, edits)
        } else {
            if mixed {
                return Ok(None);
            }
            let Scalar::Rows(source) = instance.cached_value(field)? else {
                return Ok(None);
            };
            if len != source.len() {
                return Ok(None);
            }
            let mut edits = Vec::new();
            for (i, (columns, key)) in source.iter().zip(&table.order).enumerate() {
                let prev = &table.keyed[key];
                let Some(id) = columns.get(each.key) else {
                    return Ok(None);
                };
                if prev.locals.len() != columns.len() + 1
                    || prev.locals.get(each.key) != Some(id)
                    || matches!(id, Scalar::F32(_) | Scalar::F64(_))
                    || prev.recreated
                {
                    return Ok(None);
                }
                if publish && prev.locals[..columns.len()] != columns[..] {
                    edits.push(i);
                }
            }
            (Some(source), edits)
        };
        let input_at = |i: usize| -> &[Scalar] {
            match source {
                Some(all) => &all[i],
                None => &windows[&i][0],
            }
        };
        // Intermediate settlements still check removals, moves and key reuse.
        // Without row-scoped actions there is no reader of the new locals until
        // publication. Keep the dirty source and only project the last write.
        if !publish && !unchanged {
            return Ok(Some(Patch::default()));
        }
        let mut delta = Delta {
            base: table.revision,
            revision: self.serial,
            len,
            ..Default::default()
        };
        let mut bytes = table.snapshot_bytes;
        let mut evaluated = 0;
        if edits.is_empty() {
            self.profile.record(|p| {
                p.instance_visits += 1;
                p.reused_rows += delta.len;
            });
            self.dirty = Changes::default();
            return Ok(Some(Patch::default()));
        }
        let names = (0..each.columns.len())
            .map(|j| format!("v{j}"))
            .collect::<Vec<_>>();
        let mut record = |i: usize, key: &String, row: &mut Row, changed: Cells| -> Result<()> {
            if !changed.is_empty() {
                let size = row_bytes(&row.cells)?;
                bytes = bytes - row.bytes + size;
                row.bytes = size;
                delta.columns.push((i, key.clone(), changed));
            }
            Ok(())
        };
        if let Some(locals) = Self::string_locals(&each.columns) {
            // Check the complete batch before mutating retained rows. An absent
            // value or an index local must take the normal expression path.
            if edits.iter().any(|&i| {
                locals
                    .iter()
                    .any(|&k| !matches!(input_at(i).get(k), Some(Scalar::String(_))))
            }) {
                return Ok(None);
            }
            let table = self.rows.get_mut(&list).unwrap();
            for i in edits {
                let key = &table.order[i];
                let row = Arc::make_mut(table.keyed.get_mut(key).unwrap());
                let input = input_at(i);
                let project = !self.deps[list].columns.same_inputs(&row.locals, input);
                for (prev, next) in row.locals.iter_mut().zip(input) {
                    if prev != next {
                        match (prev, next) {
                            (Scalar::String(old), Scalar::String(new)) => old.clone_from(new),
                            (old, new) => old.clone_from(new),
                        }
                    }
                }
                if !project {
                    continue;
                }
                evaluated += 1;
                let mut changed = Cells::new();
                for (&k, name) in locals.iter().zip(&names) {
                    let Scalar::String(text) = &input[k] else {
                        unreachable!()
                    };
                    if row.cells.get(name) != Some(text) {
                        let cells = Arc::make_mut(&mut row.cells);
                        cells.get_mut(name).ok_or(Error::Closed)?.clone_from(text);
                        changed.insert(name.clone(), text.clone());
                    }
                }
                record(i, key, row, changed)?;
            }
        } else {
            let pending = edits
                .into_iter()
                .map(|i| {
                    let mut locals = Vec::with_capacity(input_at(i).len() + 1);
                    locals.extend_from_slice(input_at(i));
                    locals.push(Scalar::Int(i as i32));
                    (i, locals)
                })
                .collect::<Vec<_>>();
            for (i, locals) in pending {
                let table = &self.rows[&list];
                let key = &table.order[i];
                let prev = &table.keyed[key];
                let values = if self.deps[list].columns.same_inputs(&prev.locals, &locals) {
                    None
                } else {
                    let row = prev.clone();
                    Some(self.evaluate(&each.columns, &row, &locals)?)
                };
                let table = self.rows.get_mut(&list).unwrap();
                let key = &table.order[i];
                let row = Arc::make_mut(table.keyed.get_mut(key).unwrap());
                row.locals = locals;
                let Some(values) = values else { continue };
                evaluated += 1;
                let mut changed = Cells::new();
                for (j, v) in values.into_iter().enumerate() {
                    row.flags[j] = matches!(v, Scalar::Bool(true));
                    let name = &names[j];
                    let text = v.text();
                    if row.cells.get(name) != Some(&text) {
                        Arc::make_mut(&mut row.cells).insert(name.clone(), text.clone());
                        changed.insert(name.clone(), text);
                    }
                }
                record(i, key, row, changed)?;
            }
        }
        let mut patch = Patch::default();
        if !delta.columns.is_empty() {
            let table = self.rows.get_mut(&list).unwrap();
            let raw = json(&delta)?;
            let raw = if bytes <= crate::MAX_BYTES && raw.len() < bytes {
                table.revision = self.serial;
                table.snapshot_bytes = bytes;
                raw
            } else {
                table
                    .encode(None, self.serial, false, true)?
                    .ok_or(Error::Closed)?
            };
            self.profile.record(|p| {
                p.encoded_bytes += raw.len();
                p.list_deltas += usize::from(raw.starts_with('{'));
                p.list_snapshots += usize::from(!raw.starts_with('{'));
            });
            patch.entries.push((list, Value::String(raw)));
        }
        self.profile.record(|p| {
            p.instance_visits += 1;
            p.rows += evaluated;
            p.reused_rows += delta.len - evaluated;
        });
        self.dirty = Changes::default();
        Ok(Some(patch))
    }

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
        if affected.next().is_some() {
            // Preserve the normal evaluation order. Only a final root list
            // with independent scalar siblings can publish in place here.
            let Some((tail, siblings)) = plan.slots.split_last() else {
                return Ok(None);
            };
            let index = siblings.len();
            if tail.each.is_none()
                || !self.hooks.is_empty()
                || self.instances.len() != 1
                || !self.deps[index].source.affected(&self.dirty)
                || self.deps[index].columns.affected(&self.dirty)
                || siblings.iter().any(|s| {
                    s.site != 0
                        || s.guard.is_some()
                        || s.mount.is_some()
                        || s.each.is_some()
                        || !matches!(s.ty, Type::Bool | Type::Int | Type::String)
                })
            {
                return Ok(None);
            }
            let values = self.evaluate(siblings, &Row::default(), &[])?;
            let Some(mut patch) = self.stable_source_patch(index, publish, true)? else {
                return Ok(None);
            };
            let list_entry = patch.entries.pop();
            // Input drafts may already have changed Mirror even when the
            // handler restored the previous value. Let Mirror do the filtering.
            for (i, v) in values.into_iter().enumerate() {
                patch.entries.push((i, output(v.clone())?));
                self.last[i] = v;
            }
            patch.entries.extend(list_entry);
            return Ok(Some(patch));
        }
        if dependency.source.affected(&self.dirty) {
            if dependency.columns.affected(&self.dirty) {
                return Ok(None);
            }
            return self.stable_source_patch(list, publish, false);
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
        self.splice.is_some()
            || !(self.insert.is_empty() && self.moves.is_empty() && self.remove.is_empty())
    }
    fn source<'a>(&'a self, rows: &'a [Cells], i: usize) -> &'a Cells {
        if i < rows.len() {
            &rows[i]
        } else {
            &self.insert[i - rows.len()].1
        }
    }
    fn reorder(&self, rows: &[Cells]) -> Result<Vec<usize>> {
        let mut indexes = BTreeMap::new();
        for (i, row) in rows.iter().enumerate() {
            let key = row.get("rvKey").ok_or(Error::Closed)?;
            if key.is_empty() || indexes.insert(key, i).is_some() {
                return Err(error("Invalid list keys"));
            }
        }
        let mut ordered: Vec<_> = (0..rows.len()).map(Some).collect();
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
                .replace(source)
                .is_some()
            {
                return Err(error("Duplicate list position"));
            }
        }
        for (offset, (i, _)) in self.insert.iter().enumerate() {
            if ordered
                .get_mut(*i)
                .ok_or(Error::Closed)?
                .replace(rows.len() + offset)
                .is_some()
            {
                return Err(error("Duplicate list insertion"));
            }
        }
        let mut keys = BTreeSet::new();
        ordered
            .into_iter()
            .map(|entry| {
                let source = entry.ok_or(Error::Closed)?;
                let row = self.source(rows, source);
                let key = row.get("rvKey").ok_or(Error::Closed)?;
                if key.is_empty() || !keys.insert(key) {
                    return Err(error("Duplicate list key"));
                }
                Ok(source)
            })
            .collect()
    }
}

fn validate_columns<'a>(
    delta: &Delta,
    get: impl Fn(usize) -> Option<&'a Cells>,
) -> Result<Vec<usize>> {
    // Worker deltas normally arrive in row order. Keep validation atomic
    // for arbitrary callers, without allocating a tree node for each update.
    let mut changed = Vec::with_capacity(delta.columns.len());
    for (i, key, values) in &delta.columns {
        let row = get(*i).ok_or(Error::Closed)?;
        changed.push(*i);
        if row.get("rvKey") != Some(key)
            || values
                .keys()
                .any(|k| !k.starts_with('v') || !row.contains_key(k))
        {
            return Err(error("Invalid list column update"));
        }
    }
    if !changed.is_sorted() {
        changed.sort_unstable();
    }
    if changed.windows(2).any(|w| w[0] == w[1]) {
        return Err(error("Invalid list column update"));
    }
    Ok(changed)
}
/// A changed order requires structural planning. Otherwise the returned indices
/// identify the only rows whose columns changed. Validate before mutating.
pub fn apply(raw: &str, revision: &mut u64, rows: &mut Vec<Cells>) -> Result<Option<Vec<usize>>> {
    let delta: Delta = serde_json::from_str(raw).map_err(|e| error(&e.to_string()))?;
    if *revision != delta.base || delta.revision <= delta.base || rows.len() != delta.len {
        return Err(error("Stale native list delta"));
    }
    if let Some(at) = delta.splice {
        // Validate the complete operation before moving any owned cells.
        if !delta.columns.is_empty() || !delta.moves.is_empty() {
            return Err(Error::Closed);
        }
        let mut keys = BTreeSet::new();
        for row in rows.iter() {
            let key = row.get("rvKey").ok_or(Error::Closed)?;
            if key.is_empty() || !keys.insert(key) {
                return Err(Error::Closed);
            }
        }
        match (delta.insert.as_slice(), delta.remove.as_slice()) {
            ([(i, row)], [])
                if *i == at
                    && at <= rows.len()
                    && row
                        .get("rvKey")
                        .is_some_and(|k| !k.is_empty() && !keys.contains(k)) =>
            {
                rows.insert(at, delta.insert.into_iter().next().unwrap().1);
            }
            ([], [key]) if rows.get(at).and_then(|r| r.get("rvKey")) == Some(key) => {
                rows.remove(at);
            }
            _ => return Err(Error::Closed),
        }
        *revision = delta.revision;
        return Ok(None);
    }
    let order = delta
        .structural()
        .then(|| delta.reorder(rows))
        .transpose()?;
    let changed = validate_columns(&delta, |i| match &order {
        Some(order) => order.get(i).map(|&source| delta.source(rows, source)),
        None => rows.get(i),
    })?;
    // The permutation and all updates are now validated. Each source
    // appears at most once, so transfer its map instead of cloning strings.
    let structural = order.is_some();
    if let Some(order) = order {
        let mut inserted = delta.insert;
        *rows = order
            .into_iter()
            .map(|i| {
                let len = rows.len();
                if i < len {
                    std::mem::take(&mut rows[i])
                } else {
                    std::mem::take(&mut inserted[i - len].1)
                }
            })
            .collect();
    }
    for (i, _, values) in delta.columns {
        rows[i].extend(values);
    }
    *revision = delta.revision;
    Ok((!structural).then_some(changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn column_changes_validate_before_mutation_and_return_sorted_indices() {
        let mut rows = vec![
            Cells::from([("rvKey".into(), "a".into()), ("v0".into(), "A".into())]),
            Cells::from([("rvKey".into(), "b".into()), ("v0".into(), "B".into())]),
        ];
        let initial = rows.clone();
        let mut rev = 0;
        for invalid in [
            r#"[[1,"b",{"v0":"x"}],[0,"a",{"v0":"y"}],[1,"b",{"v0":"z"}]]"#,
            r#"[[0,"a",{"v0":"x"}],[1,"wrong",{"v0":"y"}]]"#,
            r#"[[0,"a",{"v0":"x"}],[1,"b",{"v1":"y"}]]"#,
        ] {
            let raw = format!(r#"{{"base":0,"revision":1,"len":2,"columns":{invalid}}}"#);
            assert!(apply(&raw, &mut rev, &mut rows).is_err());
            assert_eq!(rev, 0);
            assert_eq!(rows, initial);
        }
        let raw =
            r#"{"base":0,"revision":1,"len":2,"columns":[[1,"b",{"v0":"新"}],[0,"a",{"v0":"A"}]]}"#;
        assert_eq!(apply(raw, &mut rev, &mut rows).unwrap(), Some(vec![0, 1]));
        assert_eq!(rows[1]["v0"], "新");
        assert_eq!(rev, 1);
    }
    #[test]
    fn stable_splice_moves_owned_cells_and_rejects_invalid_batches() {
        let mut rev = 0;
        let mut rows: Vec<Cells> =
            serde_json::from_str(r#"[{"rvKey":"a"},{"rvKey":"b"}]"#).unwrap();
        let ptr = rows[1]["rvKey"].as_ptr();
        for invalid in [
            r#""insert":[[1,{"rvKey":"a"}]]"#,
            r#""remove":["a"]"#,
            r#""remove":["b"],"moves":[[0,"a"]]"#,
            r#""remove":["b"],"columns":[[0,"a",{}]]"#,
        ] {
            let raw = format!(r#"{{"base":0,"revision":1,"len":2,"splice":1,{invalid}}}"#);
            assert!(apply(&raw, &mut rev, &mut rows).is_err());
            assert_eq!((rev, rows.len()), (0, 2));
        }
        let add = r#"{"base":0,"revision":1,"len":2,"splice":1,"insert":[[1,{"rvKey":"x"}]]}"#;
        assert_eq!(apply(add, &mut rev, &mut rows).unwrap(), None);
        assert!(apply(add, &mut rev, &mut rows).is_err());
        assert_eq!(ptr, rows[2]["rvKey"].as_ptr());
        let del = r#"{"base":1,"revision":2,"len":3,"splice":1,"remove":["x"]}"#;
        assert_eq!(apply(del, &mut rev, &mut rows).unwrap(), None);
        assert_eq!(ptr, rows[1]["rvKey"].as_ptr());
    }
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
    fn stable_suffix_uses_one_edit_and_recreated_keys_do_not() {
        let old = table(&["a", "b", "c"]);
        for (at, keys) in [
            ["x", "a", "b", "c"],
            ["a", "x", "b", "c"],
            ["a", "b", "x", "c"],
            ["a", "b", "c", "x"],
        ]
        .into_iter()
        .enumerate()
        {
            let mut new = table(&keys);
            for (key, row) in &old.keyed {
                new.keyed.insert(key.clone(), row.clone());
            }
            for (from, to) in [(&old, &new), (&new, &old)] {
                let delta = to.difference(from, 1).unwrap();
                assert_eq!(delta.splice, Some(at));
                assert!(delta.moves.is_empty());
                let mut rows = snapshot(from);
                let mut rev = 0;
                apply(&json(&delta).unwrap(), &mut rev, &mut rows).unwrap();
                assert_eq!(rows, snapshot(to));
            }
            Arc::make_mut(new.keyed.get_mut("b").unwrap()).born += 1;
            assert!(new.difference(&old, 1).is_none());
        }
    }
    #[test]
    fn edits_reorder_delete_and_insert_are_relative_to_last_publication() {
        let original = table(&["a", "b", "c", "d"]);
        let mut rows = snapshot(&original);
        let mut revision = 0;
        let original_key = rows[2]["rvKey"].as_ptr();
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
        assert_eq!(original_key, rows[0]["rvKey"].as_ptr());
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
