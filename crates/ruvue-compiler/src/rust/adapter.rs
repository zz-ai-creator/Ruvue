//! Attach a setup-script root to the native instance graph.
use super::*;
mod synchronous;

// Pick one host for the entire import graph before legacy component expansion.
// Resolve package exports in the importing component's directory. A visited
// set prevents diamonds and cycles from expanding the search indefinitely.
fn reaches_native(setup: &Setup, dir: &Path, resolver: &Resolver) -> Result<bool> {
    let mut pending = std::collections::VecDeque::new();
    let mut seen = BTreeSet::new();
    let mut enqueue =
        |pending: &mut std::collections::VecDeque<_>, dir: &Path, setup: &Setup| -> Result<()> {
            for site in &setup.component_imports {
                let file = resolver
                    .component(dir, site)
                    .map_err(|e| Error::new(site.byte, e))?;
                if seen.insert(file.clone()) {
                    pending.push_back(file);
                }
            }
            Ok(())
        };
    enqueue(&mut pending, dir, setup)?;
    while let Some(path) = pending.pop_front() {
        let src = std::fs::read_to_string(&path).map_err(|e| Error {
            file: Some(path.clone()),
            offset: 0,
            message: e.to_string(),
        })?;
        let Ok(file) = ruvue_parser::parse(&src) else {
            continue;
        };
        if file.template.body.contains('{') && file.template.body.contains("template") {
            let expanded = normalize::expand(file.template.body);
            let xml = normalize::normalize(&expanded.xml);
            if roxmltree::Document::parse(&xml).is_ok_and(|doc| {
                doc.descendants().any(|node| {
                    node.has_tag_name("template")
                        && node.attributes().any(|a| {
                            let start = a.range().start;
                            let attr = &expanded.xml[start..];
                            (attr.starts_with('#') || attr.starts_with("v-slot:"))
                                && a.value().trim().starts_with('{')
                        })
                })
            }) {
                return Ok(true);
            }
        }
        let Some(script) = file.script else {
            continue;
        };
        if script.attributes.contains("rust") && script.attributes.contains("lang") {
            return Ok(true);
        }
        if !script.body.contains("import") {
            continue;
        }
        let dir = path.parent().unwrap_or(Path::new("."));
        let at = script.body.as_ptr() as usize - src.as_ptr() as usize;
        let attach = |mut e: Error| {
            e.file.get_or_insert_with(|| path.clone());
            e
        };
        let (nested, _) = Setup::parse(script.body, at, dir, resolver).map_err(attach)?;
        enqueue(&mut pending, dir, &nested).map_err(attach)?;
    }
    Ok(false)
}

pub fn adapt_watch_root(component: &mut Component, dir: &Path, resolver: &Resolver) -> Result<()> {
    // The scalar adapter discards setup constants. Validate a native surface
    // before that conversion so a valid source gets the host diagnostic.
    if !component.setup.native.is_empty()
        && let Some(source) = component
            .root
            .descendants()
            .into_iter()
            .filter(|node| !node.imported && node.tag == "surface")
            .find_map(|node| node.attribute_node(":source"))
    {
        crate::template::surface_binding(source, &component.setup)?;
        return Err(Error::new(
            source.byte,
            "Native extensions require a compiled host. For surface bindings, omit --ui or --watch.",
        ));
    }
    adapt(component, dir, resolver, false)
}

pub fn adapt_parent(component: &mut Component, dir: &Path, resolver: &Resolver) -> Result<()> {
    if component.rust.is_none()
        && (component.root.descendants().iter().any(|node| {
            node.tag == "template"
                && node.attributes.iter().any(|a| {
                    (a.spelling.starts_with('#') || a.spelling.starts_with("v-slot:"))
                        && a.value.trim().starts_with('{')
                })
        }) || reaches_native(&component.setup, dir, resolver)?)
    {
        adapt(component, dir, resolver, false)?;
    }
    Ok(())
}

