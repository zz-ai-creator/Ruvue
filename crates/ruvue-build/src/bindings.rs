//! Resolve native Cargo dependencies for generated Rust hosts.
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
