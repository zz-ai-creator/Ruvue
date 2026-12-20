use super::*;
use ruvue_compiler::{Content, Role, UiNode};
type Check = Result<(), (usize, String)>;

fn literal(value: &str, ty: &ValueType) -> bool {
    let finite = |s: &str| s.parse::<f32>().is_ok_and(f32::is_finite);
    match ty {
        ValueType::Bool => matches!(value, "true" | "false"),
        ValueType::Int => value.parse::<i32>().is_ok(),
        ValueType::Float => finite(value),
        ValueType::Length => {
            value == "0"
                || ["px", "%"]
                    .iter()
                    .any(|unit| value.strip_suffix(unit).is_some_and(finite))
        }
        ValueType::Duration => value
            .strip_suffix("ms")
            .or_else(|| value.strip_suffix('s'))
            .is_some_and(|n| finite(n) && !n.starts_with('-')),
        ValueType::Color => value.strip_prefix('#').is_some_and(|v| {
            matches!(v.len(), 3 | 4 | 6 | 8) && v.bytes().all(|b| b.is_ascii_hexdigit())
        }),
        ValueType::List(_) | ValueType::Record(_) => false,
        ValueType::String | ValueType::Named(_) | ValueType::Inferred => true,
    }
}
fn event(component: &Component, handler: &str, expected: &[ValueType], byte: usize) -> Check {
    if let Some(args) = component.handlers.get(handler) {
        if args.is_empty()
            || args.len() == expected.len()
                && args
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| a == b || matches!(a,ValueType::Named(s) if s=="_"))
        {
            return Ok(());
        }
    } else if let Some(args) = component.interface.events.get(handler) {
        if args == expected {
            return Ok(());
        }
    } else {
        return Err((byte, format!("Unknown event handler {handler}")));
    }
    Err((byte, format!("Event argument type mismatch for {handler}")))
}

fn properties(
    component: &Component,
    node: &UiNode,
    contract: &Contract,
    primitive: Option<&Primitive>,
) -> Check {
    let mut supplied = BTreeSet::new();
    let tag = &node.tag;
    let content = primitive.and_then(|p| p.content.as_deref());
    for a in &node.attributes {
        let fail = |msg: String| (a.byte, msg);
        let value = a.value.trim();
        let mut name = a.name.as_str();
        match a.role {
            Role::Event | Role::DefaultAction | Role::NativeListener => {
                let args = contract.event(name, a.byte).map_err(|e| fail(e.message))?;
                event(component, value, args, a.byte)?;
                continue;
            }
            Role::Literal
                if matches!(name, "class" | "lang" | "dir")
                    // Keep the original choice attributes for CSS matching
                    // after the Rust model has lowered the control to a div.
                    || (node.source_tag == "input"
                        && matches!(node.attribute("type"), Some("radio" | "checkbox"))
                        && matches!(name, "value" | "name"))
                    || ruvue_compiler::metadata_attribute(&node.source_tag, name)
                    || (crate::style::is_editor_node(node)
                        && ruvue_compiler::intrinsic_count(&node.source_tag, name))
                    || name == "hidden"
                        && !node.root
                        && matches!(a.value.as_str(), "" | "hidden") =>
            {
                continue;
            }
            Role::Selector
            | Role::SelectorBool
            | Role::Condition
            | Role::Repeat
            | Role::Reference
            | Role::Class
            | Role::Style => {
                continue;
            }
            Role::Model if name.is_empty() => {
                name = match primitive {
                    Some(p) => p
                        .default_model
                        .as_deref()
                        .ok_or_else(|| fail(format!("{tag} has no default model")))?,
                    None => "modelValue",
                };
            }
            _ => {}
        }
        let model = a.role == Role::Model;
        let expected = contract
            .binding(name, model, a.byte)
            .map_err(|e| fail(format!("{tag}: {}", e.message)))?;
        if !supplied.insert(name) {
            return Err(fail(format!("Duplicate property {tag}.{name}")));
        }
        match a.role {
            Role::Model | Role::Binding => {
                let source = component
                    .interface
                    .properties
                    .get(value)
                    .ok_or_else(|| fail(format!("Unknown binding source {value}")))?;
                if model
                    && !matches!(
                        source.access,
                        Access::Model | Access::Private | Access::Output
                    )
                {
                    return Err(fail(format!("Read-only model source {value}")));
                }
                if source.ty != ValueType::Inferred
                    && *expected != ValueType::Inferred
                    && source.ty != *expected
                {
                    return Err(fail(format!(
                        "Type mismatch for {tag}.{name}: expected {expected:?}, found {:?}",
                        source.ty
                    )));
                }
            }
            Role::Literal if !literal(value, expected) => {
                return Err(fail(format!(
                    "Invalid {expected:?} literal for {tag}.{name}"
                )));
            }
            Role::Translation if *expected != ValueType::String => {
                return Err(fail(format!(
                    "{tag}.{name} requires a string for translation"
                )));
            }
            _ => {}
        }
    }
    for child in &node.children {
        match &child.content {
            Some(Content::Literal(v)) if v.trim().is_empty() => {}
            Some(_) => {
                let key = content
                    .ok_or_else(|| (child.byte, format!("{tag} does not accept inline text")))?;
                if !supplied.insert(key) {
                    return Err((child.byte, format!("Duplicate property {tag}.{key}")));
                }
            }
            None if !contract.slot => {
                return Err((child.byte, format!("{tag} does not accept children")));
            }
            None => {}
        }
    }
    for (key, p) in &contract.properties {
        if p.required && !supplied.contains(key.as_str()) {
            return Err((node.byte, format!("Missing property {tag}.{key}")));
        }
    }
    Ok(())
}

pub(super) fn check(
    component: &Component,
    catalog: &Capabilities,
    locals: &BTreeMap<&str, &Contract>,
    entry: bool,
) -> Check {
    let mut slot = false;
    for node in component.root.descendants() {
        if node.content.is_some() {
            continue;
        }
        let tag = node.tag.as_str();
        if tag == "slot" {
            if node.root
                || entry
                || slot
                || !node.attributes.is_empty()
                || !node.children.is_empty()
            {
                return Err((
                    node.byte,
                    "Expected one empty default slot inside a component".into(),
                ));
            }
            slot = true;
            continue;
        }
        let primitive = catalog.primitives.get(tag);
        let contract = primitive
            .map(|p| &p.contract)
            .or_else(|| locals.get(tag).copied())
            .ok_or_else(|| {
                (
                    node.byte,
                    format!("Unavailable Ruvis primitive or component {tag}"),
                )
            })?;
        if catalog.roots.contains(tag) != (node.root && entry) {
            return Err((
                node.byte,
                format!("Invalid application root placement for {tag}"),
            ));
        }
        properties(component, node, contract, primitive)?;
    }
    Ok(())
}
