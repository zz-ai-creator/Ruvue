//! Specialize a host from the same capability snapshot used to lower its UI.
use serde::Serialize;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct RendererFeatures {
    pub run_styles: bool,
    pub paragraph_style: bool,
    pub run_typography: bool,
    pub editor_selectable: bool,
    pub editor_typography: bool,
    pub inline_direction: bool,
    pub inline_middle: bool,
    pub inline_bidi: bool,
    pub run_paragraphs: bool,
    pub text_language: bool,
    pub positioned_paint: bool,
    pub navigation_order: bool,
    pub web_focus_ring: bool,
    pub automatic_outline: bool,
    pub keyboard_escape: bool,
    pub overlay_tab: bool,
    pub overlay_tab_anchor: bool,
    pub overlay_trap_focus: bool,
    pub overlay_top_start: bool,
    pub overlay_cross_offset: bool,
    pub overlay_manual: bool,
    pub alert_dialog: bool,
    pub active_descendant: bool,
    pub list_box: bool,
    pub toolbar: bool,
    pub note: bool,
    pub editable_combobox: bool,
    pub search_box: bool,
    pub search_clear: bool,
    pub accessible_disabled: bool,
    pub grid_button: bool,
    pub data_grid: bool,
    pub tree: bool,
    pub data_grid_selection: bool,
    pub semantic_ancestor: bool,
    pub grid_zero: bool,
    pub link_activation: bool,
    pub border_pattern: bool,
    pub background_image: bool,
    pub button_activation: bool,
    pub retained_hover: bool,
    pub style_press: bool,
    pub paragraph_direction: bool,
    pub fixed_table: bool,
    pub reparent: bool,
    pub empty_text_collapse: bool,
    pub input_columns: bool,
    pub inline_prefix: bool,
    pub inline_prefix_sources: bool,
    pub client_size: bool,
    pub scroll_width: bool,
    pub scroll_height: bool,
    pub scroll_navigation: bool,
    pub modal_restore_focus: bool,
    pub tab_origin: bool,
    pub composing_key_preview: bool,
    pub composing_key_decision: bool,
    pub preedit_offsets: bool,
    pub editor_value: bool,
    pub tab_origin_end: bool,
    pub disabled_blur: bool,
    pub pointer_tab_origin: bool,
    pub backdrop_focus: bool,
    pub overlay_pixel_snap: bool,
    pub device_pixel_grid: bool,
    pub page_pixel_grid: bool,
    pub overlay_gap: bool,
    pub focus_eligibility: bool,
    pub clip_polygon: bool,
    pub clip_inset: bool,
    pub background_color_clip: bool,
    pub empty_clip: bool,
    pub compositing_hint: bool,
    pub native_indicator: bool,
    pub border_paint: bool,
    pub visibility: bool,
    pub text_background: bool,
    pub scroll_axes: bool,
    pub pointer_events: bool,
    pub accessible_selected: bool,
    pub carousel: bool,
    pub aria_owns: bool,
    pub editor_metrics: bool,
    pub separator_click: bool,
    pub element_blur: bool,
    pub element_behavior: bool,
    pub raw_input: bool,
    pub slider: bool,
    pub relative_background: bool,
    pub motion_max_height: bool,
    pub inert: bool,
    pub aria_sort: bool,
    pub aria_busy: bool,
    pub precise_layers: bool,
    pub underline_style: bool,
    pub clipboard: bool,
    pub selection: bool,
    pub parent: bool,
    pub popup: bool,
    pub drag: bool,
    pub drag_effects: bool,
    pub drag_empty: bool,
    pub drag_modifiers: bool,
    pub drag_move_preview: bool,
    pub composition_start: bool,
    pub composition_focus_transfer: bool,
    pub composition_cancel_replacement: bool,
    pub standard_input: bool,
    pub observer_geometry: bool,
}

