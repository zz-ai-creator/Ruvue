// A fixed view has one mounted instance per template, in preorder. Capture
// the scalar reads of the normal planner, not a second expression evaluator.
#[derive(Default)]
struct BindingReads(HashMap<String, Vec<usize>>, BTreeSet<usize>);

impl BindingReads {
    fn record(&mut self, path: &str, i: usize) {
        let Some(nodes) = self.0.get_mut(path) else {
            self.0.insert(path.to_owned(), vec![i]);
            return;
        };
        if nodes.last() != Some(&i) {
            nodes.push(i);
        }
    }
}

struct FixedView {
    bindings: HashMap<String, Vec<(usize, usize)>>,
    // Text-only leaves inside a relation group can bypass it if no other
    // change requires the group this frame. Keep normal ranges for edits.
    leaf_text: HashMap<String, Vec<usize>>,
    hover: bool,
    paint: FixedPaint,
    handles: HashMap<Handle, usize>,
    // Subtrees are half-open intervals in the declaration order.
    ends: Vec<usize>,
    // A boundary may change descendant visibility or inherited inline values
    // without a change to the child's precompiled variant.
    propagate: Vec<bool>,
    switches: usize,
    // Outermost subtree that must be evaluated as a unit for this node.
    scope: Vec<Option<usize>>,
    transient: bool,
}

struct LocalPlan {
    // Keep the interaction that actually supplied the selected variants.
    // Sampling again would repeat hit tests against the same scene.
    input: Interaction,
    nodes: Vec<usize>,
    paint_nodes: Vec<usize>,
    states: BTreeMap<Key, usize>,
}

impl Live {
    fn fixed_candidate(&self) -> bool {
        // Delegated ID references, editable controls, portals and dynamic
        // lifetimes have additional observers outside the declaration subtree.
        self.specs.iter().all(|t| {
            t.list.is_none() && t.key.is_none() && t.fragments.is_empty()
                && t.condition.is_none() && t.generation.is_none() && !t.contents
                && t.editor.is_none() && !t.native_choice && t.selection.is_none()
                && t.switch.is_none() && t.popup.is_none() && t.popover.is_none()
                && t.graphics.is_none() && t.image.is_none() && t.background_image.is_none()
                && t.href.is_none() && t.href_field.is_none() && t.draggable.is_none()
                && t.slot_description.is_none() && t.labelled_by.is_none()
                && t.described_by.is_none() && t.label_for.is_none()
                && t.active_descendant.is_none() && t.controls.is_none()
                && t.owns_binding().is_none() && !matches!(t.element_id, Some((true, _)))
                && t.tab_index.is_none() && t.role_field.is_none()
                && matches!(t.role, None | Some("button"))
                && t.disabled.is_none() && t.aria_disabled.is_none() && t.inert.is_none()
                && !t.standard.iter().any(|(name, ..)| name.starts_with('['))
                && !matches!(t.source_tag, "$teleport" | "$details-content" | "$progress-track"
                    | "$progress-value" | "input" | "textarea" | "select" | "dialog" | "details"
                    | "summary" | "form" | "table" | "thead" | "tbody" | "tr" | "td" | "th")
                // Chained relative predicates (kind 30) can propagate from
                // a descendant to a sibling outside its own ancestry.
                && t.relations.iter().all(|r| r[1] <= 29)
        })
    }

