//! Source-relative resolution for all compile-time resources.
use crate::ComponentImport;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResourceKind {
    Component,
    Script,
    Native,
    Style,
    Image,
}
impl ResourceKind {
    pub fn accepts(self, path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default();
        match self {
            Self::Component => matches!(ext, "rv" | "vue" | "ruvue"),
            Self::Script => matches!(ext, "js" | "ts"),
            Self::Native => ext == "rs",
            Self::Style => ext == "css",
            Self::Image => matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "svg" | "jpg" | "jpeg" | "webp"
            ),
        }
    }
}

#[derive(Default)]
pub struct PackagePaths {
    pub root: PathBuf,
    pub assets: PathBuf,
    pub namespace: String,
    pub mode: String,
    pub aliases: BTreeMap<String, PathBuf>,
    pub dependencies: BTreeMap<String, String>,
    pub rust_identity: String,
    pub rust_names: BTreeMap<String, String>,
    pub symbols: BTreeMap<String, (PathBuf, String)>,
    pub exports: BTreeMap<ResourceKind, BTreeMap<String, PathBuf>>,
}
impl PackagePaths {
    pub fn new(root: PathBuf) -> Self {
        Self {
            assets: root.join("assets"),
            aliases: BTreeMap::from([("@".into(), root.join("src"))]),
            root,
            mode: "embed".into(),
            ..Default::default()
        }
    }
    pub fn directories(&self) -> impl Iterator<Item = (&str, &Path)> {
        self.aliases
            .iter()
            .map(|(a, p)| (a.as_str(), p.as_path()))
            .chain([("@assets", self.assets.as_path())])
    }
}
#[derive(Clone, Default)]
pub struct Resolver(Arc<BTreeMap<String, PackagePaths>>);
impl Resolver {
    pub fn packages(packages: BTreeMap<String, PackagePaths>) -> Self {
        Self(Arc::new(packages))
    }
    pub fn standalone(dir: &Path) -> Self {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let dir = dir.canonicalize().unwrap_or_else(|_| dir.into());
        let root = dir
            .ancestors()
            .find(|p| {
                std::fs::read_to_string(p.join("Cargo.toml"))
                    .is_ok_and(|s| s.lines().any(|l| l.trim_start().starts_with("[package]")))
            })
            .unwrap_or(&dir);
        Self::packages(BTreeMap::from([(
            String::new(),
            PackagePaths::new(root.into()),
        )]))
    }
    fn owner(&self, path: &Path) -> Result<&PackagePaths, String> {
        self.0
            .values()
            .filter(|p| path.starts_with(&p.root))
            .max_by_key(|p| p.root.components().count())
            .ok_or_else(|| format!("Path escapes package: {}", path.display()))
    }
    pub fn package(&self, path: &Path) -> Result<&PackagePaths, String> {
        let path = if path.as_os_str().is_empty() {
            Path::new(".")
        } else {
            path
        };
        self.owner(&path.canonicalize().map_err(|e| e.to_string())?)
    }
    pub fn public_names(&self, owner: &PackagePaths, kind: ResourceKind) -> Vec<String> {
        let mut names = Vec::new();
        for (alias, id) in &owner.dependencies {
            if let Some(exports) = self.0.get(id).and_then(|p| p.exports.get(&kind)) {
                names.extend(exports.keys().map(|key| format!("{alias}/{key}")));
            }
        }
        names
    }
    pub fn symbol(
        &self,
        dir: &Path,
        source: &str,
        key: &str,
    ) -> Result<Option<(PathBuf, String)>, String> {
        let owner = self.package(dir)?;
        if source.starts_with("./") || source.starts_with("../") {
            return Ok(None);
        }
        if source.split('/').any(|s| matches!(s, "" | "." | "..")) {
            return Err(format!("Invalid public module {source}"));
        }
        let (dep, sub) = source.split_once('/').unwrap_or((source, ""));
        if owner.aliases.contains_key(dep) && owner.dependencies.contains_key(dep) {
            return Err(format!("Ambiguous alias and dependency {dep}"));
        }
        let Some(package) = owner.dependencies.get(dep).and_then(|id| self.0.get(id)) else {
            return Ok(None);
        };
        let public = if sub.is_empty() {
            key.to_owned()
        } else {
            format!("{sub}/{key}")
        };
        if let Some(pair) = package.symbols.get(&public) {
            return Ok(Some(pair.clone()));
        }
        if package
            .exports
            .get(&ResourceKind::Component)
            .is_some_and(|m| m.contains_key(&public))
        {
            return Ok(None);
        }
        let names = package
            .symbols
            .keys()
            .chain(
                package
                    .exports
                    .get(&ResourceKind::Component)
                    .into_iter()
                    .flat_map(|m| m.keys()),
            )
            .filter(|n| n.rsplit_once('/').map_or("", |x| x.0) == sub)
            .map(|n| n.rsplit('/').next().unwrap())
            .collect::<Vec<_>>();
        Err(format!(
            "'{source}' does not export '{key}'. Public names: {}",
            names.join(", ")
        ))
    }
    pub fn component(&self, dir: &Path, site: &ComponentImport) -> Result<PathBuf, String> {
        if let Some(name) = &site.imported {
            if !self
                .package(dir)?
                .dependencies
                .contains_key(site.source.split('/').next().unwrap())
            {
                return Err(format!("No direct UI dependency '{}'", site.source));
            }
            let (dep, sub) = site.source.split_once('/').unwrap_or((&site.source, ""));
            let key = if sub.is_empty() {
                name.clone()
            } else {
                format!("{sub}/{name}")
            };
            let owner = self.package(dir)?;
            let path = owner
                .dependencies
                .get(dep)
                .and_then(|id| self.0.get(id))
                .and_then(|p| p.exports.get(&ResourceKind::Component))
                .and_then(|m| m.get(&key))
                .ok_or_else(|| format!("{} does not export component {name}", site.source))?;
            self.owner(path)?;
            Ok(path.clone())
        } else {
            if !ResourceKind::Component.accepts(Path::new(&site.source)) {
                return Err(
                    "Unsupported import. Use named imports from component libraries".into(),
                );
            }
            self.resolve(dir, ResourceKind::Component, &site.source)
        }
    }
    pub fn resolve(&self, dir: &Path, kind: ResourceKind, name: &str) -> Result<PathBuf, String> {
        if name.is_empty()
            || name.contains([':', '\\', '\0'])
            || name.starts_with('/')
            || name.contains("//")
        {
            return Err(format!("Unsupported import {name:?}"));
        }
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let dir = dir.canonicalize().map_err(|e| e.to_string())?;
        let owner = self.owner(&dir)?;
        let (package, base, file) = if name.starts_with("./") || name.starts_with("../") {
            (owner, &owner.root, dir.join(name))
        } else {
            let (prefix, key) = name
                .split_once('/')
                .ok_or_else(|| format!("Unsupported import {name}. Use ./ for local files"))?;
            if key.split('/').any(|p| matches!(p, "" | "." | "..")) {
                return Err(format!("Invalid resource path {name}"));
            }
            if owner.dependencies.contains_key(prefix) && owner.aliases.contains_key(prefix) {
                return Err(format!("Ambiguous alias and dependency {prefix}"));
            }
            if let Some(base) = owner
                .aliases
                .get(prefix)
                .or_else(|| (prefix == "@assets").then_some(&owner.assets))
            {
                (owner, base, base.join(key))
            } else {
                let dep = owner
                    .dependencies
                    .get(prefix)
                    .and_then(|id| self.0.get(id))
                    .ok_or_else(|| format!("Unknown alias or dependency {prefix}"))?;
                let file = dep
                    .exports
                    .get(&kind)
                    .and_then(|exports| exports.get(key))
                    .ok_or_else(|| format!("'{prefix}' does not export {kind:?} '{key}'"))?;
                (dep, &dep.root, file.clone())
            }
        };
        if !kind.accepts(&file) {
            return Err(format!("Unsupported import {name} for {kind:?}"));
        }
        let path = file
            .canonicalize()
            .map_err(|e| format!("Cannot resolve {name}: {e}"))?;
        let base = base.canonicalize().map_err(|e| e.to_string())?;
        if !base.starts_with(&package.root)
            || !path.starts_with(&base)
            || !std::ptr::eq(self.owner(&path)?, package)
        {
            return Err(format!("Path escapes package or alias root: {name}"));
        }
        if !path.is_file() || !kind.accepts(&path) {
            return Err(format!("Invalid {kind:?} resource {name}"));
        }
        Ok(path)
    }
}
