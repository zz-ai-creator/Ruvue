use super::*;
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
            Some("ruvue" | "vue")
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
pub fn load_package(p: &Value) -> Result<Package> {
    let root = Path::new(field(p, "manifest_path")?)
        .parent()
        .unwrap()
        .canonicalize()?;
    let config: Config = serde_json::from_value(p["metadata"]["ruvue"].clone())
        .map_err(|e| format!("{} [package.metadata.ruvue]: {e}", root.display()))?;
    if config.entry.is_none() && config.exports.is_none() {
        return Err(format!("{} requires entry or exports", root.display()).into());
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
        .is_some_and(|v| !matches!(v, "software" | "gles"))
    {
        return Err("Expected renderer.backend software or gles".into());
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
    if config
        .alias
        .keys()
        .any(|s| !s.starts_with('@') || s.contains('/') || s == "@assets")
    {
        return Err("Use @name aliases. @assets is reserved".into());
    }
    if config
        .tasks
        .values()
        .any(|v| v.first().is_none_or(String::is_empty))
    {
        return Err("Tasks require a program and optional arguments".into());
    }
    let mut exports = Map::new();
    if let Some(index) = &config.exports {
        let file = inside(&root, &root.join(index))?;
        let names = ruvue_compiler::component_exports(&fs::read_to_string(&file)?)
            .map_err(|e| format!("{}: {e}", file.display()))?;
        for (key, src) in names {
            if !src.starts_with("./") && !src.starts_with("../") {
                return Err("Re-export a relative component path".into());
            }
            exports.insert(key, view(&root, &file.parent().unwrap().join(src))?);
        }
    }
    Ok(Package {
        name: field(p, "name")?.into(),
        version: field(p, "version")?.into(),
        root,
        config,
        exports,
        dependencies: Map::new(),
        rust_names: Map::new(),
    })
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
    pub fn resolve(&self, path: &Path, site: &ruvue_compiler::ComponentImport) -> Result<PathBuf> {
        let path = path.canonicalize()?;
        let pkg = self
            .reachable()
            .into_iter()
            .map(|id| &self.packages[id])
            .filter(|p| path.starts_with(&p.root))
            .max_by_key(|p| p.root.components().count())
            .ok_or("Component outside selected packages")?;
        let src = site.source.as_str();
        if let Some(name) = &site.imported {
            let id = pkg
                .dependencies
                .get(src)
                .ok_or_else(|| format!("No direct UI dependency '{src}' in {}", pkg.name))?;
            return self.packages[id]
                .exports
                .get(name)
                .cloned()
                .ok_or_else(|| format!("'{src}' does not export '{name}'").into());
        }
        let file = if src.starts_with("./") || src.starts_with("../") {
            path.parent().unwrap().join(src)
        } else if let Some((alias, tail)) = src.split_once('/') {
            let dir = match alias {
                "@assets" => &pkg.config.assets.root,
                "@" => pkg.config.alias.get("@").map_or("src", String::as_str),
                _ => pkg
                    .config
                    .alias
                    .get(alias)
                    .ok_or_else(|| format!("Unknown alias {alias}"))?,
            };
            pkg.root.join(dir).join(tail)
        } else {
            return Err(
                format!("Use a named import from '{src}' or a relative component path").into(),
            );
        };
        view(&pkg.root, &file)
    }
    pub fn image_resolver(&self) -> ruvue_backend_ruvis::ImageResolver {
        let project = self.clone();
        Arc::new(move |file| {
            let path = file.canonicalize().map_err(|e| e.to_string())?;
            let id = project
                .reachable()
                .into_iter()
                .filter(|id| path.starts_with(&project.packages[*id].root))
                .max_by_key(|id| project.packages[*id].root.components().count())
                .ok_or("Image outside package")?;
            let p = &project.packages[id];
            Ok(ruvue_backend_ruvis::ImageScope {
                root: p.root.clone(),
                assets: p.root.join(&p.config.assets.root),
                namespace: if id == project.id {
                    String::new()
                } else {
                    format!("{}@{}/", p.name, p.version)
                },
                mode: p.config.assets.mode.clone(),
            })
        })
    }
    pub fn resolver(&self) -> ruvue_backend_ruvis::ImportResolver {
        let project = self.clone();
        Arc::new(move |p, s| project.resolve(p, s).map_err(|e| e.to_string()))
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
        let component = ruvue_compiler::compile(&src, file.parent().unwrap())
            .map_err(|e| format!("{}: {}", file.display(), e.message))?;
        let mut names = BTreeSet::new();
        for site in &component.setup.component_imports {
            if site.alias.as_ref().is_none_or(|name| !names.insert(name)) {
                return Err(format!("Invalid component import in {}", file.display()).into());
            }
            self.validate_export(&self.resolve(file, site)?, seen, stack)?;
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
