// A process accepts exactly one document. Borrowed strings and tables live
// for the life of that process, including outstanding script and image jobs.
type Wire = serde_json::Value;
type Data = &'static Wire;
fn read_wire<T: serde::Deserialize<'static>>(v: Data) -> T {
    T::deserialize(v).expect("Invalid development field")
}
fn items(v: Data) -> impl Iterator<Item = Data> + Clone {
    v.as_array().expect("Expected array").iter()
}
fn table<T>(it: impl Iterator<Item = T>) -> &'static [T] {
    Box::leak(it.collect::<Vec<_>>().into_boxed_slice())
}
struct Document {
    size: (u32, u32),
    title: &'static str,
    tags: &'static [&'static str],
    strings: &'static [&'static str],
    motion_media: bool,
    breakpoints: &'static [u32],
    switches: usize,
    nodes: Data,
    styles: Data,
    #[cfg(feature = "script")]
    script: &'static str,
    #[cfg(feature = "script")]
    slots: &'static [&'static str],
    #[cfg(feature = "script")]
    arrays: &'static [&'static str],
    #[cfg(feature = "script")]
    flags: &'static [usize],
    #[cfg(feature = "script")]
    kinds: &'static [Kind],
    #[cfg(feature = "script")]
    handlers: HashMap<&'static str, String>,
}
static DOCUMENT: std::sync::OnceLock<Document> = std::sync::OnceLock::new();
fn document() -> &'static Document {
    DOCUMENT.get().unwrap()
}
#[cfg(feature = "script")]
fn handler(name: &str) -> &'static str {
    &document().handlers[name]
}
fn install() -> Result<(), String> {
    use std::io::Read;
    let value: Wire = serde_json::from_reader(std::io::stdin().lock().take(128 << 20))
        .map_err(|e| format!("Development IR: {e}"))?;
    let data: Data = Box::leak(Box::new(value));
    if data["version"] != HOST.0
        || data["contract"] != ui::CONTRACT_VERSION
        || data["engine"] != HOST.1
        || data["renderer"] != HOST.2
        || data["mode"] != HOST.3
        || data["script"].is_string() != cfg!(feature = "script")
    {
        return Err("Incompatible development IR version, engine, renderer or mode".into());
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
                    handlers.insert(s, format!("__rvEvent_{s}"));
                }
            }
        }
    }
    let doc = Document {
        title: read_wire(&data["title"]),
        size: read_wire(&data["size"]),
        switches: read_wire(&data["switches"]),
        styles: &data["styles"],
        tags: table(items(nodes).map(|n| read_wire(&n["tag"]))),
        nodes,
        strings: table(items(&data["strings"]).map(read_wire)),
        motion_media: read_wire(&data["motionMedia"]),
        breakpoints: table(items(&data["breakpoints"]).map(read_wire)),
        #[cfg(feature = "script")]
        script: read_wire(&data["script"]),
        #[cfg(feature = "script")]
        slots: table(items(&bridge["slots"]).map(read_wire)),
        #[cfg(feature = "script")]
        arrays: table(items(&bridge["arrays"]).map(read_wire)),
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
    DOCUMENT
        .set(doc)
        .map_err(|_| "Document already loaded".to_string())
}
fn main() {
    if let Err(e) = install() {
        eprintln!("{e}");
        std::process::exit(2)
    }
    #[cfg(feature = "script")]
    {
        #[cfg(feature = "v8")]
        let result = ruvue_v8::check(document().script);
        #[cfg(not(feature = "v8"))]
        let result = ruvue_quickjs::check(document().script);
        if let Err(e) = result {
            eprintln!("Script: {e}");
            std::process::exit(1);
        }
    }
    run_document()
}

