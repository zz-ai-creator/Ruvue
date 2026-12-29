use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(usize, Option<Rc<(String, u64)>>);

include!("../src/emit/mount_table.inc");

#[test]
fn dense_handles_survive_holes_and_keyed_fallback() {
    let keys: Vec<_> = (0..48).map(|i| Key(i, None)).collect();
    let mut table = MountTable::for_order(keys.iter());
    let mut reference = BTreeMap::new();
    assert!(matches!(table, MountTable::Indexed { .. }));
    assert!(table.is_empty());
    for k in keys.iter().cloned() {
        reference.insert(k.clone(), k.0);
        table.insert(k.clone(), k.0);
    }
    for i in [0, 18, 47, 18] {
        assert_eq!(table.remove(&keys[i]), reference.remove(&keys[i]));
    }
    assert!(table.iter().eq(reference.iter()));
    assert_eq!(table.len(), reference.len());
    assert!(table.contains_key(&keys[9]));
    *table.get_mut(&keys[9]).unwrap() += 1;
    reference.insert(keys[9].clone(), 10);
    assert_eq!(table[&keys[9]], 10);
    for k in [
        keys[0].clone(),
        keys[9].clone(),
        Key(9, Some(Rc::new((String::new(), 1)))),
        Key(9, Some(Rc::new(("1:a".into(), 0)))),
        Key(9, Some(Rc::new(("1:a".into(), 1)))),
    ] {
        assert_eq!(table.get_key_value(&k), reference.get_key_value(&k));
        table.insert(k.clone(), 77);
        reference.insert(k, 77);
        assert!(table.iter().eq(reference.iter()));
    }
    assert!(matches!(table, MountTable::Keyed(_)));
    assert!(table.values().eq(reference.values()));
    assert!(table.keys().eq(reference.keys()));
    assert_eq!(table.remove(&keys[0]), Some(77));
}

#[test]
fn sparse_reordered_and_versioned_plans_use_full_identity() {
    for keys in [
        [Key(0, None), Key(3, None)],
        [Key(1, None), Key(0, None)],
        [Key(0, None), Key(1, Some(Rc::new(("".into(), u64::MAX))))],
    ] {
        assert!(matches!(
            MountTable::<usize>::for_order(keys.iter()),
            MountTable::Keyed(_)
        ));
    }
    let mut table = MountTable::for_order([Key(0, None)].iter());
    table.insert(Key(0, None), 9);
    table.insert(Key(usize::MAX, None), 10);
    assert_eq!(table.len(), 2);
    assert_eq!(table[&Key(usize::MAX, None)], 10);
}
