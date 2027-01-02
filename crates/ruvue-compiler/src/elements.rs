//! Source element vocabulary, layout classification and literal normalization.
use crate::{Role, UiNode};

pub fn semantics(tag: &str) -> &'static str {
    match tag {
        "switch" | "text" | "surface" | "canvas" | "drawing" => "native",
        "svg" => "svg-subset",
        _ => "html-subset",
    }
}

pub fn attribute_aliases(tag: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    [
        ("className", "class"),
        ("ariaLabel", "aria-label"),
        ("ariaDescription", "aria-description"),
        ("ariaHidden", "aria-hidden"),
        ("ariaSort", "aria-sort"),
        ("ariaCurrent", "aria-current"),
    ]
    .into_iter()
    .chain((tag == "label").then_some(("htmlFor", "for")))
}

/// Canonical content name. An IDL relationship does not enable a new template spelling.
pub fn content_name<'a>(tag: &str, name: &'a str) -> &'a str {
    if tag == "svg" {
        return name;
    }
    attribute_aliases(tag)
        .find_map(|(alias, key)| name.eq_ignore_ascii_case(alias).then_some(key))
        .unwrap_or(name)
}

/// Distinguish content defaults from mutable editor state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AttributeTarget {
    Default {
        initial: &'static str,
        current: &'static str,
    },
    State(&'static str),
    Content,
}

pub fn attribute_target(tag: &str, name: &str) -> AttributeTarget {
    use AttributeTarget::*;
    match (tag, content_name(tag, name)) {
        ("input", "value") => Default {
            initial: "defaultValue",
            current: "value",
        },
        ("input", "checked") => Default {
            initial: "defaultChecked",
            current: "checked",
        },
        ("option", "selected") => Default {
            initial: "defaultSelected",
            current: "selected",
        },
        ("input", "indeterminate") => State("indeterminate"),
        ("textarea" | "select", "value") => State("value"),
        _ => Content,
    }
}

pub const TAGS: &[&str] = &[
    "switch",
    "div",
    "button",
    "text",
    "input",
    "textarea",
    "label",
    "dialog",
    "svg",
    "surface",
    "img",
    "span",
    "p",
    "br",
    "hr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "a",
    "form",
    "select",
    "option",
    "progress",
    "canvas",
    "drawing",
    "nav",
    "strong",
    "b",
    "section",
    "article",
    "main",
    "aside",
    "header",
    "footer",
    "em",
    "i",
    "u",
    "ins",
    "small",
    "mark",
    "code",
    "kbd",
    "samp",
    "var",
    "cite",
    "abbr",
    "time",
    "data",
    "dfn",
    "figure",
    "figcaption",
    "blockquote",
    "address",
    "hgroup",
    "dl",
    "dt",
    "dd",
    "search",
    "ul",
    "ol",
    "li",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "fieldset",
    "details",
    "summary",
    "legend",
    "output",
];

/// Layout primitives eligible for a literal HTML popover on a standalone box.
/// The backend additionally rejects roots, choice controls and anchored dialogs.
pub fn popover_box(layout: &str) -> bool {
    matches!(layout, "div" | "text" | "button")
}

/// Keep source identity for CSS. This maps only the layout primitive.
pub fn layout_tag(tag: &str) -> &str {
    match tag {
        "strong" | "b" | "em" | "i" | "u" | "ins" | "small" | "mark" | "code" | "kbd" | "samp"
        | "var" | "cite" | "abbr" | "time" | "data" | "dfn" => "span",
        "figure" | "figcaption" | "blockquote" | "address" | "hgroup" | "dl" | "dt" | "dd"
        | "search" | "ul" | "ol" | "li" | "fieldset" | "legend" | "output" => "div",
        "summary" => "button",
        "table" | "thead" | "tbody" | "tr" | "th" | "td" => "div",
        "details" => "div",
        "nav" | "section" | "article" | "main" | "aside" | "header" | "footer" => "div",
        _ => tag,
    }
}

/// HTML editor dimensions expressed in rows or character columns.
pub fn intrinsic_count(tag: &str, key: &str) -> bool {
    matches!(
        (tag, key),
        ("input", "size") | ("textarea", "rows" | "cols")
    )
}

