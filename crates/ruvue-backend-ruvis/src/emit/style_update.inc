// A bounded overlay on the immutable snapshot, indexed by paint slot.
// The same values are used on later mounts and variant switches.
#[derive(Default)]
struct StyleOverride {
    edges: rvui::Layout,
    background: Option<u32>,
}

fn paint_slot(doc: &Document, index: usize, variant: usize) -> usize {
    let node = &doc.nodes[index];
    doc.nodes[node.style_owner.unwrap_or(index)].styles[variant]
}

impl Live {
    fn override_style(
        &self,
        index: usize,
        variant: usize,
        layout: &mut Style,
        visual: &mut Visual,
    ) {
        if let Some(edit) = self
            .style_edits
            .get(&paint_slot(&document(), index, variant))
        {
            *layout = patch_layout(std::mem::take(layout), edit.edges.iter(), [0.; 2]);
            if let (Some(rgb), Visual::Panel(ink, _)) = (edit.background, visual) {
                *ink = ui::Ink::Rgb(rgb);
            }
        }
    }

    fn layout_fits(&self, scene: &mut Scene) -> bool {
        if scene.resolved_width(scene.root()).is_err() {
            return false;
        }
        let scale = scene.physical_size()[0] as f64 / scene.logical_size()[0] as f64;
        self.mounted
            .values()
            .all(|m| match scene.layout_boxes(m.handle) {
                Ok(Some(b)) => {
                    let [w, h] = b.border_size.map(|d| (f64::from(d) * scale).ceil() + 2.);
                    w >= 2. && h >= 2. && w * h <= 32_000_000.
                }
                Ok(None) => true,
                Err(_) => false,
            })
    }

    fn apply_style_edits(&mut self, scene: &mut Scene, body: &str) -> bool {
        let start = std::time::Instant::now();
        if body.len() > 1 << 20 || self.window_parent.is_some() || self.window_id.is_some() {
            return false;
        }
        let Ok(edits) = serde_json::from_str::<Vec<watch_wire::StyleEdit>>(body) else {
            return false;
        };
        let doc = document();
        let mut updates = BTreeMap::new();
        for edit in edits {
            let Some(paint) = doc.styles.get(edit.slot) else {
                return false;
            };
            if !edit.valid()
                || updates.contains_key(&edit.slot)
                || paint.effects.motion.is_some()
                || paint.transition != 0
                || paint.svg.is_some()
                || paint.propagate_body
                || edit.background.is_some()
                    && (paint.background.is_none()
                        || paint.alpha.is_some()
                        || paint.effects.layer_background.is_some()
                        || !paint.effects.underlays.is_empty()
                        || paint.effects.gradient.is_some()
                        || paint.effects.overlay.is_some())
            {
                return false;
            }
            let edges = edit
                .edges
                .into_iter()
                .map(|(key, value)| {
                    // Omitted margins, padding and gaps have the Taffy initial length zero.
                    (
                        key,
                        rvui::LayoutValue::Literal(value.unwrap_or_else(|| "length(0)".into())),
                    )
                })
                .collect();
            updates.insert(
                edit.slot,
                StyleOverride {
                    edges,
                    background: edit.background,
                },
            );
        }
        if updates.is_empty() {
            return false;
        }
        let decoded = start.elapsed();
        // Check every occurrence, including dormant conditions and hover variants.
        for (i, node) in doc.nodes.iter().enumerate() {
            let t = &self.specs[i];
            let source = &doc.nodes[node.style_owner.unwrap_or(i)];
            for id in &source.styles {
                let Some(edit) = updates.get(id) else {
                    continue;
                };
                if i == 0
                    || t.contents
                    || t.image.is_some()
                    || t.popup.is_some()
                    || t.editor.is_some()
                    || !t.inline.is_empty()
                    || edit.background.is_some() && (node.literal.is_some() || t.native_choice)
                {
                    return false;
                }
            }
        }
        let mut changes = Vec::new();
        let mut inks = Vec::new();
        let mut undo = Vec::new();
        let mut layout_changed = false;
        for (key, m) in self.mounted.iter() {
            let Some(edit) = updates.get(&paint_slot(&doc, key.0, m.variant)) else {
                continue;
            };
            if !m.inline.is_empty()
                || m.handle == scene.root()
                || self.animations.contains_key(&(m.handle, 0))
                || self.css_clocks.contains_key(&m.handle)
            {
                return false;
            }
            let Ok((visual, layout)) = scene.properties(m.handle) else {
                return false;
            };
            if !edit.edges.is_empty() {
                layout_changed = true;
                undo.push(Change::Layout(m.handle, Box::new(layout.clone())));
                let layout = patch_layout(layout.clone(), edit.edges.iter(), [0.; 2]);
                changes.push(Change::Layout(m.handle, Box::new(layout)));
            }
            if let Some(rgb) = edit.background {
                let Visual::Panel(ink, radius) = visual else {
                    return false;
                };
                undo.push(Change::Visual(m.handle, Visual::Panel(*ink, *radius)));
                changes.push(Change::Visual(
                    m.handle,
                    Visual::Panel(ui::Ink::Rgb(rgb), *radius),
                ));
                inks.push((key.clone(), rgb));
            }
        }
        // Resolving a candidate can clamp either axis. Undoing a layout does
        // not restore scroll state, so keep those trials in the isolated scene.
        if layout_changed
            && self
                .mounted
                .values()
                .any(|m| m.css_scroll || scene.scroll_range(m.handle).is_some())
        {
            return false;
        }
        let writes = changes.len();
        let checked = start.elapsed();
        // Ruvis validates the entire batch before its first write. Commit the
        // future-mount state only after the native transaction succeeds.
        if !changes.is_empty() && scene.apply(changes).is_err() {
            return false;
        }
        // Batch validation does not check raster sizes. Resolve without consuming
        // paint damage. Even an untouched descendant may now exceed a surface limit.
        if layout_changed && !self.layout_fits(scene) {
            scene
                .apply(undo)
                .expect("only validated handles in synchronous undo");
            let _ = scene.resolved_width(scene.root());
            return false;
        }
        for (key, rgb) in inks {
            self.mounted.get_mut(&key).unwrap().paint_targets[0] = Some(ui::Ink::Rgb(rgb));
        }
        for (id, edit) in updates {
            let row = self.style_edits.entry(id).or_default();
            row.edges.extend(edit.edges);
            if edit.background.is_some() {
                row.background = edit.background;
            }
        }
        if std::env::var_os("RUVUE_WATCH_AUDIT").is_some() {
            eprintln!(
                "watch bytes={} decode_us={} trial_us={} apply_us={} prior_refs=0 reused={} mounted={} clocks={} local_writes={}",
                body.len() + 1,
                decoded.as_micros(),
                (checked - decoded).as_micros(),
                (start.elapsed() - checked).as_micros(),
                self.mounted.len(),
                self.mounted.len(),
                self.motion.len(),
                writes
            );
        }
        true
    }
}
