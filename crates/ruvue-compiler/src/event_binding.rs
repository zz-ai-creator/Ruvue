//! Shared listener plan and compiler diagnostics.
pub use ruvue_view::event_binding::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmitModifiers {
    pub once: bool,
    pub prevent: bool,
    pub stop: bool,
}

/// The component declaration wins over root fallthrough, including names like click.
#[derive(Debug, PartialEq, Eq)]
pub enum Source<'a> {
    Native(Native),
    Emit(&'a str),
}
#[derive(Debug, PartialEq, Eq)]
pub struct Action<'a> {
    pub source: Source<'a>,
    pub once: bool,
    pub method: &'a str,
    pub call: Call,
    pub arguments: Vec<&'a str>,
}
/// Lower a method or a list of path projections from the normalized template IR.
/// General expressions are rejected rather than evaluated by a JS runtime.
pub fn compile<'a>(
    attribute: &'a crate::Attribute,
    emits: &[&str],
    handler: Handler,
) -> Result<Action<'a>, Diagnostic> {
    let byte = attribute.byte;
    let fail = |reason| Diagnostic { byte, reason };
    if attribute.role != crate::Role::Event {
        return Err(fail("Expected event attribute"));
    }
    let name = &attribute.name;
    let declared = attribute.emit_name();
    let source = if emits.contains(&declared) {
        Source::Emit(declared)
    } else {
        Source::Native(lower(&format!("@{name}"), handler, byte)?)
    };
    let expr = attribute.value.trim();
    let (method, call, args) = if let Some((method, raw)) = expr.split_once('(') {
        let raw = raw.strip_suffix(')').ok_or(fail("Unclosed action"))?.trim();
        if raw.is_empty() {
            (method, Call::ExplicitEmpty, vec![])
        } else if raw == "$event" {
            (method, Call::ExplicitEvent, vec![raw])
        } else {
            (
                method,
                Call::Projections,
                raw.split(',').map(str::trim).collect(),
            )
        }
    } else {
        (expr, Call::Method, vec![])
    };
    let valid = |s: &str| {
        !s.is_empty()
            && s.chars()
                .enumerate()
                .all(|(i, c)| c == '_' || c.is_alphabetic() || (i > 0 && c.is_ascii_digit()))
    };
    if !valid(method.trim()) {
        return Err(fail("Expected action name"));
    }
    for arg in &args {
        if *arg == "$event" {
            continue;
        }
        if let Some(field) = arg.strip_prefix("$event.") {
            if let Source::Native(n) = &source {
                if !n.kind.spec().has_field(field) {
                    return Err(fail("Field unavailable on event interface"));
                }
            } else if !field.split('.').all(valid) {
                return Err(fail("Expected component payload field"));
            }
        } else if !arg.split('.').all(valid) {
            return Err(fail("Expected a path projection"));
        }
    }
    let once = match &source {
        Source::Emit(_) => attribute.emit_modifiers(false).map_err(fail)?.once,
        Source::Native(listener) => listener.binding.once,
    };
    Ok(Action {
        once,
        source,
        method: method.trim(),
        call,
        arguments: args,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn action_contract() {
        let mut attr = crate::Attribute {
            name: "click".into(),
            role: crate::Role::Event,
            value: "select(item.id,$event.ctrlKey)".into(),
            byte: 23,
            spelling: "@click".into(),
        };
        let plan = compile(&attr, &[], Handler::Any).unwrap();
        assert_eq!(plan.arguments, ["item.id", "$event.ctrlKey"]);
        attr.value = "select($event.dx)".into();
        assert_eq!(compile(&attr, &[], Handler::Any).unwrap_err().byte, 23);
        attr.value = "select($event)".into();
        let plan = compile(&attr, &["click"], Handler::Any).unwrap();
        assert!(matches!(plan.source, Source::Emit("click")));
        assert_eq!(plan.call, Call::ExplicitEvent);
        assert!(!plan.once);
        attr.name = "click.once".into();
        let plan = compile(&attr, &["click"], Handler::Any).unwrap();
        assert!(matches!(plan.source, Source::Emit("click")) && plan.once);
        let plan = compile(&attr, &[], Handler::Any).unwrap();
        assert!(matches!(plan.source, Source::Native(_)) && plan.once);
        attr.name = "click.prevent.stop".into();
        assert!(compile(&attr, &["click"], Handler::Any).is_err());
        assert!(matches!(
            compile(&attr, &[], Handler::Any).unwrap().source,
            Source::Native(_)
        ));
        let modifiers = attr.emit_modifiers(true).unwrap();
        assert!(modifiers.prevent && modifiers.stop && !modifiers.once);
        attr.name = "click.once".into();
        attr.value = "select()".into();
        assert_eq!(
            compile(&attr, &[], Handler::Any).unwrap().call,
            Call::ExplicitEmpty
        );
    }
}

#[test]
fn template_to_plan() {
    let template = r#"<template><button @click.self.prevent="save()" /></template>"#;
    let c = crate::compile(template, std::path::Path::new(".")).unwrap();
    let a = c
        .root
        .descendants()
        .into_iter()
        .flat_map(|n| n.attributes())
        .find(|a| a.role == crate::Role::Event)
        .unwrap();
    let plan = compile(a, &[], Handler::Any).unwrap();
    assert_eq!(plan.method, "save");
    assert_eq!(plan.call, Call::ExplicitEmpty);
    assert!(
        matches!(plan.source,Source::Native(ref listener) if listener.binding.guards==[Guard::SelfOnly,Guard::Prevent])
    );
}
