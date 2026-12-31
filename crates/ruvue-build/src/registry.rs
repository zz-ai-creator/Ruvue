//! Cargo exposes links metadata only to direct dependents. Preserve that boundary
//! by passing each library's children underneath its own descriptor.
use super::*;
use project::{Package, Project};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Node {
    root: PathBuf,
    version: String,
    children: Vec<Node>,
}

fn direct() -> Result<Vec<Node>> {
    let mut nodes = Vec::new();
    for (key, path) in env::vars_os() {
        let Some(prefix) = key
            .to_str()
            .and_then(|v| v.strip_suffix("_RUVUE_ROOT"))
            .filter(|v| v.starts_with("DEP_"))
        else {
            continue;
        };
        let children = match env::var_os(format!("{prefix}_RUVUE_DEPS")) {
            Some(file) => {
                watch(Path::new(&file))?;
                serde_json::from_slice(&fs::read(file)?)?
            }
            None => Vec::new(),
        };
        nodes.push(Node {
            root: PathBuf::from(path).canonicalize()?,
            version: env::var(format!("{prefix}_RUVUE_VERSION"))?,
            children,
        });
    }
    nodes.sort_by(|a, b| a.root.cmp(&b.root));
    Ok(nodes)
}

fn manifest(root: &Path) -> Result<toml::Value> {
    let path = root.join("Cargo.toml");
    watch(&path)?;
    Ok(toml::from_str(&fs::read_to_string(path)?)?)
}
fn aliases(root: &Path, data: &toml::Value) -> Result<BTreeMap<String, String>> {
    let mut names = BTreeMap::new();
    let mut inherited = None;
    for (key, dep) in data
        .get("dependencies")
        .and_then(|d| d.as_table())
        .into_iter()
        .flatten()
    {
        let mut name = dep.get("package").and_then(|p| p.as_str());
        if dep.get("workspace").and_then(|f| f.as_bool()) == Some(true) {
            if inherited.is_none() {
                for parent in root.ancestors() {
                    if parent.join("Cargo.toml").is_file() {
                        let ws = manifest(parent)?;
                        if let Some(deps) = ws.get("workspace").and_then(|w| w.get("dependencies"))
                        {
                            inherited = Some(deps.clone());
                            break;
                        }
                    }
                }
            }
            name = inherited
                .as_ref()
                .and_then(|w| w.get(key))
                .and_then(|v| v.get("package"))
                .and_then(|v| v.as_str());
        }
        names.insert(name.unwrap_or(key).to_owned(), key.clone());
    }
    Ok(names)
}

fn register(node: &Node, packages: &mut BTreeMap<String, Package>) -> Result<String> {
    let id = path_text(&node.root)?.to_string();
    if packages.contains_key(&id) {
        return Ok(id);
    }
    let data = manifest(&node.root)?;
    let mut pkg = project::load_package(&json!({
        "manifest_path":node.root.join("Cargo.toml"),
        "version":node.version,"name":data["package"]["name"],
        "metadata":data["package"].get("metadata")
    }))?;
    let names = aliases(&node.root, &data)?;
    for child in &node.children {
        let child_id = register(child, packages)?;
        let component = &packages[&child_id];
        let name = &component.name;
        let alias = names
            .get(name)
            .ok_or_else(|| format!("Declare {name} in [dependencies] of {}", pkg.name))?;
        if pkg.dependencies.insert(alias.clone(), child_id).is_some() {
            return Err(format!("Ambiguous component dependency {alias}").into());
        }
        let rust_name = if alias == name {
            manifest(&child.root)?
                .get("lib")
                .and_then(|l| l.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or(name)
                .to_owned()
        } else {
            alias.clone()
        };
        pkg.rust_names
            .insert(alias.clone(), rust_name.replace('-', "_"));
    }
    packages.insert(id.clone(), pkg);
    Ok(id)
}
fn current() -> Result<Node> {
    Ok(Node {
        root: PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).canonicalize()?,
        version: env::var("CARGO_PKG_VERSION")?,
        children: direct()?,
    })
}
fn graph(node: &Node) -> Result<Project> {
    let mut packages = BTreeMap::new();
    let id = register(node, &mut packages)?;
    project::link_exports(&mut packages)?;
    Ok(Project {
        id,
        packages: Arc::new(packages),
        workspace: node.root.clone(),
        target: env::var("OUT_DIR")?.into(),
    })
}
pub(super) fn application() -> Result<Project> {
    graph(&current()?)
}

pub(super) fn imports(pkg: &Package) -> String {
    pkg.rust_names
        .values()
        .map(|name| format!("use r#{name} as _;\n"))
        .collect()
}

pub(super) fn export() -> Result<()> {
    let node = current()?;
    let project = graph(&node)?;
    if env::var_os("CARGO_MANIFEST_LINKS").is_none() {
        return Err("Component packages require package.links".into());
    }
    let pkg = project.package();
    if pkg.exports.is_empty()
        && pkg.config.styles.is_empty()
        && pkg.config.images.is_empty()
        && pkg.config.fonts.is_empty()
    {
        return Err("Missing public component exports".into());
    }
    for file in project.inputs() {
        watch(&file)?;
    }
    let mut seen = project.validate_resources()?;
    let views = if pkg.exports.is_empty() {
        String::new()
    } else {
        library_source(&project, &mut seen)?
    };
    let native = bindings::library(&project, &seen)?;
    for file in seen {
        watch(&file)?;
    }
    output(
        "ruvue_imports.rs",
        (imports(pkg) + &native + &views).as_bytes(),
    )?;
    let file = output("ruvue_deps.json", &serde_json::to_vec(&node.children)?)?;
    println!("cargo::metadata=ruvue_root={}", path_text(&node.root)?);
    println!("cargo::metadata=ruvue_version={}", node.version);
    println!("cargo::metadata=ruvue_deps={}", path_text(&file)?);
    Ok(())
}
