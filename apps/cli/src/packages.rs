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
    entry: Option<String>,
    exports: Option<String>,
    assets: Assets,
    alias: Map<String>,
    runtime: Runtime,
    renderer: Renderer,
    tasks: Map<Vec<String>>,
    ruvis_path: Option<PathBuf>,
    native: Option<Native>,
    scenario: Option<String>,
}
#[derive(Default, Deserialize, Serialize, Clone)]
#[serde(default, deny_unknown_fields)]
struct Runtime {
    engine: Option<String>,
}
#[derive(Default, Deserialize, Serialize, Clone)]
#[serde(default, deny_unknown_fields)]
struct Renderer {
    backend: Option<String>,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
struct Native {
    manifest: PathBuf,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(default, deny_unknown_fields)]
struct Assets {
    root: String,
    mode: String,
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
    name: String,
    version: String,
    root: PathBuf,
    config: Config,
    exports: Map<PathBuf>,
    dependencies: Map<String>,
    #[serde(skip)]
    rust_names: Map<String>,
}
#[derive(Clone)]
pub struct Project {
    id: String,
    packages: Arc<Map<Package>>,
    pub target: PathBuf,
    workspace: PathBuf,
}
fn inside(root: &Path, file: &Path) -> Result<PathBuf> {
    let resolved = file
        .canonicalize()
        .map_err(|e| format!("{}: {e}", file.display()))?;
    if !resolved.starts_with(root) {
        return Err(format!("Path escapes package: {}", file.display()).into());
    }
    Ok(resolved)
}
fn view(root: &Path, file: &Path) -> Result<PathBuf> {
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
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .ok_or_else(|| format!("Missing Cargo field {k}").into())
}
fn metadata(manifest: &Path, full: bool) -> Result<Value> {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(manifest.parent().unwrap())
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(manifest);
    if !full {
        cmd.arg("--no-deps");
    } else {
        let output = Command::new("rustc").arg("-vV").output()?;
        let text = String::from_utf8(output.stdout)?;
        let host = text
            .lines()
            .find_map(|l| l.strip_prefix("host: "))
            .ok_or("Missing Rust host")?;
        cmd.args(["--filter-platform", host]);
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .trim()
            .to_string()
            .into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}
fn discover(o: &Options) -> Result<Option<PathBuf>> {
    if let Some(m) = &o.manifest {
        return Ok(Some(m.canonicalize()?));
    }
    let start = if o.entry.is_file() {
        o.entry.canonicalize()?
    } else {
        env::current_dir()?
    };
    for dir in start.ancestors() {
        let path = dir.join("Cargo.toml");
        if path.is_file() {
            let data: toml::Value = toml::from_str(&fs::read_to_string(&path)?)?;
            if data
                .get("package")
                .and_then(|v| v.get("metadata"))
                .and_then(|v| v.get("ruvue"))
                .is_some()
                || o.workspace
                || o.package.is_some()
                || (data.get("workspace").is_some()
                    && o.entry.as_os_str().is_empty()
                    && !dir.join("App.ruvue").exists()
                    && !dir.join("App.vue").exists())
            {
                return Ok(Some(path.canonicalize()?));
            }
            break;
        }
    }
    Ok(None)
}
fn load_package(p: &Value) -> Result<Package> {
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
pub fn projects(o: &Options) -> Result<Vec<Project>> {
    let Some(manifest) = discover(o)? else {
        return Ok(vec![]);
    };
    let members = metadata(&manifest, false)?;
    let mut ids = vec![];
    for p in members["packages"]
        .as_array()
        .ok_or("Missing Cargo members")?
    {
        if p["metadata"]["ruvue"].is_null() {
            continue;
        }
        if o.workspace
            || o.package.as_ref().is_some_and(|name| p["name"] == **name)
            || (o.package.is_none()
                && Path::new(field(p, "manifest_path")?).canonicalize()? == manifest)
        {
            ids.push(field(p, "id")?.to_string());
        }
    }
    if ids.is_empty() {
        if o.package.is_some() || o.workspace || o.manifest.is_some() {
            return Err(
                "No matching Ruvue package. Check [package.metadata.ruvue] or -p NAME".into(),
            );
        }
        if members["packages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| !p["metadata"]["ruvue"].is_null())
        {
            return Err("Select -p NAME or --workspace".into());
        }
        return Ok(vec![]);
    }
    let data = metadata(&manifest, true)?;
    let packages: Map<_> = data["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| !p["metadata"]["ruvue"].is_null())
        .map(|p| (p["id"].as_str().unwrap().to_owned(), p))
        .collect();
    let nodes: Map<_> = data["resolve"]["nodes"]
        .as_array()
        .ok_or("Missing Cargo resolution")?
        .iter()
        .map(|n| (n["id"].as_str().unwrap().to_owned(), n))
        .collect();
    let mut graph = Map::new();
    let mut pending = ids.clone();
    while let Some(id) = pending.pop() {
        if graph.contains_key(&id) {
            continue;
        }
        let p = packages.get(&id).ok_or("Unresolved Cargo member")?;
        let mut pkg = load_package(p)?;
        for dep in nodes[&id]["deps"].as_array().unwrap() {
            let to = field(dep, "pkg")?;
            let Some(target) = packages.get(to) else {
                continue;
            };
            if !dep["dep_kinds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["kind"].is_null())
            {
                continue;
            }
            let key = field(dep, "name")?;
            let default_lib = target["targets"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| {
                    t["kind"]
                        .as_array()
                        .is_some_and(|k| k.iter().any(|v| v == "lib" || v == "rlib"))
                })
                .and_then(|t| t["name"].as_str());
            let name = p["dependencies"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|d| d["kind"].is_null() && d["name"] == target["name"])
                .find_map(|d| {
                    let alias = d["rename"].as_str().or(d["name"].as_str())?;
                    (alias.replace('-', "_") == key
                        || (d["rename"].is_null() && default_lib == Some(key)))
                    .then_some(alias)
                })
                .unwrap_or(key);
            pkg.dependencies.insert(name.into(), to.into());
            pkg.rust_names.insert(name.into(), key.into());
            pending.push(to.into());
        }
        graph.insert(id, pkg);
    }
    let packages = Arc::new(graph);
    let target = PathBuf::from(field(&data, "target_directory")?);
    let workspace = PathBuf::from(field(&data, "workspace_root")?);
    Ok(ids
        .into_iter()
        .map(|id| Project {
            id,
            packages: packages.clone(),
            target: target.clone(),
            workspace: workspace.clone(),
        })
        .collect())
}

impl Project {
    fn package(&self) -> &Package {
        &self.packages[&self.id]
    }
    fn reachable(&self) -> BTreeSet<&str> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![self.id.as_str()];
        while let Some(id) = todo.pop() {
            if seen.insert(id) {
                todo.extend(self.packages[id].dependencies.values().map(String::as_str));
            }
        }
        seen
    }
    fn resolve(&self, path: &Path, site: &ruvue_compiler::ComponentImport) -> Result<PathBuf> {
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
    fn validate_export(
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
    fn inspect_export(&self, tag: &str) -> Result<Value> {
        let owner = self.package();
        let (key, name) = tag.split_once("::").unwrap_or(("", tag));
        let mut candidates = Vec::new();
        if (key.is_empty() || key == owner.name) && owner.exports.contains_key(name) {
            candidates.push((owner.name.as_str(), owner));
        }
        for (alias, id) in &owner.dependencies {
            let package = &self.packages[id];
            if (key.is_empty() || key == alias) && package.exports.contains_key(name) {
                candidates.push((alias.as_str(), package));
            }
        }
        let [(alias, package)] = candidates.as_slice() else {
            if candidates.is_empty() {
                return Err(
                    format!("Unknown public component {tag}. See ruvue metadata --json").into(),
                );
            }
            let choices = candidates
                .iter()
                .map(|(a, _)| format!("{a}::{name}"))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!("Ambiguous component {name}. Choose {choices}").into());
        };
        let file = &package.exports[name];
        let src = fs::read_to_string(file)?;
        let api = ruvue_compiler::compile(&src, file.parent().unwrap())
            .map_err(|e| format!("{}: {}", file.display(), e.message))?
            .public_api();
        Ok(
            json!({"name":name,"package":package.name,"version":package.version,"specifier":alias,"source":file,"api":api}),
        )
    }
    fn sync(&self) -> Result<Value> {
        let pkg = self.package();
        let path = pkg.root.join("src/lib.rs");
        let mut source = String::from(project::STUB);
        let marker = "// Generated by ruvue sync. SHA-256: ";
        let mut imports = Vec::new();
        for (alias, id) in &pkg.dependencies {
            if !self.packages[id].exports.is_empty() {
                let name = &pkg.rust_names[alias];
                imports.push(format!("use r#{name} as _;"));
            }
        }
        imports.sort();
        if !imports.is_empty() {
            let body = imports.join("\n") + "\n";
            source.push_str(&format!(
                "{marker}{:x}\n{body}",
                Sha256::digest(body.as_bytes())
            ));
        }
        let manual = || {
            format!(
                "Expected the Ruvue starter src/lib.rs. For custom Rust targets add these imports manually: {}",
                imports.join(" ")
            )
        };
        let old = fs::read_to_string(&path)
            .map_err(|_| manual())?
            .replace("\r\n", "\n");
        let valid = old == project::STUB
            || old
                .strip_prefix(project::STUB)
                .and_then(|s| s.strip_prefix(marker))
                .and_then(|s| s.split_once('\n'))
                .is_some_and(|(hash, body)| {
                    hash == format!("{:x}", Sha256::digest(body.as_bytes()))
                });
        if !valid || inside(&pkg.root, &path)? != path || fs::symlink_metadata(&path)?.is_symlink()
        {
            return Err(manual().into());
        }
        let changed = old != source;
        if changed {
            fs::write(&path, source)?;
        }
        Ok(json!({"changed":changed,"imports":imports}))
    }
    fn execute(&self, base: &Options) -> Result<Value> {
        if base.command == "sync" {
            return self.sync();
        }
        if base.command == "inspect"
            && let Some(tag) = base.tag.as_deref()
            && !matches!(tag, "project" | "assets")
        {
            return self.inspect_export(tag);
        }
        let mut o = base.clone();
        let p = self.package();
        let c = &p.config;
        o.project = Some(self.clone());
        o.manifest = Some(p.root.join("Cargo.toml"));
        if o.ruvis_path.is_none() {
            o.ruvis_path = c.ruvis_path.as_ref().map(|s| p.root.join(s))
        }
        if o.engine.is_empty() {
            o.engine = c.runtime.engine.clone().unwrap_or_else(|| "quickjs".into())
        }
        if o.renderer.is_empty() {
            o.renderer = if matches!(o.command.as_str(), "build" | "run") {
                c.renderer
                    .backend
                    .clone()
                    .unwrap_or_else(|| "software".into())
            } else {
                "software".into()
            }
        }
        o.validate()?;
        if let Some(entry) = &c.entry
            && o.entry.as_os_str().is_empty()
        {
            o.entry = view(&p.root, &p.root.join(entry))?
        }
        if o.command == "test"
            && o.preview["scenario"].is_null()
            && let Some(file) = &c.scenario
        {
            o.preview["scenario"] = json!(inside(&p.root, &p.root.join(file))?)
        }
        if o.command == "task" {
            let name = o.tag.as_ref().ok_or("Expected task name")?;
            let argv = c.tasks.get(name).ok_or("Unknown project task")?;
            let out = Command::new(&argv[0])
                .args(&argv[1..])
                .current_dir(&p.root)
                .output()?;
            return Ok(
                json!({"task":name,"ok":out.status.success(),"status":out.status.code(),"stdout":String::from_utf8_lossy(&out.stdout),"stderr":String::from_utf8_lossy(&out.stderr)}),
            );
        }
        if o.command == "metadata"
            || (o.command == "inspect" && matches!(o.tag.as_deref(), Some("project" | "assets")))
        {
            return Ok(if o.tag.as_deref() == Some("assets") {
                json!({"assets":self.assets()?})
            } else {
                self.info()?
            });
        }
        if matches!(
            o.command.as_str(),
            "check" | "build" | "context" | "emit" | "test"
        ) {
            self.native()?;
            if o.command == "check" || o.entry.as_os_str().is_empty() {
                self.assets()?;
            }
            let mut seen = BTreeSet::new();
            for file in p.exports.values() {
                self.validate_export(file, &mut seen, &mut Vec::new())?
            }
        }
        if o.entry.as_os_str().is_empty() {
            if matches!(o.command.as_str(), "build" | "check" | "test") {
                let result = Command::new("cargo")
                    .current_dir(&p.root)
                    .arg(&o.command)
                    .arg("--lib")
                    .args(o.release.then_some("--release"))
                    .output()?;
                if !result.status.success() {
                    return Err(String::from_utf8_lossy(&result.stderr).to_string().into());
                }
            } else if o.command != "context" {
                return Err("Library has no application entry".into());
            }
            return Ok(json!({"project":self.info()?,"library":true}));
        }
        let mut data = ruvis::execute(&o)?;
        if o.command == "context" && data["ok"] != false {
            data["project"] = self.info()?
        }
        Ok(data)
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

pub fn dispatch(mut o: Options) -> Result<Value> {
    if matches!(o.command.as_str(), "new" | "init") {
        return project::create_ruvis(&o.entry, o.command == "init");
    }
    if o.command == "schema" {
        return Ok(serde_json::from_str(include_str!(
            "../../../docs/ruvue.schema.json"
        ))?);
    }
    if matches!(o.command.as_str(), "list" | "capabilities" | "themes")
        || (o.command == "inspect" && o.tag.as_deref().is_none_or(|s| ruvis::TAGS.contains(&s)))
    {
        return ruvis::execute(&o);
    }
    let selected = projects(&o)?;
    if o.workspace {
        if !matches!(
            o.command.as_str(),
            "check" | "build" | "test" | "metadata" | "context"
        ) {
            return Err("Use --workspace with check, build, test, metadata or context".into());
        }
        o.json = true;
        let mut results = vec![];
        for project in selected {
            let data = project.execute(&o).unwrap_or_else(
                |e| json!({"ok":false,"diagnostics":[{"code":"RV1100","message":e.to_string()}]}),
            );
            results.push(json!({"name":project.package().name,"result":data}))
        }
        return Ok(json!({"ok":results.iter().all(|r|r["result"]["ok"]!=false),"members":results}));
    }
    if let Some(project) = selected.first() {
        return project.execute(&o);
    }
    if matches!(o.command.as_str(), "metadata" | "task" | "inspect" | "sync") {
        return Err("Expected [package.metadata.ruvue] in Cargo.toml".into());
    }
    if o.entry.as_os_str().is_empty() {
        o.entry = ["App.ruvue", "App.vue"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
            .ok_or("Expected a Ruvue Cargo package or an entry file")?;
    }
    if o.engine.is_empty() {
        o.engine = "quickjs".into()
    }
    if o.renderer.is_empty() {
        o.renderer = "software".into()
    }
    o.validate()?;
    ruvis::execute(&o)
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
pub fn stage(host: &Path, assets: &[Asset]) -> Result<bool> {
    let mut fresh = true;
    for a in assets.iter().filter(|a| a.mode == "copy") {
        let dir = host.join("assets");
        fs::create_dir_all(&dir)?;
        let dest = dir.join(&a.sha256);
        let bytes = fs::read(&a.path)?;
        if format!("{:x}", Sha256::digest(&bytes)) != a.sha256 {
            return Err("Asset changed during build. Retry.".into());
        }
        if fs::read(&dest).ok().as_ref() != Some(&bytes) {
            fs::write(dest, bytes)?;
            fresh = false;
        }
    }
    Ok(fresh)
}