fn templates() -> &'static [Template] {
    table(items(document().nodes).map(template))
}
fn template(node: Data) -> Template {
    let b = &node["bindings"];
    let source = node["styleOwner"].as_u64()
        .map_or(node, |id| &document().nodes[id as usize]);
    let ids: Vec<usize> = read_wire(&source["styles"]);
    let data = table(ids.iter().map(|i| &document().styles[*i]));
    let variants = data.iter().copied();
    let literal: Option<usize> = read_wire(&node["literal"]);
    let mut pool = HashMap::new();
    let styles = table(ids.into_iter().map(|id| {
        *pool.entry(id).or_insert_with(|| {
            let decoded = decode_style(&document().styles[id], literal);
            &*Box::leak(Box::new(decoded))
        })
    }));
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
    let role: Option<&'static str> = read_wire(&b["role"]);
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
            let key: &'static str = read_wire(&file[0]);
            let path: &'static str = read_wire(&file[1]);
            let load: &'static (dyn Fn() -> ImageBytes + Send + Sync) =
                Box::leak(Box::new(move || {
                    std::fs::read(path)
                        .map(std::borrow::Cow::Owned)
                        .map_err(|e| e.to_string())
                }));
            files.insert(name.as_str(), (key, load));
        }
        Some(ImageSpec {
            src: read_wire(&b["image"]["literal"]),
            load: read_wire(&b["load"]),
            error: read_wire(&b["error"]),
            lookup: Box::new(move |name| files.get(name).copied()),
            styles: table(variants.clone().map(image_style)),
        })
    };
    Template {
        source_tag: read_wire(&node["source_tag"]),
        image,
        role,
        choice_model: read_wire(&b["choice_model"]),
        radio_group: read_wire(&b["radio_group"]),
        native_choice: matches!(node["tag"].as_str(),Some("input" | "progress" | "select")) && b["editor"].is_null(),
        state: read_wire(state),
        event: read_wire(&b["click"]),
        layout_event: read_wire(&b["layout_event"]),
        parent: read_wire(&node["parent"]),
        switch: read_wire(&node["switch"]),
        literal_text: literal,
        runs: table(items(&b["runs"]).map(read_wire)),
        href: read_wire(&b["href"]),
        run_styles: table(variants.clone().map(|v| table(items(&v["runs"]).map(read_wire)) as &'static [RunPaint])),
        class_fields: table(items(&node["classes"]).map(read_wire)),
        inline: table(items(&b["inline"]).map(read_wire)),
        keys: table(items(&b["keys"]).map(|k| KeyBinding {
            key: read_wire(&k["key"]),
            pressed: read_wire(&k["pressed"]),
            prevent: read_wire(&k["prevent"]),
            handler: read_wire(&k["handler"]),
            generation: read_wire(&k["generation"]),
        })),
        language: read_wire(&data[0]["language"]),
        mask: read_wire(&node["mask"]),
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
        inset_shadows: table(variants.clone().map(|v| {
            table(items(&v["inset_shadows"]).map(|a| (read_wire(&a[0]), ink(&a[1]).unwrap())))
        })),
        important: table(variants.clone().map(|v| match v.get("important") {
            Some(keys) => table(items(keys).map(read_wire)),
            None => &[] as &[&str],
        })),
        local_colors: table(variants.map(|v| read_wire(&v["local_color"]))),
        effects: Box::new(move |i| styles[i].3),
        style: Box::new(move |i, vp| {
            let layout = if viewport[i] {
                decode_layout(&data[i]["layout"], vp)
            } else {
                styles[i].0.clone()
            };
            (layout, styles[i].1.clone(), styles[i].2.clone())
        }),
        editor_style: Box::new(move |i| {
            let v = data[i];
            (
                read_wire::<Option<_>>(&v["size"]).unwrap_or(16.),
                read_wire::<Option<_>>(&v["weight"]).unwrap_or(400),
                text_style(v),
            )
        }),
        aria_current: read_wire(&b["aria_current"]),
        aria_modal: read_wire(&b["aria_modal"]),
        viewport_modal: read_wire(&b["viewport_modal"]),
        dismiss_clear: read_wire(&b["dismiss_clear"]),
        aria_pressed: read_wire(&b["aria_pressed"]),
        expanded: read_wire(&b["expanded"]),
        controls: read_wire(&b["controls"]),
        aria_disabled: read_wire(&b["aria_disabled"]),
        has_popup: read_wire(&b["has_popup"]),
        popup_height: read_wire(&b["popup_height"]),
        popup_gap: read_wire(&b["popup_gap"]),
        popup_auto_width: read_wire(&b["popup_auto_width"]),
        popup_autofocus: read_wire(&b["popup_autofocus"]),
        popup_placement: read_wire(&b["popup_placement"]),
        tab_index: read_wire(&b["tab_index"]),
        orientation: read_wire(&b["orientation"]),
        value_min: read_wire(&b["value_min"]),
        value_max: read_wire(&b["value_max"]),
        value_now: read_wire(&b["value_now"]),
        element_id: read_wire(&b["element_id"]),
        label_for: read_wire(&b["label_for"]),
        value_text: read_wire(&b["value_text"]),
        readonly: read_wire(&b["readonly"]),
        invalid: read_wire(&b["invalid"]),
        required: read_wire(&b["required"]),
        aria_hidden: read_wire(&b["aria_hidden"]),
        aria_required: read_wire(&b["aria_required"]),
        labelled_by: read_wire(&b["labelled_by"]),
        described_by: read_wire(&b["described_by"]),
        placeholder: read_wire(&b["placeholder"]),
        generation: read_wire(&b["generation"]),
        vector: read_wire(&b["vector"]),
        label_field: read_wire(&b["label_field"]),
        disabled: read_wire(&b["disabled"]),
        label: read_wire(&b["label"]),
        model_owner: read_wire(&b["model_owner"]),
        editor: read_wire(&b["editor"]),
        multiline: read_wire(&b["multiline"]),
        password: read_wire(&b["password"]),
        form_events: read_wire(&b["form_events"]),
        button_action: read_wire(&b["button_action"]),
        resize: table(data.iter().copied().map(|v| read_wire(&v["resize"]))),
        popup: read_wire(&b["popup"]),
        list: read_wire(&b["list"]),
        key: read_wire(&b["key"]),
        condition: read_wire(&b["condition"]),
        text: read_wire(&b["text"]),
        close: read_wire(&b["close"]),
        focus: read_wire(&b["focus"]),
        blur: read_wire(&b["blur"]),
        pointer_enter: read_wire(&b["pointer_enter"]),
        pointer_leave: read_wire(&b["pointer_leave"]),
        hint: read_wire(&b["hint"]),
        slot_label: read_wire(&b["slot_label"]),
        slot_description: read_wire(&b["slot_description"]),
        edge_versions: read_wire(&b["edge_versions"]),

        editor_input: read_wire(&b["editor_input"]),
    }
}
