use ruvue_runtime::view::binary as rvui;
type ViewPaint=rvui::Paint;
type Wire=rvui::View;
fn table<T>(it: impl Iterator<Item = T>) -> ViewTable<T> {
    if it.size_hint().1 == Some(0) { Default::default() } else { it.collect() }
}
// @symbols
trait Bind<'d> {
    type Output;
    fn bind(&'d self)->Self::Output;
}
impl<'d> Bind<'d> for String {
    type Output=&'static str;
    fn bind(&'d self)->Self::Output{symbol(self)}
}
impl<'d,T:Bind<'d>> Bind<'d> for Option<T>{
    type Output=Option<T::Output>;
    fn bind(&'d self)->Self::Output{self.as_ref().map(Bind::bind)}
}
impl<'d,T:Bind<'d>,const N:usize> Bind<'d> for [T;N]{
    type Output=[T::Output;N];
    fn bind(&'d self)->Self::Output{std::array::from_fn(|i|self[i].bind())}
}
macro_rules! tuple_binding {
    ($($name:ident:$i:tt),*) => {
        impl<'d,$($name:Bind<'d>),*> Bind<'d> for ($($name),*) {
            type Output=($($name::Output),*);
            fn bind(&'d self)->Self::Output {($(self.$i.bind()),*)}
        }
    }
}
tuple_binding!(A:0,B:1);
tuple_binding!(A:0,B:1,C:2);
tuple_binding!(A:0,B:1,C:2,D:3);
macro_rules! scalar_binding{
    ($($t:ty),*)=>{$(impl<'d> Bind<'d> for $t{type Output=$t;fn bind(&'d self)->$t{*self}})*};
}
scalar_binding!(bool,u8,u32,usize);
struct Document {
    size: (u32, u32),
    title: &'static str,
    tab_boundary: ui::TabBoundary,
    tags: ViewTable<&'static str>,
    strings: ViewTable<String>,
    orientation_media: bool,
    motion_media: bool,
    breakpoints: ViewTable<f32>,
    extra_axes:[Vec<f32>;3],
    switches: usize,
    nodes: Vec<rvui::Node>,
    styles: Vec<ViewPaint>,
    #[cfg(feature = "native-view")]
    // @behavior_field
    #[cfg(feature = "native-view")]
    slots: ViewTable<&'static str>,
    #[cfg(feature = "native-view")]
    arrays: ViewTable<&'static str>,
    #[cfg(feature = "native-view")]
    flags: ViewTable<usize>,
    #[cfg(feature = "native-view")]
    kinds: ViewTable<Kind>,
    #[cfg(feature = "native-view")]
    handlers: HashMap<&'static str, &'static str>,
}
// @document_store
// Drop the document guard before entering the blocking desktop loop.
fn development_title()->&'static str {document().title}
#[cfg(feature = "native-view")]
fn handler(name: &str) -> &'static str {
    document().handlers[name]
}
fn install() -> Result<(), String> {
    use std::io::Read;
    let mut bytes=Vec::new();
    (/* @document_reader */).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    // @startup_read
    if bytes.len()>rvui::LIMIT{return Err("View exceeds 128 MiB".into());}
    let value: Wire = /* @read_view */;
    drop(bytes);
    // @startup_parse
    let doc=decode_document(value)?;
    // @startup_decode
    store_document(doc)
        .map_err(|_| "Document already loaded".to_string())
}
fn decode_document(data:Wire)->Result<Document,String>{
    if data.version!=HOST.0 || data.contract!=ui::CONTRACT_VERSION || data.engine!=HOST.1
        || data.renderer!=HOST.2 || data.mode!=HOST.3 {
        return Err("Incompatible development IR version, engine, renderer or mode".into());
    }
    if /* @behavior_check */ {
        return Err("Incompatible development IR behavior contract. Restore the matching executable and view.".into());
    }
    data.validate_tables()?;
    #[cfg(feature = "native-view")]
    let bridge=data.bridge.ok_or("Missing native binding plan")?;
    #[cfg(feature = "native-view")]
    let mut handlers = HashMap::new();
    #[cfg(feature = "native-view")]
    for n in &data.nodes {
        let b=&n.bindings;
        for s in [&b.click,&b.close,&b.reset_action]
            .into_iter().filter_map(Option::as_deref)
            .chain(b.selection.iter().flat_map(|s|s[1..].iter().map(String::as_str)))
            .chain(b.standard.iter().map(|item|item.1.as_str()).filter(|s|!ruvue_runtime::view::event_binding::host_action(s))) {
            let name=/* @event_name */;
            handlers.insert(symbol(s),symbol(&name));
        }
    }
    let doc=Document{
        title:symbol(&data.title),
        tab_boundary:match data.tab_boundary.as_str(){
            "Cycle"=>ui::TabBoundary::Cycle,
            "Stop"=>ui::TabBoundary::Stop,
            "Exit"=>ui::TabBoundary::Exit,
            _=>return Err("Unknown window tab boundary".into()),
        },
        size:data.size,
        switches:data.switches,
        styles:data.styles,
        tags:table(data.nodes.iter().map(|n|symbol(&n.tag))),
        nodes:data.nodes,
        strings:data.strings.into(),
        orientation_media:data.orientation_media,
        motion_media:data.motion_media,
        breakpoints:data.breakpoints.into(),
        extra_axes:{let [height,ratio]=data.extra_axes;[height,ratio,data.resolution]},
        #[cfg(feature = "native-view")]
        // @behavior_init
        #[cfg(feature = "native-view")]
        slots:table(bridge.slots.iter().map(Bind::bind)),
        #[cfg(feature = "native-view")]
        arrays:table(bridge.arrays.iter().map(Bind::bind)),
        #[cfg(feature = "native-view")]
        flags:bridge.flags.into(),
        #[cfg(feature = "native-view")]
        kinds:bridge.kinds.iter().map(|k|match k.as_str(){
            "Float"|"F32"|"F64"=>Ok(Kind::Float), "Int"=>Ok(Kind::Int),
            "String"=>Ok(Kind::String),"Bool"=>Ok(Kind::Bool),
            _=>Err("Invalid slot type")
        }).collect::<Result<Vec<_>,_>>()?.into(),
        #[cfg(feature = "native-view")]
        handlers,
    };
    // @validate_plan
    Ok(doc)
}
fn main() {
    if let Err(e) = install() {
        eprintln!("{e}");
        std::process::exit(2)
    }
// @check_engine
    run_document()
}

fn templates() -> ViewTable<Template> {
    let doc=document();
    // Decoding needs the per-occurrence payload ID, not a second subtree DAG.
    let mut ids=HashMap::new();
    let mut payloads=Vec::new();
    let slots=doc.nodes.iter().enumerate().map(|(i,n)|{
        let key=(n.style_owner.unwrap_or(i),n.literal.is_some(),n.mask);
        *ids.entry(key).or_insert_with(||{payloads.push(key);payloads.len()-1})
    }).collect::<Vec<_>>();
    let mut paints=HashMap::new();
    let bases=std::rc::Rc::new(layout_bases(&doc.styles));
    let blocks:Vec<_>=payloads.iter().map(|&(owner,literal,mask)|{
        let source=&doc.nodes[owner];
        let ids=source.styles.clone();
        let data=table(ids.iter().map(|&i|&doc.styles[i]));
        let variants=data.iter().copied();
        let styles=table(ids.iter().copied().map(|id|paints.entry((id,literal)).or_insert_with(||
            std::rc::Rc::new(decode_style(&doc.styles[id],literal,decode_layout(&doc.styles[id].layout,[0.,0.],&bases[id])))).clone()));
        let effects=styles.clone();
        let layouts=ids.clone();
        let bases=bases.clone();
        let viewport:Vec<bool>=variants.clone().map(|v|v.layout.values().any(|v|matches!(v,rvui::LayoutValue::Formula(..)|rvui::LayoutValue::Comparison(..)))).collect();
        let inherited=source.inherited.clone();
        let lookup=source.lookup.clone();
        let motion_stride=((document().breakpoints.len() * 2 + 1)*(document().extra_axes[0].len()*2+1)*(document().extra_axes[1].len()*2+1)*(document().extra_axes[2].len()*2+1) << (document().switches + usize::from(document().orientation_media))) * 2;
        let layout_doc=document();
        let editor_doc=document();
        std::rc::Rc::new(TemplateBlock {
            inline_direction:table(variants.clone().map(|v|v.inline_direction)),
            inline_middle:table(variants.clone().map(|v|v.inline_middle)),
            inline_text:table(variants.clone().map(|v|v.inline_text)),
            inline_bidi:table(variants.clone().map(|v|v.inline_bidi)),
            paragraph:table(variants.clone().map(|v|v.paragraph)),
            run_styles: table(variants.clone().map(|v| table(v.runs.iter().map(|r|{
                let (f,b,s,o)=&r.6;
                let (spacing,features,axes)=&r.7;
                (r.0,r.1,r.2,r.3,r.4,r.5,(table(f.iter().map(Bind::bind)),*b,*s,*o),
                 (*spacing,table(features.iter().copied()),table(axes.iter().copied())),(r.8.0.bind(),r.8.1))
            })))) ,
            resize: table(data.iter().copied().map(|v| v.resize)),
        html_rtl: table(data.iter().map(|s|s.html_rtl)),
        language: data[0].language.bind(),
        mask,
        motion_sensitive: lookup.last().is_some_and(|((g,_,_),_)| *g >= motion_stride),
        viewport_sensitive: lookup.last().is_some_and(|((g,_,_),_)| *g % motion_stride >= (2 << document().switches)),
        system: lookup.iter().any(|((g, _, _), _)| g % 2 == 1),
        select: Box::new(move |group, parent, flags| {
            let key = (group, inherited[parent], flags);
            lookup[lookup.binary_search_by_key(&key, |r| r.0).unwrap()].1
        }),
        transition:table(variants.clone().map(|v|v.transition)),
        editor_inks:table(variants.clone().map(text_ink)),
        placeholder_inks:table(variants.clone().map(|v|ink(v.placeholder.as_deref()).unwrap_or(ui::Ink::Rgb(0x757575)))),
        outlines:table(variants.clone().map(|v|!v.hide_outline)),
        inset_outlines:table(variants.clone().map(|v|v.inset_outline.as_ref().map(|(w,c)|(*w,ink(Some(c)).unwrap())))),
        outer_outlines:table(variants.clone().map(|v|v.outer_outline.as_ref().map(|(w,c)|(*w,ink(Some(c)).unwrap())))),
        editor_rows:table(variants.clone().map(|v|v.editor_rows)),
        ua_inset:table(variants.clone().map(|v|v.ua_inset)),
        outline_offsets:table(variants.clone().map(|v|v.outline_offset.unwrap_or_default())),
        box_media:table(variants.clone().map(|v|v.box_media)),
        input_columns:table(variants.clone().map(|v|v.input_columns)),
        interaction:table(variants.clone().map(|v|(v.cursor.bind(),v.selectable,v.overscroll,v.plain_control,v.hide_scrollbars,v.pointer_excluded,v.visibility,(v.layout.contains_key("position"),v.compositing_hint),v.range_vertical,v.relative_background.bind(),v.scheme.as_deref()==Some("dark"),v.underline_style))),
        typography:table(variants.clone().map(|v|{
            let t=&v.typography;
            (t.spacing,table(t.features.iter().copied()),table(t.variations.iter().copied()))
        })),
        inset_shadows:table(variants.clone().map(|v|table(v.inset_shadows.iter().map(|(w,c)|(*w,ink(Some(c)).unwrap()))))),
        important:table(variants.clone().map(|v|table(v.important.iter().map(Bind::bind)))),
        measures:table(variants.clone().map(|v|table(v.measures.iter().map(|(key,ops)|(key.bind(),table(ops.iter().copied())))))),
        local_colors:table(variants.map(|v|v.local_color)),
        effects: Box::new(move |i| effects[i].3.clone()),
        style: Box::new(move |i, vp| {
            let layout = if viewport[i] {
                decode_layout(&layout_doc.styles[layouts[i]].layout, vp,&bases[layouts[i]])
            } else {
                styles[i].0.clone()
            };
            (layout, styles[i].1.clone(), styles[i].2.clone())
        }),
        editor_style: Box::new(move |i| {
            let v = &editor_doc.styles[ids[i]];
            (
                v.size.unwrap_or(16.),
                v.weight.unwrap_or(400),
                text_style(v),
            )
        }),

        })
    }).collect();
    // @binding_cache
    table(doc.nodes.iter().zip(slots).map(|(node,id)|template(node,blocks[id].clone() /* @options_arg */)))
}
fn template(node:&rvui::Node,block:std::rc::Rc<TemplateBlock>)->Template{
    let b=&node.bindings;
    let doc=document();
    let source=node.style_owner.map_or(node,|i|&doc.nodes[i]);
    let variants=source.styles.iter().map(|&id|&doc.styles[id]);
    let literal=node.literal;
    let role=b.role.bind();
    let state=if role==Some("combobox") && b.expanded.is_some(){&b.expanded}
        else if b.selected.is_some(){&b.selected}else{&b.checked};
    let image_spec=|image:&rvui::Image| {
        let mut files=BTreeMap::new();
        for (name,(key,path)) in &image.paths {
            let key=key.clone();
            let path=path.clone();
            let external=path.is_none();
            let resource_key=key.clone();
            let load: std::sync::Arc<dyn Fn(&ruvue_runtime::resources::Cancellation) -> ResourceBytes + Send + Sync> =
                std::sync::Arc::new(move |cancelled| {
                    let Some(path)=&path else{return ruvue_runtime::images::external_image(&resource_key,cancelled)};
                    ruvue_runtime::resources::read_bounded(std::path::Path::new(path),ruvue_runtime::resources::ResourceKind::Image)
                        .map(std::borrow::Cow::Owned)
                        .map_err(|_|String::from("Image resource unavailable"))
                });
            files.insert(name.clone(), (key, external, load));
        }
        std::rc::Rc::new(ImageSpec {
            src: image.literal.bind(),
            lookup: Box::new(move |name| files.get(name).cloned()),
            styles: table(variants.clone().map(image_style)),
        })
    };
    let native_choice=matches!(node.tag.as_str(),"input" | "progress" | "select") && b.editor.is_none();
    Template {
        contents: node.tag == "contents",
        fixed: variants.clone().any(|v| matches!(v.layout.get("position"),Some(rvui::LayoutValue::Literal(p)) if p=="Fixed")),
        source_tag: node.source_tag.bind(),
        parent: node.parent.bind(),
        switch: node.switch.bind(),
        literal_text: literal,
        text_case:table(node.text_case.iter().copied()),
        relations: table(node.relations.iter().copied()),
        query_classes: table(node.query_classes.iter().map(|(name,g,l)|(name.bind(),*g,*l))),
        class_fields: table(node.classes.iter().map(Bind::bind)),
        text: b.text.bind(),
        // @binding_start
        fonts:table(b.fonts.iter().map(|font|{
            FontSpec{family:font.family.clone(),alias:font.alias(),files:table(font.files.iter().map(|font| -> ResourceFile {
            let path=font.path.clone();
            let key=font.key.clone();
            (font.key.clone(),path.is_none(),std::sync::Arc::new(move |cancelled|{
                if let Some(path)=&path{
                    ruvue_runtime::resources::read_bounded(std::path::Path::new(path),ruvue_runtime::resources::ResourceKind::Font)
                        .map(std::borrow::Cow::Owned).map_err(|_|String::from("Font resource unavailable"))
                }else{ruvue_runtime::resources::external_font(&key,cancelled)}
            }))
            }))}
        })),
        font_masks:table(b.font_masks.iter().copied()),
        background_image:b.background_image.as_ref().map(image_spec),
        image:b.image.as_ref().map(image_spec),
        event: b.click.bind(),
        run_ids: table(b.run_ids.iter().map(|(at,len,bound,name,parent,class)|(*at,*len,*bound,name.bind(),*parent,class.bind()))),
        runs: table(b.runs.iter().map(Bind::bind)),
        href: b.href.bind(),href_field:b.href_field.bind(),
        fragments: table(b.fragments.iter().map(Bind::bind)),
        list: b.list.bind(),
        key: b.key.bind(),
        condition: b.condition.bind(),
        standard: table(b.standard.iter().map(|item|item.bind())),
        block,
        authored_role: b.authored_role.bind(),
        role_field: b.role_field.bind(),
        role,
        choice_model: b.choice_model.bind(),
        radio_group: b.radio_group.bind(),
        native_choice,
        state: state.bind(),
        checked_field:b.checked.bind(),
        active_descendant:b.active_descendant.bind(),
        data_attrs: table(b.data_attrs.iter().map(Bind::bind)),
        inline: table(b.inline.iter().map(Bind::bind)),
        aria_sort: b.aria_sort.bind(),
        aria_current: b.aria_current.bind(),
        aria_modal: b.aria_modal.bind(),
        skip_restore: b.skip_restore.bind(),
        tab_origin_end: b.tab_origin_end.bind(),
        viewport_modal: b.viewport_modal.bind(),
        dismiss_clear: b.dismiss_clear.bind(),
        dismiss_within: b.dismiss_within.bind(),
        inert: b.inert.bind(),
        aria_multiselectable: b.aria_multiselectable.bind(),
        aria_busy: b.aria_busy.bind(),
        aria_pressed: b.aria_pressed.bind(),
        expanded: b.expanded.bind(),
        controls: b.controls.bind(),
        aria_disabled: b.aria_disabled.bind(),
        aria_autocomplete: b.aria_autocomplete.bind(),
        has_popup: b.has_popup.bind(),
        popup_x: b.popup_x.bind(), popup_y: b.popup_y.bind(),
        popup_height: b.popup_height.bind(),
        popup_gap: b.popup_gap.bind(),
        popup_auto_width: b.popup_auto_width.bind(),
        popup_autofocus: b.popup_autofocus.bind(),
        popup_placement: b.popup_placement.bind(),
        tab_index: b.tab_index.bind(),
        orientation: b.orientation.bind(),
        range_step: b.range_step.bind(),
        value_min: b.value_min.bind(),
        value_max: b.value_max.bind(),
        value_now: b.value_now.bind(),
        element_id: b.element_id.bind(),
        label_for: b.label_for.bind(),
        value_text: b.value_text.bind(),
        readonly: b.readonly.bind(),
        invalid: b.invalid.bind(),
        required: b.required.bind(),
        aria_hidden: b.aria_hidden.bind(),
        aria_description: b.aria_description.bind(),
        indeterminate: b.indeterminate.bind(),
        autofocus: b.autofocus,
        aria_required: b.aria_required.bind(),
        labelled_by: b.labelled_by.bind(),
        described_by: b.described_by.bind(),
        placeholder: b.placeholder.bind(),
        generation: b.generation.bind(),
        vector: b.vector.bind(),vector_fields:b.vector_fields.bind(),
        label_field: b.label_field.bind(),
        disabled: b.disabled.bind(),
        label: b.label.bind(),
        model_owner: b.model_owner.bind(),
        editor: b.editor.bind(),
        multiline: b.multiline.bind(),
        password: b.password.bind(),
        default_value:b.default_value.bind(),
        reset_action:b.reset_action.bind(),
        selection:b.selection.bind(),
        render_root:b.render_root,
        choice_name:b.choice_name.bind(),choice_value:b.choice_value.bind(),
        entry_name:b.entry_name.bind(),
        entry_value:b.entry_value.bind(),
        form_id:b.form_id.bind(),
        no_validate:b.no_validate,
        button_action: b.button_action.bind(),
        popover:b.popover.bind(),
        popup: b.popup.bind(),
        close: b.close.bind(),
        draggable: b.draggable.0.bind(),
        scrollbars:b.scrollbars,
        windowed:b.windowed,
        lazy_editor:b.lazy_editor,
        value_property:b.value_property,
        graphics: b.graphics.bind(),
        hint: b.hint.bind(),
        manual_overlay: b.manual_overlay.bind(),
        overlay_trap_focus:b.overlay_trap_focus.bind(),overlay_tab_anchor:b.overlay_tab_anchor.bind(),popup_cross_offset:b.popup_cross_offset.bind(),
        overlay_pixel_snap:b.overlay_pixel_snap.bind(),
        popup_gap_field: b.popup_gap_field.bind(),
        slot_label: b.slot_label.bind(),
        slot_description: b.slot_description.bind(),
        editor_input: b.editor_input.bind(),
        // @binding_end
    }
}
