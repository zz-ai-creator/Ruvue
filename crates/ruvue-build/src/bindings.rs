//! Register native functions on the script worker before setup evaluation.
use super::{Result, project::Project};
use ruvue_compiler::native::Native;
use std::{
    collections::BTreeSet,
    fmt::Write,
    path::{Path, PathBuf},
};

fn route(project: &Project, file: &Path) -> Result<String> {
    let resolver = project.resolver();
    let root = &resolver.package(file)?.root;
    let mut queue = vec![(project.id.as_str(), String::new())];
    let mut seen = BTreeSet::new();
    while let Some((id, path)) = queue.pop() {
        if !seen.insert(id) {
            continue;
        }
        let p = &project.packages[id];
        if &p.root == root {
            return Ok(path);
        }
        for (alias, target) in &p.dependencies {
            let name = &p.rust_names[alias];
            let next = if path.is_empty() {
                format!("::r#{name}::")
            } else {
                format!("{path}__ruvue_dep_{name}::")
            };
            queue.push((target, next));
        }
    }
    Err(format!("Missing native owner for {}", file.display()).into())
}

pub(crate) fn library(project: &Project, seen: &BTreeSet<PathBuf>) -> Result<String> {
    let mut out = String::new();
    for name in project.package().rust_names.values() {
        writeln!(
            out,
            "#[doc(hidden)] pub use ::r#{name} as __ruvue_dep_{name};"
        )?;
    }
    for file in seen
        .iter()
        .filter(|p| p.extension().is_some_and(|v| v == "rs"))
    {
        if route(project, file)?.is_empty() {
            let m = Native::parse(file)?;
            writeln!(out, "#[doc(hidden)] pub mod {} {{ {} }}", m.id, m.source)?;
        }
    }
    Ok(out)
}

pub fn install(
    project: Option<&Project>,
    imports: &ruvue_compiler::native::Imports,
    source: &mut String,
    cli: bool,
) -> Result<()> {
    let mut code = String::new();
    if imports.is_empty() {
        return Ok(());
    }
    let (marker, parameter, register) = if source.contains("/*ruvue-mixed-factory*/factory") {
        (
            "/*ruvue-mixed-factory*/factory",
            "profile:ruvue_runtime::native_view::Profiler",
            "profile.register(engine.as_mut(),",
        )
    } else {
        ("/*ruvue-native-factory*/factory", "", "engine.register(")
    };
    if cli {
        source.push_str("\nmod __rv_api {pub use ::ruvis;pub use ::ruvue_runtime::{Handle,surface}; pub type Context=::ruvue_runtime::NativeContext<::ruvis::desktop::Wake>;}\n");
    }
    write!(
        code,
        r#"{{
        let session=_bindings.clone();
        {register}"__rvRelease",Box::new(move|args|{{
            if let [Value::Number(id)]=args {{session.release(*id as usize);}}
            Ok(Value::Undefined)
        }}))?;
    }}"#
    )?;
    for file in imports.iter().map(|(f, _)| f).collect::<BTreeSet<_>>() {
        let m = Native::parse(file)?;
        let path = project
            .map(|p| route(p, file))
            .transpose()?
            .unwrap_or_default();
        let id = &m.id;
        if path.is_empty() {
            let prefix = if cli {
                "use super::__rv_api as ruvue;"
            } else {
                ""
            };
            writeln!(source, "mod {id} {{ {prefix} {} }}", m.source)?;
        }
        for (name, f) in m.functions {
            if !imports.contains(&(file.clone(), name.clone())) {
                continue;
            }
            let mut args = String::new();
            let mut types = String::new();
            let mut prepare = String::new();
            for (i, (_, ty)) in f.parameters.iter().enumerate() {
                write!(args, "a{i},")?;
                if ty.contains("Handle") {
                    types.push_str("usize,");
                    write!(prepare, "let a{i}=port.get(a{i})?;")?;
                } else {
                    write!(types, "{ty},")?;
                }
            }
            let decode = if args.is_empty() {
                r#"if data!="[]"{return Err("Expected zero arguments".into())}"#.to_owned()
            } else {
                format!(
                    "let ({args}):({types})=serde_json::from_str(data).map_err(|e|e.to_string())?;"
                )
            };
            let ctx = if !f.context {
                ""
            } else if f.borrowed {
                "&port.context(),"
            } else {
                "port.context(),"
            };
            let mut call = format!("{path}{id}::{name}({ctx}{args})");
            if f.asynchronous {
                call = format!("ruvue_runtime::block_on(&port,{call})?")
            }
            if f.fallible {
                call.push_str(".map_err(|e|e.to_string())?")
            }
            let encode = if f.returns == "SurfaceSource" {
                "port.store(ruvue_runtime::Handle::new(output))?"
            } else if f.returns.contains("Handle") {
                "port.store(output)?"
            } else {
                "output"
            };
            let invoke = format!(
                "move || ->std::result::Result<serde_json::Value,String>{{let output={call};serde_json::to_value({encode}).map_err(|e|e.to_string())}}"
            );
            let execute = if f.asynchronous {
                format!("session.spawn({invoke}).map(serde_json::Value::from)")
            } else {
                format!("({invoke})()")
            };
            let (capture, port) = if f.context
                || f.asynchronous
                || !prepare.is_empty()
                || f.returns == "SurfaceSource"
                || f.returns.contains("Handle")
            {
                (
                    "let session=_bindings.clone();",
                    "let port=session.clone();",
                )
            } else {
                ("", "")
            };
            writeln!(
                code,
                r#"{{
                {capture}
                {register}"{id}_{name}",Box::new(move|args|{{
                    let [Value::String(data)]=args else{{return Err(ScriptError::Type("Expected native argument array".into()))}};
                    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||->std::result::Result<serde_json::Value,String>{{
                        {port}
                        {decode}
                        {prepare}
                        {execute}
                    }})).unwrap_or_else(|_|Err("Native function panicked".into()));
                    Ok(Value::String(match result{{
                        Ok(v)=>serde_json::json!([true,v]),
                        Err(e)=>serde_json::json!([false,e])
                    }}.to_string()))
                }}))?;
            }}"#
            )?;
        }
    }
    if !code.is_empty() {
        let at = source
            .rfind(marker)
            .ok_or("Native modules require a script worker")?;
        source.replace_range(
            at..at + marker.len(),
            &format!("move |{parameter}|{{let mut engine=factory()?;{code} Ok(engine)}}"),
        );
    }
    Ok(())
}

/// Native libraries compile in their own Cargo context. Only the first edge
/// of a forwarding chain is a dependency of a generated application host.
pub fn dependencies(
    project: &Project,
    imports: &ruvue_compiler::native::Imports,
) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for file in imports.iter().map(|(f, _)| f).collect::<BTreeSet<_>>() {
        let path = route(project, file)?;
        if let Some(dep) = path.strip_prefix("::r#") {
            names.insert(dep.split("::").next().unwrap().to_owned());
        } else {
            names.extend(ruvue_compiler::native::identifiers(file)?);
        }
    }
    names.remove("ruvue");
    Ok(names)
}
