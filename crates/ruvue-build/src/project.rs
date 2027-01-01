use super::*;
use ruvue_compiler::{PackagePaths, Resolver, ResourceKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
type Map<T> = BTreeMap<String, T>;

#[derive(Default, Deserialize, Serialize, Clone)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Config {
    pub entry: Option<String>,
    pub components: Map<String>,
    pub styles: Map<String>,
    pub images: Map<String>,
    pub fonts: Map<String>,
    pub assets: Assets,
    pub alias: Map<String>,
    pub runtime: Runtime,
    pub renderer: Renderer,
    pub tasks: Map<Vec<String>>,
    pub ruvis_path: Option<PathBuf>,
    pub native: Option<Native>,
    pub scenario: Option<String>,
}
#[derive(Default, Deserialize, Serialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Runtime {
    #[serde(rename = "host-features", skip_serializing_if = "Option::is_none")]
    pub host_features: Option<Vec<String>>,
    pub engine: Option<String>,
}
#[derive(Default, Deserialize, Serialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Renderer {
    pub backend: Option<String>,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Native {
    pub manifest: PathBuf,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Assets {
    pub root: String,
    pub mode: String,
}
impl Default for Assets {
    fn default() -> Self {
        Self {
            root: "assets".into(),
            mode: "embed".into(),
        }
    }
}

#[derive(Serialize)]
pub struct Package {
    #[serde(skip)]
    manifest_digest: [u8; 32],
    pub name: String,
    pub version: String,
    pub root: PathBuf,
    pub config: Config,
    pub exports: Map<PathBuf>,
    pub dependencies: Map<String>,
    #[serde(skip)]
    pub rust_names: Map<String>,
}
#[derive(Clone)]
pub struct Project {
    pub id: String,
    pub packages: Arc<Map<Package>>,
    pub target: PathBuf,
    pub workspace: PathBuf,
}
pub fn inside(root: &Path, file: &Path) -> Result<PathBuf> {
    let resolved = file
        .canonicalize()
        .map_err(|e| format!("{}: {e}", file.display()))?;
    if !resolved.starts_with(root) {
        return Err(format!("Path escapes package: {}", file.display()).into());
    }
    Ok(resolved)
}
pub fn view(root: &Path, file: &Path) -> Result<PathBuf> {
    let path = inside(root, file)?;
    if !path.is_file()
        || !matches!(
            path.extension().and_then(|x| x.to_str()),
            Some("rv" | "vue" | "ruvue")
        )
    {
        return Err(format!("Expected a component file at {}", path.display()).into());
    }
    Ok(path)
}
pub fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .ok_or_else(|| format!("Missing Cargo field {k}").into())
}
fn local_paths(root: &Path, config: &Config) -> PackagePaths {
    let mut paths = PackagePaths::new(root.to_owned());
    let assets = root.join(&config.assets.root);
    paths.assets = assets.canonicalize().unwrap_or(assets);
    paths.mode = config.assets.mode.clone();
    paths.aliases.extend(
        config
            .alias
            .iter()
            .map(|(key, dir)| (key.clone(), root.join(dir))),
    );
    paths
}
pub fn load_package(p: &Value) -> Result<Package> {
    let root = Path::new(field(p, "manifest_path")?)
        .parent()
        .unwrap()
        .canonicalize()?;
    let config: Config = serde_json::from_value(p["metadata"]["ruvue"].clone())
        .map_err(|e| format!("{} [package.metadata.ruvue]: {e}", root.display()))?;
    package_from_config(
        root,
        config,
        field(p, "name")?.into(),
        field(p, "version")?.into(),
    )
}

#[test]
fn renderer_options_are_explicit() {
    for (name, valid) in [("software", true), ("gpu", true), ("auto", false)] {
        let mut config = Config {
            entry: Some("App.rv".into()),
            ..Default::default()
        };
        config.renderer.backend = Some(name.into());
        assert_eq!(
            package_from_config(PathBuf::new(), config, "sample".into(), "0.1.0".into()).is_ok(),
            valid
        );
    }
    assert!(toml::from_str::<Renderer>("texture = 'legacy'").is_err());
}