    fn fixed_index(&self, model: &Model, reads: BindingReads) -> Option<FixedView> {
        if self.order.len() != self.specs.len() || self.mounted.len() != self.order.len() {
            return None;
        }
        // Without relation witnesses a handle can only contribute to a
        // state-dependent selector on itself or its ancestors. Track their
        // complete subtrees, including text descendants of a control.
        let all_handles = self.specs.iter().any(|t| !t.relations.is_empty()) || self.has_transient_relations();
        let mut handles = if all_handles { HashMap::with_capacity(self.order.len()) } else { HashMap::new() };
        let mut ends = vec![self.order.len(); self.order.len()];
        let mut open = Vec::new();
        let mut groups = vec![false; self.order.len()];
        let mut upward = 0usize;
        let mut propagate = Vec::with_capacity(self.order.len());
        // A fixed view has one key per template, already sorted. Check
        // lockstep identity before using a sequential scan for later passes.
        for (i, (k, (stored, node))) in self.order.iter().zip(self.mounted.iter()).enumerate() {
            let t = &self.specs[i];
            if k != stored || k.0 != i
                || !k.row().is_empty()
                || node.parent.as_ref().map(|p| p.0) != t.parent
                || node.layout_parent() != &node.parent
            {
                return None;
            }
            while open.last().copied() != t.parent {
                ends[open.pop()?] = i;
            }
            open.push(i);
            // Sibling evidence and ranks need the complete group, including
            // hidden elements. Unrelated groups elsewhere remain independent.
            if t.mask & 0xf80 != 0
                || t.relations.iter().any(|r| match r[1] {
                    // The compiler may attach rank tests to every template,
                    // including a root which does not consume the bit.
                    5..=10 | 13 | 14 => t.mask & r[0] != 0,
                    3 | 4 | 15..=29 => true,
                    _ => false,
                })
            {
                if let Some(parent) = t.parent {
                    groups[parent] = true;
                } else if self.specs.iter().skip(1).any(|other| other.parent.is_none()) {
                    return None;
                }
            }
            for &[bit, kind, state, _] in t.relations.iter() {
                if matches!(kind, 1 | 2 | 12 | 18..=29) {
                    upward |= bit;
                }
                if kind == 11 || (matches!(kind, 0..=4 | 15..=17) && state & (3 << 18) != 0) {
                    groups[i] = true;
                }
            }
            if all_handles { handles.insert(node.handle, i); }
        }
        // Every subject of an upward relation owns its entire subtree.
        // Include all possible witnesses even when a single one disappears.
        let mut scope = if upward == 0 && !groups.iter().any(|&g|g) {
            Vec::new()
        } else { vec![None; self.order.len()] };
        for (i, t) in self.specs.iter().enumerate() {
            if !scope.is_empty() {
                scope[i] = t.parent.and_then(|p| scope[p])
                    .or_else(|| (groups[i] || t.mask & upward != 0).then_some(i));
            }
            let non_leaf = ends[i] > i + 1;
            propagate.push(
                non_leaf
                    && (t.source_tag == "button"
                        || t.role == Some("button")
                        || !t.inline.is_empty()
                        || (t.local_colors.len() > 1
                            && (0..t.local_colors.len()).any(|v| {
                                (t.style)(v, self.viewport).0.display == ui::taffy::Display::None
                            }))),
            );
        }
        // Inherited inline declarations, control names and relation witnesses
        // must be resolved by the full property planner as a unit.
        let mut paint = FixedPaint::default();
        // Variant geometry and inks are constant for one style block at the
        // current viewport. This temporary index dies with this planning pass.
        let mut styles = HashMap::new();
        paint.slots.reserve_exact(self.order.len());
        paint.variants.reserve_exact(self.order.len());
        let mut blocked_until = 0;
        let mut input_end = 0;
        for (i, (t, mounted)) in self.specs.iter().zip(self.mounted.values()).enumerate() {
            if !all_handles {
                if t.mask != 0 {input_end=input_end.max(ends[i]);}
                if i<input_end {handles.insert(mounted.handle,i);}
            }
            if matches!(t.source_tag, "button" | "li") || t.role.is_some() || !t.inline.is_empty()
                || ends[i] > i + 1 && t.local_colors.iter().enumerate().any(|(v, _)| {
                    let fx = (t.effects)(v);
                    fx.plan.is_some() || fx.color_ns > 0
                })
            {
                blocked_until = blocked_until.max(ends[i]);
            }
            let scoped_leaf = ends[i] == i + 1 && t.text.is_some() && t.class_fields.is_empty();
            let mut slot = None;
            if i >= blocked_until && (scope.is_empty() || scope[i].is_none() || scoped_leaf) && !reads.1.contains(&i) {
                slot = paint.record(t, self.viewport, &mut styles);
            }
            paint.slots.push(slot);
            paint.variants.push(mounted.variant);
        }
        let mut index = FixedView {
            bindings: HashMap::with_capacity(reads.0.len()),
            leaf_text: HashMap::new(),
            hover: self.specs.iter().any(|t| t.mask & 1 != 0
                || t.standard.iter().any(|(name, ..)| *name != "click")),
            paint,
            handles,
            ends,
            propagate,
            switches: model.switches,
            scope,
            transient: self.has_transient_relations(),
        };
        // Scalar dependencies are stable for the lifetime of this fixed tree.
        // Resolve their structural boundaries once, including control names.
        for (path, roots) in reads.0 {
            // Only narrow paths whose every read is a direct leaf. record()
            // rejects relationship witnesses (including :empty), editor and
            // nonvisual bindings. A class or attribute read keeps normal scope.
            if roots.iter().any(|&i| index.scope.get(i).copied().flatten().is_some())
                && roots.iter().all(|&i| index.paint.slots[i].is_some()
                    && index.ends[i] == i + 1 && self.specs[i].class_fields.is_empty()
                    && self.specs[i].text == Some(path.as_str()))
            {
                index.leaf_text.insert(path.clone(), roots.clone());
            }
            let mut ranges = self.fixed_ranges(&index, roots);
            ranges.sort_unstable();
            ranges.dedup();
            index.bindings.insert(path, ranges);
        }
        Some(index)
    }

