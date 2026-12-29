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
    pub exports: Option<String>,
    pub components: Map<String>,
    pub modules: Map<String>,
    pub styles: Map<String>,
    pub scripts: Map<String>,
    pub images: Map<String>,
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
    pub name: String,
    pub version: String,
    pub root: PathBuf,
    pub config: Config,
    pub exports: Map<PathBuf>,
    pub symbols: Map<(PathBuf, String)>,
    #[serde(skip)]
    pub forwards: Map<(String, String)>,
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
    paths.assets = root.join(&config.assets.root);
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
    if config.exports.is_none() && root.join("src/index.ts").is_file() {
        config.exports = Some("src/index.ts".into())
    }
    if config.entry.is_none() && config.exports.is_none() && config.components.is_empty() {
        config.entry = ["src/App.rv", "src/App.vue", "src/App.ruvue"]
            .into_iter()
            .find(|p| root.join(p).is_file())
            .map(str::to_owned);
    }
    if config.entry.is_none()
        && config.components.is_empty()
        && config.modules.is_empty()
        && config.exports.is_none()
        && config.styles.is_empty()
        && config.images.is_empty()
        && config.scripts.is_empty()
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
        .is_some_and(|v| !matches!(v, "native" | "quickjs" | "v8"))
    {
        return Err("Expected runtime.engine native, quickjs or v8".into());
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
        (ResourceKind::Script, &config.scripts),
        (ResourceKind::Image, &config.images),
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
    if config.modules.contains_key("") {
        return Err("Empty public module name".into());
    }
    let mut symbols = Map::new();
    let mut forwards = Map::new();
    for (prefix, index) in config
        .modules
        .iter()
        .map(|(k, v)| (k.as_str(), v))
        .chain(config.exports.iter().map(|v| ("", v)))
    {
        if !prefix.is_empty()
            && (!prefix.split('/').all(|p| {
                !p.is_empty()
                    && p.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            }) || prefix.starts_with('/'))
        {
            return Err("Invalid public module path".into());
        }
        let file = inside(&root, &root.join(index))?;
        let names = ruvue_compiler::public_exports(&fs::read_to_string(&file)?)
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let resolver = Resolver::packages(BTreeMap::from([(
            String::new(),
            local_paths(&root, &config),
        )]));
        for (name, (src, local)) in names {
            let key = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if exports.contains_key(&key)
                || symbols.contains_key(&key)
                || forwards.contains_key(&key)
            {
                return Err(format!("Duplicate export {key}").into());
            }
            let Some(kind) = [
                ResourceKind::Script,
                ResourceKind::Component,
                ResourceKind::Native,
            ]
            .into_iter()
            .find(|k| k.accepts(Path::new(&src))) else {
                forwards.insert(key, (src, local));
                continue;
            };
            let path = resolver.resolve(file.parent().unwrap(), kind, &src)?;
            if kind == ResourceKind::Component {
                exports.insert(key, path);
            } else {
                symbols.insert(key, (path, local));
            }
        }
    }
    Ok(Package {
        name,
        version,
        root,
        config,
        exports,
        symbols,
        forwards,
        dependencies: Map::new(),
        rust_names: Map::new(),
    })
}
pub fn link_exports(packages: &mut Map<Package>) -> Result<()> {
    for pkg in packages.values() {
        for file in pkg
            .exports
            .values()
            .chain(pkg.symbols.values().map(|(path, _)| path))
        {
            if packages.values().any(|p| {
                p.root != pkg.root && p.root.starts_with(&pkg.root) && file.starts_with(&p.root)
            }) {
                return Err(format!("Export crosses a package boundary in {}", pkg.name).into());
            }
        }
    }
    loop {
        let mut progress = false;
        let mut unresolved = None;
        for id in packages.keys().cloned().collect::<Vec<_>>() {
            for (key, (src, item)) in packages[&id].forwards.clone() {
                let (dep, sub) = src.split_once('/').unwrap_or((&src, ""));
                let target = packages[&id]
                    .dependencies
                    .get(dep)
                    .ok_or_else(|| format!("No direct dependency {dep} for re-export {key}"))?;
                let original = if sub.is_empty() {
                    item
                } else {
                    format!("{sub}/{item}")
                };
                let p = &packages[target];
                if let Some(file) = p.exports.get(&original).cloned() {
                    if !key
                        .rsplit('/')
                        .next()
                        .unwrap()
                        .starts_with(|c: char| c.is_ascii_uppercase())
                    {
                        return Err(format!("Expected uppercase component export {key}").into());
                    }
                    packages
                        .get_mut(&id)
                        .unwrap()
                        .exports
                        .insert(key.clone(), file);
                } else if let Some(pair) = p.symbols.get(&original).cloned() {
                    packages
                        .get_mut(&id)
                        .unwrap()
                        .symbols
                        .insert(key.clone(), pair);
                } else {
                    unresolved = Some(format!(
                        "Missing or cyclic public export {original} from {src}"
                    ));
                    continue;
                }
                packages.get_mut(&id).unwrap().forwards.remove(&key);
                progress = true;
            }
        }
        if !progress {
            return if let Some(msg) = unresolved {
                Err(msg.into())
            } else {
                Ok(())
            };
        }
    }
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
            .flat_map(|id| {
                let p = &self.packages[id];
                p.config
                    .exports
                    .iter()
                    .chain(p.config.modules.values())
                    .map(|path| p.root.join(path))
            })
            .collect()
    }
    /// Re-read public source indexes against the original Cargo graph. This
    /// never invokes Cargo or changes the set of linked native dependencies.
    pub fn refresh_indexes(&self) -> Result<Self> {
        let mut packages = Map::new();
        for id in self.reachable() {
            let old = &self.packages[id];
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
            paths.symbols = p.symbols.clone();
            paths.dependencies = p.dependencies.clone();
            paths.rust_names = p.rust_names.clone();
            paths
                .exports
                .insert(ResourceKind::Component, p.exports.clone());
            for (kind, map) in [
                (ResourceKind::Style, &p.config.styles),
                (ResourceKind::Script, &p.config.scripts),
                (ResourceKind::Image, &p.config.images),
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
                collect(p, &namespace, &base, &base, &mut out)?;
            } else if p.config.assets.root != "assets" && p.config.assets.mode != "external" {
                return Err(format!("Missing assets directory {}", dir.display()).into());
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
        for (path, key) in pkg.symbols.values() {
            files.extend(ruvue_compiler::validate_symbol(path, key, &resolver)?);
        }
        for name in pkg.config.scripts.values() {
            files.extend(ruvue_compiler::script_dependencies(
                &pkg.root.join(name),
                &resolver,
            )?);
        }
        files.extend(pkg.config.images.values().map(|name| pkg.root.join(name)));
        for name in pkg.config.styles.values() {
            let file = pkg.root.join(name);
            let dependencies = ruvue_compiler::stylesheet_dependencies(&file, &resolver)
                .map_err(|e| format!("{}: {}", file.display(), e.message))?;
            files.extend(dependencies);
        }
        Ok(files)
    }
    pub fn validate_export(
        &self,
        file: &Path,
        seen: &mut BTreeSet<PathBuf>,
        stack: &mut Vec<PathBuf>,
    ) -> Result<()> {
        if seen.contains(file) {
            return Ok(());
        }
        if stack.len() >= 64 || stack.iter().any(|item| item == file) {
            return Err(format!(
                "Component import cycle or excessive depth at {}",
                file.display()
            )
            .into());
        }
        stack.push(file.to_owned());
        let src = fs::read_to_string(file)?;
        let component = self
            .compile_source(file, &src)
            .map_err(|e| format!("{}: {}", file.display(), e.message))?;
        seen.extend(component.setup.files.iter().cloned());
        let mut names = BTreeSet::new();
        for site in &component.setup.component_imports {
            if site.alias.as_ref().is_none_or(|name| !names.insert(name)) {
                return Err(format!("Invalid component import in {}", file.display()).into());
            }
            self.validate_export(
                &self.resolver().component(file.parent().unwrap(), site)?,
                seen,
                stack,
            )?;
        }
        stack.pop();
        seen.insert(file.to_owned());
        Ok(())
    }
}
#[derive(Serialize)]
pub struct Asset {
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
                key: format!("{id}@assets/{rel}"),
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
                    .chain(p.config.scripts.values())
                    .map(|f| p.root.join(f)),
            );
            files.extend(p.config.modules.values().map(|v| p.root.join(v)));
            if let Some(index) = &p.config.exports {
                files.push(p.root.join(index))
            }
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
                    "copy" => writeln!(
                        source,
                        "{key:?} => std::fs::read(std::env::current_exe().ok()?.parent()?.join(\"assets/{}\")).ok().map(std::borrow::Cow::Owned),",
                        a.sha256
                    )?,
                    _ => {}
                }
            }
            source.push_str("_ => None,\n}}\n");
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
