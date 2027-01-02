//! Template vocabulary shared by list, inspect, capabilities and context.
use serde_json::{Value, json};

use ruvue_compiler::elements::{self, TAGS};

pub(crate) fn contracts() -> Value {
    Value::Object(
        TAGS.iter()
            .map(|&tag| (tag.to_owned(), inspect(tag).expect("registered tag")))
            .collect(),
    )
}

pub(crate) fn inspect(tag: &str) -> Option<Value> {
    let canonical = tag.to_ascii_lowercase();
    let tag = canonical.as_str();
    let layout = ruvue_compiler::elements::layout_tag(tag);
    let (fields, text, elements, mut data) = match layout {
        "div" => (
            "@click @keydown @keyup disabled :disabled aria-label accessible-label role aria-modal dismiss-focus aria-pressed aria-expanded aria-selected aria-multiselectable aria-activedescendant aria-controls aria-owns aria-haspopup aria-disabled aria-checked aria-orientation aria-valuemin aria-valuemax aria-valuenow aria-valuetext aria-invalid aria-labelledby aria-describedby aria-required tabindex autofocus",
            true,
            true,
            json!({
                "defaults":{"display":"block","position":"static"},
                "limitations":["Use display: flex for flex layout. Inline content supports text, span and br.","Use separate text nodes when combining text with child elements."],
                "example":"<div><div>First</div><div>Second</div></div>"
            }),
        ),
        "form" => (
            "aria-label aria-labelledby @submit @submit.prevent @reset @reset.prevent",
            false,
            true,
            json!({
                "defaults":{"display":"block","role":"form"},
                "limitations":["Local actions only. Use a named submit handler. Nested forms and network submission are unavailable."],
                "example":r#"<form aria-label="Search" @submit.prevent="search"><button>Search</button></form>"#
            }),
        ),
        "select" => (
            "name v-model required disabled :disabled aria-label aria-labelledby @change",
            false,
            true,
            json!({
                "defaults":{"role":"combobox","multiple":false},
                "limitations":["Rust requires a writable string v-model and supports @change with the committed value. Provide static option children and a single string selection. Use a label or accessible name."],
                "example":r#"<select v-model="kind" aria-label="Format"><option value="txt">Plain</option></select>"#
            }),
        ),
        "option" => (
            "value selected disabled",
            true,
            false,
            json!({
                "defaults":{"role":"option","disabled":false},"limitations":["Only static text inside select. Set selected only for uncontrolled selection."]
            }),
        ),
        "progress" => (
            "value :value max :max aria-label aria-labelledby",
            false,
            false,
            json!({
                "defaults":{"role":"progressbar","max":1},"limitations":["Omit value for indeterminate progress. Supply an accessible name."],
                "example":r#"<progress aria-label="Download" value="3" max="10"/>"#
            }),
        ),
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let mut info = json!({"defaults":{"display":"block"},"limitations":["Use text, static span classes and br for inline content."]});
            if tag != "p" {
                info["defaults"]["level"] = json!(tag.as_bytes()[1] - b'0');
                info["defaults"]["role"] = json!("heading");
            }
            ("aria-label", true, true, info)
        }
        "span" => (
            "",
            true,
            true,
            json!({"defaults":{"display":"inline"},"limitations":["Text run in a paragraph. Style with a static class. No independent layout box."]}),
        ),
        "br" => (
            "",
            false,
            false,
            json!({"defaults":{},"limitations":["Empty line break within text."]}),
        ),
        "hr" => (
            "",
            false,
            false,
            json!({"defaults":{"display":"block","role":"separator"},"limitations":["Empty separator."]}),
        ),
        "a" => (
            "href @click aria-label tabindex",
            true,
            true,
            json!({
                "defaults":{"role":"link"},"requiredAttributes":["href"],"activation":["click","Enter"],
                "limitations":["Standalone anchor with literal or bound href. An optional Rust getter may omit the address. Handle navigation explicitly in the application."],
                "example":r#"<a href="help" @click="openHelp()">Help</a>"#
            }),
        ),
        "button" => (
            "type @click @keydown @keyup disabled :disabled aria-label accessible-label aria-labelledby aria-describedby aria-pressed aria-expanded aria-controls aria-owns aria-haspopup aria-disabled tabindex",
            true,
            true,
            json!({
                "defaults":{"role":"button","type":"submit","disabled":false,"display":"flex","flexDirection":"row","alignItems":"center","justifyContent":"center"},
                "activation":["click","Enter","Space"],
                "limitations":["Supported types are button, submit and reset. Form actions require an enclosing form. Provide a name through child text or an accessible label. Style the control explicitly.","Do not nest interactive controls. Use aria-label or aria-labelledby without a single text label.","Separate text from child elements using <text>."],
                "example":r#"<button @click="save()">Save</button>"#
            }),
        ),
        "text" => (
            "text :text",
            true,
            false,
            json!({
                "defaults":{},
                "limitations":["Provide one text value through content or the text attribute."]
            }),
        ),
        "input" | "textarea" => {
            let multiline = tag == "textarea";
            let mut editor = json!({
                "defaults":{"multiline":multiline,"required":false,"readonly":false,"disabled":false},
                "limitations":["Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label."]
            });
            let limits = editor["limitations"].as_array_mut().unwrap();
            if multiline {
                limits.push("CSS resize accepts both, none, horizontal and vertical.".into());
                limits.push("Omit type. Use plain initial text or a string v-model.".into());
                editor["example"] = r#"<textarea v-model="notes" aria-label="Notes" />"#.into();
            } else {
                limits.push(
                    "Use text or password for single-line editors, checkbox for a boolean and radio for a string choice. Range supports min, max, step, value and input/change listeners. Use textarea for multiple lines."
                        .into(),
                );
                editor["defaults"]["type"] = "text".into();
                editor["types"] = json!([
                    "text", "password", "checkbox", "radio", "range", "search", "email", "url",
                    "tel"
                ]);
                editor["requiredAttributes"] = json!([]);
                editor["models"] = json!({"text":"string","password":"string","checkbox":"boolean","radio":"string","search":"string","email":"string","url":"string","tel":"string"});
                editor["example"] =
                    r#"<input type="text" v-model="query" aria-label="Search" />"#.into();
            }
            if multiline {
                editor["defaults"]["resize"] = "both".into();
            }
            (
                "name v-model aria-label accessible-label required readonly disabled :disabled placeholder aria-invalid aria-labelledby aria-describedby aria-required tabindex @keydown @keyup",
                multiline,
                false,
                editor,
            )
        }
        "label" => (
            "for aria-label accessible-label",
            true,
            true,
            json!({
                "defaults":{},
                "requiredAttributes":["for"],
                "limitations":["Use for with a target id. Activation is delegated to that control.","Use separate text nodes when combining text with child elements."],
                "example":r#"<label for="query">Search</label>"#
            }),
        ),
        "switch" => (
            "v-model aria-label accessible-label disabled :disabled",
            false,
            true,
            json!({
                "defaults":{"role":"switch"},
                "requiredAttributes":["v-model"],
                "limitations":["Use a writable boolean model. The switch owns activation."]
            }),
        ),
        "dialog" => (
            "v-model width height popover gap autofocus placement tab-order trap-focus cross-offset pixel-snap restore-focus tab-origin @close",
            false,
            true,
            json!({
                "defaults":{},
                "requiredAttributes":["v-model","width","height"],
                "limitations":["Use a boolean model and pixel dimensions or 100% on both axes for a viewport modal. Anchored overlays also accept auto dimensions and 100% width. Use below-start to follow the anchor direction, below-left or below-right for a physical edge, and left-start or right-start for top-aligned side placement. Placement may flip at the viewport edge. A comma-separated list of physical candidates uses the supplied order, best fit and cross-axis shifting. Use left or right with start, center or end, and above or below with left, center or right. Read selectedOverlayCandidate() after layout. The above-start placement and signed cross-offset in px require renderer support. Use tab-order=anchor only with popover=manual. Literal restore-focus=false requires a viewport modal and modal-restore-focus plus tab-origin. Literal tab-origin=end requires tab-origin-end and a viewport modal or trapped manual popover."]
            }),
        ),
        "svg" => (
            "viewBox",
            false,
            true,
            json!({
                "defaults":{},
                "requiredAttributes":["viewBox"],
                "limitations":["Provide one path with fill=currentColor. viewBox and d accept literals or bound geometry strings."]
            }),
        ),
        "canvas" | "drawing" => (
            ":source id",
            false,
            false,
            json!({
                "defaults":{},
                "requiredAttributes":[],"requiresOneOf":[":source","id"],
                "events": if tag == "drawing" { vec!["dblclick"] } else { vec![] },
                "sourceType": if tag == "canvas" { "CanvasSource" } else { "DrawingSource" },
                "limitations":["Use a Rust :source or a id for script batches. Set the viewport size in CSS. Shape child elements are unsupported."]
            }),
        ),
        "surface" => (
            ":source width height :width :height",
            false,
            false,
            json!({"defaults":{"objectFit":"fill","objectPosition":"50% 50%"},"requiredAttributes":[":source"],
            "limitations":["Bind a Rust SurfaceSource. Bitmap accepts packed RGBA8 and supports UI composition. Native child windows require Windows desktop and cannot composite opacity, transforms or rounded clipping. Paired dimensions override intrinsic size. No Canvas JS context."]}),
        ),
        "img" => (
            "src :src alt :alt width height @load @error @abort",
            false,
            false,
            json!({
                "defaults":{"objectFit":"fill","objectPosition":"50% 50%"},
                "requiredAttributes":["src"],
                "limitations":["Packaged copy/embed assets load locally. HTTP(S), custom URLs and external package keys require an application ImageLoader or ResourceProvider. No built-in network access or fallback."]
            }),
        ),
        _ => return None,
    };
    data["name"] = tag.into();
    data["backend"] = "ruvis".into();
    data["layoutTag"] = layout.into();
    if tag == "div" || matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
        data["headingLevels"] = json!([1, 2, 3, 4, 5, 6]);
    }
    data["semantics"] = elements::semantics(tag).into();
    match tag {
        "strong" | "b" => data["defaults"]["fontWeight"] = json!(700),
        "nav" => data["defaults"]["role"] = json!("navigation"),
        "ul" | "ol" | "li" => {
            data["defaults"]["role"] = json!(if tag == "li" { "listitem" } else { "list" });
            data["limitations"] = json!([
                "List and listitem accessibility roles. No automatic bullets, counters or numbering."
            ]);
        }
        "details" => {
            data["example"] =
                json!("<details open><summary>More</summary><div>Content</div></details>");
            data["limitations"] = json!([
                "Requires a leading summary and explicit body elements. Literal open only. No name groups or repeated rows."
            ]);
        }
        "summary" => {
            data["defaults"]["role"] = json!("button");
            data["example"] = json!("<details><summary>More</summary><div>Content</div></details>");
            data["limitations"] = json!([
                "First child of details. Activation and expanded state are managed by the disclosure. No automatic marker."
            ]);
        }
        "fieldset" => {
            data["defaults"]["role"] = json!("group");
            data["limitations"] = json!([
                "Group only. Use aria-label or aria-labelledby. No implicit legend association or disabled propagation."
            ]);
        }
        "legend" | "output" => {
            data["limitations"] = json!([
                "Block content only. No native legend border, form calculation or live region."
            ])
        }
        "em" | "i" | "var" | "cite" | "dfn" | "address" => {
            data["defaults"]["fontStyle"] = json!("italic")
        }
        "u" | "ins" => data["defaults"]["textDecoration"] = json!("underline"),
        "small" => data["defaults"]["fontSize"] = json!("83.3333%"),
        "mark" | "kbd" | "samp" | "code" => {
            data["limitations"] = json!([
                "Inline text run. No independent highlight background or per-run font family."
            ])
        }

        _ if layout == "div" && tag != "div" => {
            data["limitations"] =
                json!(["Block layout and type selector only. No implicit landmark role."])
        }
        _ => {}
    }
    data["attributes"] = json!(
        fields
            .split_whitespace()
            .chain(
                (tag == "input")
                    .then_some(["type", "checked", "value", "@change"])
                    .into_iter()
                    .flatten()
            )
            .chain([
                "id", "class", "style", ":class", ":style", "lang", "dir", "v-show"
            ])
            .collect::<Vec<_>>()
    );
    if matches!(layout, "span" | "br" | "option") {
        data["attributes"] = match layout {
            "span" => json!(["class"]),
            "br" => json!([]),
            _ => json!(["value", "selected", "disabled", "class", "id"]),
        };
    }
    let attrs = data["attributes"].as_array_mut().unwrap();
    let mut add = |key: &str| {
        if !attrs.iter().any(|a| a == key) {
            attrs.push(json!(key));
        }
    };
    if ruvue_compiler::elements::popover_box(layout) {
        add("popover");
    }
    if layout == "button" {
        add("popovertarget");
        add("popovertargetaction");
    }
    if !matches!(layout, "br" | "option") {
        add("data-*");
        add("title");
        if layout != "span" {
            for key in ["aria-hidden", "aria-busy", "aria-description", ":data-*"] {
                add(key);
            }
            if tag != "dialog" {
                add("hidden");
                add(":hidden");
            }
            if matches!(
                layout,
                "div"
                    | "button"
                    | "input"
                    | "textarea"
                    | "a"
                    | "select"
                    | "progress"
                    | "form"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
            ) {
                add("aria-current");
            }
        }
    }
    if !matches!(layout, "span" | "br" | "option") {
        add("@pointerenter");
        add("@pointerleave");
        if matches!(
            layout,
            "button" | "input" | "textarea" | "a" | "select" | "div"
        ) {
            add("@focus");
            add("@blur");
        }
        if matches!(tag, "input" | "textarea") {
            add("@input");
            add(":value");
        }
        add("draggable");
        add(":draggable");
    }
    if matches!(tag, "time" | "ins") {
        add("datetime");
    }
    if matches!(tag, "blockquote" | "ins") {
        add("cite");
    }
    if tag == "data" {
        add("value");
    }
    if matches!(tag, "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
        add("aria-level");
    }
    if matches!(tag, "button" | "input" | "textarea" | "select") {
        add("autofocus");
    }
    if tag == "label" {
        add("htmlFor");
    }
    if tag == "textarea" {
        add("rows");
        add("cols");
    }
    if tag == "input" {
        add("size");
        add("indeterminate");
        add(":indeterminate");
    }
    if !matches!(layout, "br" | "option") {
        add("className");
    }
    if matches!(tag, "button" | "div") {
        add(":aria-busy");
        add(":aria-hidden");
        add("@dblclick");
        add("@contextmenu");
    }
    if tag == "div" {
        add("@scroll");
        add("@scrollend");
        add("scrollbars");
        add("windowing");
    }
    if tag == "th" {
        add("scope");
    }
    if matches!(tag, "th" | "div") {
        add("aria-sort");
        add(":aria-sort");
    }
    if tag == "details" {
        add("open");
    }
    if tag == "summary" {
        attrs.retain(|v| v != "aria-expanded" && v != ":aria-expanded");
    }
    if tag == "fieldset" {
        attrs.retain(|v| v != "disabled" && v != ":disabled");
    }
    if !matches!(layout, "span" | "option" | "br") {
        let fields = data["attributes"].as_array().unwrap();
        data["attributeAliases"] = elements::attribute_aliases(tag)
            .filter(|(_, key)| {
                !matches!(*key, "aria-current" | "aria-sort" | "aria-label")
                    || fields.iter().any(|v| v == key)
            })
            .map(|(alias, key)| (alias.to_owned(), Value::from(key)))
            .collect::<serde_json::Map<_, _>>()
            .into();
    }
    if !data["limitations"].is_array() {
        data["limitations"] = json!([]);
    }
    if tag == "div" {
        data["limitations"].as_array_mut().unwrap().push(json!("A noninteractive role=heading defaults to level 2. Literal aria-level accepts 1 through 6."));
    }
    if matches!(tag, "input" | "textarea") {
        data["limitations"].as_array_mut().unwrap().push(json!("Positive integer size on input and rows/cols on textarea set editor fallback dimensions. CSS sizes take priority."));
    }
    if tag == "input" {
        data["limitations"].as_array_mut().unwrap().push(json!("Search, email, url and tel use the plain text editor. No validation or special keyboard. Indeterminate controls checkbox presentation independently of the boolean model."));
    }
    if !matches!(layout, "span" | "br" | "option") {
        data["limitations"].as_array_mut().unwrap().push(json!("Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata, without a tooltip."));
    }
    if matches!(tag, "button" | "div") {
        data["pointerGestures"] = json!({
            "events":["dblclick","contextmenu"],"requires":ruvue_build::STANDARD_INPUT.iter().map(|name|format!("{name} 1")).collect::<Vec<_>>().join(", "),
            "arguments":["$event.clientX","$event.clientY"],"units":"logical client px"
        });
    }
    if tag == "div" {
        data["windowing"] = json!({"values":["none","fixed"],"default":"none","dynamic":false,"limit":"one vertical viewport with a direct keyed fixed-height repeat"});
        data["scrollbars"] = json!({"values":["none","auto"],"default":"none","dynamic":false});
    }
    let inline = matches!(
        layout,
        "p" | "div" | "span" | "button" | "label" | "a" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
    );
    data["content"] = json!({"text":text,"elements":elements,"mixed":inline});
    if inline {
        data["content"]["inlineTags"] = json!(
            TAGS.iter()
                .copied()
                .filter(|t| matches!(ruvue_compiler::elements::layout_tag(t), "span" | "br"))
                .collect::<Vec<_>>()
        );
    }
    if ruvue_compiler::elements::popover_box(layout) {
        data["limitations"].as_array_mut().unwrap().push(json!("Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID."));
    }
    if matches!(tag, "table" | "thead" | "tbody" | "tr" | "th" | "td") {
        data["example"] = json!(
            r#"<table style="width:100%;table-layout:fixed;border-collapse:collapse" aria-label="Files"><thead><tr><th scope="col">Name</th></tr></thead><tbody><tr><td>Notes</td></tr></tbody></table>"#
        );
        data["defaults"]["role"] = json!(match tag {
            "table" => Some("table"),
            "tr" => Some("row"),
            "th" => Some("columnheader"),
            "td" => Some("cell"),
            _ => None,
        });
        data["limitations"] = json!([
            "Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.",
            "Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.",
            "Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution."
        ]);
        if !matches!(tag, "th" | "td") {
            data["content"] = json!({"text":false,"elements":true,"mixed":false});
        }
    }
    // Sparse exceptions only. Ordinary names and template aliases already live in this contract.
    let mut state = serde_json::Map::new();
    for field in data["attributes"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
    {
        use elements::AttributeTarget::*;
        let name = field.trim_start_matches(':');
        let target = match elements::attribute_target(tag, name) {
            Default { initial, current } => json!({"content":initial,"current":current}),
            State(current) => json!({"content":null,"current":current}),
            Content => continue,
        };
        state.insert(name.to_owned(), target);
    }
    if !state.is_empty() {
        data["attributeState"] = state.into();
    }
    data["cssContract"] = crate::css_contract::tag_ref(tag);
    Some(data)
}