    // A hover/press/focus transition affects both paths, including the node
    // losing a state. Resolve ancestors before detaching any mounted entries.
    fn fixed_states(&self, index: &FixedView, input: Interaction) -> BTreeMap<Key, usize> {
        let mut states = BTreeMap::new();
        let focus = 16
            | 32
            | (if input.keyboard_navigation {
                64 | 4096
            } else {
                0
            })
            | ((input.focus_visible as usize) << 2)
            | ((input.pressed as usize) << 1);
        for (handle, mut flags) in [(input.hover, 1), (input.press, 2), (input.focus, focus)] {
            let Some(&i) = handle.and_then(|h| index.handles.get(&h)) else {
                continue;
            };
            let mut current = Some(i);
            while let Some(j) = current {
                *states.entry(self.order[j].clone()).or_default() |= flags;
                flags &= 1 | 2 | 16 | 4096;
                current = self.specs[j].parent;
            }
        }
        states
    }

    fn changed_states(&self, index: &FixedView, next: &BTreeMap<Key, usize>) -> Vec<usize> {
        let Some(last) = self.interaction else {
            return Vec::new();
        };
        let old = self.fixed_states(index, last);
        let mut changed = Vec::new();
        for k in old.keys().chain(next.keys()) {
            let delta =
                old.get(k).copied().unwrap_or_default() ^ next.get(k).copied().unwrap_or_default();
            if delta != 0 && (index.transient || self.specs[k.0].mask & delta != 0) {
                changed.push(k.0);
            }
        }
        changed
    }

    fn fixed_ranges(&self, index: &FixedView, mut roots: Vec<usize>) -> Vec<(usize, usize)> {
        // Name-from-content controls need all their children, even when
        // only one text binding changed. Include complete sibling groups
        // when selector ranks or adjacent/general siblings are involved.
        for root in &mut roots {
            let mut parent = self.specs[*root].parent;
            while let Some(i) = parent {
                let spec = &self.specs[i];
                if spec.source_tag == "button" || spec.role == Some("button") {
                    *root = i;
                }
                parent = spec.parent;
            }
        }
        let mut ranges = Vec::with_capacity(roots.len());
        for i in roots {
            if let Some(root) = index.scope.get(i).copied().flatten() {
                ranges.push((root, index.ends[root]));
            } else if index.propagate[i] {
                ranges.push((i, index.ends[i]));
            } else {
                ranges.push((i, i + 1));
                // The child selector only observes the parent's variant. A
                // single-variant child cannot relay a different variant to
                // its own descendants. Independent dirty roots remain queued.
                let mut j = i + 1;
                while j < index.ends[i] {
                    if self.specs[j].local_colors.len() > 1 {
                        ranges.push((j, index.ends[j]));
                    }
                    j = index.ends[j];
                }
            }
        }
        ranges
    }

    fn fixed_input(&self, scene: &Scene, index: &FixedView) -> Interaction {
        // Hover is a style input, distinct from pointer dispatch and capture.
        // An existing mouse boundary still needs a real stationary hit test.
        let skip = !index.hover && !index.transient /* @mouse_target */ /* @fixed_watch */;
        Interaction::sample(scene, !skip)
    }