impl RendererFeatures {
    pub fn assemble(self, source: &str) -> Cow<'_, str> {
        let mut source = self.marker_lines(source);
        if self.standard_input {
            source = Cow::Owned(standard_input_host(&source, self));
        }
        if self.element_blur {
            source = Cow::Owned(
                source
                    .replace(
                        "/* @apply_element_blur */ false",
                        "scene.blur_if_focused(h).unwrap_or(false)",
                    )
                    .replace(
                        "/* @web_element_blur */ false",
                        "scene.blur_if_focused(h).unwrap_or(false)",
                    ),
            );
        }
        for (enabled, begin, end, replacement) in [
            (
                self.element_behavior,
                "// @behavior_begin",
                "// @behavior_end",
                r#"
                    let anchor=t.source_tag=="a" && d.semantics.href.is_some();
                    scene.set_focusable(h,Some(anchor || d.semantics.index.is_some())).map_err(|e|format!("Element focus: {e:?}"))?;
                    scene.set_keyboard_activation(h,anchor).map_err(|e|format!("Element keyboard activation: {e:?}"))?;
            "#,
            ),
            (
                self.observer_geometry,
                "// @layout_sample_begin",
                "// @layout_sample_end",
                include_str!("emit/observer_geometry.inc"),
            ),
            (
                self.standard_input && source.contains("mod standard_input {"),
                "// @dom_route_sync",
                "// @dom_route_sync_end",
                "self.sync_standard(scene,model)?;",
            ),
        ] {
            if enabled && let Some(start) = source.find(begin) {
                let stop =
                    start + source[start..].find(end).expect("closed host section") + end.len();
                source.to_mut().replace_range(start..stop, replacement);
            }
        }
        source
    }

    // All substitutions in replace_markers target single-line strings
    // containing '@'. Specialize those lines together so ordered replacements
    // (including markers introduced by earlier ones) retain their semantics.
    // The later whole-host edits above need the complete source.
    fn marker_lines(self, source: &str) -> Cow<'_, str> {
        if source.len() < 8192 || source.contains('\0') {
            return self.replace_markers(source);
        }
        let mut rest = source;
        let mut gaps = Vec::new();
        let mut markers = String::new();
        while let Some(at) = rest.find('@') {
            let start = rest[..at].rfind('\n').map_or(0, |i| i + 1);
            let end = rest[at..].find('\n').map_or(rest.len(), |i| at + i + 1);
            gaps.push(&rest[..start]);
            markers.push_str(&rest[start..end]);
            markers.push('\0');
            rest = &rest[end..];
        }
        if gaps.is_empty() {
            return Cow::Borrowed(source);
        }
        let edited = self.replace_markers(&markers);
        let mut result =
            String::with_capacity(source.len() + edited.len().saturating_sub(markers.len()));
        let mut lines = edited.split_terminator('\0');
        for gap in gaps {
            result.push_str(gap);
            result.push_str(lines.next().expect("host marker line"));
        }
        debug_assert!(lines.next().is_none());
        result.push_str(rest);
        Cow::Owned(result)
    }

    fn replace_markers(self, source: &str) -> Cow<'_, str> {
        let mut source = Cow::Borrowed(source);
        if self.fixed_table && source.contains("// @fixed_table_layout") {
            source=Cow::Owned(source.replace("// @fixed_table_layout", "scene.set_fixed_table(h,Some(columns)).map_err(|e|format!(\"Table layout failed: {e:?}\"))?;").replace(r#"/* @fixed_table_missing */ { let _=columns; return Err("Renderer requires fixed-table=1".into()); }"#, ""));
        }
        if self.run_styles {
            source =
                Cow::Owned(source.replace("// @run_styles", include_str!("emit/run_styles.inc")));
        }
        if self.run_typography {
            source = Cow::Owned(source.replace(
                "// @run_typography",
                include_str!("emit/run_typography.inc"),
            ));
        }
        if self.paragraph_style {
            source = Cow::Owned(
                source
                    .replace("// @paragraph", include_str!("emit/paragraph.inc"))
                    .replace(
                        "// @decode_paragraph",
                        include_str!("emit/paragraph_helper.inc"),
                    ),
            );
        }
        if self.editor_typography {
            source=Cow::Owned(source.replace("// @editor_typography",r#"let (spacing,features,axes)=&t.typography[variant];
                scene.set_typography(h,ui::Typography{letter_spacing:*spacing,features:features.to_vec(),variations:axes.to_vec()}).map_err(|e|format!("Editor typography: {e:?}"))?;"#));
        }
        if self.editor_selectable {
            source=Cow::Owned(source.replace("// @editor_selection_style",r#"scene.set_editor_selectable(h, t.interaction[variant].1.unwrap_or(true)).map_err(|e|format!("Editor selection: {e:?}"))?;"#));
        }
        if self.run_paragraphs {
            source = Cow::Owned(source.replace(
                "// @run_paragraphs",
                include_str!("emit/run_paragraphs.inc"),
            ));
        }
        if self.inline_middle {
            source = Cow::Owned(
                source.replace("// @inline_middle", include_str!("emit/inline_middle.inc")),
            );
        }
        if self.inline_bidi {
            source =
                Cow::Owned(source.replace("// @inline_bidi", include_str!("emit/inline_bidi.inc")));
        }
        if self.inline_direction {
            source = Cow::Owned(source.replace(
                "// @inline_direction",
                include_str!("emit/inline_direction.inc"),
            ));
        }
        if self.text_language {
            source=Cow::Owned(source.replace("// @text_language",r#"if is_text_visual || t.editor.is_some(){scene.set_text_language(h,t.language.filter(|s|!s.is_empty())).map_err(|e|format!("Text language: {e:?}"))?;}"#));
        }
        if self.background_color_clip {
            source = Cow::Owned(source.replace(
                "// @background_color_clip",
                r#"if fx.background_clip != old.and_then(|o|o.background_clip) {
                let area=match fx.background_clip {
                    Some(true)=>ui::BackgroundClip::ContentBox,
                    Some(false)=>ui::BackgroundClip::PaddingBox,
                    None=>ui::BackgroundClip::BorderBox,
                };
                scene.set_background_clip(h,area).map_err(|e|format!("Background clip: {e:?}"))?;
            }"#,
            ));
        }
        if self.clip_polygon {
            let empty = if self.empty_clip {
                r#"scene.set_empty_clip(h).map_err(|e|format!("Empty CSS clip: {e:?}"))?;"#
            } else {
                r#"return Err("Renderer lacks empty-clip".into());"#
            };
            let inset = if self.clip_inset {
                r#"scene.set_clip_inset(h,Some(_sides.map(|[px,fraction]|ui::MotionLength{px,fraction}))).map_err(|e|format!("CSS clip inset: {e:?}"))?;"#
            } else {
                r#"return Err("Renderer lacks clip-inset".into());"#
            };
            let apply = r#"if let Some(_sides)=fx.clip_inset {
                /* @inset */
            } else if fx.empty_clip {
                /* @empty */
            } else if !fx.clip_polygon.is_empty() || old.is_some_and(|o|o.clip_inset.is_some() || o.empty_clip || !o.clip_polygon.is_empty()) {
                scene.set_clip_polygon(h,(!fx.clip_polygon.is_empty()).then(||fx.clip_polygon.clone())).map_err(|e|format!("CSS clip polygon: {e:?}"))?;
            }"#.replace("/* @empty */",empty).replace("/* @inset */",inset);
            source = Cow::Owned(source.replace("// @clip_polygon", &apply));
        }
        if self.compositing_hint {
            source = Cow::Owned(source.replace("// @compositing_hint", r#"scene.set_compositing_hint(h,_compositing).map_err(|e|format!("Compositing hint: {e:?}"))?;"#));
        }
        if self.web_focus_ring {
            source = Cow::Owned(source.replace("// @web_focus_ring", r#"scene.set_web_focus_ring(h,t.outlines[variant] && t.ua_inset[variant]&32!=0).map_err(|e|format!("Web focus outline: {e:?}"))?;"#));
        }
        let automatic = if self.automatic_outline {
            r#"scene.set_automatic_outline(h, t.outer_outlines[variant].map(|(_, ink)| ink)).map_err(|e| format!("Automatic outline: {e:?}"))?;"#
        } else {
            r#"return Err("Renderer lacks automatic-outline".into());"#
        };
        source = Cow::Owned(source.replace("// @automatic_outline", automatic));
        if self.navigation_order {
            source = Cow::Owned(source.replace("// @navigation_order", r#"
            if (!partial || branch) && self.specs.iter().any(|t|t.fixed) {
                let document: Vec<_> = self.order.iter().filter_map(|k|self.mounted.get(k).map(|m|m.handle)).collect();
                scene.set_navigation_order(&document).map_err(|e|format!("Document order: {e:?}"))?;
            }
            "#));
        }
        if self.positioned_paint {
            source = Cow::Owned(source.replace("// @positioned_paint",r#"scene.set_positioned_paint(h,_positioned).map_err(|e|format!("Positioned paint: {e:?}"))?;"#));
        }
        if self.native_indicator {
            source = Cow::Owned(source.replace("// @native_indicator",r#"if t.source_tag=="input" && matches!(t.role,Some("checkbox"|"switch"|"radio")) {
                let indicator = if plain_control { None }
                    else if t.role==Some("radio") { Some(ui::NativeIndicator::Radio { checked:d.state }) }
                    else { Some(ui::NativeIndicator::Checkbox { checked:d.state, mixed:d.semantics.mixed }) };
                scene.set_native_indicator(h,indicator).map_err(|e|format!("Input indicator: {e:?}"))?;
            } else"#));
        }
        source=Cow::Owned(source.replace("// @pattern_css",if self.border_pattern {r#"
            scene.set_border_pattern(h,if media&1!=0{ui::OutlinePattern::Dashed}else{ui::OutlinePattern::Solid}).map_err(|e|format!("Border pattern: {e:?}"))?;
        "#}else{r#"return Err("Dashed borders require border-pattern=1".into());"#})
        .replace("// @image_css",if self.background_image {r#"
            let picture=url.map(|name|self.images.background(t,name)).transpose()?;
            scene.set_background_image(h,picture,ui::ImageFit::Cover,[0.,0.]).map_err(|e|format!("CSS background: {e:?}"))?;
        "#}else{r#"return Err("Local CSS backgrounds require background-image=1".into());"#}));
        if self.border_paint {
            source = Cow::Owned(source.replace(
                "// @border_paint",
                r#"if prev.as_ref().is_none_or(|m| m.handle != h) { scene.set_separate_border_paint(h,true).map_err(|e|format!("CSS border paint: {e:?}"))?; }"#,
            ));
        }
        if self.visibility {
            source = Cow::Owned(source.replace(
                "// @apply_visibility",
                r#"scene.set_visibility(h, visibility).map_err(|e|format!("Visibility: {e:?}"))?;"#,
            ));
        }
        if self.text_background {
            source=Cow::Owned(source.replace("/* @native_text_fill */ false","true").replace("// @apply_text_fill",r#"if is_text_visual {scene.set_text_background(h, fx.text_fill).map_err(|e|format!("Text background: {e:?}"))?;}"#));
        }
        if self.scroll_axes {
            source=Cow::Owned(source.replace("None /* @scroll_boundary */",r#"Some(self.scene.take_scroll_boundary(h).map_err(|e|format!("Scroll boundary: {e:?}"))?)"#)
            .replace("/* @scroll_axes */ scene.set_scroll_chain(h, if overscroll[0]!=0 { ui::ScrollChain::Contain } else { ui::ScrollChain::Edge }).map_err(err)?;",r#"scene.set_scroll_chain_axes(h, overscroll.map(|v| if v==0 {ui::ScrollChain::Edge} else {ui::ScrollChain::Contain})).map_err(err)?;
                        scene.set_scroll_feedback(h, overscroll.map(|v|v!=2)).map_err(err)?;"#));
        }
        source = Cow::Owned(source.replace("// @separator_click", if self.separator_click {
            r#"scene.set_pointer_click(h,!d.disabled).map_err(|e|format!("Separator pointer: {e:?}"))?;"#
        } else { r#"return Err("Requires Ruvis separator-click=1".into());"# }));
        if self.carousel {
            source = Cow::Owned(source.replace("// @toolbar_role",r#"Some("region")=>Role::Region,Some("tabpanel")=>Role::TabPanel,// @toolbar_role"#)
                .replace("// @inspect_toolbar",r#"Role::Region=>("Region",None),Role::TabPanel=>("TabPanel",None),// @inspect_toolbar"#)
                .replace("// @carousel_tree",r#"result["ariaRoleDescription"]=json!(self.scene.role_description(h));
            result["controlsList"]=json!(self.scene.controls_list(h).iter().filter_map(|target|
                self.live.mounted.values().find(|m|m.handle==*target)?.semantics.element_id.as_deref()
            ).collect::<Vec<_>>());"#)
                .replace("// @carousel_inspect",r#"semantics["ariaRoleDescription"]=json!(self.scene.role_description(h));
            semantics["controlsList"]=json!(self.scene.controls_list(h).iter().filter_map(|target|
                self.live.mounted.values().find(|m|m.handle==*target)?.semantics.element_id.as_deref()
            ).collect::<Vec<_>>());"#)
                .replace("// @role_descriptions",r#"
                for key in &self.order {
                    if !self.specs[key.0].data_attrs.iter().any(|x|x.0=="aria-roledescription"){continue}
                    let node=&self.mounted[key];
                    let desc=node.semantics.data_attrs.iter().flat_map(|a|a.iter()).find(|x|x.0=="aria-roledescription").map(|x|x.1.as_str()).filter(|s|!s.trim().is_empty());
                    if scene.role_description(node.handle)!=desc {
                        scene.set_role_description(node.handle,desc).map_err(|e|format!("Role description: {e:?}"))?;
                    }
                }
                "#)
                .replace("// @control_targets",r#"
                let mut targets=Vec::new();
                for id in owner.semantics.controls.as_deref().unwrap_or_default().split_ascii_whitespace(){
                    if let Some(key)=ids.get(id){
                        let h=self.mounted[key].handle;
                        if !targets.contains(&h){targets.push(h)}
                    }
                }
                if scene.controls_list(owner.handle)!=targets.as_slice(){
                    scene.set_controls_list(owner.handle,&targets).map_err(|e|format!("Controls: {e:?}"))?;
                }
                "#));
        } else {
            source = Cow::Owned(source.replace("// @single_control_check",r#"if controls.as_ref().is_some_and(|s|s.chars().any(char::is_whitespace)){return Err("Expected a single ID for aria-controls".into());}"#)
                .replace("// @control_targets",r#"                    let target = owner
                        .semantics
                        .controls
                        .as_ref()
                        .and_then(|id| ids.get(id))
                        .map(|k| self.mounted[k].handle);
                    if scene.controls(owner.handle) != target {
                        scene
                            .set_controls(owner.handle, target)
                            .map_err(|e| format!("Controls: {e:?}"))?;
                    }
"#));
        }
        if self.accessible_selected {
            source = Cow::Owned(source.replace(
                "// @accessible_selected",
                r#"result["accessibleSelected"]=json!(self.scene.accessible_selected(h));"#,
            ));
        }
        if !self.aria_owns {
            source = Cow::Owned(source.replace("// @generic_owner", r#"Some("none" | "presentation") => return Err("Generic containers require aria-owns=1".into()),"#));
        }
        if self.aria_owns {
            source = Cow::Owned(
                source
                    .replace(
                        "// @generic_owner",
                        r#"Some("none" | "presentation") => Role::Generic,
                        None if t.owns_binding().is_some()=>Role::Generic,"#,
                    )
                    .replace(
                        "// @inspect_list_box",
                        r#"Role::Generic=>("Generic",None), // @inspect_list_box"#,
                    )
                    .replace("// @apply_owns", include_str!("emit/aria_owns.inc")),
            );
        } else {
            source = Cow::Owned(source.replace("// @apply_owns",r#"if self.order.iter().any(|k|self.specs[k.0].owns_binding().is_some()){return Err("Requires aria-owns=1".into());}"#));
        }
        if self.element_blur {
            source = Cow::Owned(element_blur_host(&source));
        }
        if self.pointer_events {
            source = Cow::Owned(pointer_events_host(&source));
        }
        if self.raw_input {
            source = Cow::Owned(media_scale_host(&source));
        }
        if self.device_pixel_grid && source.contains("/* @device_grid */") {
            source = Cow::Owned(source.replace(
                r#"/* @device_grid */ return Err("Renderer does not support device-pixel-grid".into())"#,
                "Scene::with_device_grid",
            ));
        }
        if self.page_pixel_grid && source.contains("/* @page_grid */") {
            source =
                Cow::Owned(source.replace("/* @page_grid */ Scene::new", "Scene::with_page_grid"));
        }
        if source.contains("@max_height_channel") && self.motion_max_height {
            source = Cow::Owned(
                source
                    .replace("// @max_height_channel", r#""max-height" => MaxHeight,"#)
                    .replace("/* @max_height_default */", "MaxHeight |")
                    .replace("/* @max_height_supported */ false", "true"),
            );
        }
        if self.keyboard_escape && source.contains("/* @key_default */") {
            source = Cow::Owned(source.replace(
                "/* @key_default */ self.scene.dispatch(event)",
                "if key == \"Escape\" { self.scene.dispatch_escape() } else { self.scene.dispatch(event) }",
            ));
        }
        if source.contains("// @overlay_gap") {
            source = Cow::Owned(source.replace(
                "// @overlay_gap",
                if self.overlay_gap {
                    r#"scene.set_overlay_gap(h,gap).map_err(|e|format!("Overlay gap: {e:?}"))?;"#
                } else {
                    r#"let _=gap; return Err("Changing a mounted overlay gap requires overlay-gap=1".into());"#
                },
            ));
        }
        if source.contains("// @button_activation") {
            source = Cow::Owned(source.replace(
                "// @button_activation",
                if self.button_activation {
                    r#"scene.set_button_activation(h,true).map_err(|e|format!("Button activation: {e:?}"))?;"#
                } else {
                    r#"return Err("button role=radio requires button-activation=1".into());"#
                },
            ));
        }
        source=Cow::Owned(source.replace("// @anchor_activation",if self.link_activation {r#"
                        scene.set_link_activation(h,true).map_err(|e|format!("Link activation: {e:?}"))?;
                "#}else{r#"return Err("Menu anchors require link-activation=1".into());"#}));
        if self.grid_zero || self.semantic_ancestor {
            source = Cow::Owned(source.replace(
                "// @semantic_empty_cells",
                include_str!("emit/semantic_empty_cells.inc"),
            ));
        }
        if self.semantic_ancestor {
            source = Cow::Owned(source.replace(
                "// @retained_semantic_ancestor",
                "if self.scene.semantics(h).is_some() && self.scene.semantic_bounds(h).ok().flatten().is_some(){pending.push((after,h));continue;}",
            ).replace("// @retained_semantic_bounds",r#"
                if view.is_none() && let Some(rect)=self.scene.semantic_bounds(h).ok().flatten(){
                    let [x,y,r,b]=rect.edges();
                    result["bounds"]=json!({"x":logical(x),"y":logical(y),"width":logical(r-x),"height":logical(b-y)});
                }
            "#));
        }
        if self.tree {
            source=Cow::Owned(source.replace("// @tree_role",r#"Some("tree")=>Role::Tree,Some("treeitem")=>Role::TreeItem,"#)
                .replace("// @tree_setup",r#"
                if d.semantics.bound_role.or(t.role)==Some("tree"){
                    scene.set_aria_multiselectable(h,d.semantics.aria_multiselectable).map_err(|e|format!("Tree: {e:?}"))?;
                }
                if t.role==Some("treeitem"){
                    let number=|key:&str|d.semantics.data_attrs.as_deref().unwrap_or_default().iter().find(|(k,_)|k==key)
                        .filter(|(_,v)|!v.is_empty()).map(|(_,s)|s.parse::<i32>().ok().filter(|&n|n>0 || key=="aria-setsize" && n== -1).ok_or_else(||format!("Invalid {key}"))).transpose();
                    scene.set_tree_position(h,number("aria-level")?.map(|n|n as usize),number("aria-posinset")?.map(|n|n as usize),number("aria-setsize")?).map_err(|e|format!("Tree position: {e:?}"))?;
                    scene.set_aria_selected(h,(!d.semantics.tab_unspecified).then_some(d.state)).map_err(|e|format!("Tree selection: {e:?}"))?;
                    scene.set_aria_checked(h,d.semantics.tree_checked.map(|v|match v{None=>ui::AriaChecked::Mixed,Some(true)=>ui::AriaChecked::True,Some(false)=>ui::AriaChecked::False})).map_err(|e|format!("Tree check: {e:?}"))?;
                    scene.set_pointer_click(h,!d.disabled).map_err(|e|format!("Tree pointer: {e:?}"))?;
                }"#)
                .replace("// @inspect_tree_role",r#"Role::Tree=>("Tree",None),Role::TreeItem=>("TreeItem",None),"#)
                .replace("// @inspect_tree_fields",r#"if matches!(self.scene.semantics(h),Some((_,Role::TreeItem))){
                    let (level,pos,size)=self.scene.tree_position(h);
                    semantics["level"]=json!(level);semantics["posInSet"]=json!(pos);semantics["setSize"]=json!(size);
                    semantics["selected"]=json!(self.scene.aria_selected(h));
                    semantics["checked"]=match self.scene.aria_checked(h){Some(ui::AriaChecked::Mixed)=>json!("mixed"),v=>json!(v.map(|x|x==ui::AriaChecked::True))};
                }"#)
                .replace("// @preview_tree_fields",r#"if matches!(control,Some((_,Role::TreeItem))){
                    let (level,pos,size)=self.scene.tree_position(h);
                    result["level"]=json!(level);result["posInSet"]=json!(pos);result["setSize"]=json!(size);
                    result["selected"]=json!(self.scene.aria_selected(h));
                    result["checked"]=match self.scene.aria_checked(h){Some(ui::AriaChecked::Mixed)=>json!("mixed"),v=>json!(v.map(|x|x==ui::AriaChecked::True))};
                }"#));
        } else {
            source = Cow::Owned(source.replace(
                "// @tree_role",
                r#"Some("tree"|"treeitem")=>return Err("Requires tree=1".into()),"#,
            ));
        }
        if self.data_grid_selection {
            source=Cow::Owned(source.replace("// @grid_aria_selected",r#"scene.set_aria_selected(h,(!d.semantics.tab_unspecified).then_some(d.state)).map_err(|e|format!("Grid selected: {e:?}"))?;"#)
                .replace("// @inspect_grid_selected",r#"Role::Row(_)|Role::GridCell(_)=>semantics["selected"]=json!(self.scene.aria_selected(h)),
                // @inspect_grid_selected"#)
                .replace("/* @grid_selected */","Role::Row(_)|Role::GridCell(_)=>self.scene.aria_selected(h), /* @grid_selected */"));
        } else {
            source = Cow::Owned(source.replace(
                "// @grid_aria_selected",
                r#"return Err("Renderer requires data-grid-selection=1".into());"#,
            ));
        }
        if self.data_grid {
            source=Cow::Owned(source.replace("// @inspect_grid_button",r#"Role::RowGroup=>("RowGroup",None),Role::GridCell(_)=>("GridCell",None),Role::GridColumnHeader(_)=>("ColumnHeader",None),
        // @inspect_grid_button"#)
                .replace("// @tree_grid_cell",r#"Role::GridCell(range)|Role::GridColumnHeader(range)=>{result["rowIndex"]=json!(range.start[0]);result["columnIndex"]=json!(range.start[1]);}
                    // @tree_grid_cell"#)
                .replace("// @data_grid_role",r#"Some("rowgroup")=>Role::RowGroup,
                            Some(kind @ ("gridcell"|"columnheader")) if t.source_tag=="div"=>{
                                let start=**d.semantics.table_position.as_ref().unwrap();
                                let range=ui::GridRange{start,end:[start[0]+1,start[1]+1]};
                                if kind=="columnheader"{Role::GridColumnHeader(range)}else{Role::GridCell(range)}
                            },"#));
        } else {
            source=Cow::Owned(source.replace("// @data_grid_role",r#"Some("rowgroup"|"gridcell"|"columnheader") if t.source_tag=="div"=>return Err("Renderer requires data-grid=1".into()),"#));
        }
        if self.grid_button {
            source=Cow::Owned(source.replace("// @inspect_grid_button",r#"Role::GridCellButton(_)=>("GridCell",None),"#)
                .replace("// @inspect_grid_selected",r#"Role::GridCellButton(cell)=>semantics["selected"]=json!(cell.selected),"#)
                .replace("// @tree_grid_cell",r#"Role::GridCellButton(cell)=>{result["rowIndex"]=json!(cell.range.start[0]);result["columnIndex"]=json!(cell.range.start[1]);}"#)
                .replace("/* @grid_selected */","Role::GridCellButton(cell)=>Some(cell.selected),")
                .replace("// @passive_grid",r#"scene.set_focusable(h,Some(false)).map_err(|e|format!("Grid: {e:?}"))?;"#)
                .replace("// @grid_button_role",r#"Some("gridcell")=>{
                    let start=**d.semantics.table_position.as_ref().unwrap();
                    Role::GridCellButton(ui::GridCell{range:ui::GridRange{start,end:[start[0]+1,start[1]+1]},selected:d.state})
                },"#));
        } else {
            source = Cow::Owned(source.replace(
                "// @grid_button_role",
                r#"Some("gridcell")=>return Err("Renderer requires grid-button=1".into()),"#,
            ));
        }
        if self.editable_combobox {
            source=Cow::Owned(source.replace("// @inspect_editable_combo",r#"Role::EditableComboBox => ("EditableComboBox",None),"#)
            .replace("// @editable_combo_role",r#"if t.role==Some("combobox"){
                if !matches!(scene.semantics(h),Some((_,Role::EditableComboBox))){
                    scene.control(h,name,Role::EditableComboBox).map_err(|e|format!("Editable combo: {e:?}"))?;
                }
                let completion=t.aria_autocomplete.map(|v| match v {
                    "inline"=>ui::AriaAutoComplete::Inline,"list"=>ui::AriaAutoComplete::List,
                    "both"=>ui::AriaAutoComplete::Both,_=>ui::AriaAutoComplete::None,
                });
                if scene.aria_autocomplete(h)!=completion {
                    scene.set_aria_autocomplete(h,completion).map_err(|e|format!("Autocomplete: {e:?}"))?;
                }
            }"#).replace("/* @completion_read */ None::<&str>",r#"self.scene.aria_autocomplete(h).map(|v| match v {
                ui::AriaAutoComplete::Inline=>"inline",ui::AriaAutoComplete::List=>"list",
                ui::AriaAutoComplete::Both=>"both",ui::AriaAutoComplete::None=>"none"
            })"#));
        }
        if self.search_box {
            source = Cow::Owned(source.replace("// @inspect_search_box", r#"Role::SearchBox => ("SearchBox", None),"#)
                .replace("// @search_box_role", r#"if t.role == Some("searchbox") && !matches!(scene.semantics(h), Some((_,Role::SearchBox))) {
                    scene.control(h, name, Role::SearchBox).map_err(|e| format!("Search box: {e:?}"))?;
                }"#));
        }
        if self.note && source.contains("// @inspect_note") {
            source =
                Cow::Owned(source.replace("// @inspect_note", r#"Role::Note => ("Note", None),"#));
        }
        if source.contains("// @note_role") {
            source = Cow::Owned(source.replace(
                "// @note_role",
                if self.note {
                    r#"Some("note") => Role::Note,"#
                } else {
                    r#"Some("note") => return Err("note requires note=1".into()),"#
                },
            ));
        }
        if source.contains("@apply_active_descendant") || source.contains("@read_active_descendant")
        {
            source=Cow::Owned(source.replace("// @apply_active_descendant",if self.active_descendant{r#"// Keep the DOM IDREF while its accessibility target is unavailable.
            let target=target.filter(|&h| !scene.accessibility_hidden(h));
            // The getter also hides stale handles. Clearing must reach the setter.
            if target.is_none() || scene.active_descendant(owner.handle)!=target {
                scene.set_active_descendant(owner.handle,target).map_err(|e|format!("Active descendant: {e:?}"))?;
            }"#}else{r#"let _=target;return Err("Requires active-descendant=1".into());"#})
            .replace("/* @read_active_descendant */ None::<Handle>",if self.active_descendant{"self.scene.active_descendant(h)"}else{"None::<Handle>"}));
        }
        if source.contains("@list_box")
            || source.contains("@inspect_list_box")
            || source.contains("@list_multi_read")
        {
            source=Cow::Owned(source.replace("// @list_box_role",if self.list_box {r#"Some("listbox")=>Role::ListBox,Some("option") if d.semantics.tab_unspecified=>Role::OptionUnspecified,"#}else{r#"Some("listbox")=>return Err("Requires list-box=1".into()),"#})
            .replace("// @list_box_reset",if self.list_box {r#"if matches!(t.source_tag,"ul"|"div") && !matches!(d.semantics.bound_role.or(t.role),Some("listbox"|"tree"))
                && prev.as_ref().is_some_and(|p|p.handle==h && p.semantics.aria_multiselectable.is_some()) {
                scene.set_aria_multiselectable(h,None).map_err(|e|format!("Clear ListBox state: {e:?}"))?;
            }"#}else{""})
            .replace("// @list_box_setup",if self.list_box {r#"if d.semantics.bound_role.or(t.role)==Some("listbox") {
                scene.set_aria_multiselectable(h,d.semantics.aria_multiselectable).map_err(|e|format!("ListBox: {e:?}"))?;
            }
            if t.source_tag=="li" && d.semantics.bound_role.or(t.role)==Some("listitem") && t.has_activation(){
                scene.set_pointer_click(h,!d.disabled).map_err(|e|format!("List item: {e:?}"))?;
            }"#}else{""})
            .replace("// @inspect_list_box",if self.list_box {r#"Role::ListBox=>("ListBox",None),Role::OptionUnspecified=>("Option",None),"#}else{""})
            .replace("/* @list_multi_read */ None::<bool>",if self.list_box {"self.scene.aria_multiselectable(h)"}else{"None::<bool>"}));
        }
        if self.toolbar && source.contains("// @inspect_toolbar") {
            source = Cow::Owned(source.replace(
                "// @inspect_toolbar",
                r#"Role::Toolbar => ("Toolbar", None),"#,
            ));
        }
        if source.contains("// @toolbar_role") {
            source = Cow::Owned(source.replace(
                "// @toolbar_role",
                if self.toolbar {
                    r#"Some("toolbar") => Role::Toolbar,"#
                } else {
                    r#"Some("toolbar") => return Err("toolbar requires toolbar=1".into()),"#
                },
            ));
        }
        if self.alert_dialog && source.contains("// @inspect_alert_dialog") {
            source = Cow::Owned(source.replace(
                "// @inspect_alert_dialog",
                r#"Role::AlertDialog => ("AlertDialog", None),"#,
            ));
        }
        if source.contains("// @alert_dialog") {
            source = Cow::Owned(source.replace(
                "// @alert_dialog",
                if self.alert_dialog {
                    r#"Some("alertdialog") => Role::AlertDialog,"#
                } else {
                    r#"Some("alertdialog") => return Err("alertdialog requires alert-dialog=1".into()),"#
                },
            ));
        }
        if self.style_press {
            source = Cow::Owned(
                source.replace("/* @style_press */pressed_node()", "style_pressed_node()"),
            );
        }
        if self.retained_hover {
            source = Cow::Owned(
                source
                    .replace(
                        "// @retained_hover_start",
                        "scene.set_retained_hover(true);",
                    )
                    .replace(
                        "/* @style_hover */hovered_node()",
                        "retained_hovered_node()",
                    ),
            );
        }
        if self.composing_key_preview {
            source = Cow::Owned(source.replace(
                "// @composing_key_preview",
                "scene.set_composing_key_preview(true);",
            ));
        }
        if self.disabled_blur {
            source =
                Cow::Owned(source.replace("// @disabled_blur", "scene.set_disabled_blur(true);"));
        }
        if self.pointer_tab_origin {
            source = Cow::Owned(source.replace(
                "// @pointer_tab_origin",
                "scene.set_pointer_tab_origin(true);",
            ));
        }
        if self.scroll_navigation {
            source = Cow::Owned(source
                .replace("// @scroll_navigation_start", "let previous_focus=self.interaction.and_then(|i|i.focus); let parked_before=self.parked_focus.as_ref().map(|(k,_)|k.clone()); scene.set_scroll_navigation(!self.measure_without_navigation);")
                .replace("// @scroll_navigation_refresh", "if self.interaction.and_then(|i|i.focus)!=scene.focused(){return true;}")
                .replace("// @scroll_navigation_end", include_str!("emit/focus_scroll.inc"))
                .replace("/* @inspect_layout */layout_bounds", "scroll_layout_bounds"));
        }
        if source.contains("// @modal_restore_focus") {
            let policy = if self.modal_restore_focus && self.tab_origin {
                ".and_then(|h| { if t.skip_restore { scene.set_modal_restore_focus(h,false)?; } Ok(h) })"
            } else {
                ".and_then(|h| if t.skip_restore { Err(ui::Error::Invalid) } else { Ok(h) })"
            };
            source = Cow::Owned(source.replace("// @modal_restore_focus", policy));
        }
        if source.contains("// @detach_origin") {
            source = Cow::Owned(source.replace(
                "// @detach_origin",
                if self.tab_origin {
                    r#"// Resume sequential navigation at the removed subtree's logical gap.
            let mut parent = m.parent.as_ref();
            let mut anchor = None;
            for prev in self.order.iter().rev().skip_while(|prev| *prev != key).skip(1) {
                let Some(node) = old.get(prev).or_else(|| self.mounted.get(prev)) else { continue };
                if Some(prev) == parent {
                    parent = node.parent.as_ref();
                } else if node.parent.as_ref() == parent && (keep.contains(prev) || !old.contains_key(prev)) {
                    anchor = Some(node.handle);
                    break;
                }
            }
            scene.set_tab_origin_after(anchor).map_err(|e|format!("Detach navigation origin: {e:?}"))?;"#
                } else {
                    ""
                },
            ));
        }
        if source.contains("// @tab_origin") {
            source = Cow::Owned(source.replace(
                "// @tab_origin",
                if self.tab_origin {
                    r#"if (self.mounted[k].opened_without_focus || self.specs[k.0].skip_restore) && scene.focused().is_none() {
                        if self.specs[k.0].tab_origin_end {
                            // @apply_end_origin
                        } else {
                        // A floating root is painted last. Resume at its logical gap instead.
                        let mut parent = self.mounted[k].parent.as_ref();
                        let mut anchor = None;
                        for key in self.order.iter().rev().skip_while(|key| *key != k).skip(1) {
                            let node = &self.mounted[key];
                            if Some(key) == parent {
                                if !self.specs[k.0].skip_restore { break; }
                                // A wrapper with no preceding child occupies its parent's gap.
                                parent = node.parent.as_ref();
                            } else if keep.contains(key) && node.parent.as_ref() == parent {
                                anchor = Some(node.handle);
                                break;
                            }
                        }
                        scene.set_tab_origin_after(anchor).map_err(|e| format!("Dialog navigation origin: {e:?}"))?;
                        }
                    }"#
                } else {
                    ""
                },
            ));
        }
        if source.contains("// @check_tab_origin_end") {
            let supported = self.tab_origin && self.tab_origin_end;
            source = Cow::Owned(source.replace("// @check_tab_origin_end", if supported { "" } else {
                r#"if t.tab_origin_end {return Err("tab-origin=end requires tab-origin-end=1".into());}"#
            }).replace("// @apply_end_origin", if supported { "scene.set_tab_origin_end();" } else { "" }));
        }
        if source.contains("// @backdrop_focus") {
            source = Cow::Owned(source.replace(
                "// @backdrop_focus",
                if self.backdrop_focus {
                    r#"scene.set_modal_backdrop_within(h, true).map_err(|e| format!("Modal backdrop: {e:?}"))?;"#
                } else {
                    r#"return Err("clear-within-modal requires backdrop-focus=1".into());"#
                },
            ));
        }
        for (marker, enabled, yes, no) in [
            (
                "// @top_start_branch",
                self.overlay_top_start,
                r#"Some("above-start") => Some(ui::OverlayPlacement::TopStart),"#,
                "",
            ),
            (
                "// @anchor_trap_focus",
                self.overlay_trap_focus,
                ".and_then(|root| {if t.overlay_trap_focus {scene.set_overlay_trap_focus(root,true)?;} Ok(root)})",
                ".and_then(|root|if t.overlay_trap_focus {Err(ui::Error::Invalid)}else{Ok(root)})",
            ),
            (
                "// @anchor_tab_order",
                self.overlay_tab_anchor,
                ".and_then(|root| {if t.overlay_tab_anchor {scene.set_overlay_tab_anchor(root,true)?;} Ok(root)})",
                ".and_then(|root|if t.overlay_tab_anchor {Err(ui::Error::Invalid)}else{Ok(root)})",
            ),
            (
                "// @init_cross_offset",
                self.overlay_cross_offset,
                ".and_then(|root| {if let Some(offset)=d.semantics.popup_cross_offset {scene.set_overlay_cross_offset(root,offset)?;} Ok(root)})",
                ".and_then(|root|if t.popup_cross_offset.is_some(){Err(ui::Error::Invalid)}else{Ok(root)})",
            ),
            (
                "// @update_cross_offset",
                self.overlay_cross_offset,
                r#"scene.set_overlay_cross_offset(h,offset).map_err(|e|format!("Overlay offset: {e:?}"))?;"#,
                r#"return Err(format!("Unsupported cross-offset {offset}"));"#,
            ),
        ] {
            if source.contains(marker) {
                source = Cow::Owned(source.replace(marker, if enabled { yes } else { no }));
            }
        }
        if source.contains("// @overlay_pixel_snap") {
            source = Cow::Owned(source.replace("// @overlay_pixel_snap",if self.overlay_pixel_snap {
                ".and_then(|root| { if t.overlay_pixel_snap {scene.set_overlay_pixel_snap(root,true)?;} Ok(root) })"
            }else{
                ".and_then(|root| { if t.overlay_pixel_snap {Err(ui::Error::Invalid)} else {Ok(root)} })"
            }));
        }
        if source.contains("// @overlay_manual") {
            source = Cow::Owned(source.replace(
                "// @overlay_manual",
                if self.overlay_manual {
                    ".and_then(|root| { if t.manual_overlay {scene.set_overlay_manual(root,true)?;} Ok(root) })"
                } else {
                    ".and_then(|root| { if t.manual_overlay {Err(ui::Error::Invalid)} else {Ok(root)} })"
                },
            ));
        }
        if source.contains("// @overlay_tab") {
            source=Cow::Owned(source.replace("// @overlay_tab",if self.overlay_tab {
                r#".and_then(|root| {
                            let menu = self.specs.iter().enumerate().any(|(i, spec)|
                                matches!(spec.role, Some("menu" | "listbox")) && self.popup_ancestor(i) == Some(d.key.0));
                            scene.set_overlay_dismiss_on_tab(root, menu)?;
                            Ok(root)
                        })"#
            } else {""}));
        }
        if source.contains("@html_inert") {
            source=Cow::Owned(source.replace("// @html_inert",if self.inert {
                r#"scene.set_inert(h,d.semantics.inert).map_err(|e|format!("Inert subtree: {e:?}"))?;"#
            }else{r#"return Err("HTML inert requires inert=1".into());"#}));
        }
        if source.contains("@sort_") {
            source = Cow::Owned(
                source
                    .replace(
                        "// @sort_write",
                        if self.aria_sort {
                            r#"let sort = match d.semantics.aria_sort.as_deref() {
                    None => None,
                    Some("none") => Some(ui::AriaSort::None),
                    Some("ascending") => Some(ui::AriaSort::Ascending),
                    Some("descending") => Some(ui::AriaSort::Descending),
                    Some("other") => Some(ui::AriaSort::Other),
                    _ => return Err("Invalid aria-sort token".into()),
                };
                scene.set_aria_sort(h,sort).map_err(|e|format!("Sort state: {e:?}"))?;"#
                        } else {
                            r#"return Err("aria-sort requires aria-sort=1".into());"#
                        },
                    )
                    .replace(
                        "/* @sort_read */ None::<&str>",
                        if self.aria_sort {
                            r#"self.scene.aria_sort(h).map(|sort| match sort {
                    ui::AriaSort::None => "none", ui::AriaSort::Ascending => "ascending",
                    ui::AriaSort::Descending => "descending", ui::AriaSort::Other => "other",
                })"#
                        } else {
                            "None::<&str>"
                        },
                    ),
            );
        }
        if source.contains("@accessible_disabled") {
            source = Cow::Owned(source.replace("// @accessible_disabled", if self.accessible_disabled {
                r#"scene.set_accessible_disabled(h,d.semantics.accessible_disabled).map_err(|e|format!("Accessible disabled: {e:?}"))?;"#
            } else {
                r#"if t.source_tag=="div" && matches!(t.role,None|Some("toolbar"|"group")) {return Err("Container aria-disabled requires accessible-disabled=1".into());}"#
            }).replace("/* @accessible_disabled_read */ control.disabled", if self.accessible_disabled {"self.scene.accessible_disabled(h)"}else{"control.disabled"})
            .replace("/* @accessible_disabled_tree */ self.scene.control_state(h).is_ok_and(|s|s.disabled)", if self.accessible_disabled {"self.scene.accessible_disabled(h)"}else{"self.scene.control_state(h).is_ok_and(|s|s.disabled)"}));
        }
        if source.contains("@aria_busy") {
            source=Cow::Owned(source.replace("// @aria_busy",if self.aria_busy {
                r#"scene.set_busy(h,d.semantics.aria_busy).map_err(|e|format!("Busy state: {e:?}"))?;"#
            }else{r#"return Err("aria-busy requires aria-busy=1".into());"#})
            .replace("/* @aria_busy_read */ None::<bool>", if self.aria_busy {"self.scene.busy(h)"}else{"None::<bool>"}));
        }
        if source.contains("// @precise_layers") {
            source=Cow::Owned(source.replace("// @precise_layers", if self.precise_layers {
                include_str!("emit/precise_layers.inc")
            } else {
                r#"if css_hard_stops { return Err("Coincident gradient stops require layer-effects=1".into()); }"#
            }));
        }
        if source.contains("// @relative_fill") {
            source=Cow::Owned(source.replace("// @underline_style",if self.underline_style {r#"
                let (double,color)=_decoration.unwrap_or_default();
                scene.set_underline_style(h,if double {ui::UnderlineStyle::Double}else{ui::UnderlineStyle::Solid},color.map(ui::Ink::Rgba)).map_err(|e|format!("Underline style: {e:?}"))?;
            "#}else{r#"return Err("Decorated underline requires underline-style=1".into());"#}));
            source=Cow::Owned(source.replace("// @relative_fill",if self.relative_background {r#"
                let fill=image.as_deref().map(|raw|relative_gradient::parse_with_color(raw,_dark_scheme,channels(current_ink).unwrap_or(255).to_be_bytes()).ok_or("Invalid gradient")).transpose()?.map(|g|ui::RelativeFill{field:ui::Field::Linear{start:g.start,end:g.end},stops:g.stops,repeat:g.repeat});
                scene.set_relative_background(h,fill).map_err(|e|format!("Background image: {e:?}"))?;
            "#}else{r#"if image.is_some(){return Err("Repeating gradients require relative-background=1".into());}"#}));
        }
        if source.contains("// @range_role") {
            source = Cow::Owned(source.replace("// @range_role",if self.slider {r#"Some("slider") => Role::Slider,"#}else{r#"Some("slider") => return Err("Range requires slider=1".into()),"#}).replace("// @range_value",if self.slider {r#"if let Some((limits,now))=d.semantics.slider {
                scene.set_slider(h,ui::SliderValue{min:limits.min,max:limits.max,now,vertical:d.semantics.vertical,value_text:d.value_text.clone()}).map_err(|e|format!("Slider: {e:?}"))?;
            }"#}else{""}));
        }
        if self.slider && source.contains("// @slider_role") {
            source = Cow::Owned(
                source.replace("// @slider_role", r#"Role::Slider => ("Slider", None),"#),
            );
        }
        if self.observer_geometry && source.contains("// @client_geometry") {
            source = Cow::Owned(source.replace("// @client_geometry",
                "if let Ok(Some(g))=scene.intersection_geometry(h,None,[0.;4]) {return Some(g.target_rect)}"));
        }
        if self.paragraph_direction && source.contains("// @bidi_base_direction") {
            source = Cow::Owned(source.replace("// @bidi_base_direction", r#"if (is_text_visual || t.editor.is_some()) && prev.as_ref().is_none_or(|old|old.handle!=h || old.rtl!=rtl) {
                let dir=if rtl {ui::taffy::Direction::Rtl}else{ui::taffy::Direction::Ltr};
                scene.set_paragraph_direction(h,Some(dir)).map_err(|e|format!("Paragraph direction: {e:?}"))?;
            }"#));
        }
        if self.reparent && source.contains("// @reparent") {
            source = Cow::Owned(source.replace("// @reparent", r#"scene.reparent(old.handle,parent.handle).map_err(|e|format!("Teleport move: {e:?}"))?;"#));
        }
        if self.inline_prefix_sources && source.contains("// @image_prefix") {
            let marker = include_str!("emit/image_sources.inc")
                .replace(
                    "@notice",
                    &crate::IMAGE_NOTICE
                        .lines()
                        .map(|line| format!("// {line}"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
                .replace(
                    "@low",
                    &format!(
                        "{:?}",
                        include_bytes!("../assets/chromium/default_100_percent/broken_image.png")
                    ),
                )
                .replace(
                    "@high",
                    &format!(
                        "{:?}",
                        include_bytes!("../assets/chromium/default_200_percent/broken_image.png")
                    ),
                );
            source = Cow::Owned(source.replace("// @image_prefix", &marker));
        } else if self.inline_prefix && source.contains("// @image_prefix") {
            source = Cow::Owned(
                source.replace("// @image_prefix", include_str!("emit/image_prefix.inc")),
            );
        }
        if self.empty_text_collapse && source.contains("// @empty_text_collapse") {
            source = Cow::Owned(source.replace(
                "// @empty_text_collapse",
                r#"if old.is_none() && is_text_visual && t.editor.is_none() && t.image.is_none()
                    && t.role.is_none() && t.run_ids.is_empty()
                    && matches!(&t.runs[..], [] | [(0 | 1, _)])
                    && matches!(t.source_tag,"span"|"text"|"div"|"p"|"label"|"h1"|"h2"|"h3"|"h4"|"h5"|"h6") {
                    scene.set_empty_text_collapse(h,true).map_err(|e|format!("Empty text: {e:?}"))?;
                }"#,
            ));
        }
        if self.editor_metrics && source.contains("// @input_columns") {
            source = Cow::Owned(source.replace("// @input_columns", r#"
                if let Some((rows,gutter)) = t.editor_rows[variant] {
                    scene.set_editor_metrics(h,t.input_columns[variant],rows,gutter,t.ua_inset[variant]&16!=0).map_err(|e|format!("Editor metrics: {e:?}"))?;
                }"#));
        } else if self.input_columns && source.contains("// @input_columns") {
            source = Cow::Owned(source.replace("// @input_columns",r#"if !t.multiline {
                scene.set_input_columns(h,t.input_columns[variant]).map_err(|e|format!("Input columns: {e:?}"))?;
            }"#));
        }
        if self.client_size && source.contains("/* @client_size */ return None") {
            source = Cow::Owned(source.replace(
                "/* @client_size */ return None",
                "return scene.client_size(h).ok().map(Option::unwrap_or_default)",
            ));
        }
        if self.scroll_width && source.contains("/* @scroll_width */ { let _=(scene,h); None }") {
            source = Cow::Owned(source.replace(
                "/* @scroll_width */ { let _=(scene,h); None }",
                "scene.scroll_width(h).ok().map(|width| width.unwrap_or(0.).round() as f64)",
            ));
        }
        if self.scroll_height && source.contains("/* @scroll_height */ { let _=(scene,h); None }") {
            source = Cow::Owned(source.replace(
                "/* @scroll_height */ { let _=(scene,h); None }",
                "scene.scroll_height(h).ok().map(|height| height.unwrap_or(0.).round() as f64)",
            ));
        }
        if self.composing_key_decision && source.contains("/* @composing_key_decision */") {
            source = Cow::Owned(source.replace(
                "/* @composing_key_decision */ !self.scene.route_key(event)",
                "self.scene.route_composing_key(event, None) == Some(false)",
            ));
        }
        if self.composition_cancel_replacement && source.contains("/* @ime_cancel */") {
            source = Cow::Owned(source.replace(
                "/* @ime_cancel */ self.scene.edit(Edit::Cancel)",
                "self.scene.cancel_composition_replacement()",
            ));
        }
        if self.preedit_offsets && source.contains("/* @web_preedit */None") {
            source =
                Cow::Owned(source.replace("/* @web_preedit */None", "editor.preedit_offsets()"));
        }
        source
    }
}

/// Enable input preview only when the selected renderer advertises the complete hook set.
fn standard_input_host(source: &str, features: RendererFeatures) -> String {
    let RendererFeatures {
        clipboard,
        selection,
        parent,
        popup,
        drag,
        drag_effects,
        drag_empty,
        drag_modifiers,
        ..
    } = features;
    let drag_effects = (drag_effects, drag_empty, drag_modifiers);
    if !source.contains("// @dom_route_module")
        || !(source.contains("// @standard_rust") || source.contains("// @dom_route_dispatch"))
    {
        return source.to_owned();
    }
    let clipboard_source = if clipboard {
        include_str!("emit/clipboard.rs")
    } else {
        ""
    };
    let selection_source = if selection {
        include_str!("emit/selection.rs")
    } else {
        ""
    };
    let transport = match (drag, drag_effects) {
        (true, (true, true, _)) => include_str!("emit/drag_empty.rs"),
        (true, (true, false, _)) => concat!(
            include_str!("emit/drag_primary.rs"),
            include_str!("emit/drag_required.rs")
        ),
        (true, _) => include_str!("emit/drag_primary.rs"),
        _ => "",
    };
    let callbacks = if !drag {
        ""
    } else if drag_effects.0 && drag_effects.2 {
        include_str!("emit/drag_native.rs")
    } else if drag_effects.0 {
        concat!(
            include_str!("emit/drag_callbacks.rs"),
            "\n",
            include_str!("emit/drag_end_effect.rs")
        )
    } else {
        include_str!("emit/drag_callbacks.rs")
    };
    let drag_module = if drag && drag_effects.0 {
        concat!(
            include_str!("emit/drag.rs"),
            "\n",
            include_str!("emit/drag_effects.rs")
        )
    } else if drag {
        concat!(
            include_str!("emit/drag.rs"),
            "\n",
            include_str!("emit/drag_bool.rs"),
            "\n",
            include_str!("emit/drag_target.rs")
        )
    } else {
        include_str!("emit/drag_target.rs")
    };
    let scoped = source
        .lines()
        .find(|line| line.starts_with("struct Live ") || line.starts_with("struct Live<"))
        .is_some_and(|line| line.starts_with("struct Live<"));
    // Standard input is appended after the offline host specializes its
    // borrowed document. Both impls must follow the host's lifetime.
    let standard = include_str!("emit/standard.inc");
    let standard = if scoped {
        standard
            .replace("impl Live {", "impl Live<'_> {")
            .replace("impl Template {", "impl Template<'_> {")
    } else {
        standard.to_owned()
    };
    let standard = if features.slider {
        format!("{}\n{}", include_str!("emit/range.inc"), standard
            .replace("// @range_state","ranges:std::rc::Rc<RangeInputs>,")
            .replace("// @range_init","let ranges=state.ranges.clone(); let range_tree=std::rc::Rc::downgrade(tree);")
            .replace("// @range_raw","if let Some(t)=range_tree.upgrade(){ranges.raw(&t,scene,event,reply);}")
            .replace("// @range_cleanup","state.ranges.prune(tree);")
            .replace("// @range_register","if let Some((limits,now))=m.semantics.slider {state.ranges.register(scene,tree,h,RangeInput{limits,now,plain:spec.interaction[m.variant].3,controlled:matches!(spec.value_now,Some((true,_))),vertical:spec.interaction[m.variant].8,rtl:m.rtl,disabled:m.disabled||m.hidden})?;}"))
    } else {
        standard
    };
    let callbacks = callbacks.replace(
        "scene.on_drag_move_with_modifiers(move |h, xy, m| { tree.move_drag(h, xy, m); });",
        if features.drag_move_preview {
            "scene.on_drag_move_preview(move |h, xy, m| tree.move_drag(h, xy, m));"
        } else {
            "scene.on_drag_move_with_modifiers(move |h, xy, m| { tree.move_drag(h, xy, m); });"
        },
    );
    source.replace("// @dom_route_module",&format!("use ruvue_runtime::app::{{WebValue as ListenerWebValue, OverlaySelection as ListenerOverlaySelection, OverlayGeometry as ListenerOverlayGeometry}};\nmod standard_input {{ {} {} {} {} }}\n{}",concat!(include_str!("emit/raw_input.rs"),"\n",include_str!("emit/toggle.rs")),clipboard_source,selection_source,format_args!("{transport}\n{drag_module}\n{callbacks}"),standard))
    .replace("// @inline_query",r#"if live.native_events.inline_document &&
        matches!(op,W::First(_)|W::All(_)|W::ById(_)|W::Matches(_)|W::Closest(_)|W::Parent|W::Children|W::ChildCount|W::ChildAt(_)|W::LastChild|W::NamedItem(_)|W::Next|W::Previous|W::Contains(_)|W::TextContent|W::LocalName|W::Connected|W::Classes|W::Attribute(_)){
            return live.native_events.document.borrow().query(instance,op)
        }"#)
    .replace("// @reconcile_mouse", if features.retained_hover {
        "tree.reconcile_mouse(scene,||scene.retained_hovered_node());"
    } else { "" })
    .replace("/* @mouse_target */", if features.retained_hover {
        "&& !self.native_events.tree.has_mouse_target()"
    } else { "" })
    .replace("// @reconcile_stationary", if features.retained_hover {
        "if self.native_events.ready && self.interaction.and_then(|i|i.hover)!=input.hover{return true;}"
    } else { "" })
    .replace("/* @popover_listener_body */", "$($body)*")
    .replace("// @anchored_toggle_close",r#"if self.native_events.ready && self.specs[k.0].popup.is_some_and(|(..,anchored)|anchored) && self.specs[k.0].close.is_none(){
        self.before_toggle(h,false,None);
        self.queue_toggle(h,false,None);
        self.native_events.toggles.flush_target(&self.native_events.tree,h);
    }"#)
    .replace("/* @auto_drag */",if drag {" || s.href.is_some() || s.href_field.is_some() || s.image.is_some()"}else{""})
    .replace("// @drag_source", if drag {include_str!("emit/drag_source.inc")}else{r#"if m.semantics.draggable==Some(true){return Err("draggable requires Ruvis drag-events revision 1".into())}"#})
    .replace("// @drag_install",if drag{"tree.install_drag(scene);"}else{""})
    .replace("// @dialog_state",if popup{"dialogs:std::rc::Rc<std::cell::RefCell<std::collections::HashSet<Handle>>>,"}else{""})
    .replace("// @dialog_install",if popup{include_str!("emit/dialog_events.inc")}else{r#"
        if self.specs.iter().any(|t|t.standard.iter().any(|(name,..)|matches!(name.split('.').next(),Some("cancel"|"close")))){
            return Err("Dialog events require Ruvis popup-events revision 1".into());
        }"#})
    .replace("// @retire_dialog_handle",if popup{r#"// Rebuilding the physical layer does not close a surviving dialog.
                    if self.specs[k.0].source_tag=="dialog" && self.specs[k.0].popup.is_some_and(|(..,anchored)|!anchored)
                        && desired.iter().any(|d| &d.key==k && d.generation==self.mounted[k].generation) {
                        self.native_events.dialogs.borrow_mut().remove(&h);
                    }"#}else{""})
    .replace("// @dialog_register",if popup{r#"if spec.source_tag=="dialog" && spec.popup.is_some_and(|(..,anchored)|!anchored){state.dialogs.borrow_mut().insert(h);}"#}else{""})
    .replace("// @check_node_parent", if parent {""} else {r#"if spec.graphics.is_some() && matches!(plan.kind,Kind::Dblclick|Kind::Click){return Err("Graphics activation requires Ruvis node-parent revision 1".into())}"#})
    .replace("// @node_parent", if parent {r#"
        let mut cursor=h;
        while let Some(node)=cursor {
            if let Some(el)=tree.input_target(node){return Some(el)}
            cursor=scene.node_parent(node);
        }"#}else{""})
    .replace("// @logical_click",r#"
        let (x,y)=((l+r)/2,(t+b)/2);
        if self.scene.hit_test(x,y).is_none() {
            let tree=&self.live.native_events.tree;
            if let Some(el)=tree.element(h)
                && tree.router.listens_on_path(el,&[ruvue_runtime::events::Kind::Click]) {
                self.move_pointer(x,y);
                let tree=&self.live.native_events.tree;
                let hit=self.scene.hovered_node().and_then(|node|tree.input_target(node));
                if hit.and_then(|at|tree.router.common_target(at,el))!=Some(el){
                    return Err("Click target is outside the visible input scope".into())
                }
                self.press_pointer(x,y);
                self.flush()?;
                self.release_pointer(x,y,true)?;
                return Ok(None)
            }
        }"#)
    .replace("} else if require_action {","} else if require_action && !self.live.native_events.tree.logical_activation() {")
    .replace("// @selection_config_changed","self.native_events.selection_configured=false;self.native_events.select_fields.clear();")
    .replace("// @install_selection",if selection {r#"
            let observe=self.specs.iter().flat_map(|s|s.standard.iter()).any(|(name,_,_)|
                matches!(name.split('.').next(),Some("select"|"selectionchange")));
            tree.observe_selection(scene,observe);
    "#}else{""})
    .replace("// @seed_selection",if selection {"tree.seed_selection(scene,h,el);"}else{""})
    .replace("// @install_clipboard",if clipboard {"tree.install_clipboard(scene);"}else{""})
    .replace("// @check_clipboard",if clipboard {""}else{r#"if matches!(plan.kind,Kind::Copy|Kind::Cut|Kind::Paste){return Err("Clipboard events require Ruvis clipboard-preview revision 1".into())}"#})
    .replace("// @clipboard_command",if clipboard {r#"
        if matches!(name.as_str(),"c"|"x"|"v") {
            use ui::{Clipboard,ClipboardCommand};
            let mut memory=ui::MemoryClipboard::default();
            memory.write(ui::Transfer::Text(self.input.clipboard.clone()))?;
            let command=match name.as_str(){"c"=>ClipboardCommand::Copy,"x"=>ClipboardCommand::Cut,_=>ClipboardCommand::Paste};
            self.scene.dispatch_clipboard(command,&mut memory)?;
            if let ui::Transfer::Text(text)=memory.read("text/plain")?{self.input.clipboard=text;}
            return Ok(());
        }
    "#}else{""})
    .replace("// @range_restore",if features.slider {r#"
        if let Some((limits,_))=d.semantics.slider && !matches!(t.value_now,Some((true,_))) && let Some(old)=prev.as_ref() && retained && old.generation==d.generation
            && let Some(value)=self.native_events.ranges.draft(old.handle) {
            d.semantics.slider=Some((limits,limits.value(&value.to_string())));
        }
    "#}else{""})
    .replace("// @dom_route_start",r#"
        if !self.native_events.ready && self.needs_standard_input(){self.native_events.motions.install(scene);}
        let state=&mut self.native_events;
        state.patch_document=std::mem::take(&mut state.document_current)
            && state.selection_configured && !state.dynamic && !state.inline_document
            && (self.fixed.is_some() || self.flat.is_some() && self.specs.iter().all(|t|
                t.editor.is_none() && t.selection.is_none() && t.draggable.is_none()
                && t.href.is_none() && t.href_field.is_none() && t.image.is_none()
                && !matches!(t.source_tag,"input"|"select"|"textarea"|"details"|"summary"|"form"|"dialog")
                && !t.standard.iter().any(|(name,..)|name.starts_with('['))));
    "#)
    .replace("// @event_structure",r#"
        self.native_events.patch_document &= keep.is_none() && !branch
            && (local.is_some() || self.flat.as_ref().is_some_and(|f|f.switches==model.switches));
    "#)
    .replace("// @fixed_document",r#"
        // One borrow for the local diff. This loop has no user callbacks.
        let mut patch_doc=self.native_events.patch_document.then(||self.native_events.document.borrow_mut());
    "#)
    .replace("// @event_paint",r#"
        // FixedPaint::record only accepts actual source elements.
        if let Some(doc)=patch_doc.as_deref_mut()
            && !NativeEvents::write_content(doc,model.switches,t,node,classes,text) {
            self.native_events.patch_document=false;
            patch_doc=None;
        }
    "#)
    .replace("// @event_update",r#"
        if self.native_events.patch_document && !self.native_events.patch_element(model.switches,t,prev,&next){
            self.native_events.patch_document=false;
        }
    "#)
    .replace("// @resource_events",r#"if self.native_events.ready {
            self.native_events.tree.image_events(&events);
        }"#)
    .replace("// @dom_route_focus",if features.disabled_blur {
        "if live.native_events.ready && (!live.native_events.tree.pending_down_focus.replace(false) || live.keys.borrow().is_empty()) {live.native_events.tree.sync_focus(scene);}"
    }else{"if live.native_events.ready{live.native_events.tree.sync_focus(scene);}"})
    .replace("// @dom_route_flush","if live.native_events.ready{live.native_events.sample_window_size(scene);live.native_events.motions.flush(&live.native_events.tree);live.native_events.toggles.flush(&live.native_events.tree);live.native_events.tree.flush_search(scene);live.native_events.tree.sync_focus(scene);/* @flush_range *//* @flush_selection */sent|=!live.keys.borrow().is_empty();}")
    .replace("/* @flush_range */",if features.slider {"sent|=live.native_events.ranges.flush(scene,&live.native_events.tree);"}else{""})
    .replace("/* @flush_selection */",if selection {"live.native_events.tree.flush_selection();"}else{""})
    .replace("// @dom_choice_model",r#"if self.native_events.ready && spec.source_tag=="input" && matches!(spec.role,Some("checkbox"|"radio"|"switch")){return false;}"#)
    .replace("// @prune_subscriptions",r#"{
        let state=&mut live.native_events;
        let mut subscriptions=state.subscriptions.borrow_mut();let count=subscriptions.len();
        subscriptions.retain(|_,reg|reg.active() || reg.bind(&state.tree.router,None));
        if count!=subscriptions.len(){state.hooks.prune(scene,&state.tree,&subscriptions);}
    }"#)
    .replace("// @web_listeners",include_str!("emit/web_listeners.inc"))
    .replace("fn needs_standard_input(&self)->bool {","fn needs_standard_input(&self)->bool {self.native_events.dynamic || ")
    .replace("// @selection_render","self.observe_select_render(&desired,partial);")
    .replace("// @dom_route_state","native_events: NativeEvents,")
    .replace("// @dom_route_init","native_events: Default::default(),")
    .replace("/* @publish_focus */ false", if features.focus_eligibility {"true"}else{"false"})
    .replace("/* @listener_eligible */ false", if features.focus_eligibility {"scene.focus_eligible(h)"}else{"false"})
    .replace("/* @focus_blocked */ false", if features.focus_eligibility {"!scene.focus_eligible(m.handle)"}else{"false"})
    .replace("// @listener_focus",r#"
        if self.app.take_document_listener_change() && !live.order.is_empty(){
            if let Err(error)=live.sync_standard(scene,&self.model){
                live.keys.borrow_mut().push(RoutedCall::Listener(Err(ruvue_runtime::Error::Script(error))));
            }
        }
        // Raw input borrows Scene. Commit in order after the callback releases it.
        let state=&live.native_events;
        for id in std::mem::take(&mut *state.spin_changes.borrow_mut()){
            if let Some((_,m))=live.by_instance(id){m.apply_spin(scene);}
        }
        // @apply_editor_writes
        state.tree.apply_focus_requests(scene,&state.focus_requests,|id|live.by_instance(id).map(|(_,m)|m.handle));
        // @apply_editor_writes
    "#)
    .replace("// @listener_port",r#"let live=_live; if live.native_events.port.is_none() {
        let spin_attrs=live.native_events.spin_attrs.clone();
        let spin_changes=live.native_events.spin_changes.clone();
        let focus_requests=live.native_events.focus_requests.clone();
        live.native_events.document_host=Some(self.app.clone());
        let forms=live.native_events.forms.clone();
        let form_nav=std::rc::Rc::downgrade(&live.navigation);
        let document=live.native_events.document.clone();
        let subscriptions=live.native_events.subscriptions.clone();
        let bridge=std::rc::Rc::downgrade(&live.native_events.web_port);
        let calls=std::rc::Rc::downgrade(&live.keys);
        let tree=std::rc::Rc::downgrade(&live.native_events.tree);
        let app=self.app.clone();
        let effects=self.effects.clone();
        let dirty=self.web_dirty.clone();
        live.native_events.port=Some(self.session.worker.listener_port().with_document(self.app.clone(),move|target,op|{
            use ruvue_runtime::app::{WebOp as W,WebValue as V,WebError};
            match op{
                W::EnvironmentPhase(name,capture,window)=>{
                    let Some(tree)=tree.upgrade() else{return V::Missing};
                    V::Classes(tree.router.script_environment_phase(&name,capture,window))
                }
                W::FormActivation|W::FormFinish(_)|W::FormReport(_)=>{
                    let Some(nav)=form_nav.upgrade() else{return V::Missing};
                    script_form_action(&forms,&nav,target,&op)
                }
                W::SetPointerCapture(_)|W::HasPointerCapture(_)|W::ReleasePointerCapture(_)=>{
                    let Some(tree)=tree.upgrade() else{return V::Bool(false)};
                    let Some(el)=document.borrow().element(target) else{return V::Bool(false)};
                    V::Bool(pointer_capture_action(&tree.router,el,&op))
                }
                W::Subscribe(ref name,capture,once,id)|W::SubscribeScript(ref name,capture,once,id,_)|W::SubscribeEnvironment(ref name,capture,once,id,_,_)=>{
                    let Some(tree)=tree.upgrade() else{return V::Bool(false)};
                    let el=if let W::SubscribeEnvironment(_,_,_,_,_,window)=op {
                        tree.router.environment_target(window)
                    } else {
                        let Some(el)=document.borrow().element(target) else{return V::Bool(false)};
                        el
                    };
                    let Ok(mut entries)=subscriptions.try_borrow_mut() else{return V::Failure(WebError::CallbackException)};
                    if entries.len()>=256 || entries.contains_key(&id){return V::Failure(WebError::ListenerLimit)}
                    let mut reg=app.registration(id,target,name.as_str(),capture,once);
                    if let W::SubscribeScript(_,_,_,_,passive)|W::SubscribeEnvironment(_,_,_,_,passive,_)=op{
                        register_script(&mut reg,passive,id,bridge.clone(),calls.clone());
                    }
                    if !reg.bind(&tree.router,Some(el)){return V::Bool(false)}
                    let result=if matches!(op,W::SubscribeScript(..)|W::SubscribeEnvironment(..)){V::Text(reg.script_order())}else{V::Bool(true)};
                    entries.insert(id,reg);
                    dirty.set(true);
                    result
                }
                W::Observe(..)|W::ReadObservation(_)=>{
                    let write=matches!(op,W::Observe(..));
                    let Ok(mut effects)=effects.try_borrow_mut() else{return V::Failure(WebError::CallbackException)};
                    let v=effects.observation(target,op);
                    if write && matches!(v,V::Number(_)){dirty.set(true)}
                    v
                }
                W::SetAriaValueNow(value)=>{
                    let attrs=spin_attrs.borrow();
                    let Some(a)=attrs.get(&target) else{return V::Bool(false)};
                    a.reflect(value);
                    spin_changes.borrow_mut().insert(target);
                    dirty.set(true);
                    V::Bool(true)
                }
                W::Attribute(name) if name.eq_ignore_ascii_case("aria-valuenow")=>{
                    spin_attrs.borrow().get(&target).and_then(|a|a.raw.borrow().clone()).map_or(V::Missing,V::Text)
                }
                W::Checked|W::Indeterminate=>document.borrow().element(target).and_then(|el|{
                    let tree=tree.upgrade()?;
                    if let Some(state)=tree.router.checkbox(el){
                        Some(if matches!(op,W::Checked){state.checked}else{state.indeterminate})
                    }else{
                        tree.router.radio_checked(el).map(|checked|matches!(op,W::Checked)&&checked)
                    }
                }).map_or(V::Missing,V::Bool),
                // @request_editor_value
                W::Value=>document.borrow().element(target)
                    .and_then(|el|tree.upgrade()?.editor_value(el))
                    .map_or(V::Missing,V::Text),
                W::Selection | W::SelectedText=>document.borrow().element(target)
                    .and_then(|el|Some(tree.upgrade()?.editor_selection(el,matches!(op,W::SelectedText))))
                    .unwrap_or(V::Missing),
                W::ClientWidth|W::ClientHeight|W::OffsetWidth|W::OffsetHeight=>document.borrow().element(target)
                    .and_then(|el|tree.upgrade()?.box_size(el,matches!(op,W::ClientWidth|W::ClientHeight)))
                    .map_or(V::Missing,|size|V::Number(size[usize::from(matches!(op,W::ClientHeight|W::OffsetHeight))].round().into())),
                W::ScrollWidth=>document.borrow().element(target)
                    .and_then(|el|tree.upgrade()?.scroll_width(el)).map_or(V::Missing,V::Number),
                W::ScrollHeight=>document.borrow().element(target)
                    .and_then(|el|tree.upgrade()?.scroll_height(el)).map_or(V::Missing,V::Number),
                W::OverlayGeometry=>document.borrow().element(target)
                    .and_then(|el|tree.upgrade()?.overlay_geometry(el)).map_or(V::Missing,V::Geometry),
                W::SelectedOverlayCandidate=>document.borrow().element(target)
                    .and_then(|el|tree.upgrade()?.selected_overlay_candidate(el)).map_or(V::Missing,V::Overlay),
                W::Rect=>{
                    let doc=document.borrow();
                    let Some([x,y,w,h])=doc.element(target)
                        .and_then(|el|tree.upgrade()?.client_rect(el,doc.boxless(target))) else {return V::Missing};
                    V::Rect(ruvue_runtime::app::DomRect::new(x.into(),y.into(),w.into(),h.into()))
                }
                W::Dispatch(name,detail,bubbles,cancelable,composed)=>{
                    let Some(tree)=tree.upgrade() else{return V::Failure(ruvue_runtime::app::WebError::Disconnected)};
                    let Some(el)=document.borrow().element(target) else{return V::Failure(ruvue_runtime::app::WebError::Disconnected)};
                    let event=ruvue_runtime::events::Event::custom(name,detail,ruvue_runtime::events::EventInit{bubbles,cancelable,composed});
                    match tree.router.dispatch_event(el,&event){
                        Ok(accepted)=>V::Bool(accepted),
                        Err(ruvue_runtime::events::Error::Unmounted)=>V::Failure(ruvue_runtime::app::WebError::Disconnected),
                        Err(_)=>V::Failure(ruvue_runtime::app::WebError::CallbackException),
                    }
                }
                W::Click=>{
                    let Some(tree)=tree.upgrade() else{return V::Failure(ruvue_runtime::app::WebError::Disconnected)};
                    let Some(el)=document.borrow().element(target) else{return V::Failure(ruvue_runtime::app::WebError::Disconnected)};
                    if !tree.router.mounted(el){return V::Failure(ruvue_runtime::app::WebError::Disconnected)}
                    match tree.router.click_then(el,||{
                        if let Some(nav)=form_nav.upgrade(){
                            activate_form_button(&forms,target,&tree,&nav);
                        }
                    }){
                        Ok(())=>V::Bool(true),
                        Err(ruvue_runtime::events::Error::Unmounted)=>V::Failure(ruvue_runtime::app::WebError::Disconnected),
                        Err(_)=>V::Failure(ruvue_runtime::app::WebError::CallbackException),
                    }
                }
                W::Focus=>{
                    let Some(el)=document.borrow().focus_candidate(target) else{return V::Bool(false)};
                    let mut requests=focus_requests.borrow_mut();
                    if requests.last()!=Some(&(target,el,true)){requests.push((target,el,true))}
                    dirty.set(true);
                    V::Bool(true)
                }
                W::Blur|W::Active=>{
                    let active=focus_requests.borrow().last().map(|v|v.2.then_some(v.0)).unwrap_or_else(||{
                        let el=tree.upgrade()?.active_element()?;
                        document.borrow().instance_of(el)
                    });
                    if matches!(op,W::Blur) {
                        if active!=Some(target){return V::Bool(false)}
                        let Some(el)=document.borrow().element(target) else{return V::Bool(false)};
                        focus_requests.borrow_mut().push((target,el,false));
                        dirty.set(true);
                        return V::Bool(true)
                    }
                    V::Nodes(active.into_iter().collect())
                }
                _=>document.borrow().query(target,op),
            }
        }));
        *live.native_events.web_port.borrow_mut()=live.native_events.port.clone();
    }"#)
    .replace("/* @projection_slots */SLOTS",if source.contains("document().slots"){"document().slots"}else{"SLOTS"})
    .replace("/* @projection */project_listener",if source.contains("// @standard_rust"){"project_listener"}else{"project_script_listener"})
    .replace(r#"/* @dom_method */("__rvStandard",vec![V::String(event.into()),V::String(row.into())])"#,if source.contains("// @standard_rust"){r#"("__rvStandard",vec![V::String(event.into()),V::String(row.into())])"#}else{"(handler(event),vec![V::String(row.into())])"})
    .replace("// @search_enter", if features.search_box {
        r#"if !event.ctrl && !event.alt && !event.meta
            && matches!(scene.semantics(*target),Some((_,ui::Role::SearchBox)))
            && let Some(editor)=scene.editor(*target) && !editor.composing() {
                if !editor.is_read_only() && tree.router.listens_on_path(el,&[Kind::Beforeinput]) {
                    reply.prevent_default=tree.fire(el,Kind::Beforeinput,Data::Input{
                        target_value:Some(editor.text().into()),data:None,
                        input_type:"insertLineBreak".into(),is_composing:false,
                    },true);
                }
                if !reply.prevent_default {tree.search_tasks.borrow_mut().push(el);}
            }"#
    } else { "" })
    .replace("// @search_escape", if features.search_clear {
        r#"if let RawInput::Key{target,event,..}=event && event.pressed && event.key=="Escape" && scene.can_clear_search(*target) {return}"#
    } else { "" })
    .replace("// @search_preview", if features.search_clear {
        r#"ClearSearch => {
            tree.watch_change(el,false);
            if let Some(state)=tree.changes.borrow_mut().get_mut(&el) {
                state.preview(editor.text());
            }
            return false;
        },"#
    } else { "" })
    .replace("// @search_result", if features.search_clear {
        r#"if matches!(cmd, ui::Edit::ClearSearch) && matches!(outcome, ui::EditOutcome::Changed) {
            let text=editor.text();
            if let Some(state)=tree.changes.borrow_mut().get_mut(&el) {
                state.edited(text, true);
            }
            tree.fire(el,Kind::Input,Data::TextCommit(text.to_owned()),false);
            if tree.router.mounted(el) {
                tree.fire(el,Kind::Search,Data::TextCommit(text.to_owned()),false);
            }
        }"#
    } else { "" })
    .replace("// @request_editor_value", if features.editor_value {r#"W::SetValue(value)=>{
                    let Some(el)=document.borrow().element(target) else{return V::Bool(false)};
                    let accepted=tree.upgrade().is_some_and(|t|t.request_value(target,el,value));
                    if accepted {dirty.set(true);}
                    V::Bool(accepted)
                },"#}else{""})
    .replace("// @editor_assign_api",if features.editor_value {include_str!("emit/editor_value.inc")}else{""})
    .replace("// @apply_editor_writes",if features.editor_value {"self.apply_editor_writes(live,scene);"}else{""})
    .replace("// @set_editor_value",if features.editor_value {"if let W::SetValue(value)=op{return V::Bool(self.assign_value(live,scene,node,&value))}"}else{""})
    .replace("// @drop_editor_assignment",if features.editor_value {"if self.specs[k.0].editor.is_some() && !keep.contains(k){self.native_events.tree.reset_editor(m.handle);}"}else{""})
    .replace("// @skip_assigned",if features.editor_value {"if live.native_events.tree.assigned(node.handle,Some(text)){continue}"}else{""})
    .replace("false /* @assigned_editor */",if features.editor_value {r#"t.editor.is_some() && prev.as_ref().is_some_and(|p|{
                let text=scene.editor(p.handle).filter(|e|!t.password && !e.is_password()).map(|e|e.text());
                self.native_events.tree.assigned(p.handle,text)
            })"#}else{"false"})
    .replace("// @discard_assignment",if features.editor_value {r#"if assigned && !same_model && let Some(p)=&prev {
                self.native_events.tree.discard_assignment(p.handle);
            }"#}else{""})
    .replace("/* @preedit_offsets */None", if features.preedit_offsets {"editor.preedit_offsets()"} else {"None"})
    .replace("// @key_value_hook", if features.editor_value {
        "let owner=self.clone();scene.on_key_value_requests(move |_,h|owner.key_writes(h));"
    } else {""})
    .replace("// @composition_transfer_hook", if features.composition_focus_transfer {
        r#"let owner=self.clone();
        scene.on_composition_focus_transfer(move |s,h,data,changed,prior| {
            INPUT_SCENE.set(s,||owner.transfer_composition(s,h,data,changed,prior));
        });"#
    } else {""})
    .replace("// @composition_start_hook", if features.composition_start {
        r#"let owner=self.clone();
        scene.on_composition_start(move |s,h|owner.element(h).is_some_and(|el|
            INPUT_SCENE.set(s,||{
                let selected=s.editor(h).filter(|e|!e.is_password()).map(|e|e.selected().to_owned()).unwrap_or_default();
                let Ok(start)=owner.fire_result(el,Kind::Compositionstart,Data::Composition(selected),true) else{return false};
                // Finish a vetoed session after start dispatch unwinds. A stale target is not a veto.
                if start.default_prevented && start.target_alive && owner.element(h)==Some(el) && owner.router.mounted(el) {
                    owner.fire(el,Kind::Compositionend,Data::Composition(String::new()),false);
                }
                start.default_prevented || !start.target_alive
            })));"#
    } else {""})
    .replace("/* @can_cancel_composition */ false",if features.composition_start {"true"}else{"false"})
    .replace("// @dom_route_variant","Listener(ruvue_runtime::Result<()>), Notification(String,Vec<ruvue_runtime::Value>,Box<ruvue_runtime::events::dom::Frame>),")
    .replace("false /* @invalid_event */","live.form_event(m.handle,ruvue_runtime::events::Kind::Invalid,None)")
    .replace("false /* @unhandled_edit */",r#"t.editor.is_some() && t.standard.iter().any(|(name,_,_)|name.split('.').next()==Some("input")) && prev.as_ref().is_some_and(|p|self.native_events.tree.unhandled_edit(p.handle))"#)
    .replace("// @skip_unhandled_edit","if live.native_events.tree.unhandled_edit(node.handle){continue;}")
    .replace("// @clear_change_baseline","live.native_events.tree.reset_editor(node.handle);")
    .replace("// @dispatch_form_event",r#"if accepted.is_none() && live.form_event(form.handle,if reset{ruvue_runtime::events::Kind::Reset}else{ruvue_runtime::events::Kind::Submit},submitter){return Ok(());}
        if !reset {
            let tree=&live.native_events.tree;
            if let Some(el)=tree.element(form.handle)
                && tree.router.listens_on_path(el,&[ruvue_runtime::events::Kind::Formdata]){
                let entries=controls.iter().filter_map(|&k|{
                    let t=&live.specs[k.0];
                    let m=&live.mounted[k];
                    let name=m.semantics.choice.as_ref().map(|c|c.name.as_str()).or_else(||m.semantics.button_attrs.as_ref()?.first()?.as_deref()).or(t.entry_name)?;
                    if name.is_empty() || m.disabled{return None}
                    let value=if t.editor.is_some(){scene.editor(m.handle)?.text().to_owned()}
                    else if t.button_action==Some("submit") && submitter==Some(m.handle){m.semantics.button_attrs.as_ref().and_then(|attrs|attrs[1].clone()).unwrap_or_default()}
                    else if t.native_choice && matches!(t.role,Some("radio"|"checkbox"|"switch")) && m.state{m.semantics.choice.as_ref()?.value.clone()}
                    else if t.native_choice && t.role==Some("combobox"){self.model.fields.get(t.entry_value?)?.strip_prefix('+')?.to_owned()}
                    else{return None};
                    Some((name.to_owned(),value))
                });
                tree.router.construct_form_data(el,entries).map_err(|e|ScriptError::Script(format!("Form data: {e:?}")))?;
            }
        }"#)
    // Rust projects optional target IDs as strings. Script listeners keep the nullable object.
    .replace("// @static_script_binding",if source.contains("// @standard_rust"){""}else{"let script_index=index;let script_binding=plan.binding.clone();"})
.replace("// @dynamic_script_binding",if source.contains("// @standard_rust"){""}else{r#"let script_index=i;let script_binding=event_binding::lower(&format!("@{ty}{mods}"),Handler::Any,byte).map_err(|e|e.reason.to_string())?.binding;"#})
.replace("// @script_site",if source.contains("// @standard_rust"){""}else{r#"
if !event_binding::host_action(event) || event_binding::control_steps(event).is_some() || event_binding::template_click(event,false).is_some(){
 let method=if event_binding::host_action(event){""}else{&handler(event)};
 if let Some(link)=site.script_site(&tree.router,script_binding,method,key.row(),event){
 state.document.borrow_mut().register_script(m.instance,link.with_generation(m.versions[script_index].clone()));
 }
}"#})
.replace("/* @script_payload */true",if source.contains("// @standard_rust"){"false"}else{"true"})
    .replace("/* @missing_target */V::Null",if source.contains("// @standard_rust"){"V::String(String::new())"}else{"V::Null"})
    .replace(if source.contains("// @standard_rust"){"// @standard_rust"}else{"// @dom_route_dispatch"},r#"RoutedCall::Notification(name,args,frame)=>{self.session.worker.push_notification(&name,args,frame)?;continue;} RoutedCall::Listener(result)=>{result?;self.session.worker.push("__rvEdited",vec![],Policy::Latest)?;continue;}"#)
    .replace(r#"Err("auxClick requires raw-input revision 1".into())"#,r#"
        for phase in [ui::PointerPhase::Start,ui::PointerPhase::End] {
            self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase,position:[_x as f64,_y as f64],pressure:None,tilt:None},_button,self.pointer_modifiers());
            self.flush()?;
        }
        Ok(())"#)
    .replace("impl ScenarioInput {", &"impl Preview { fn pointer_modifiers(&self)->ui::ActivationModifiers { let [shift,ctrl,alt,meta]=self.input.modifiers(); ui::ActivationModifiers{shift,ctrl,alt,meta} } } impl ScenarioInput {".replace("impl Preview {",if scoped {"impl Preview<'_> {"}else{"impl Preview {"}))
    .replace("// @drag_modifiers", if drag && drag_effects.0 {"self.scene.set_drag_modifiers(self.pointer_modifiers());"} else {""})
    .replace("false /* @contact_preview */", "self.scene.preview_pointer(sample,if phase==ui::PointerPhase::Move{-1}else{0},self.pointer_modifiers())")
    .replace("None /* @wheel_preview */",r#"Some({
                    let [shift,ctrl,alt,meta]=keys;
                    let scale=if lines {1.}else{f64::from(self.scale)};
                    self.scene.preview_wheel([f64::from(x),f64::from(y)],[dx*scale,dy*scale],lines,ui::ActivationModifiers{shift,ctrl,alt,meta})
                })"#)
    .replace("self.scene.pointer_move(x, y);","if self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase:ui::PointerPhase::Move,position:[x as f64,y as f64],pressure:None,tilt:None},-1,self.pointer_modifiers()){return;} self.scene.pointer_move(x,y);")
    .replace("fn press_pointer(&mut self, x: i32, y: i32) {","fn press_pointer(&mut self, x: i32, y: i32) { if self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase:ui::PointerPhase::Start,position:[x as f64,y as f64],pressure:None,tilt:None},0,self.pointer_modifiers()){return;}")
    .replace("fn release_pointer(&mut self, x: i32, y: i32, require_action: bool) -> Check<()> {","fn release_pointer(&mut self, x: i32, y: i32, require_action: bool) -> Check<()> { if self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase:ui::PointerPhase::End,position:[x as f64,y as f64],pressure:None,tilt:None},0,self.pointer_modifiers()){self.scene.cancel_pointer_action();return Ok(());}")
}

fn element_blur_host(source: &str) -> String {
    source
        .replace(
            "// @blur_closed_popover",
            "self.blur_closed_popover(scene)?;",
        )
        .replace(
            "// @blur_removed_element",
            r#"// Close overlays first so their own focus restoration is preserved.
        // Detached DOM nodes do not transfer focus to a sequential neighbour.
        if let Some(focus) = scene.focused()
            && let Some((key, m)) = old.iter().find(|(_,m)| m.handle == focus)
            && !keep.contains(key)
            && !desired.iter().any(|d| &d.key == key && d.generation == m.generation)
        {
            // Parked rows still exist logically. Clear native focus before
            // removal to prevent Ruvis from focusing a surviving neighbour.
            scene.blur_if_focused(focus).map_err(|e|format!("Detach focus: {e:?}"))?;
            if !self.parked_focus.as_ref().is_some_and(|(k,_)| k == key) {
                // @detach_origin
            }
        }"#,
        )
        .replace(
            "// @blur_closing_focus",
            r#"scene.blur_if_focused(focus).map_err(|e|format!("Popover blur: {e:?}"))?;"#,
        )
}

/// Enable per-node hit testing only for pointer-events revision 1.
fn pointer_events_host(source: &str) -> String {
    source.replace(r#"/* @pointer_events */ if pointer_excluded { return Err("pointer-events requires renderer revision 1".into()); }"#,r#"scene.set_pointer_events(h,!pointer_excluded).map_err(|e|format!("Pointer events: {e:?}"))?;"#)
}

/// Raw-input revision 1 exposes the exact device scale before layout.
fn media_scale_host(source: &str) -> String {
    source.replace("/* @media_scale */ None", "Some(_scene.scale_factor())")
}

#[test]
fn standard_input_respects_borrowed_preview_templates() {
    for (declaration, expected) in [
        ("struct Live {}", "impl Template {"),
        ("struct Live<'d> {}", "impl Template<'_> {"),
    ] {
        let host = format!("{declaration}\n// @dom_route_module\n// @standard_rust");
        let output = standard_input_host(&host, RendererFeatures::default());
        assert!(output.contains(expected));
        assert_eq!(
            output.contains("impl Template {"),
            declaration == "struct Live {}"
        );
    }
}

#[test]
fn preview_grid_capabilities_are_independent() {
    let host = r#"if device {
        /* @device_grid */ return Err("Renderer does not support device-pixel-grid".into())
    } else {
        /* @page_grid */ Scene::new
    }"#;
    for device_pixel_grid in [false, true] {
        for page_pixel_grid in [false, true] {
            let features = RendererFeatures {
                device_pixel_grid,
                page_pixel_grid,
                ..Default::default()
            };
            let code = features.assemble(host);
            assert_eq!(code.contains("Scene::with_device_grid"), device_pixel_grid);
            assert_eq!(code.contains("Scene::with_page_grid"), page_pixel_grid);
            assert_eq!(code.contains("Scene::new"), !page_pixel_grid);
            assert_eq!(code.contains("return Err"), !device_pixel_grid);
        }
    }
}

#[test]
fn overlay_and_escape_capabilities_are_independent() {
    let host = "/* @key_default */ self.scene.dispatch(event)
// @overlay_tab";
    for keyboard_escape in [false, true] {
        for overlay_tab in [false, true] {
            let features = RendererFeatures {
                keyboard_escape,
                overlay_tab,
                ..Default::default()
            };
            let code = features.assemble(host);
            assert_eq!(code.contains("dispatch_escape()"), keyboard_escape);
            assert_eq!(code.contains("set_overlay_dismiss_on_tab"), overlay_tab);
        }
    }
}

#[test]
fn empty_text_requires_renderer_opt_in() {
    let host = "// @empty_text_collapse";
    assert_eq!(RendererFeatures::default().assemble(host), host);
    let code = RendererFeatures {
        empty_text_collapse: true,
        ..RendererFeatures::default()
    }
    .assemble(host);
    assert_eq!(code.matches("scene.set_empty_text_collapse(").count(), 1);
    assert!(code.contains("is_text_visual"));
    assert!(code.contains("t.editor.is_none()"));
    assert!(code.contains("t.run_ids.is_empty()"));
    assert!(code.contains("matches!(&t.runs[..], [] | [(0 | 1, _)])"));
    assert!(code.contains("t.role.is_none()"));
    assert!(code.contains("t.image.is_none()"));
    assert!(!code.contains("\"button\""));
}

#[test]
fn paragraph_direction_follows_text_and_editor_handles() {
    let host = "// @bidi_base_direction";
    assert_eq!(RendererFeatures::default().assemble(host), host);
    let code = RendererFeatures {
        paragraph_direction: true,
        ..Default::default()
    }
    .assemble(host);
    assert!(code.contains("(is_text_visual || t.editor.is_some())"));
    assert!(code.contains("old.handle!=h || old.rtl!=rtl"));
    assert_eq!(code.matches("scene.set_paragraph_direction(").count(), 1);
}

#[test]
fn marker_runs_preserve_surrounding_source_and_replacement_order() {
    let features = RendererFeatures {
        paragraph_direction: true,
        run_styles: true,
        element_blur: true,
        overlay_tab: true,
        overlay_pixel_snap: true,
        editor_typography: true,
        ..Default::default()
    };
    let padding = "let name = \"中🙂\";\r\n".repeat(900);
    for host in [
        format!("{padding}// @bidi_base_direction\n{padding}"),
        format!("{padding}// @run_styles\r\n{padding}// @overlay_tab\n// @run_styles\n{padding}"),
        format!("// @blur_removed_element\n{padding}// @editor_typography"),
        format!("{padding}/* @media_scale */ None\n{padding}\0// @overlay_pixel_snap"),
        format!("{padding}let email = \"example@host\";\n{padding}"),
        padding,
    ] {
        assert_eq!(
            features.marker_lines(&host),
            features.replace_markers(&host)
        );
    }
}