fn package_from_config(
    root: PathBuf,
    mut config: Config,
    name: String,
    version: String,
) -> Result<Package> {
    if config.entry.is_none() && config.components.is_empty() {
        config.entry = ["src/App.rv", "src/App.vue", "src/App.ruvue"]
            .into_iter()
            .find(|p| root.join(p).is_file())
            .map(str::to_owned);
    }
    if config.entry.is_none()
        && config.components.is_empty()
        && config.styles.is_empty()
        && config.images.is_empty()
        && config.fonts.is_empty()
    {
        return Err(format!("{} requires an entry or public exports", root.display()).into());
    }
    if let Some(names) = &config.runtime.host_features {
        crate::host_features::normalize(names.iter().cloned())?;
    }
    if !matches!(config.assets.mode.as_str(), "embed" | "copy" | "external") {
        return Err("Expected assets.mode embed, copy or external".into());
    }
    if config
        .runtime
        .engine
        .as_deref()
        .is_some_and(|v| v != "native")
    {
        return Err("Expected runtime.engine native".into());
    }
    if config
        .renderer
        .backend
        .as_deref()
        .is_some_and(|v| !matches!(v, "software" | "gpu"))
    {
        return Err("Expected renderer.backend software or gpu".into());
    }
    for dir in config.alias.values().chain([&config.assets.root]) {
        if dir.is_empty()
            || Path::new(dir).components().any(|c| {
                !matches!(
                    c,
                    std::path::Component::Normal(_) | std::path::Component::CurDir
                )
            })
        {
            return Err(format!("Expected package-relative directory: {dir}").into());
        }
    }
    if config.alias.keys().any(|s| {
        s.is_empty()
            || s == "@assets"
            || s.trim_start_matches('@').contains('@')
            || s.starts_with("@@")
            || !s
                .trim_start_matches('@')
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    }) {
        return Err("Use name or @name aliases. @assets is reserved".into());
    }
    if config
        .tasks
        .values()
        .any(|v| v.first().is_none_or(String::is_empty))
    {
        return Err("Tasks require a program and optional arguments".into());
    }
    for (kind, map) in [
        (ResourceKind::Style, &config.styles),
        (ResourceKind::Image, &config.images),
        (ResourceKind::Font, &config.fonts),
    ] {
        for (key, name) in map {
            let file = inside(&root, &root.join(name))?;
            if key.contains([':', '\\'])
                || key.split('/').any(|s| matches!(s, "" | "." | ".."))
                || !kind.accepts(Path::new(key))
                || !file.is_file()
                || !kind.accepts(&file)
            {
                return Err(format!("Invalid {kind:?} export {key}").into());
            }
        }
    }
    let mut exports = Map::new();
    for (name, relative) in &config.components {
        if !ruvue_compiler::rust::valid_marker(name) || Path::new(relative).is_absolute() {
            return Err(format!("Invalid Rust component export {name}").into());
        }
        exports.insert(name.clone(), view(&root, &root.join(relative))?);
    }
    Ok(Package {
        manifest_digest: Sha256::digest(std::fs::read(root.join("Cargo.toml"))?).into(),
        name,
        version,
        root,
        config,
        exports,
        dependencies: Map::new(),
        rust_names: Map::new(),
    })
}
pub fn link_exports(packages: &mut Map<Package>) -> Result<()> {
    for pkg in packages.values() {
        for name in pkg
            .config
            .styles
            .values()
            .chain(pkg.config.images.values())
            .chain(pkg.config.fonts.values())
        {
            let file = inside(&pkg.root, &pkg.root.join(name))?;
            if packages.values().any(|p| {
                p.root != pkg.root && p.root.starts_with(&pkg.root) && file.starts_with(&p.root)
            }) {
                return Err(
                    format!("Resource export crosses a package boundary in {}", pkg.name).into(),
                );
            }
        }
        for file in pkg.exports.values() {
            if packages.values().any(|p| {
                p.root != pkg.root && p.root.starts_with(&pkg.root) && file.starts_with(&p.root)
            }) {
                return Err(format!("Export crosses a package boundary in {}", pkg.name).into());
            }
        }
    }
    Ok(())
}
impl Project {
    pub fn package(&self) -> &Package {
        &self.packages[&self.id]
    }
    pub fn reachable(&self) -> BTreeSet<&str> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![self.id.as_str()];
        while let Some(id) = todo.pop() {
            if seen.insert(id) {
                todo.extend(self.packages[id].dependencies.values().map(String::as_str));
            }
        }
        seen
    }
    pub fn watch_indexes(&self) -> Vec<PathBuf> {
        self.reachable()
            .into_iter()
            .map(|id| self.packages[id].root.join("Cargo.toml"))
            .collect()
    }
    /// Re-read public source indexes against the original Cargo graph. This
    /// never invokes Cargo or changes the set of linked native dependencies.
    pub fn refresh_indexes(&self) -> Result<Self> {
        let mut packages = Map::new();
        for id in self.reachable() {
            let old = &self.packages[id];
            let manifest = old.root.join("Cargo.toml");
            let digest: [u8; 32] = Sha256::digest(std::fs::read(&manifest)?).into();
            if digest != old.manifest_digest {
                return Err(format!(
                    "{} changed. Restart to reload the Cargo graph.",
                    manifest.display()
                )
                .into());
            }
            let mut p = package_from_config(
                old.root.clone(),
                old.config.clone(),
                old.name.clone(),
                old.version.clone(),
            )?;
            p.dependencies.clone_from(&old.dependencies);
            p.rust_names.clone_from(&old.rust_names);
            packages.insert(id.to_owned(), p);
        }
        link_exports(&mut packages)?;
        Ok(Self {
            packages: Arc::new(packages),
            ..self.clone()
        })
    }
    pub fn resolver(&self) -> Resolver {
        let mut packages = BTreeMap::new();
        for id in self.reachable() {
            let p = &self.packages[id];
            let mut paths = local_paths(&p.root, &p.config);
            if id != self.id {
                paths.namespace = format!("{}@{}/", p.name, p.version);
            }
            paths.rust_identity = format!("{}@{}", p.name, p.version);
            paths.dependencies = p.dependencies.clone();
            paths.rust_names = p.rust_names.clone();
            paths
                .exports
                .insert(ResourceKind::Component, p.exports.clone());
            for (kind, map) in [
                (ResourceKind::Style, &p.config.styles),
                (ResourceKind::Image, &p.config.images),
                (ResourceKind::Font, &p.config.fonts),
            ] {
                paths.exports.insert(
                    kind,
                    map.iter()
                        .map(|(key, v)| (key.clone(), p.root.join(v)))
                        .collect(),
                );
            }
            packages.insert(id.into(), paths);
        }
        Resolver::packages(packages)
    }
    pub fn compile_source(
        &self,
        file: &Path,
        src: &str,
    ) -> std::result::Result<ruvue_compiler::Component, ruvue_compiler::Error> {
        ruvue_compiler::compile_with_resolver(src, file.parent().unwrap(), &self.resolver())
    }
    pub fn native(&self) -> Result<Option<(String, PathBuf)>> {
        let p = self.package();
        let Some(native) = &p.config.native else {
            return Ok(None);
        };
        let file = p.root.join(&native.manifest).canonicalize()?;
        let data: toml::Value = toml::from_str(&fs::read_to_string(&file)?)?;
        if file.file_name() != Some(std::ffi::OsStr::new("Cargo.toml")) {
            return Err("Expected native.manifest pointing to Cargo.toml".into());
        }
        let name = data
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(|s| s.as_str())
            .ok_or("Missing native package.name")?;
        Ok(Some((name.into(), file.parent().unwrap().into())))
    }
    pub fn assets(&self) -> Result<Vec<Asset>> {
        let mut out = vec![];
        for id in self.reachable() {
            let p = &self.packages[id];
            let dir = p.root.join(&p.config.assets.root);
            if dir.try_exists()? {
                let base = inside(&p.root, &dir)?;
                if base == p.root {
                    return Err("Choose a dedicated asset directory".into());
                }
                let namespace = if id == self.id {
                    String::new()
                } else {
                    format!("{}@{}/", p.name, p.version)
                };
                if self.packages.values().any(|other| {
                    other.root != p.root
                        && other.root.starts_with(&p.root)
                        && (other.root.starts_with(&base) || base.starts_with(&other.root))
                }) {
                    return Err(format!("Asset root crosses package boundary in {}", p.name).into());
                }
                collect(p, &namespace, &base, &base, &mut out)?;
            } else if p.config.assets.root != "assets" && p.config.assets.mode != "external" {
                return Err(format!("Missing assets directory {}", dir.display()).into());
            }
        }
        let resolver = self.resolver();
        let root = &self.package().root;
        for name in resolver.public_names(resolver.package(root)?, ResourceKind::Font) {
            let path = resolver.resolve(root, ResourceKind::Font, &name)?;
            let owner = resolver.package(&path)?;
            if !path.starts_with(&owner.assets) && !out.iter().any(|a| a.path == path) {
                let mut hash = Sha256::new();
                std::io::copy(&mut fs::File::open(&path)?, &mut hash)?;
                out.push(Asset {
                    key: owner.resource_key(&path)?,
                    kind: "font",
                    path,
                    mode: "embed".into(),
                    sha256: format!("{hash:x}", hash = hash.finalize()),
                });
            }
        }
        out.sort_by(|a, b| a.key.cmp(&b.key));
        if out.windows(2).any(|w| w[0].key == w[1].key) {
            return Err("Duplicate package asset key".into());
        }
        Ok(out)
    }
    pub fn info(&self) -> Result<Value> {
        let deps: Map<_> = self
            .reachable()
            .into_iter()
            .map(|id| (id.to_owned(), &self.packages[id]))
            .collect();
        Ok(
            json!({"id":self.id,"package":self.package(),"workspace":self.workspace,"target":self.target,"packages":deps,"assets":self.assets()?}),
        )
    }
    pub fn validate_resources(&self) -> Result<BTreeSet<PathBuf>> {
        let pkg = self.package();
        let mut files = BTreeSet::new();
        let resolver = self.resolver();
        files.extend(
            pkg.config
                .images
                .values()
                .chain(pkg.config.fonts.values())
                .map(|name| pkg.root.join(name)),
        );
        for name in pkg.config.styles.values() {
            let file = pkg.root.join(name);
            let dependencies = ruvue_compiler::stylesheet_dependencies(&file, &resolver)
                .map_err(|e| format!("{}: {}", file.display(), e.message))?;
            files.extend(dependencies);
        }
        Ok(files)
    }
    pub fn validate_export(&self, file: &Path, seen: &mut BTreeSet<PathBuf>) -> Result<()> {
        if !seen.contains(file) {
            self.export_module(file, seen, &self.resolver())?;
        }
        Ok(())
    }
    pub(crate) fn export_module(
        &self,
        file: &Path,
        seen: &mut BTreeSet<PathBuf>,
        resolver: &Resolver,
    ) -> Result<ruvue_compiler::rust::Module> {
        let mut component = ruvue_compiler::compile_with_resolver(
            &fs::read_to_string(file)?,
            file.parent().unwrap(),
            resolver,
        )
        .map_err(|e| format!("{}: {}", file.display(), e.message))?;
        component.rust.get_or_insert_with(Default::default);
        ruvue_compiler::rust::load_library(&mut component, file, resolver)
            .map_err(|e| format!("{}: {}", file.display(), e.message))?;
        if let Some(root) = &component.rust {
            fn visit(
                root: &ruvue_compiler::rust::Module,
                id: usize,
                stack: &mut Vec<usize>,
                visited: &mut BTreeSet<usize>,
            ) -> Result<()> {
                let module = if id == 0 { root } else { &root.modules[id - 1] };
                if stack.len() >= 64
                    || stack.contains(&id)
                    || module
                        .imports
                        .values()
                        .any(|name| !module.module_ids.contains_key(name))
                {
                    return Err(format!(
                        "Component import cycle or excessive depth at {}",
                        module.path.display()
                    )
                    .into());
                }
                if visited.insert(id) {
                    stack.push(id);
                    for child in module.module_ids.values() {
                        visit(root, *child, stack, visited)?;
                    }
                    stack.pop();
                }
                Ok(())
            }
            visit(root, 0, &mut Vec::new(), &mut BTreeSet::new())?;
        }
        seen.extend(component.setup.files);
        seen.insert(file.to_owned());
        Ok(component.rust.expect("resolved Rust module"))
    }
}
#[derive(Serialize)]
pub struct Asset {
    pub kind: &'static str,
    pub key: String,
    pub path: PathBuf,
    pub mode: String,
    pub sha256: String,
}
fn collect(pkg: &Package, id: &str, root: &Path, dir: &Path, out: &mut Vec<Asset>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ty = entry.file_type()?;
        if ty.is_dir() {
            collect(pkg, id, root, &path, out)?
        } else if ty.is_file() {
            let rel = path
                .strip_prefix(root)?
                .to_str()
                .ok_or("Expected UTF-8 asset")?
                .replace('\\', "/");
            let mut hash = Sha256::new();
            std::io::copy(&mut fs::File::open(&path)?, &mut hash)?;
            out.push(Asset {
                key: ruvue_compiler::asset_key(id, &rel),
                kind: ruvue_compiler::asset_kind(&path),
                path,
                mode: pkg.config.assets.mode.clone(),
                sha256: format!("{:x}", hash.finalize()),
            })
        } else {
            return Err(format!("Unsupported asset link or device {}", path.display()).into());
        }
    }
    Ok(())
}

