//! Array slots still contain complete JSON in the VM and the UI. Only the
//! single-flight reply between them can carry a prefix/suffix splice.
use super::*;

// Both inputs are serialized arrays. Never split a UTF-8 scalar even when
// two different characters share leading or trailing bytes.
pub(super) fn splice(old: &str, new: &str) -> Option<String> {
    if !old.starts_with('[') || !new.starts_with('[') {
        return None;
    }
    let mut head = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !new.is_char_boundary(head) {
        head -= 1
    }
    let mut tail = old[head..]
        .bytes()
        .rev()
        .zip(new[head..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !new.is_char_boundary(new.len() - tail) {
        tail -= 1
    }
    let mut patch = format!("\0{}:{head}:{tail}:", old.len());
    if patch.len() >= head + tail {
        return None;
    }
    patch.push_str(&new[head..new.len() - tail]);
    Some(patch)
}

impl Worker {
    /// Apply a reply from spawn_with_arrays to the previous serialized array.
    #[doc(hidden)]
    pub fn apply_array(slot: &mut Value, value: Value) -> Result<()> {
        let Value::String(raw) = &value else {
            return Err(Error::Closed);
        };
        let Some(delta) = raw.strip_prefix('\0') else {
            *slot = value;
            return Ok(());
        };
        let Value::String(before) = slot else {
            return Err(Error::Closed);
        };
        let mut parts = delta.splitn(4, ':');
        let mut number = || {
            parts
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(Error::Closed)
        };
        let len = number()?;
        let start = number()?;
        let end = len.checked_sub(number()?).ok_or(Error::Closed)?;
        let body = parts.next().ok_or(Error::Closed)?;
        if len != before.len()
            || before.get(start..end).is_none()
            || len - (end - start) + body.len() > MAX_BYTES
        {
            return Err(Error::Closed);
        }
        before.replace_range(start..end, body);
        Ok(())
    }
}

impl Mirror {
    pub(super) fn take_output(&mut self) -> Output {
        let values = self.values.borrow();
        let mut output = Vec::new();
        for (i, dirty) in self.changed.iter_mut().enumerate() {
            if !std::mem::take(dirty) {
                continue;
            }
            let value = &values[i];
            let base = self.array_bases.get_mut(&i).and_then(Option::take);
            let delta = match (base, value) {
                (Some(old), Value::String(raw)) if self.revisions[i] == 0 => splice(&old, raw),
                _ => None,
            };
            output.push((
                i,
                self.revisions[i],
                delta.map(Value::String).unwrap_or_else(|| value.clone()),
            ));
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows(a: &str, b: &str, c: &str) -> String {
        serde_json::json!([{"id":1,"text":a},{"id":2,"text":b},{"id":3,"text":c}]).to_string()
    }
    #[test]
    fn splices_preserve_utf8_and_lengths_and_reject_an_invalid_base() {
        let edge = "\\\"汉🙂".repeat(70);
        for (a, b) in [
            ("😀", "😁"),
            ("尾", "\n"),
            ("", "new"),
            ("列a", ""),
            ("", ""),
            ("中", "丮"),
        ] {
            let old = rows(&edge, a, &edge);
            let next = rows(&edge, b, &edge);
            let patch = splice(&old, &next).expect("large common edges");
            assert!(patch.len() < next.len());
            let mut value = Value::String(old);
            Worker::apply_array(&mut value, Value::String(patch.clone())).unwrap();
            assert_eq!(value, Value::String(next));
            let mut bad = Value::String("[]".into());
            assert!(Worker::apply_array(&mut bad, Value::String(patch)).is_err());
            assert_eq!(bad, Value::String("[]".into()));
        }
        assert!(splice("[]", "[1]").is_none());
    }
    #[test]
    fn only_published_arrays_are_bases_and_edits_reset_the_transport() {
        let mut mirror = Mirror {
            types: vec![Kind::String, Kind::String].into(),
            values: Rc::new(RefCell::new(vec![Value::String(String::new()); 2])),
            changed: vec![false; 2],
            revisions: vec![0; 2],
            array_bases: [(0, None)].into_iter().collect(),
        };
        let edge = "x".repeat(512);
        let publish = |m: &mut Mirror, v: &str, init| {
            let val = Value::String(rows(&edge, v, &edge));
            m.accept(
                Patch {
                    entries: vec![(0, val.clone()), (1, val)],
                    ..Default::default()
                },
                init,
            )
            .unwrap();
        };
        publish(&mut mirror, "before", true);
        let mut ui = mirror.output().unwrap()[0].2.clone();
        publish(&mut mirror, "intermediate", false);
        publish(&mut mirror, "after", false);
        let out = mirror.output().unwrap();
        assert!(text_len(&out[0].2) < 80);
        assert!(text_len(&out[1].2) > 1000);
        Worker::apply_array(&mut ui, out[0].2.clone()).unwrap();
        assert_eq!(ui, Value::String(rows(&edge, "after", &edge)));
        assert_eq!(mirror.values.borrow()[0], ui);
        mirror.revisions[0] = 1;
        publish(&mut mirror, "edited", false);
        assert!(text_len(&mirror.output().unwrap()[0].2) > 1000);
    }
}
