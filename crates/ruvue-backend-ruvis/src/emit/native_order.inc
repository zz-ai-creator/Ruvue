    // Called only for a complete projection. A partial branch cannot prove
    // that it owns all siblings of an affected parent.
    fn plan_child_order(
        &mut self,
        scene: &Scene,
        desired: &[Desired],
        positions: &std::collections::HashMap<Key, usize>,
        orders: &mut Vec<(Key, Vec<Key>)>,
    ) -> Result<bool, String> {
        if self.order.is_empty() || self.order.iter().eq(desired.iter().map(|d| &d.key)) {
            return Ok(false);
        }
        let fallback = |profile: &mut Option<SyncProfile>, reason| {
            if let Some(p) = profile { *p.fallback.entry(reason).or_default() += 1; }
            Ok(false)
        };
        if std::env::var_os("RUVUE_NATIVE_REORDER").as_deref() == Some(std::ffi::OsStr::new("0")) {
            return fallback(&mut self.profile, "orderDisabled");
        }
        if !self.popups.is_empty() || desired.iter().any(|d| self.specs[d.key.0].popup.is_some() || self.specs[d.key.0].popover.is_some_and(|p| !p[0].is_empty())) {
            return fallback(&mut self.profile, "orderOverlay");
        }

        // Dropping old children and appending new ones already handles suffix
        // inserts and arbitrary deletes. Only a survivor after a new child or
        // an inversion among survivors needs a final permutation.
        let mut cursor = BTreeMap::new();
        let mut affected = BTreeMap::new();
        for d in desired {
            let Some(parent) = &d.layout_parent else { continue };
            let start = cursor.entry(parent).or_insert(0);
            if let Some(&pos) = positions.get(&d.key) {
                let old = &self.mounted[&d.key];
                if old.layout_parent() != &d.layout_parent || old.generation != d.generation {
                    return fallback(&mut self.profile, "orderIdentity");
                }
                if pos < *start {
                    affected.entry(parent).or_insert_with(|| (Vec::new(), Vec::new()));
                }
                *start = pos + 1;
            } else {
                *start = usize::MAX;
            }
        }
        if affected.is_empty() { return Ok(true); }
        for key in &self.order {
            let node = &self.mounted[key];
            if let Some((before, _)) = node.layout_parent().as_ref().and_then(|p| affected.get_mut(p)) {
                before.push(node.handle);
            }
        }
        for d in desired {
            if let Some((_, after)) = d.layout_parent.as_ref().and_then(|p| affected.get_mut(p)) {
                after.push(d.key.clone());
            }
        }
        // Validate every old parent before any removals. An inconsistent scene
        // is an error; no write has happened at this point.
        for (key, (before, _)) in &affected {
            let parent = self.mounted[*key].handle;
            if !scene.child_order(parent).map_err(|e| format!("Sibling preflight: {e:?}"))?
                .eq(before.iter().copied()) {
                return Err("Stale native sibling order".into());
            }
        }
        orders.extend(affected.into_iter().map(|(key, (_, after))| (key.clone(), after)));
        Ok(true)
    }

    fn apply_child_order(&mut self, scene: &mut Scene, orders: Vec<(Key, Vec<Key>)>) -> Result<(), String> {
        for (parent, keys) in orders {
            let handles: Vec<_> = keys.iter().map(|k| self.mounted[k].handle).collect();
            scene.reorder_children(self.mounted[&parent].handle, &handles)
                .map_err(|e| format!("Reorder native children: {e:?}"))?;
            if let Some(p) = &mut self.profile { p.reordered_parents += 1; }
        }
        Ok(())
    }
