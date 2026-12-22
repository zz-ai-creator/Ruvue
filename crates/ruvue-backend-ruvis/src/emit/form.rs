//! Preserve authored editor defaults separately from reactive model values.
use super::*;
use ruvue_compiler::{Attribute, Setup};

// Preserve literal successful-control metadata before choices and editors
// consume name/value to build their model bindings.
pub(super) fn entries(n: &mut UiNode) {
    let choice =
        n.source_tag == "input" && matches!(n.attribute("type"), Some("checkbox" | "radio"));
    if !n.imported && n.source_tag == "button" {
        for (attr, key) in [("name", "$entryName"), ("value", "$entryValue")] {
            if let Some(value) = n
                .attributes
                .iter()
                .find(|a| a.name == attr && a.role == Role::Literal)
                .map(|a| a.value.clone())
            {
                n.attributes.push(Attribute {
                    role: Role::DefaultAction,
                    name: key.into(),
                    spelling: key.into(),
                    value,
                    byte: n.byte,
                });
            }
        }
    } else if !n.imported
        && (choice || matches!(n.tag.as_str(), "input" | "button" | "select" | "textarea"))
        && let Some(name) = n
            .attribute("name")
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            // Unnamed choices still expose their value to event delegation.
            // An empty name keeps them out of FormData.
            .or_else(|| choice.then(String::new))
    {
        let fallback = if choice { "on" } else { "" };
        let value = if n.tag == "button" || fallback == "on" {
            n.attribute("value").unwrap_or(fallback)
        } else {
            ""
        }
        .to_owned();
        for (key, value) in [("$entryName", name), ("$entryValue", value)] {
            n.attributes.push(Attribute {
                role: Role::DefaultAction,
                name: key.into(),
                spelling: key.into(),
                value,
                byte: n.byte,
            });
        }
    }
    for child in &mut n.children {
        entries(child);
    }
}

pub(super) fn normalize(c: &mut Component) -> Result<(), (usize, String)> {
    fn editors(n: &mut UiNode, setup: &mut Setup) -> Result<(), (usize, String)> {
        let multi = !n.imported && n.tag == "textarea";
        if multi
            || !n.imported
                && n.tag == "input"
                && matches!(n.attribute("type"), None | Some("text" | "password"))
        {
            let at = n.byte;
            let mut initial = None;
            if !multi && let Some(value) = n.attribute("value") {
                initial = Some(value.to_owned());
                n.attributes.retain(|a| a.spelling != "value");
            }
            if multi && !n.children.is_empty() {
                if let [child] = n.children.as_slice()
                    && let Some(Content::Literal(v)) = &child.content
                {
                    initial = Some(v.strip_prefix('\n').unwrap_or(v).to_owned());
                    n.children.clear();
                } else {
                    return Err((
                        at,
                        "Use plain initial text or a writable model for textarea".into(),
                    ));
                }
            }
            if !n.attributes.iter().any(|a| a.role == Role::Model)
                && !n
                    .attributes
                    .iter()
                    .any(|a| a.role == Role::Binding && a.name == "value")
            {
                let key = format!("__rvEditor{at}");
                if setup.functions.contains_key(&key)
                    || setup.interface.properties.contains_key(&key)
                {
                    return Err((at, "Reserved editor name".into()));
                }
                setup.interface.properties.insert(
                    key.clone(),
                    Property {
                        ty: ValueType::String,
                        access: Access::Private,
                        required: false,
                    },
                );
                if let Some(default) = &initial {
                    n.attributes.push(Attribute {
                        role: Role::DefaultAction,
                        spelling: "$defaultValue".into(),
                        name: "$defaultValue".into(),
                        value: default.clone(),
                        byte: at,
                    });
                }
                let value = serde_json::json!(initial.unwrap_or_default());
                writeln!(setup.code, "\n;const {key}=__rv.ref({key:?},{value});").unwrap();
                n.attributes.push(Attribute {
                    name: String::new(),
                    role: Role::Model,
                    spelling: "v-model".into(),
                    value: key,
                    byte: at,
                });
            } else if initial.is_some() {
                return Err((
                    at,
                    "Initialize the model instead of setting a second initial value".into(),
                ));
            }
            // The successful-control metadata already holds the literal name.
            n.attributes.retain(|a| a.spelling != "name");
        }
        for child in &mut n.children {
            editors(child, setup)?;
        }
        Ok(())
    }
    editors(&mut c.root, &mut c.setup)?;
    for form in c
        .root
        .descendants()
        .into_iter()
        .filter(|n| !n.imported && n.tag == "form")
    {
        if let Some(child) = form
            .descendants()
            .into_iter()
            .skip(1)
            .find(|n| !n.imported && n.tag == "form")
        {
            return Err((child.byte, "Forms cannot be nested".into()));
        }
    }
    Ok(())
}