/// Literal attributes preserved for CSS matching or source inspection.
pub fn metadata_attribute(tag: &str, key: &str) -> bool {
    (key == "title" && tag != "$document")
        || key.starts_with("data-")
        || matches!(
            (tag, key),
            ("input" | "button", "type")
                | ("time" | "ins", "datetime")
                | ("data", "value")
                | ("th", "scope")
                | ("blockquote" | "ins", "cite")
        )
}

// Component imports take precedence even when their name differs from a
// built-in by case alone. Never lowercase prop names or binding expressions.
pub(crate) fn normalize_builtins(n: &mut UiNode, imported: &impl Fn(&str) -> bool) {
    if matches!(n.tag.as_str(), "Teleport" | "teleport") {
        n.tag = "div".into();
        n.source_tag = "$teleport".into();
        for attr in &mut n.attributes {
            if matches!(attr.name.as_str(), "to" | "disabled" | "defer") {
                if attr.role == Role::Literal && attr.name != "to" {
                    attr.value = "true".into();
                }
                attr.name = format!("data-{}", attr.name);
                attr.spelling = format!(
                    "{}{}",
                    if attr.role == Role::Binding { ":" } else { "" },
                    attr.name
                );
            }
        }
    }
    let lower = n.tag.to_ascii_lowercase();
    // PascalCase names can be registered primitives even without imports.
    let pascal =
        n.tag.starts_with(char::is_uppercase) && n.tag.chars().any(|c| c.is_ascii_lowercase());
    n.imported = imported(&n.tag);
    if !pascal && !n.imported && TAGS.contains(&lower.as_str()) {
        n.tag = lower;
        if n.source_tag != "$teleport" {
            n.source_tag.clone_from(&n.tag);
        }
        if n.tag == "svg" {
            return;
        }
        for a in &mut n.attributes {
            if !matches!(a.role, Role::Literal | Role::Binding) || a.name.starts_with("v-") {
                continue;
            }
            a.name.make_ascii_lowercase();
            // Property assignment and normal model reconciliation share the
            // value binding, but the renderer needs the assignment mode too.
            if a.role == Role::Binding
                && (a.name == "value.prop" || a.spelling == ":value.prop")
                && matches!(n.tag.as_str(), "input" | "textarea")
            {
                a.name = "value".into();
                a.spelling = ":value.prop".into();
                continue;
            }
            let canonical = content_name(&n.tag, &a.name);
            if canonical != a.name {
                a.name = canonical.to_owned();
            }
            if a.role == Role::Binding {
                a.spelling = format!(":{}", a.name);
                match a.name.as_str() {
                    "class" => a.role = Role::Class,
                    "style" => a.role = Role::Style,
                    _ => {}
                }
            } else {
                a.spelling.clone_from(&a.name);
                if matches!(
                    a.name.as_str(),
                    "dir"
                        | "role"
                        | "type"
                        | "aria-checked"
                        | "aria-hidden"
                        | "aria-current"
                        | "aria-sort"
                        | "aria-pressed"
                        | "aria-level"
                        | "aria-posinset"
                        | "aria-setsize"
                        | "aria-multiselectable"
                        | "aria-busy"
                        | "inert"
                        | "aria-selected"
                        | "aria-expanded"
                        | "aria-invalid"
                        | "aria-disabled"
                        | "aria-required"
                        | "aria-modal"
                        | "aria-orientation"
                        | "aria-autocomplete"
                        | "aria-haspopup"
                        | "tab-boundary"
                ) || matches!(
                    a.name.as_str(),
                    "autofocus"
                        | "checked"
                        | "disabled"
                        | "required"
                        | "readonly"
                        | "selected"
                        | "hidden"
                ) && a.value.eq_ignore_ascii_case(&a.name)
                {
                    a.value.make_ascii_lowercase();
                }
            }
        }
    }
    for child in &mut n.children {
        normalize_builtins(child, imported);
    }
}

/// Undeclared attributes that may fall through to a single native root.
pub fn root_attribute(name: &str) -> bool {
    matches!(
        name,
        "class"
            | "v-show"
            | "id"
            | "title"
            | "role"
            | "tabindex"
            | "lang"
            | "dir"
            | "for"
            | "accessible-label"
            | "disabled"
            | "readonly"
            | "required"
            | "placeholder"
    ) || name.starts_with("aria-")
        || name.starts_with("data-")
}
