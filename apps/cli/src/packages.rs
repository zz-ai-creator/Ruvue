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

trait Commands {
    fn inspect_export(&self, tag: &str) -> Result<Value>;
    fn execute(&self, base: &Options) -> Result<Value>;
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
        let api = ruvue_compiler::compile(&src, file.parent().unwrap())
            .map_err(|e| format!("{}: {}", file.display(), e.message))?
            .public_api();
        Ok(
            json!({"name":name,"package":package.name,"version":package.version,"specifier":alias,"source":file,"api":api}),
        )
    }
    fn execute(&self, base: &Options) -> Result<Value> {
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
            let mut data = json!({"project":self.info()?,"library":true});
            if o.command == "context" {
                data["capabilities"] = ruvis::capabilities();
                data["registered"] = json!(ruvis::TAGS);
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
pub fn dispatch(mut o: Options) -> Result<Value> {
    if matches!(o.command.as_str(), "new" | "init") {
        return project::create_ruvis(&o.entry, o.command == "init", o.git.as_deref());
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
    if o.command == "inspect" && !matches!(o.tag.as_deref(), Some("project" | "assets")) {
        return ruvis::execute(&o);
    }
    if matches!(o.command.as_str(), "metadata" | "task" | "inspect") {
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
