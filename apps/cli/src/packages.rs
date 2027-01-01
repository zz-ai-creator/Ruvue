use super::*;
use ruvue_build::project::*;
pub use ruvue_build::project::{Asset, Project};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
type Map<T> = BTreeMap<String, T>;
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
        let detail = String::from_utf8_lossy(&out.stderr);
        let message = detail.trim();
        if message.contains("package collision in the lockfile") && message.contains("ruvis v") {
            return Err(format!("{message}\nUse one Ruvis source for the application, the ruvue facade and the preview. Point direct path dependencies at the same vendor/ruvis/crates/ruvis. A Git patch cannot redirect a path dependency.").into());
        }
        return Err(message.to_owned().into());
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
                    && !dir.join("App.rv").exists()
                    && !dir.join("App.vue").exists())
            {
                return Ok(Some(path.canonicalize()?));
            }
            break;
        }
    }
    Ok(None)
}
// Reuse a caller's locked Cargo resolution only for a local library with no
// Ruvue imports. Read the actual declaration and never accept an output path.
fn local_library(name: &str) -> Result<Project> {
    let input: Value = serde_json::from_reader(std::io::stdin().lock())?;
    let workspace = env::current_dir()?.canonicalize()?;
    let member = field(&input, "member")?;
    let manifest = workspace.join("Cargo.toml");
    let bytes = std::fs::read(&manifest)?;
    if format!("{:x}", Sha256::digest(&bytes)) != field(&input, "workspace")?
        || format!(
            "{:x}",
            Sha256::digest(std::fs::read(workspace.join("Cargo.lock"))?)
        ) != field(&input, "lock")?
    {
        return Err("Changed Cargo workspace or lock".into());
    }
    let data: toml::Value = toml::from_str(std::str::from_utf8(&bytes)?)?;
    if !data
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(|m| m.as_array())
        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(member)))
    {
        return Err("Expected an explicit workspace member".into());
    }
    let path = workspace.join(member).join("Cargo.toml").canonicalize()?;
    if !path.starts_with(&workspace)
        || path != Path::new(field(&input, "manifest")?).canonicalize()?
    {
        return Err("Foreign library manifest".into());
    }
    let bytes = std::fs::read(&path)?;
    if format!("{:x}", Sha256::digest(&bytes)) != field(&input, "digest")? {
        return Err("Changed library manifest".into());
    }
    let declaration: toml::Value = toml::from_str(std::str::from_utf8(&bytes)?)?;
    let pkg = declaration.get("package").ok_or("Missing package")?;
    if pkg.get("name").and_then(|v| v.as_str()) != Some(name) {
        return Err("Unexpected library name".into());
    }
    let version = pkg.get("version").ok_or("Missing package version")?;
    let version = if version.get("workspace").and_then(|v| v.as_bool()) == Some(true) {
        data.get("workspace")
            .and_then(|w| w.get("package"))
            .and_then(|p| p.get("version"))
            .and_then(|v| v.as_str())
    } else {
        version.as_str()
    };
    if version != Some(field(&input, "version")?) {
        return Err("Unexpected library version".into());
    }
    let package = load_package(
        &json!({"manifest_path":path,"name":name,"version":field(&input,"version")?,"metadata":pkg.get("metadata")}),
    )?;
    if package.config.entry.is_some() || package.exports.is_empty() {
        return Err("Library input does not support applications".into());
    }
    let id = field(&input, "id")?.to_owned();
    let mut graph = Map::from([(id.clone(), package)]);
    link_exports(&mut graph)?;
    Ok(Project {
        id,
        packages: Arc::new(graph),
        target: workspace.join("target"),
        workspace,
    })
}

