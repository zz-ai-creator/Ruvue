//! Preserve authored editor defaults separately from reactive model values.
use super::*;
use ruvue_compiler::Attribute;

// Preserve literal successful-control metadata before choices and editors
// consume name/value to build their model bindings.
pub(super) fn entries(n: &mut UiNode) {
    let choice =
        n.source_tag == "input" && matches!(n.attribute("type"), Some("checkbox" | "radio"));
    if !n.imported && (n.source_tag == "button" || choice) {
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
        && matches!(n.tag.as_str(), "input" | "button" | "select" | "textarea")
        && let Some(name) = n
            .attribute("name")
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    {
        let value = if n.tag == "button" {
            n.attribute("value").unwrap_or_default().to_owned()
        } else {
            String::new()
        };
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
