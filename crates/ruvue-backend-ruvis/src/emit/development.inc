type Wire = serde_json::Value;
type Data<'a> = &'a Wire;
fn read_wire<'a,T: serde::Deserialize<'a>>(v: Data<'a>) -> T {
    T::deserialize(v).expect("Invalid development field")
}
fn items(v: Data<'_>) -> impl Iterator<Item = Data<'_>> + Clone {
    v.as_array().expect("Expected array").iter()
}
fn table<T>(it: impl Iterator<Item = T>) -> ViewTable<T> {
    it.collect()
}
// Only binding symbols cross the static listener ABI. Share them across
// versions. Never retain the JSON, view tables or decoded paint objects here.
fn symbol(s: &str) -> &'static str {
    static POOL: std::sync::Mutex<(std::collections::BTreeSet<&'static str>,usize)> =
        std::sync::Mutex::new((std::collections::BTreeSet::new(),0));
    let mut pool=POOL.lock().unwrap();
    if let Some(&old)=pool.0.get(s){return old}
    let size=s.len()+64;
    if pool.1+size > 16<<20 {drop(pool);panic!("Development binding symbol budget exceeded")}
    pool.1+=size;
    let value:&'static str=Box::leak(s.to_owned().into_boxed_str());
    pool.0.insert(value);
    value
}
trait Binding { fn decode(v: Data)->Self; }
fn binding<T:Binding>(v:Data)->T{T::decode(v)}
impl Binding for &'static str{fn decode(v:Data)->Self{symbol(v.as_str().unwrap())}}
impl<T:Binding> Binding for Option<T>{fn decode(v:Data)->Self{(!v.is_null()).then(||binding(v))}}
impl<T:Binding,const N:usize> Binding for [T;N]{fn decode(v:Data)->Self{std::array::from_fn(|i|binding(&v[i]))}}
macro_rules! tuple_binding {
    ($($name:ident:$i:tt),*) => {
        impl<$($name:Binding),*> Binding for ($($name),*) {
            fn decode(v:Data)->Self{($(binding(&v[$i])),*)}
        }
    }
}
tuple_binding!(A:0,B:1);
tuple_binding!(A:0,B:1,C:2);
tuple_binding!(A:0,B:1,C:2,D:3);
impl Binding for bool {fn decode(v:Data)->Self{read_wire(v)}}
impl Binding for u8 {fn decode(v:Data)->Self{read_wire(v)}}
impl Binding for u32 {fn decode(v:Data)->Self{read_wire(v)}}
impl Binding for usize {fn decode(v:Data)->Self{read_wire(v)}}
struct Document {
    size: (u32, u32),
    title: &'static str,
    tab_boundary: ui::TabBoundary,
    tags: ViewTable<&'static str>,
    strings: ViewTable<String>,
    motion_media: bool,
    breakpoints: ViewTable<u32>,
    switches: usize,
    nodes: Wire,
    styles: Wire,
    #[cfg(feature = "script")]
    // @behavior_field
    #[cfg(feature = "script")]
    slots: ViewTable<&'static str>,
    #[cfg(feature = "script")]
    arrays: ViewTable<&'static str>,
    #[cfg(feature = "script")]
    flags: ViewTable<usize>,
    #[cfg(feature = "script")]
    kinds: ViewTable<Kind>,
    #[cfg(feature = "script")]
    handlers: HashMap<&'static str, &'static str>,
}
// @document_store
// Drop the document guard before entering the blocking desktop loop.
fn development_title()->&'static str {document().title}
#[cfg(feature = "script")]
fn handler(name: &str) -> &'static str {
    document().handlers[name]
}
fn install() -> Result<(), String> {
    use std::io::Read;
    let mut bytes=Vec::new();
    (/* @document_reader */).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    // @startup_read
    let value: Wire = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Development IR: {e}"))?;
    // @startup_parse
    let doc=decode_document(value)?;
    // @startup_decode
    store_document(doc)
        .map_err(|_| "Document already loaded".to_string())
}
fn decode_document(value:Wire)->Result<Document,String>{
    let data: Data = &value;
    if data["version"] != HOST.0
        || data["contract"] != ui::CONTRACT_VERSION
        || data["engine"] != HOST.1
        || data["renderer"] != HOST.2
        || data["mode"] != HOST.3
    {
        return Err("Incompatible development IR version, engine, renderer or mode".into());
    }
    if /* @behavior_check */ {
        return Err("Incompatible development IR behavior contract. Restore the matching executable and view.".into());
    }
    let nodes = &data["nodes"];
    if !nodes.as_array().is_some_and(|a| !a.is_empty()) {
        return Err("Missing document root".into());
    }
    #[cfg(feature = "script")]
    let bridge = &data["bridge"];
    #[cfg(feature = "script")]
    let mut handlers = HashMap::new();
    for (i, n) in items(nodes).enumerate() {
        if (i == 0 && !n["parent"].is_null())
            || (i > 0 && !n["parent"].as_u64().is_some_and(|p| p < i as u64))
        {
            return Err("Invalid development node parent".into());
        }
        #[cfg(feature = "script")]
        {
            let b = &n["bindings"];
            for event in [&b["click"], &b["close"], &b["focus"], &b["blur"], &b["pointer_enter"], &b["pointer_leave"], &b["load"], &b["error"]]
                .into_iter()
                .chain(items(&b["form_events"]))
                .chain(items(&b["keys"]).map(|k| &k["handler"]))
            {
                if let Some(s) = event.as_str() {
                    handlers.insert(symbol(s), symbol(&(/* @event_name */)));
                }
            }
        }
    }
    let doc = Document {
        title: binding(&data["title"]),
        tab_boundary: match data.get("tabBoundary").and_then(|v|v.as_str()) {
            Some("Cycle") => ui::TabBoundary::Cycle,
            Some("Stop") => ui::TabBoundary::Stop,
            Some("Exit") | None => ui::TabBoundary::Exit,
            _ => return Err("Unknown window tab boundary".into()),
        },
        size: read_wire(&data["size"]),
        switches: read_wire(&data["switches"]),
        styles: data["styles"].clone(),
        tags: table(items(nodes).map(|n| binding(&n["tag"]))),
        nodes:nodes.clone(),
        strings: table(items(&data["strings"]).map(read_wire)),
        motion_media: read_wire(&data["motionMedia"]),
        breakpoints: table(items(&data["breakpoints"]).map(read_wire)),
        #[cfg(feature = "script")]
        // @behavior_init
        #[cfg(feature = "script")]
        slots: table(items(&bridge["slots"]).map(binding)),
        #[cfg(feature = "script")]
        arrays: table(items(&bridge["arrays"]).map(binding)),
        #[cfg(feature = "script")]
        flags: table(items(&bridge["flags"]).map(read_wire)),
        #[cfg(feature = "script")]
        kinds: table(items(&bridge["kinds"]).map(|k| match k.as_str().unwrap() {
            "Float" => Kind::Float,
            "Int" => Kind::Int,
            "Bool" => Kind::Bool,
            "String" => Kind::String,
            _ => panic!("Invalid slot type"),
        })),
        #[cfg(feature = "script")]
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
    table(items(&document().nodes).map(template))
}
fn template(node: Data) -> Template {
    let b = &node["bindings"];
    let doc=document();
    let source = node["styleOwner"].as_u64()
        .map_or(node, |id| &doc.nodes[id as usize]);
    let ids: Vec<usize> = read_wire(&source["styles"]);
    let data = table(ids.iter().map(|i| &doc.styles[*i]));
    let variants = data.iter().copied();
    let literal: Option<usize> = read_wire(&node["literal"]);
    let mut pool = HashMap::new();
    let styles = table(ids.iter().copied().map(|id| {
        pool.entry(id).or_insert_with(|| {
            let decoded = decode_style(&document().styles[id], literal);
            std::rc::Rc::new(decoded)
        }).clone()
    }));
    let effects=styles.clone();
    let layouts=ids.clone();
    let viewport: Vec<bool> = variants
        .clone()
        .map(|v| {
            v["layout"]
                .as_object()
                .unwrap()
                .values()
                .any(Wire::is_array)
        })
        .collect();
    let inherited: Vec<usize> = read_wire(&source["inherited"]);
    let lookup: Vec<((usize, usize, usize), usize)> = read_wire(&source["lookup"]);
    let role: Option<&'static str> = binding(&b["role"]);
    let state = if role == Some("combobox") && !b["expanded"].is_null() {
        &b["expanded"]
    } else if !b["selected"].is_null() {
        &b["selected"]
    } else {
        &b["checked"]
    };
    let image = if b["image"].is_null() {
        None
    } else {
        let mut files = BTreeMap::new();
        for (name, file) in b["image"]["paths"].as_object().unwrap() {
            let key: &'static str = binding(&file[0]);
            let path: String = read_wire(&file[1]);
            let load: std::sync::Arc<dyn Fn() -> ImageBytes + Send + Sync> =
                std::sync::Arc::new(move || {
                    std::fs::read(&path)
                        .map(std::borrow::Cow::Owned)
                        .map_err(|e| e.to_string())
                });
            files.insert(name.clone(), (key, load));
        }
        Some(std::rc::Rc::new(ImageSpec {
            src: binding(&b["image"]["literal"]),
            load: binding(&b["load"]),
            error: binding(&b["error"]),
            lookup: Box::new(move |name| files.get(name).cloned()),
            styles: table(variants.clone().map(image_style)),
        }))
    };
    let layout_doc=document();
    let editor_doc=document();
    Template {
        source_tag: binding(&node["source_tag"]),
        image,
        role,
        choice_model: binding(&b["choice_model"]),
        radio_group: binding(&b["radio_group"]),
        native_choice: matches!(node["tag"].as_str(),Some("input" | "progress" | "select")) && b["editor"].is_null(),
        state: binding(state),
        event: binding(&b["click"]),
        layout_event: binding(&b["layout_event"]),
        parent: binding(&node["parent"]),
        switch: binding(&node["switch"]),
        literal_text: literal,
        runs: table(items(&b["runs"]).map(binding)),
        href: binding(&b["href"]),
        run_styles: table(variants.clone().map(|v| table(items(&v["runs"]).map(read_wire)))),
        class_fields: table(items(&node["classes"]).map(binding)),
        inline: table(items(&b["inline"]).map(binding)),
        keys: table(items(&b["keys"]).map(|k| KeyBinding {
            key: binding(&k["key"]),
            pressed: binding(&k["pressed"]),
            prevent: binding(&k["prevent"]),
            handler: binding(&k["handler"]),
            generation: binding(&k["generation"]),
        })),
        language: binding(&data[0]["language"]),
        mask: binding(&node["mask"]),
        motion_sensitive: lookup.last().is_some_and(|((g,_,_),_)| {
            *g >= ((document().breakpoints.len() * 2 + 1) << document().switches) * 2
        }),
        system: lookup.iter().any(|((g, _, _), _)| g % 2 == 1),
        select: Box::new(move |group, parent, flags| {
            let key = (group, inherited[parent], flags);
            lookup[lookup.binary_search_by_key(&key, |r| r.0).unwrap()].1
        }),
        transition: table(variants.clone().map(|v| read_wire(&v["transition"]))),
        editor_inks: table(variants.clone().map(text_ink)),
        placeholder_inks: table(
            variants
                .clone()
                .map(|v| ink(&v["placeholder"]).unwrap_or(ui::Ink::Rgb(0x757575))),
        ),
        outlines: table(variants.clone().map(|v| v["hide_outline"] != true)),
        inset_outlines: table(variants.clone().map(|v| {
            v["inset_outline"]
                .as_array()
                .map(|a| (read_wire(&a[0]), ink(&a[1]).unwrap()))
        })),
        outer_outlines: table(variants.clone().map(|v| {
            v["outer_outline"]
                .as_array()
                .map(|a| (read_wire(&a[0]), ink(&a[1]).unwrap()))
        })),
        outline_offsets: table(variants.clone().map(|v| v["outline_offset"].as_f64().unwrap_or_default() as f32)),
        interaction: table(variants.clone().map(|v| (
            v["cursor"].as_str().map(symbol), v["selectable"].as_bool(),
            v["contain_scroll"].as_bool().unwrap_or(false), v["plain_control"].as_bool().unwrap_or(false),
        ))),
        typography: table(variants.clone().map(|v| {
            let t = &v["typography"];
            if t.is_null() { return (0., table(std::iter::empty()), table(std::iter::empty())); }
            (read_wire(&t["spacing"]), table(items(&t["features"]).map(read_wire)), table(items(&t["variations"]).map(read_wire)))
        })),
        inset_shadows: table(variants.clone().map(|v| {
            table(items(&v["inset_shadows"]).map(|a| (read_wire(&a[0]), ink(&a[1]).unwrap())))
        })),
        important: table(variants.clone().map(|v| match v.get("important") {
            Some(keys) => table(items(keys).map(binding)),
            None => std::sync::Arc::from([]),
        })),
        local_colors: table(variants.map(|v| read_wire(&v["local_color"]))),
        effects: Box::new(move |i| effects[i].3.clone()),
        style: Box::new(move |i, vp| {
            let layout = if viewport[i] {
                decode_layout(&layout_doc.styles[layouts[i]]["layout"], vp)
            } else {
                styles[i].0.clone()
            };
            (layout, styles[i].1.clone(), styles[i].2.clone())
        }),
        editor_style: Box::new(move |i| {
            let v = &editor_doc.styles[ids[i]];
            (
                read_wire::<Option<_>>(&v["size"]).unwrap_or(16.),
                read_wire::<Option<_>>(&v["weight"]).unwrap_or(400),
                text_style(v),
            )
        }),
        aria_current: binding(&b["aria_current"]),
        aria_modal: binding(&b["aria_modal"]),
        viewport_modal: binding(&b["viewport_modal"]),
        dismiss_clear: binding(&b["dismiss_clear"]),
        aria_pressed: binding(&b["aria_pressed"]),
        expanded: binding(&b["expanded"]),
        controls: binding(&b["controls"]),
        aria_disabled: binding(&b["aria_disabled"]),
        has_popup: binding(&b["has_popup"]),
        popup_height: binding(&b["popup_height"]),
        popup_gap: binding(&b["popup_gap"]),
        popup_auto_width: binding(&b["popup_auto_width"]),
        popup_autofocus: binding(&b["popup_autofocus"]),
        popup_placement: binding(&b["popup_placement"]),
        tab_index: binding(&b["tab_index"]),
        orientation: binding(&b["orientation"]),
        value_min: binding(&b["value_min"]),
        value_max: binding(&b["value_max"]),
        value_now: binding(&b["value_now"]),
        element_id: binding(&b["element_id"]),
        label_for: binding(&b["label_for"]),
        value_text: binding(&b["value_text"]),
        readonly: binding(&b["readonly"]),
        invalid: binding(&b["invalid"]),
        required: binding(&b["required"]),
        aria_hidden: binding(&b["aria_hidden"]),
        aria_description: binding(&b["aria_description"]),
        indeterminate: binding(&b["indeterminate"]),
        autofocus: b["autofocus"].as_bool().unwrap_or(false),
        aria_required: binding(&b["aria_required"]),
        labelled_by: binding(&b["labelled_by"]),
        described_by: binding(&b["described_by"]),
        placeholder: binding(&b["placeholder"]),
        generation: binding(&b["generation"]),
        vector: binding(&b["vector"]),
        label_field: binding(&b["label_field"]),
        disabled: binding(&b["disabled"]),
        label: binding(&b["label"]),
        model_owner: binding(&b["model_owner"]),
        editor: binding(&b["editor"]),
        multiline: binding(&b["multiline"]),
        password: binding(&b["password"]),
        form_events: binding(&b["form_events"]),
        button_action: binding(&b["button_action"]),
        resize: table(data.iter().copied().map(|v| read_wire(&v["resize"]))),
        popup: binding(&b["popup"]),
        fragments: table(items(&b["fragments"]).map(binding)),
        list: binding(&b["list"]),
        key: binding(&b["key"]),
        condition: binding(&b["condition"]),
        text: binding(&b["text"]),
        close: binding(&b["close"]),
        focus: binding(&b["focus"]),
        blur: binding(&b["blur"]),
        pointer_enter: binding(&b["pointer_enter"]),
        drag: binding(&b["drag"]),
        graphics: binding(&b["graphics"]),
        pick: binding(&b["pick"]),
        pointer_leave: binding(&b["pointer_leave"]),
        hint: binding(&b["hint"]),
        slot_label: binding(&b["slot_label"]),
        slot_description: binding(&b["slot_description"]),
        edge_versions: binding(&b["edge_versions"]),

        editor_input: binding(&b["editor_input"]),
    }
}