pub fn projects(o: &Options) -> Result<Vec<Project>> {
    if o.library_input {
        return Ok(vec![local_library(
            o.package.as_deref().ok_or("Missing library name")?,
        )?]);
    }
    let Some(manifest) = discover(o)? else {
        return Ok(vec![]);
    };
    // Named prepare always needs the resolved graph. Limit selection to workspace
    // members even when external packages have Ruvue metadata.
    let resolved = o.command == "prepare" && o.package.is_some();
    let members = metadata(&manifest, resolved)?;
    let workspace_ids: BTreeSet<_> = members["workspace_members"]
        .as_array()
        .ok_or("Missing workspace members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut ids = vec![];
    for p in members["packages"]
        .as_array()
        .ok_or("Missing Cargo members")?
    {
        if p["metadata"]["ruvue"].is_null() || !workspace_ids.contains(field(p, "id")?) {
            continue;
        }
        if o.workspace
            || o.package.as_ref().is_some_and(|name| p["name"] == **name)
            || o.additional.iter().any(|name| p["name"] == **name)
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
    let data = if resolved {
        members
    } else {
        metadata(&manifest, true)?
    };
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
            pkg.rust_names.insert(name.into(), key.into());
            pkg.dependencies.insert(name.into(), to.into());
            pending.push(to.into());
        }
        graph.insert(id, pkg);
    }
    link_exports(&mut graph)?;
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

trait Commands {
    fn inspect_export(&self, tag: &str) -> Result<Value>;
    fn execute(&self, base: &Options) -> Result<Value>;
}
fn component_contract(api: &ruvue_compiler::ComponentApi) -> Value {
    let mut contract = json!(api);
    if let Some(abi) = &api.rust_abi {
        contract["rustAbi"]["handlerArguments"] = json!(abi.handler_arguments());
    }
    contract
}

// Report declaration sites, not computed values. Application rules, media
// and live state can still override any of these when the component mounts.
fn style_sources(component: &ruvue_compiler::Component, file: &Path) -> Vec<Value> {
    let mut sources = Vec::new();
    for rule in &component.styles {
        let mut declarations = Vec::new();
        for d in &rule.values {
            let property = d.name.as_str();
            if !property.starts_with("--")
                && !d.source.contains("var(")
                && !matches!(
                    property,
                    "display"
                        | "min-width"
                        | "min-height"
                        | "max-width"
                        | "max-height"
                        | "width"
                        | "height"
                        | "overflow"
                        | "overflow-x"
                        | "overflow-y"
                        | "flex"
                        | "flex-grow"
                        | "flex-shrink"
                        | "flex-basis"
                        | "margin"
                        | "padding"
                        | "gap"
                )
            {
                continue;
            }
            declarations.push(json!({
                "name":property, "value":d.source, "byte":d.byte, "important":d.important
            }));
        }
        if !declarations.is_empty() {
            sources.push(json!({
                "source":rule.origin.as_deref().unwrap_or(file), "scoped":rule.scope.is_some(),
                "byte":rule.byte, "selectorKey":rule.class, "declarations":declarations
            }));
        }
    }
    sources
}

impl Commands for Project {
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
                    format!("Unknown Ruvue tag or public component {tag}. Check ruvue list --json and ruvue metadata --json.").into(),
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
        let component = self
            .compile_source(file, &src)
            .map_err(|e| format!("{}: {}", file.display(), e.message))?;
        let api = component_contract(&component.public_api());
        let styles = style_sources(&component, file);
        Ok(
            json!({"name":name,"package":package.name,"version":package.version,"specifier":alias,"source":file,"api":api,"styleSources":styles}),
        )
    }
    fn execute(&self, base: &Options) -> Result<Value> {
        if base.command == "exports" {
            let owner = self.package();
            let alias = base.tag.as_deref().unwrap_or(&owner.name);
            let p = if base.tag.is_none() || alias == owner.name {
                owner
            } else {
                &self.packages[owner
                    .dependencies
                    .get(alias)
                    .ok_or_else(|| format!("No direct Ruvue dependency {alias}"))?]
            };
            let mut entries = Vec::new();
            for (key, file) in &p.exports {
                let api = self
                    .compile_source(file, &fs::read_to_string(file)?)
                    .map_err(|e| e.message)?
                    .public_api();
                let prefix = if owner.root == p.root {
                    "crate".to_owned()
                } else {
                    owner
                        .rust_names
                        .get(alias)
                        .cloned()
                        .unwrap_or_else(|| alias.replace('-', "_"))
                };
                let entry = json!({
                    "name":key, "module":alias, "kind":"component", "api":component_contract(&api),
                    "import":format!("use {prefix}::views::{key};")
                });
                entries.push(entry);
            }
            return Ok(
                json!({"ok":true,"package":alias,"version":p.version,"exports":entries,"styles":p.config.styles.keys().collect::<Vec<_>>(),"fonts":p.config.fonts.keys().collect::<Vec<_>>(),"images":p.config.images.keys().collect::<Vec<_>>() }),
            );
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
        if let Some(request) = &c.runtime.host_features {
            let normalized = ruvue_build::host_features::normalize(request.iter().cloned())?;
            if o.host_features
                .as_ref()
                .is_some_and(|cli| cli != &normalized)
            {
                return Err(
                    "--host-features conflicts with package.metadata.ruvue.runtime.host-features"
                        .into(),
                );
            }
            o.host_features = Some(normalized);
        }
        if o.ruvis_path.is_none() {
            o.ruvis_path = c.ruvis_path.as_ref().map(|s| p.root.join(s))
        }
        if o.engine.is_empty() {
            o.engine = c.runtime.engine.clone().unwrap_or_else(|| "native".into())
        }
        if o.renderer.is_empty() {
            o.renderer = if matches!(o.command.as_str(), "build" | "run" | "prepare") || o.ui {
                c.renderer
                    .backend
                    .clone()
                    .unwrap_or_else(|| "software".into())
            } else {
                "software".into()
            }
        }
        if o.command == "prepare"
            && let Some(selected) = &o.host_features
        {
            let selected = ruvue_build::host_features::resolve(selected, false)?;
            let data = metadata(&p.root.join("Cargo.toml"), true)?;
            let nodes = data["resolve"]["nodes"]
                .as_array()
                .ok_or("Missing Cargo resolution")?;
            let root = nodes
                .iter()
                .find(|v| v["id"] == self.id)
                .ok_or("Missing Cargo root")?;
            let edge = root["deps"]
                .as_array()
                .and_then(|edges| edges.iter().find(|d| d["name"] == "ruvis"))
                .ok_or(
                    "Modular prepare requires a direct ruvis dependency with matching features",
                )?;
            let renderer = nodes
                .iter()
                .find(|v| v["id"] == edge["pkg"])
                .ok_or("Missing Ruvis package")?;
            let actual: Vec<String> = serde_json::from_value(renderer["features"].clone())?;
            ruvue_build::host_features::verify(&selected, &actual)?;
        }
        o.validate()?;
        if let Some(entry) = &c.entry
            && o.entry.as_os_str().is_empty()
        {
            o.entry = view(&p.root, &p.root.join(entry))?
        }
        if o.command == "test"
            && o.matrix.is_none()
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
            } else if o.command == "inspect" && c.entry.is_some() {
                let mut info = self.info()?;
                info["rustHosts"] = direct_dependencies(&o, None)?.inspection(&o);
                info
            } else {
                self.info()?
            });
        }
        let mut seen = BTreeSet::new();
        if matches!(
            o.command.as_str(),
            "check" | "build" | "context" | "emit" | "test"
        ) {
            self.native()?;
            if o.command == "check" || o.entry.as_os_str().is_empty() {
                self.assets()?;
            }
            seen = self.validate_resources()?;
            for file in p.exports.values() {
                self.validate_export(file, &mut seen)?
            }
        }
        if o.entry.as_os_str().is_empty() {
            if o.ui || o.mount || o.complex_scripts || o.emit_rust {
                return Err("This check requires an application entry".into());
            }
            if o.command == "prepare" {
                let (file, reused, index) = ruvue_build::prepare_library(self)?;
                return Ok(
                    json!({"library":true,"generated":file,"reusedExports":reused,"factoryIndex":index}),
                );
            }
            if !o.fast && matches!(o.command.as_str(), "build" | "check" | "test") {
                let result = Command::new("cargo")
                    .current_dir(&p.root)
                    .arg(&o.command)
                    .arg("--lib")
                    .args(o.release.then_some("--release"))
                    .output()?;
                if !result.status.success() {
                    return Err(String::from_utf8_lossy(&result.stderr).to_string().into());
                }
            } else if !o.fast && o.command != "context" {
                return Err("Library has no application entry".into());
            }
            let mut data = json!({"project":self.info()?,"library":true});
            if o.command == "check" {
                data["checkMode"] = json!(if o.fast { "contracts" } else { "full" });
                data["nativeChecked"] = json!(!o.fast);
            }
            if o.command == "context" {
                data["files"] = json!(seen);
                data["capabilities"] = crate::capabilities::capabilities();
                data["registered"] = json!(ruvue_compiler::elements::TAGS);
            }
            return Ok(data);
        }
        let mut data = ruvis::execute(&o)?;
        if o.command == "context" && data["ok"] != false {
            data["project"] = self.info()?
        }
        Ok(data)
    }
}
fn checked(o: &Options, run: impl FnOnce() -> Result<Value>) -> Result<Value> {
    if o.command != "check" || !(o.json || o.strict) {
        return run();
    }
    let (result, warnings) = ruvue_compiler::css_diagnostics::capture(run);
    let mut data = result?;
    let mut sources = BTreeMap::new();
    if !warnings.is_empty() && data["diagnostics"].is_null() {
        data["diagnostics"] = json!([]);
    }
    for warning in warnings {
        let source = sources
            .entry(warning.file.clone())
            .or_insert_with(|| fs::read_to_string(&warning.file).ok());
        let prefix = source.as_ref().and_then(|s| s.get(..warning.byte));
        let line = prefix.map(|s| s.bytes().filter(|b| *b == b'\n').count() + 1);
        let column = prefix.map(|s| s.rsplit('\n').next().unwrap().chars().count() + 1);
        data["diagnostics"].as_array_mut().unwrap().push(json!({
            "code":"RV9102","severity":"warning","file":warning.file,"byte":warning.byte,
            "line":line,"column":column,"message":warning.message,
            "suggestion":"Inspect the skipped CSS rule or declaration. Compare supported properties in ruvue capabilities --json and verify the computed style."
        }));
    }
    if o.strict {
        data["strict"] = true.into();
        if data["diagnostics"]
            .as_array()
            .is_some_and(|ds| ds.iter().any(|d| d["severity"] == "warning"))
        {
            data["ok"] = false.into();
        }
    }
    Ok(data)
}

