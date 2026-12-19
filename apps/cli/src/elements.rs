//! Template vocabulary shared by list, inspect, capabilities and context.
use serde_json::{Value, json};

pub(crate) use ruvue_compiler::TAGS;

pub(crate) fn contracts() -> Value {
    Value::Object(
        TAGS.iter()
            .map(|&tag| (tag.to_owned(), inspect(tag).expect("registered tag")))
            .collect(),
    )
}

pub(crate) fn inspect(tag: &str) -> Option<Value> {
    let layout = ruvue_compiler::layout_tag(tag);
    let (fields, text, elements, mut data) = match layout {
        "window" => (
            "title width height tab-boundary",
            false,
            true,
            json!({
                "defaults":{"display":"flex","flexDirection":"column","tab-boundary":"exit"},
                "tabBoundaries":["exit","cycle","stop"],
                "limitations":["Use one application root. Set window dimensions in integer pixels."]
            }),
        ),
        "div" => (
            "@layout @click @keydown @keyup disabled :disabled aria-label accessible-label role aria-modal dismiss-focus aria-pressed aria-expanded aria-selected aria-controls aria-haspopup aria-disabled aria-checked aria-orientation aria-valuemin aria-valuemax aria-valuenow aria-valuetext aria-invalid aria-labelledby aria-describedby aria-required tabindex",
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
                "limitations":["Standalone anchor with literal href. Handle navigation explicitly in the application."],
                "example":r#"<a href="help" @click="openHelp">Help</a>"#
            }),
        ),
        "button" => (
            "type @click @keydown @keyup disabled :disabled aria-label accessible-label aria-labelledby aria-describedby aria-pressed aria-expanded aria-controls aria-haspopup aria-disabled tabindex",
            true,
            true,
            json!({
                "defaults":{"role":"button","type":"submit","disabled":false,"display":"flex","flexDirection":"row","alignItems":"center","justifyContent":"center"},
                "activation":["click","Enter","Space"],
                "limitations":["Supported types are button, submit and reset. Form actions require an enclosing form. Provide a name through child text or an accessible label. Style the control explicitly.","Do not nest interactive controls. Use aria-label or aria-labelledby without a single text label.","Separate text from child elements using <text>."],
                "example":r#"<button @click="save">Save</button>"#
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
                    "Use text or password for single-line editors, checkbox for a boolean and radio for a string choice. Use textarea for multiple lines."
                        .into(),
                );
                editor["defaults"]["type"] = "text".into();
                editor["types"] = json!(["text", "password", "checkbox", "radio"]);
                editor["requiredAttributes"] = json!([]);
                editor["models"] = json!({"text":"string","password":"string","checkbox":"boolean","radio":"string"});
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
            "v-model width height popover gap autofocus placement @close",
            false,
            true,
            json!({
                "defaults":{},
                "requiredAttributes":["v-model","width","height"],
                "limitations":["Use a boolean model and pixel dimensions or 100% on both axes for a viewport modal. Anchored overlays also accept auto dimensions and 100% width."]
            }),
        ),
        "svg" => (
            "viewBox",
            false,
            true,
            json!({
                "defaults":{},
                "requiredAttributes":["viewBox"],
                "limitations":["Provide exactly one static path with d and fill=currentColor."]
            }),
        ),
        "canvas" | "drawing" => (
            ":source",
            false,
            false,
            json!({
                "defaults":{},
                "requiredAttributes":[":source"],
                "events": if tag == "drawing" { vec!["dblclick"] } else { vec![] },
                "sourceType": if tag == "canvas" { "CanvasSource" } else { "DrawingSource" },
                "limitations":["Bind a Rust graphics field and size the viewport with CSS. Shape child elements are unsupported."]
            }),
        ),
        "surface" => (
            ":source width height :width :height @layout",
            false,
            false,
            json!({"defaults":{"objectFit":"fill","objectPosition":"50% 50%"},"requiredAttributes":[":source"],
            "limitations":["Bind a Rust SurfaceSource. Bitmap accepts packed RGBA8 and supports UI composition. Native child windows require Windows desktop and cannot composite opacity, transforms or rounded clipping. Paired dimensions override intrinsic size. D3D11 texture import requires a compatible Windows ANGLE host with --renderer gles --texture-d3d11. Offline texture trees report geometry only. No Canvas JS context."]}),
        ),
        "img" => (
            "src :src alt :alt width height @load @error",
            false,
            false,
            json!({
                "defaults":{"objectFit":"fill","objectPosition":"50% 50%"},
                "requiredAttributes":["src"],
                "limitations":["The default loader resolves local assets. Enable network-images for HTTP/HTTPS or register an ImageLoader. Custom loaders have priority."]
            }),
        ),
        _ => return None,
    };
    data["name"] = tag.into();
    data["backend"] = "ruvis".into();
    data["semantics"] = match tag {
        "window" | "switch" | "text" | "surface" | "canvas" | "drawing" => "native",
        "svg" => "svg-subset",
        _ => "html-subset",
    }
    .into();
    match tag {
        "strong" | "b" => data["defaults"]["fontWeight"] = json!(700),
        "nav" => data["defaults"]["role"] = json!("navigation"),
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
    let inline = matches!(
        layout,
        "p" | "div" | "span" | "button" | "label" | "a" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
    );
    data["content"] = json!({"text":text,"elements":elements,"mixed":inline});
    if inline {
        data["content"]["inlineTags"] = json!(["span", "strong", "b", "br"]);
    }
    Some(data)
}
