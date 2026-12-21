//! Facts that depend on already lowered controls, shared by validation and emission.
use ruvue_compiler::{Attribute, UiNode, elements};

pub(crate) fn is_editor(node: &UiNode) -> bool {
    matches!(node.source_tag.as_str(), "input" | "textarea")
        && !node.attributes.iter().any(|a| {
            a.name == "class"
                && a.value
                    .split_whitespace()
                    .any(|c| matches!(c, "rvCheckboxDefault" | "rvRadioDefault"))
        })
}

/// These literals affect source semantics or styles and do not bind native properties.
pub(crate) fn source_attribute(node: &UiNode, attr: &Attribute) -> bool {
    let name = attr.name.as_str();
    matches!(name, "class" | "lang" | "dir")
        || (node.source_tag == "input"
            && matches!(node.attribute("type"), Some("radio" | "checkbox"))
            && matches!(name, "value" | "name"))
        || (elements::metadata_attribute(&node.source_tag, name) && !(node.root && name == "title"))
        || (is_editor(node) && elements::intrinsic_count(&node.source_tag, name))
        || (name == "hidden" && !node.root && matches!(attr.value.as_str(), "" | "hidden"))
}
