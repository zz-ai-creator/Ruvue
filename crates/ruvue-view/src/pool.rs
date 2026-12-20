//! Immutable template DAG. Only a document owns its pool. Mount keys, parent
//! indices, parameters and event destinations belong to occurrences.
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Block {
    pub payload: usize,
    pub children: Vec<usize>,
}

#[derive(Debug)]
pub struct Pool<T> {
    pub payloads: Vec<T>,
    pub blocks: Vec<Block>,
    /// One flat payload sequence per repeated subtree, plus singletons.
    pub templates: Vec<Vec<usize>>,
    /// One index per occurrence of a complete template, in document order.
    pub instances: Vec<usize>,
}

impl<T: Ord> Pool<T> {
    /// Parents precede children in both the native and validated wire trees.
    /// Build bottom up without recursion, including very deep input documents.
    pub fn build(nodes: impl Iterator<Item = (Option<usize>, T)>) -> Self {
        let mut payloads = BTreeMap::new();
        let mut rows = Vec::new();
        for (parent, value) in nodes {
            let next = payloads.len();
            let payload = *payloads.entry(value).or_insert(next);
            rows.push((parent, payload));
        }
        let mut ordered: Vec<_> = payloads.into_iter().collect();
        ordered.sort_unstable_by_key(|e| e.1);
        // Wire rows need only be parent-before-child. A nonpreorder or
        // interleaved subtree cannot be replaced by one contiguous occurrence.
        let mut sizes = vec![1usize; rows.len()];
        let mut ends: Vec<usize> = (1..=rows.len()).collect();
        let mut ordered_tree = vec![true; rows.len()];
        for (i, (parent, _)) in rows.iter().enumerate().rev() {
            if let Some(p) = *parent {
                sizes[p] += sizes[i];
                if ends[i] - i != sizes[i] || !ordered_tree[i] {
                    ordered_tree[p] = false;
                }
                ends[p] = ends[p].max(ends[i]);
            }
        }
        let mut children = vec![Vec::new(); rows.len()];
        let mut instances = vec![0; rows.len()];
        let mut ids = BTreeMap::new();
        for (i, (parent, payload)) in rows.into_iter().enumerate().rev() {
            let mut edges = std::mem::take(&mut children[i]);
            edges.reverse();
            let next = ids.len();
            let block = *ids.entry((payload, edges)).or_insert(next);
            instances[i] = block;
            if let Some(p) = parent {
                children[p].push(block);
            }
        }
        let mut blocks: Vec<_> = ids.into_iter().collect();
        blocks.sort_unstable_by_key(|e| e.1);
        let blocks: Vec<_> = blocks
            .into_iter()
            .map(|((payload, children), _)| Block { payload, children })
            .collect();
        let mut counts = vec![0usize; blocks.len()];
        for &id in &instances {
            counts[id] += 1;
        }
        let mut templates = Vec::new();
        let mut occurrences = Vec::new();
        let mut seen = BTreeMap::new();
        let mut i = 0;
        while i < instances.len() {
            let id = instances[i];
            let whole =
                counts[id] > 1 && sizes[i] > 1 && ordered_tree[i] && ends[i] - i == sizes[i];
            let key = if whole {
                (true, id)
            } else {
                (false, blocks[id].payload)
            };
            let index = *seen.entry(key).or_insert_with(|| {
                let mut sequence = Vec::new();
                let mut work = vec![id];
                while let Some(b) = work.pop() {
                    sequence.push(blocks[b].payload);
                    if whole {
                        work.extend(blocks[b].children.iter().rev().copied());
                    }
                }
                templates.push(sequence);
                templates.len() - 1
            });
            occurrences.push(index);
            i += templates[index].len();
        }
        Self {
            payloads: ordered.into_iter().map(|e| e.0).collect(),
            blocks,
            templates,
            instances: occurrences,
        }
    }
    pub fn slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.instances
            .iter()
            .flat_map(|&id| self.templates[id].iter().copied())
    }
}

#[test]
fn ordered_children_and_instance_slots() {
    let pool = Pool::build(
        [
            (None, "root"),
            (Some(0), "row"),
            (Some(1), "a"),
            (Some(1), "b"),
            (Some(0), "row"),
            (Some(4), "a"),
            (Some(4), "b"),
            (Some(0), "row"),
            (Some(7), "b"),
            (Some(7), "a"),
        ]
        .into_iter(),
    );
    assert_eq!(pool.instances[1], pool.instances[2]);
    assert_ne!(pool.instances[1], pool.instances[3]);
    assert_eq!(pool.blocks.len(), 5);
    assert_eq!(pool.templates[pool.instances[1]], [1, 2, 3]);
    assert_eq!(
        pool.slots().collect::<Vec<_>>(),
        [0, 1, 2, 3, 1, 2, 3, 1, 3, 2]
    );
}

/// Find shared starts of ordered property lists. A prefix ends at the first
/// mismatch: shorthand and longhand writes must keep their original order.
/// Of the two neighbours in lexical order, at least one contains the longest
/// matching prefix. Split adjacent pairs only if both can reuse the base.
pub fn bases<T: Ord>(rows: &[Vec<T>]) -> Vec<usize> {
    let mut order: Vec<_> = (0..rows.len()).collect();
    order.sort_unstable_by_key(|&i| &rows[i]);
    let mut lengths = vec![0; rows.len()];
    let mut i = 0;
    while i + 1 < order.len() {
        let a = &rows[order[i]];
        let b = &rows[order[i + 1]];
        let common = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        if common < 2 {
            i += 1;
            continue;
        }
        while i < order.len() && rows[order[i]].starts_with(&a[..common]) {
            lengths[order[i]] = common;
            i += 1;
        }
    }
    lengths
}

#[test]
fn keep_property_order_and_absent_keys() {
    assert_eq!(
        bases(&[vec![1, 2, 3], vec![], vec![1, 2, 4], vec![2, 1], vec![1, 2]]),
        [2, 0, 2, 0, 2]
    );
}

#[test]
fn interleaved_wire_rows_keep_their_original_addresses() {
    let pool = Pool::build(
        [
            (None, "root"),
            (Some(0), "r"),
            (Some(0), "r"),
            (Some(1), "c"),
            (Some(2), "c"),
        ]
        .into_iter(),
    );
    assert_eq!(pool.slots().collect::<Vec<_>>(), [0, 1, 1, 2, 2]);
}