    fn local_plan(&self, scene: &Scene, model: &Model, changes: &RowChanges, sampled: Option<Interaction>) -> Option<LocalPlan> {
        let index = self.fixed.as_ref()?;
        if self.interaction.is_none()
            || changes.structural
            || !changes.indices.is_empty()
            || self.viewport_changed(scene)
            || self.appearance != scene.appearance()
            || index.switches != model.switches
            || self.order.len() != self.specs.len()
        {
            return None;
        }
        let input = sampled.unwrap_or_else(|| self.fixed_input(scene, index));
        let states = self.fixed_states(index, input);
        let mut ranges = self.fixed_ranges(index, self.changed_states(index, &states));
        let direct = !changes.scalars.is_empty() /* @fixed_watch */;
        let mut leaves = Vec::new();
        for &path in &changes.scalars {
            if direct && let Some(extra) = index.leaf_text.get(path) {
                leaves.extend_from_slice(extra);
            } else if let Some(extra) = index.bindings.get(path) {
                ranges.extend_from_slice(extra);
            }
        }
        ranges.sort_unstable();
        // Walk the union once, in preorder. A general node owns every
        // selected descendant, even when another field also marks it for ink.
        let mut nodes = Vec::new();
        let mut paint_nodes = Vec::new();
        let capacity=ranges.len().min(self.order.len());
        if direct {paint_nodes.reserve(capacity+leaves.len());} else {nodes.reserve(capacity);}
        let mut end = 0;
        let mut blocked_until = 0;
        for (first,last) in ranges {
            for i in first.max(end)..last {
                if direct && i>=blocked_until && index.scope.get(i).copied().flatten().is_none()
                    && index.paint.slots[i].is_some() {
                    paint_nodes.push(i);
                } else {
                    blocked_until=blocked_until.max(index.ends[i]);
                    nodes.push(i);
                }
            }
            end=end.max(last);
        }
        if !leaves.is_empty() {
            // Scoped leaves can be direct only outside complete ordinary
            // ranges. The merged list still needs ordered, unique updates.
            paint_nodes.extend(leaves.into_iter().filter(|i|nodes.binary_search(i).is_err()));
            paint_nodes.sort_unstable();
            paint_nodes.dedup();
        }
        Some(LocalPlan {
            paint_nodes,
            input,
            nodes,
            states,
        })
    }
}

// Only bypass the ordinary property diff when every reachable variant is
// identical except for the glyph or solid panel ink. A constant variant may
// still receive new text. Store inks, never a duplicate layout or scene.
#[derive(Default)]
struct FixedPaint {
    slots: Vec<Option<std::num::NonZeroUsize>>,
    // Store descriptors only for eligible nodes. Most templates need just
    // one nullable index, even when the template itself is large.
    properties: Vec<PaintSlot>,
    // Mirrors only selector inputs. Both paths update this in preorder, and
    // a structural sync discards the entire index.
    variants: Vec<usize>,
    inks: Vec<ui::Ink>,
}

#[derive(Clone, Copy)]
enum PaintKind {
    Panel(f32),
    Text(f32, u16),
}

#[derive(Clone, Copy)]
struct PaintSlot {
    offset: usize,
    kind: PaintKind,
    variants: usize,
    // The group cannot change under local_plan. Cache one verified input
    // per output for binary variants, never guess unobserved combinations.
    inputs: [usize; 2],
    class: Option<&'static str>,
}