pub fn dispatch(mut o: Options) -> Result<Value> {
    if matches!(o.command.as_str(), "new" | "init") {
        return project::create_ruvis(&o);
    }
    if o.command == "schema" {
        return Ok(serde_json::from_str(include_str!("../ruvue.schema.json"))?);
    }
    if matches!(
        o.command.as_str(),
        "list" | "capabilities" | "api" | "themes"
    ) || (o.command == "inspect"
        && o.tag
            .as_deref()
            .is_none_or(|s| ruvue_compiler::elements::TAGS.contains(&s)))
    {
        return ruvis::execute(&o);
    }
    let selected = projects(&o)?;
    if o.workspace || !o.additional.is_empty() {
        let mut selected = selected;
        if !o.additional.is_empty() {
            let names = o.package.iter().chain(&o.additional).collect::<Vec<_>>();
            if names
                .iter()
                .any(|name| !selected.iter().any(|p| &p.package().name == *name))
            {
                return Err("Unknown Ruvue prepare package".into());
            }
            selected.sort_by_key(|p| names.iter().position(|n| *n == &p.package().name));
        } else if !matches!(
            o.command.as_str(),
            "check" | "build" | "test" | "metadata" | "context"
        ) {
            return Err("Use --workspace with check, build, test, metadata or context".into());
        }
        o.json = true;
        let mut results = vec![];
        for project in selected {
            let data = checked(&o, || project.execute(&o)).unwrap_or_else(
                |e| json!({"ok":false,"diagnostics":[{"code":"RV1100","message":e.to_string()}]}),
            );
            results.push(json!({"name":project.package().name,"result":data}))
        }
        return Ok(json!({"ok":results.iter().all(|r|r["result"]["ok"]!=false),"members":results}));
    }
    if let Some(project) = selected.first() {
        return checked(&o, || project.execute(&o));
    }
    if o.command == "inspect" && !matches!(o.tag.as_deref(), Some("project" | "assets")) {
        return ruvis::execute(&o);
    }
    if matches!(
        o.command.as_str(),
        "metadata" | "task" | "inspect" | "exports"
    ) {
        return Err("Expected [package.metadata.ruvue] in Cargo.toml".into());
    }
    if o.entry.as_os_str().is_empty() {
        o.entry = ["App.rv", "App.vue", "App.ruvue"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
            .ok_or("Expected a Ruvue Cargo package or an entry file")?;
    }
    if o.engine.is_empty() {
        o.engine = "native".into()
    }
    if o.renderer.is_empty() {
        o.renderer = "software".into()
    }
    o.validate()?;
    checked(&o, || ruvis::execute(&o))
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

/// Reuse direct normal dependencies selected by Cargo for the application's Rust modules.
pub fn native_dependencies(
    o: &Options,
    imports: &ruvue_compiler::native::Imports,
) -> Result<toml::Table> {
    let Some(project) = &o.project else {
        return Ok(toml::Table::new());
    };
    let names = ruvue_build::bindings::dependencies(project, imports)?;
    Ok(direct_dependencies(o, Some(&names))?.extra)
}

#[derive(Default)]
pub struct HostDependencies {
    pub extra: toml::Table,
    pub facade: Option<String>,
    declared: Vec<String>,
    renderer_manifests: BTreeSet<String>,
}

impl HostDependencies {
    fn inspection(&self, o: &Options) -> Value {
        // Keep the Cargo side visible even when the selected preview checkout
        // fails validation. Actual host generation still requires resolve().
        let (manifest, error) = match ruvue_build::Renderer::resolve(o.ruvis_path.as_deref()) {
            Ok(renderer) => (renderer.root.map(|root| root.join("Cargo.toml")), None),
            Err(error) => (None, Some(error.to_string())),
        };
        json!({
            "application": {"directCrates":self.declared,"rendererManifests":self.renderer_manifests},
            "preview": {
                "runtime": "ruvue_runtime",
                "renderer": "ruvis",
                "rendererManifest": manifest,
                "rendererError": error,
                "facade": self.facade,
                "forwardedCrates": self.extra.keys().collect::<Vec<_>>(),
                "desktop": false
            }
        })
    }
}

pub fn direct_dependencies(
    o: &Options,
    names: Option<&BTreeSet<String>>,
) -> Result<HostDependencies> {
    let Some(project) = &o.project else {
        return Ok(HostDependencies::default());
    };
    let pkg = project.package();
    let data = metadata(&pkg.root.join("Cargo.toml"), true)?;
    let node = data["resolve"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == project.id)
        .ok_or("Missing Cargo root")?;
    let packages = data["packages"].as_array().unwrap();
    let mut dependencies = HostDependencies::default();
    for dep in node["deps"].as_array().unwrap() {
        let name = field(dep, "name")?;
        if !dep["dep_kinds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k["kind"].is_null())
        {
            continue;
        }
        if names.is_some_and(|set| !set.contains(name)) {
            continue;
        }
        let target = packages
            .iter()
            .find(|p| p["id"] == dep["pkg"])
            .ok_or("No Cargo dependency")?;
        if names.is_none() {
            dependencies.declared.push(name.to_owned());
            if o.command == "inspect" {
                // Only report the selected application's own Ruvis or the
                // one behind its facade. Other workspace members can differ.
                let renderer = match field(target, "name")? {
                    "ruvis" => Some(target),
                    "ruvue" => data["resolve"]["nodes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|n| n["id"] == dep["pkg"])
                        .and_then(|n| n["deps"].as_array())
                        .and_then(|edges| edges.iter().find(|edge| edge["name"] == "ruvis"))
                        .and_then(|edge| packages.iter().find(|p| p["id"] == edge["pkg"])),
                    _ => None,
                };
                if let Some(pkg) = renderer {
                    dependencies
                        .renderer_manifests
                        .insert(field(pkg, "manifest_path")?.into());
                }
            }
            // Cargo's edge name is the Rust identifier, including a possible
            // rename. Match the actual package before reserving that name.
            if field(target, "name")? == "ruvue" {
                dependencies.facade = Some(name.to_owned());
                continue;
            }
            if matches!(name, "ruvue_runtime" | "ruvis" | "ruvue_host") {
                continue;
            }
        }
        let mut spec = toml::Table::new();
        spec.insert("package".into(), field(target, "name")?.into());
        let origin = target["source"].as_str().unwrap_or("");
        if let Some(git) = origin.strip_prefix("git+") {
            let (url, rev) = git.rsplit_once('#').ok_or("Missing locked Git revision")?;
            spec.insert("git".into(), url.split('?').next().unwrap().into());
            spec.insert("rev".into(), rev.into());
        } else if origin.starts_with("registry+") {
            spec.insert(
                "version".into(),
                format!("={}", field(target, "version")?).into(),
            );
        } else {
            spec.insert(
                "path".into(),
                Path::new(field(target, "manifest_path")?)
                    .parent()
                    .unwrap()
                    .to_string_lossy()
                    .to_string()
                    .into(),
            );
        }
        let resolved = data["resolve"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == dep["pkg"])
            .ok_or("Missing features")?;
        spec.insert("default-features".into(), false.into());
        spec.insert(
            "features".into(),
            toml::Value::try_from(&resolved["features"])?,
        );
        dependencies
            .extra
            .insert(name.into(), toml::Value::Table(spec));
    }
    Ok(dependencies)
}

/// Share identical local crates between the generated host and native adapters.
/// Cargo rejects two dependency names for one package. Preserve the alias in Rust.
pub fn merge_native(manifest: &mut String, extra: toml::Table) -> Result<String> {
    if extra.is_empty() {
        return Ok(String::new());
    }
    let mut doc: toml::Table = toml::from_str(manifest)?;
    let deps = doc
        .get_mut("dependencies")
        .and_then(toml::Value::as_table_mut)
        .ok_or("Missing host dependencies")?;
    let mut aliases = String::new();
    for (key, mut spec) in extra {
        let package = spec
            .get("package")
            .and_then(toml::Value::as_str)
            .ok_or("Missing native package")?
            .to_owned();
        let same_path = if let Some(path) = spec.get("path").and_then(toml::Value::as_str) {
            let root = Path::new(path).canonicalize()?;
            deps.iter().find_map(|(host, v)| {
                let dir = v.get("path")?.as_str()?;
                (Path::new(dir).canonicalize().ok()? == root).then(|| host.clone())
            })
        } else {
            None
        };
        if let Some(host) = same_path {
            let entry = deps.get_mut(&host).unwrap().as_table_mut().unwrap();
            if let Some(features) = spec.get("features").and_then(toml::Value::as_array) {
                let dst = entry
                    .entry("features")
                    .or_insert(toml::Value::Array(Vec::new()))
                    .as_array_mut()
                    .ok_or("Expected feature list")?;
                for feature in features {
                    if !dst.contains(feature) {
                        dst.push(feature.clone())
                    }
                }
            }
            let name = host.replace('-', "_");
            if key != name {
                if deps.contains_key(&key) {
                    return Err(
                        format!("Native alias {key} conflicts with a host dependency").into(),
                    );
                }
                aliases += &format!("\nextern crate r#{name} as r#{key};\n");
            }
        } else if deps.contains_key(&key) {
            if package == key
                && matches!(key.as_str(), "serde_json" | "serde")
                && spec
                    .get("version")
                    .and_then(toml::Value::as_str)
                    .is_some_and(|v| v.starts_with("=1."))
            {
                spec.as_table_mut().unwrap().remove("default-features");
                deps.insert(key, spec);
            } else {
                return Err(format!("Native dependency {key} conflicts with a different host source. Use the same source or a distinct Cargo alias").into());
            }
        } else {
            deps.insert(key, spec);
        }
    }
    *manifest = toml::to_string(&doc)?;
    Ok(aliases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handler_arguments_use_dom_interfaces_and_keep_record_boundaries() {
        let source = r#"<template><div/></template><script lang="rust">
            struct Models { model_value: Option<String> }
            struct Data { value: String, edited: bool }
            enum Emit { Click(PointerEvent), Key(String,KeyboardEvent), Change(InputEvent, Data), Options(String, Vec<String>), Clear }
        </script>"#;
        let api = ruvue_compiler::compile(source, Path::new("."))
            .unwrap()
            .public_api();
        let contract = component_contract(&api);
        assert_eq!(contract["emits"]["click"], json!(["String"]));
        let args = &contract["rustAbi"]["handlerArguments"];
        assert_eq!(args["click"], json!(["PointerEvent"]));
        assert_eq!(args["key"], json!(["String", "KeyboardEvent"]));
        assert_eq!(args["options"], json!(["String", "Vec<String>"]));
        assert_eq!(args["clear"], json!([]));
        assert_eq!(args["update:modelValue"], json!(["String"]));
        assert_eq!(args["change"][0], "InputEvent");
        let fields = args["change"][1]["fields"].as_array().unwrap();
        assert_eq!(fields.len(), 2);
        assert!(fields.contains(&json!(["value", "String"])));
        assert!(fields.contains(&json!(["edited", "bool"])));
    }

    #[test]
    fn inspection_reports_style_sources_without_inferring_defaults() {
        let source = r#"<template><div class="divider"/></template>
            <style scoped>.divider { flex-grow: 0; --accent: red; color: var(--accent) }</style>
            <style>.divider { min-width: 250px }</style>"#;
        let component = ruvue_compiler::compile(source, Path::new(".")).unwrap();
        let rules = style_sources(&component, Path::new("Item.rv"));
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0]["scoped"], true);
        assert_eq!(rules[0]["source"], "Item.rv");
        assert_eq!(rules[0]["declarations"][0]["name"], "flex-grow");
        assert_eq!(rules[0]["declarations"][1]["name"], "--accent");
        assert_eq!(rules[0]["declarations"][2]["value"], "var(--accent)");
        assert_eq!(rules[1]["scoped"], false);
        assert_eq!(rules[1]["declarations"][0]["value"], "250px");
    }

    #[test]
    fn native_import_reuses_local_host_package_and_unions_features() {
        for name in ["drawing", "graphics"] {
            let mut host = String::from("[dependencies]\ndrawing={path='.',features=['ui']}\n");
            let extra = toml::from_str(&format!(
                "{name}={{package='drawing',path='./',features=['ui','desktop']}}"
            ))
            .unwrap();
            let aliases = merge_native(&mut host, extra).unwrap();
            let manifest: toml::Value = toml::from_str(&host).unwrap();
            let deps = manifest["dependencies"].as_table().unwrap();
            assert_eq!(deps.len(), 1);
            assert_eq!(deps["drawing"]["features"].as_array().unwrap().len(), 2);
            assert_eq!(aliases.contains("as r#graphics"), name == "graphics");
        }
    }

    #[test]
    fn native_import_rejects_conflicting_host_source() {
        let mut host = String::from("[dependencies]\ndrawing={path='.'}\n");
        let deps = toml::from_str("drawing={package='drawing',path='..'}").unwrap();
        assert!(
            merge_native(&mut host, deps)
                .unwrap_err()
                .to_string()
                .contains("different host source")
        );
    }
}
