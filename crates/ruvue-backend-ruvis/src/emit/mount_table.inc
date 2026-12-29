// A full plan in template order needs neither tree pages nor an auxiliary
// index. Keep the actual key for borrowed parent/owner lookups. Temporary
// holes are possible when moving retained nodes into the next plan.
enum MountTable<T> {
    Indexed { slots: Vec<(Key, Option<T>)>, len: usize },
    Keyed(BTreeMap<Key, T>),
}
impl<T> Default for MountTable<T> {
    fn default() -> Self {
        Self::Keyed(BTreeMap::new())
    }
}
impl<T> MountTable<T> {
    fn for_order<'a>(keys: impl ExactSizeIterator<Item = &'a Key>) -> Self {
        let capacity = keys.len();
        if keys.enumerate().all(|(i, k)| k.0 == i && k.1.is_none()) {
            Self::Indexed { slots: Vec::with_capacity(capacity), len: 0 }
        } else {
            Self::default()
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Indexed { len, .. } => *len,
            Self::Keyed(m) => m.len(),
        }
    }
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn get_key_value(&self, key: &Key) -> Option<(&Key, &T)> {
        match self {
            Self::Indexed { slots, .. } => {
                let (k, v) = slots.get(key.0)?;
                if k != key { return None; }
                Some((k, v.as_ref()?))
            }
            Self::Keyed(m) => m.get_key_value(key),
        }
    }
    fn get(&self, key: &Key) -> Option<&T> {
        self.get_key_value(key).map(|(_, v)| v)
    }
    fn contains_key(&self, key: &Key) -> bool {
        self.get(key).is_some()
    }
    fn get_mut(&mut self, key: &Key) -> Option<&mut T> {
        match self {
            Self::Indexed { slots, .. } => {
                let (k, v) = slots.get_mut(key.0)?;
                if k != key { return None; }
                v.as_mut()
            }
            Self::Keyed(m) => m.get_mut(key),
        }
    }
    fn remove(&mut self, key: &Key) -> Option<T> {
        match self {
            Self::Indexed { slots, len } => {
                let (k, v) = slots.get_mut(key.0)?;
                if k != key { return None; }
                let old = v.take()?;
                *len -= 1;
                Some(old)
            }
            Self::Keyed(m) => m.remove(key),
        }
    }
    fn insert(&mut self, key: Key, value: T) {
        match self {
            Self::Keyed(m) => { m.insert(key, value); }
            Self::Indexed { slots, len } => {
                if key.1.is_none() && key.0 == slots.len() {
                    slots.push((key, Some(value)));
                    *len += 1;
                } else if key.1.is_none() && key.0 < slots.len() {
                    if slots[key.0].1.replace(value).is_none() { *len += 1; }
                } else {
                    // A sparse or repeated key can never alias a positional key.
                    let mut map: BTreeMap<_, _> = std::mem::take(slots).into_iter()
                        .filter_map(|(k, v)| Some((k, v?))).collect();
                    map.insert(key, value);
                    *self = Self::Keyed(map);
                }
            }
        }
    }
    fn iter(&self) -> impl DoubleEndedIterator<Item = (&Key, &T)> {
        let (slots, keyed) = match self {
            Self::Indexed { slots, .. } => (slots.as_slice(), None),
            Self::Keyed(m) => (&[][..], Some(m)),
        };
        slots.iter().filter_map(|(k, v)| Some((k, v.as_ref()?)))
            .chain(keyed.into_iter().flatten())
    }
    fn values(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.iter().map(|(_, v)| v)
    }
    fn keys(&self) -> impl DoubleEndedIterator<Item = &Key> {
        self.iter().map(|(k, _)| k)
    }
}
impl<T> std::ops::Index<&Key> for MountTable<T> {
    type Output = T;
    fn index(&self, key: &Key) -> &T {
        self.get(key).expect("Missing mounted key")
    }
}
impl<T> FromIterator<(Key, T)> for MountTable<T> {
    fn from_iter<I: IntoIterator<Item = (Key, T)>>(iter: I) -> Self {
        Self::Keyed(iter.into_iter().collect())
    }
}
