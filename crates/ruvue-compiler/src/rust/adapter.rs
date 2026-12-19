//! Attach a setup-script root to the native instance graph.
use super::*;
mod synchronous;

pub fn adapt_parent(component: &mut Component, dir: &Path, resolver: &Resolver) -> Result<()> {
    adapt(component, dir, resolver, false)
}

pub(super) fn adapt(
    component: &mut Component,
    dir: &Path,
    resolver: &Resolver,
    child: bool,
) -> Result<()> {
    if component.rust.is_some() || (!child && component.setup.component_imports.is_empty()) {
        return Ok(());
    }
    let setup = &component.setup;
    let mut imports = BTreeMap::new();
    let mut found = child;
    for site in &setup.component_imports {
        let path = resolver
            .component(dir, site)
            .map_err(|e| Error::new(site.byte, e))?;
        let src =
            std::fs::read_to_string(&path).map_err(|e| Error::new(site.byte, e.to_string()))?;
        found |= ruvue_parser::parse(&src).is_ok_and(|f| {
            f.script
                .is_some_and(|s| s.attributes.contains("rust") && s.attributes.contains("lang"))
        });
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
    if !found {
        return Ok(());
    }
    let offset = component.setup_byte;
    if !setup.native.is_empty()
        || !setup.template_refs.is_empty()
        || (!child && setup.props_object)
        || setup
            .defaults
            .keys()
            .any(|k| !setup.models.values().any(|m| m == k))
        || (!child && setup.emitter.is_some())
        || (!child && !setup.models.is_empty())
    {
        return Err(Error::new(
            offset,
            "Mixed scripts support local scalar state and required child props",
        ));
    }
    let mut m = Module {
        offset,
        imports,
        adapter: Some(setup.code.clone()),
        script_props: setup.props_name.clone(),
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
    if let Some(emitter) = &setup.emitter {
        let actions = synchronous::actions(&setup.code, emitter);
        m.adapter = Some(format!(
            "const {emitter}=__rvemit;\n{}{actions}",
            setup.code
        ));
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
            if !child || (!model && !p.required) || m.props.insert(key.clone(), ty).is_some() {
                return Err(Error::new(
                    offset,
                    "Expected a unique required prop or scalar child model",
                ));
            }
            m.script_ports.insert(key.clone(), name.clone());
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