impl Project {
    pub fn inputs(&self) -> Vec<PathBuf> {
        let mut files = vec![self.workspace.join("Cargo.toml")];
        let lock = self.workspace.join("Cargo.lock");
        if lock.exists() {
            files.push(lock)
        }
        for id in self.reachable() {
            let p = &self.packages[id];
            files.push(p.root.join("Cargo.toml"));
            files.extend(
                p.config
                    .styles
                    .values()
                    .chain(p.config.images.values())
                    .chain(p.config.fonts.values())
                    .map(|f| p.root.join(f)),
            );
            let dir = p.root.join(&p.config.assets.root);
            if dir.is_dir() {
                files.push(dir)
            }
        }
        files
    }
    pub fn decorate(&self, source: &mut String, assets: &[Asset], desktop: bool) -> Result<()> {
        use std::fmt::Write;
        let mut startup = String::new();
        if !assets.is_empty() {
            source.push_str("\npub fn ruvue_asset(key:&str)->Option<std::borrow::Cow<'static,[u8]>> {match key {\n");
            for a in assets {
                let key = &a.key;
                match a.mode.as_str() {
                    "embed" => writeln!(
                        source,
                        "{key:?} => Some(std::borrow::Cow::Borrowed(include_bytes!({:?}))),",
                        a.path
                    )?,
                    "copy" if matches!(a.kind, "font" | "image" | "svg") => writeln!(
                        source,
                        "{key:?} => ruvue_runtime::resources::read_bounded(&std::env::current_exe().ok()?.parent()?.join(\"assets/{}\"),ruvue_runtime::resources::ResourceKind::{}).ok().map(std::borrow::Cow::Owned),",
                        a.sha256,
                        if a.kind == "font" { "Font" } else { "Image" }
                    )?,
                    "copy" => writeln!(
                        source,
                        "{key:?} => std::fs::read(std::env::current_exe().ok()?.parent()?.join(\"assets/{}\")).ok().map(std::borrow::Cow::Owned),",
                        a.sha256
                    )?,
                    _ => {}
                }
            }
            source.push_str("_ => None,\n}}\n");
            if assets.iter().any(|a| a.kind == "font") {
                source.push_str("pub fn ruvue_font_asset(key:&str)->Option<ruvue_runtime::resources::FontAsset>{use ruvue_runtime::resources::FontAsset; match key {\n");
                let resolver = self.resolver();
                let root = &self.package().root;
                let mut allowed = BTreeMap::new();
                for name in resolver.public_names(resolver.package(root)?, ResourceKind::Font) {
                    let path = resolver.resolve(root, ResourceKind::Font, &name)?;
                    allowed.insert(name, resolver.package(&path)?.resource_key(&path)?);
                }
                for a in assets
                    .iter()
                    .filter(|a| a.kind == "font" && a.key.starts_with("@assets/"))
                {
                    allowed.insert(a.key.clone(), a.key.clone());
                }
                for (name, key) in allowed {
                    let Some(a) = assets.iter().find(|a| a.kind == "font" && a.key == key) else {
                        return Err(format!("Missing authorized font {name}").into());
                    };
                    if a.mode == "external" {
                        writeln!(source, "{name:?}=>Some(FontAsset::External({key:?})),")?;
                    } else {
                        writeln!(
                            source,
                            "{name:?}=>ruvue_asset({key:?}).map(FontAsset::Bytes),"
                        )?;
                    }
                }
                source.push_str("_=>None,}}\n");
            }
            startup.push_str("std::hint::black_box(ruvue_asset as fn(&str)->Option<std::borrow::Cow<'static,[u8]>>);\n");
        }
        if desktop && self.native()?.is_some() {
            startup.push_str("ruvue_host::initialize();\n")
        }
        if !startup.is_empty() {
            let at = source
                .rfind("fn main() {")
                .ok_or("Missing generated main")?
                + "fn main() {".len();
            source.insert_str(at, &startup);
        }
        Ok(())
    }
}
