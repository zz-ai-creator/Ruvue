impl Bridge {
    fn capture_host(&self, live: &Live, scene: &Scene) {
        use ruvue_runtime::app::{Element, Viewport};
        let mut nodes = BTreeMap::new();
        if !self.app.tracking() {
            return;
        }
        let mut duplicates = BTreeSet::new();
        for key in &live.order {
            let Some(n) = live.mounted.get(key) else {
                continue;
            };
            let Some(id) = n.semantics.element_id.as_ref() else {
                continue;
            };
            let h = n.handle;
            let editor = scene.editor(h);
            let selection = editor.filter(|e| !e.is_password()).map(|e| {
                e.selection_offsets()
                    .map(|i| e.text()[..i].encode_utf16().count())
            });
            let (hidden, disabled) = Self::host_flags(live, n);
            let drawing = false /* @host_drawing */;
            let node = Element {
                instance: n.instance,
                drawing,
                editor: editor.is_some(),
                bounds: scene.layout_bounds(h).ok().flatten(),
                focused: scene.focused() == Some(h),
                disabled,
                hidden,
                selection,
                composing: editor.is_some_and(ui::Editor::composing),
                read_only: editor.is_some_and(ui::Editor::is_read_only),
                scroll: scene.scroll_range(h),
            };
            if nodes.insert(id.clone(), node).is_some() {
                duplicates.insert(id.clone());
            }
        }
        for id in duplicates {
            nodes.remove(&id);
        }
        self.app.publish(
            Viewport {
                logical: scene.logical_size(),
                physical: scene.physical_size(),
                dark: scene.appearance() == ui::Appearance::Dark,
                reduced_motion: live.reduce_motion,
                mounted: live.mounted.len(),
            },
            nodes,
        );
    }
    fn host_flags(live: &Live, n: &Mounted) -> (bool, bool) {
        let (mut hidden, mut disabled) = (n.hidden, n.disabled);
        let mut parent = n.parent.as_ref();
        while let Some(p) = parent.and_then(|k| live.mounted.get(k)) {
            hidden |= p.hidden;
            disabled |= p.disabled;
            parent = p.parent.as_ref();
        }
        (hidden, disabled)
    }
    fn apply_host(&self, live: &Live, scene: &mut Scene) -> bool {
        use ruvue_runtime::app::{Action as A, byte_offset};
        let mut changed = false;
        for (id, instance, op) in self.app.drain() {
            let Some((_key, n)) = live.mounted.iter().find(|(_, n)| {
                n.instance == instance && n.semantics.element_id.as_ref() == Some(&id)
            }) else {
                continue;
            };
            let h = n.handle;
            if Self::host_flags(live, n) != (false, false)
                || scene.editor(h).is_some_and(ui::Editor::composing)
            {
                continue;
            }
            changed |= match op {
                A::Focus => scene.focus_preserving_modality(h).is_ok(),
                A::Pick(_position) => {
                    // @host_pick
                    false
                }
                A::Scroll([x, y]) => scene.scroll_xy(h, x, y).unwrap_or(false),
                A::Select([a, b]) => {
                    let Some(e) = scene.editor(h).filter(|e| !e.is_password()) else {
                        continue;
                    };
                    let (Some(a), Some(b)) = (byte_offset(e.text(), a), byte_offset(e.text(), b))
                    else {
                        continue;
                    };
                    scene.set_editor_selection(h, a, b).is_ok()
                }
                _ if scene.focused() != Some(h) || scene.editor(h).is_none() => false,
                edit => scene.edit(match edit {
                    A::SelectAll => ui::Edit::All,
                    A::Insert(t) => ui::Edit::Commit(t),
                    A::Undo => ui::Edit::Undo,
                    A::Redo => ui::Edit::Redo,
                    A::Backspace => ui::Edit::Backspace,
                    A::Delete => ui::Edit::Delete,
                    A::Home => ui::Edit::Home(false),
                    A::End => ui::Edit::End(false),
                    A::Left => ui::Edit::Left(false),
                    A::Right => ui::Edit::Right(false),
                    A::Up => ui::Edit::Up(false),
                    A::Down => ui::Edit::Down(false),
                    _ => unreachable!(),
                }),
            };
        }
        changed
    }
}