impl FixedPaint {
    fn record(&mut self, t: &Template, viewport: [f32; 2],
        styles: &mut HashMap<(*const (), bool, bool, Option<&'static str>), Option<std::num::NonZeroUsize>>,
    ) -> Option<std::num::NonZeroUsize> {
        if t.local_colors.is_empty() || t.system || t.viewport_sensitive || t.motion_sensitive
            || t.mask != 0 || !t.relations.is_empty() || !t.inline.is_empty()
            || !t.runs.is_empty() || !t.run_ids.is_empty() || t.text_case.iter().any(|&m| m != 0)
            || t.role.is_some() || t.event.is_some() || !t.standard.is_empty()
            || t.vector.is_some() || t.vector_fields.is_some() || t.element_id.is_some()
            || !matches!(t.source_tag, "div" | "span" | "p" | "text")
            || t.class_fields.len() > 1 || t.class_fields.first().is_some_and(|p| p.contains('|'))
            || (t.text.is_none() && t.class_fields.is_empty() && t.local_colors.len() == 1)
        {
            return None;
        }
        // Verify the field as well as the style block before sharing the
        // selector proof. Text paths and parents are occurrence-specific.
        let class=t.class_fields.first().copied();
        let key=(std::ptr::from_ref(&*t.block).cast::<()>(), t.text.is_some(), t.literal_text.is_some(),class);
        *styles.entry(key).or_insert_with(|| {
            let offset=self.inks.len();
            let Some(kind)=self.verify_style(t, viewport) else {
                self.inks.truncate(offset);
                return None;
            };
            self.properties.push(PaintSlot {
                offset, kind, variants: t.local_colors.len(), inputs: [usize::MAX; 2], class,
            });
            std::num::NonZeroUsize::new(self.properties.len())
        })
    }

    fn verify_style(&mut self, t: &Template, viewport: [f32; 2]) -> Option<PaintKind> {
        let mut base = None;
        for v in 0..t.local_colors.len() {
            let fx = (t.effects)(v);
            if fx.plan.is_some() || fx.layers.is_some() || fx.gradient.is_some()
                || fx.mask.is_some() || fx.overlay.is_some() || fx.text_fill.is_some()
                || fx.background_clip.is_some()
                || fx.clip_inset.is_some() || fx.empty_clip || !fx.clip_polygon.is_empty() || fx.z.is_some() || fx.opacity != 1.
                || fx.transform != ui::Affine::default()
                || [fx.opacity_ns, fx.transform_ns, fx.height_ns, fx.width_ns, fx.color_ns,
                    fx.border_ns, t.transition[v]].iter().any(|&ns| ns != 0)
                || t.interaction[v] != t.interaction[0] || t.typography[v] != t.typography[0]
                || t.paragraph[v] != t.paragraph[0] || t.html_rtl[v] != t.html_rtl[0]
                || t.inline_direction[v] != t.inline_direction[0] || t.inline_bidi[v] != t.inline_bidi[0]
                || t.inline_middle[v] != t.inline_middle[0]
                || t.inline_text[v] != t.inline_text[0]
                || t.local_colors[v] != t.local_colors[0] || t.ua_inset[v] != t.ua_inset[0]
                || t.box_media[v] != t.box_media[0] || t.resize[v] != t.resize[0]
                || t.input_columns[v].is_some() || t.outlines[v] != t.outlines[0]
                || t.inset_outlines[v] != t.inset_outlines[0] || t.outer_outlines[v] != t.outer_outlines[0]
                || t.outline_offsets[v] != t.outline_offsets[0]
                || !t.inset_shadows[v].is_empty() || t.run_styles.get(v).is_some_and(|s| !s.is_empty())
            {
                return None;
            }
            let (layout, mut visual, extra) = (t.style)(v, viewport);
            let ink = match &mut visual {
                Visual::Panel(ink, _) if t.text.is_none() => ink,
                Visual::Text(_, _, _, ink) => ink,
                _ => return None,
            };
            self.inks.push(std::mem::replace(ink, ui::Ink::Accent));
            let props = (layout, visual, extra);
            if let Some(first) = &base {
                if first != &props { return None; }
            } else {
                base = Some(props);
            }
        }
        let kind = match base?.1 {
            Visual::Panel(_, radius) => PaintKind::Panel(radius),
            Visual::Text(_, size, weight, _) if t.text.is_some() || t.literal_text.is_some() =>
                PaintKind::Text(size, weight),
            _ => return None,
        };
        Some(kind)
    }
}

impl Live {
    // In preorder, a pending parent is already resolved. The remaining nodes
    // can consume its new variant in the normal reconciliation loop.
    fn fixed_paint(&mut self, scene: &Scene, model: &Model, nodes: &[usize],
                   changes: &mut Vec<Change>) -> Result<(), String> {
        if nodes.is_empty() {return Ok(());}
        let paint = &mut self.fixed.as_mut().ok_or("Missing fixed index")?.paint;
        let group = style_group(false, false, scene, model.switches, 0);
        // A single immutable model may supply many occurrences of each
        // binding. Reuse only verified reads for this call, never across commits.
        // @fixed_document
        let mut last_class=None;
        let mut last_text=None;
        let mut update = |i: usize, node: &mut Mounted| -> Result<(), String> {
            let t = &self.specs[i];
            let pos = paint.slots[i].ok_or("Missing fixed style")?;
            let slot = &mut paint.properties[pos.get()-1];
            let classes = match slot.class {
                None => 0,
                Some(field) => {
                    if let Some((key,bits))=last_class && field==key { bits } else {
                        let bits=match model.fields.get(field).map(String::as_str) {
                            Some("true") => 1 << 13,
                            Some("false") => 0,
                            Some(_) => return Err(format!("Expected boolean class field {field}")),
                            None => return Err(format!("Missing state {field}")),
                        };
                        last_class=Some((field,bits));
                        bits
                    }
                }
            };
            let variant = if slot.variants == 1 { 0 } else {
                let parent = t.parent.map_or(0, |p| paint.variants[p]);
                if slot.variants == 2 {
                    // Parent is a live slice index, and only one class bit
                    // can be present. The all-ones sentinel is unreachable.
                    let key = (parent << 1) | usize::from(classes != 0);
                    if slot.inputs[0] == key { 0 }
                    else if slot.inputs[1] == key { 1 }
                    else {
                        let v = (t.select)(group, parent, classes);
                        slot.inputs[v] = key;
                        v
                    }
                } else {
                    (t.select)(group, parent, classes)
                }
            };
            paint.variants[i] = variant;
            let text = if let Some(field)=t.text {
                if let Some((key,value))=last_text && field==key { Some(value) } else {
                    let value=model.fields.get(field).ok_or_else(||format!("Missing state {field}"))?.as_str();
                    last_text=Some((field,value));
                    Some(value)
                }
            } else {None};
            let text_changed = text != node.text.as_deref();
            if node.variant == variant && node.classes == classes && !text_changed {return Ok(());}
            let ink = paint.inks[slot.offset + variant];
            if text_changed || node.paint_targets[0] != Some(ink) {
                // record verified every variant against the same immutable
                // geometry. Scene::apply still validates the complete batch.
                let next = match slot.kind {
                    PaintKind::Text(size, weight) => {
                        let value = if let Some(bound) = text {
                            bound.to_owned()
                        } else if let Some(i) = t.literal_text {
                            STRINGS[i].to_owned()
                        } else {
                            return Err("Missing fixed text".into());
                        };
                        Visual::Text(value, size, weight, ink)
                    }
                    PaintKind::Panel(radius) => Visual::Panel(ink, radius),
                };
                changes.push(Change::Visual(node.handle, next));
            }
            // @event_paint
            if text_changed {
                if let (Some(old), Some(next)) = (&mut node.text, text) {
                    next.clone_into(old);
                } else {
                    node.text = text.map(str::to_owned);
                }
            }
            node.paint_targets[0] = Some(ink);
            node.classes = classes;
            node.variant = variant;
            Ok(())
        };
        // The fixed index verified one sorted Key per template. Walk a dense
        // interval once instead of starting a new tree search at every leaf.
        // A sparse update, including a lone node, still probes only its keys.
        let first = nodes[0];
        let last = nodes[nodes.len() - 1];
        if let MountTable::Indexed{slots,..}=&mut self.mounted {
            // fixed_index checked that entry i is exactly the unkeyed
            // template i. Verify that invariant without walking a second
            // array of keys while patching a batch.
            for &i in nodes {
                let (key,value)=slots.get_mut(i).ok_or("Missing fixed entry")?;
                if key.0!=i || !key.row().is_empty(){return Err("Stale fixed order".into());}
                update(i,value.as_mut().ok_or("Missing fixed node")?)?;
            }
        } else if nodes.len() >= 32 && last - first < nodes.len() * 12
            && let MountTable::Keyed(map) = &mut self.mounted {
            let mut iter = map.range_mut(&self.order[first]..=&self.order[last]);
            let mut next = first;
            for &i in nodes {
                let (key, node) = iter.nth(i - next).ok_or("Missing fixed entry")?;
                if key != &self.order[i] {return Err("Stale fixed order".into());}
                update(i, node)?;
                next = i + 1;
            }
        } else {
            for &i in nodes {
                update(i, self.mounted.get_mut(&self.order[i]).ok_or("Missing fixed node")?)?;
            }
        }
        Ok(())
    }
}