pub(super) fn adapt(
    component: &mut Component,
    dir: &Path,
    resolver: &Resolver,
    child: bool,
) -> Result<()> {
    if component.rust.is_some() {
        return Ok(());
    }
    let setup = &component.setup;
    let mut imports = BTreeMap::new();
    for site in &setup.component_imports {
        let Some(alias) = &site.alias else {
            continue;
        };
        let key = if let Some(public) = &site.imported {
            let owner = resolver
                .package(dir)
                .map_err(|e| Error::new(site.byte, e))?;
            let dep = owner
                .rust_names
                .get(&site.source)
                .cloned()
                .unwrap_or_else(|| site.source.replace('-', "_"));
            format!("{dep}::{public}")
        } else {
            site.source.clone()
        };
        imports.insert(alias.clone(), key);
    }
    let offset = component.setup_byte;
    if (!child && setup.props_object)
        || (!child && setup.emitter.is_some())
        || (!child && !setup.models.is_empty())
    {
        return Err(Error::new(
            offset,
            "Mixed scripts support local scalar state and scalar child props",
        ));
    }
    let mut m = Module {
        offset,
        imports,
        adapter: Some(setup.code.clone()),
        script_native: setup.native.clone(),
        script_refs: setup.template_refs.values().cloned().collect(),
        script_props: setup.props_name.clone(),
        script_untyped_events: setup.untyped_events.clone(),
        script_timers: setup.timers.clone(),
        ..Module::default()
    };
    for (name, params) in &setup.interface.events {
        let args = params
            .iter()
            .map(|ty| match ty {
                ValueType::Bool => Ok(Type::Bool),
                ValueType::String => Ok(Type::String),
                ValueType::Int => Ok(Type::Int),
                ValueType::Float => Ok(Type::F64),
                _ => Err(Error::new(offset, "Mixed events require scalar payloads")),
            })
            .collect::<Result<Vec<_>>>()?;
        m.emits.insert(name.clone(), (name.clone(), args));
    }
    if setup.emitter.is_some() || !setup.models.is_empty() {
        let emitter = setup.emitter.as_deref().unwrap_or_default();
        let actions = synchronous::checked_actions(&setup.code, emitter, &setup.models)
            .map_err(|message| Error::new(offset, message))?;
        let prefix = setup
            .emitter
            .as_ref()
            .map(|name| format!("const {name}=__rvemit;\n"))
            .unwrap_or_default();
        m.adapter = Some(format!("{prefix}{}{actions}", setup.code));
    }
    m.root_site();
    for (name, p) in &setup.interface.properties {
        let wire = if p.ty == ValueType::Inferred {
            setup.scalar_outputs.get(name).unwrap_or(&p.ty)
        } else {
            &p.ty
        };
        let ty = match wire {
            ValueType::Bool => Type::Bool,
            ValueType::String => Type::String,
            ValueType::Int => Type::Int,
            ValueType::Float => Type::F64,
            _ => {
                return Err(Error::new(
                    offset,
                    format!("Expected a typed scalar script binding for {name}"),
                ));
            }
        };
        m.read(name.clone(), ty, String::new())?;
        if matches!(p.access, Access::Input | Access::Model) {
            let model = p.access == Access::Model;
            let public = setup
                .models
                .iter()
                .find_map(|(external, local)| (local == name).then_some(external))
                .unwrap_or(name);
            let key = kebab(public).replace('-', "_");
            if !child || m.props.insert(key.clone(), ty).is_some() {
                return Err(Error::new(
                    offset,
                    "Expected a unique scalar child prop or model",
                ));
            }
            m.script_ports.insert(key.clone(), name.clone());
            if !model && !p.required {
                m.optional.insert(key.clone());
                let fallback = if ty == Type::Bool {
                    "false"
                } else {
                    "undefined"
                };
                m.script_defaults.insert(
                    name.clone(),
                    setup
                        .defaults
                        .get(name)
                        .map_or(fallback, String::as_str)
                        .into(),
                );
            }
            if model {
                m.writes.insert(name.clone());
                if !p.required && setup.defaults.contains_key(name) {
                    m.optional.insert(key.clone());
                }
                let event = format!("update-{}", key.replace('_', "-"));
                m.emits.insert(event.clone(), (event, vec![ty]));
                m.models.insert(key);
            }
        } else if p.access == Access::Private {
            m.writes.insert(name.clone());
        } else if p.access == Access::Computed {
            m.getters.insert(name.clone());
        }
    }
    for (public, local) in &setup.exposed {
        let (ty, _) = m.reads.get(local).ok_or_else(|| {
            Error::new(
                offset,
                format!("Expected a scalar exposed field for {public}"),
            )
        })?;
        m.exposed.insert(public.clone(), *ty);
        m.script_exposed.insert(public.clone(), local.clone());
    }
    // The ordinary script provide() call still runs. Export only direct,
    // statically named scalar cells to typed Rust descendants.
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &setup.code, oxc_span::SourceType::mjs()).parse();
    for stmt in &parsed.program.body {
        use oxc_ast::ast::{Argument, Expression, Statement};
        if let Statement::ExpressionStatement(stmt) = stmt
            && let Expression::CallExpression(call) = &stmt.expression
            && matches!(&call.callee, Expression::Identifier(id) if id.name == "provide")
            && let [Argument::StringLiteral(key), value] = call.arguments.as_slice()
            && let Some(key) = key.value.as_str()
        {
            let field = match value {
                Argument::Identifier(id) if m.reads.contains_key(id.name.as_str()) => {
                    Some(id.name.to_string())
                }
                _ => None,
            };
            m.script_providers.insert(key.to_owned(), field);
        }
    }
    for (name, params) in &setup.functions {
        m.script_args.insert(name.clone(), params.clone());
    }
    let files = std::mem::take(&mut component.setup.files);
    component.setup = Setup {
        files,
        ..Setup::default()
    };
    component.rust = Some(m);
    Ok(())
}
