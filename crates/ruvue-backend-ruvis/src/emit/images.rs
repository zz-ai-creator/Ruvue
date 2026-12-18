//! Resolve image identifiers before generating the host. Runtime names are
//! matched against a finite table, never joined to arbitrary filesystem paths.
use super::*;

pub struct ImageScope {
    pub root: PathBuf,
    pub assets: PathBuf,
    pub namespace: String,
    pub mode: String,
}
pub type ImageResolver = std::sync::Arc<dyn Fn(&Path) -> Result<ImageScope, String> + Send + Sync>;

#[derive(Serialize)]
pub(super) struct Source {
    pub(super) literal: Option<String>,
    #[serde(skip)]
    pub(super) paths: BTreeMap<String, (String, PathBuf)>,
    #[serde(skip)]
    entries: BTreeMap<String, (String, String)>,
}
fn supported(path: &Path) -> bool {
    path.extension().and_then(|v| v.to_str()).is_some_and(|v| {
        matches!(
            v.to_ascii_lowercase().as_str(),
            "png" | "svg" | "jpg" | "jpeg" | "webp"
        )
    })
}
fn list(root: &Path, dir: &Path, recurse: bool, files: &mut Vec<PathBuf>) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let dir = dir.canonicalize().map_err(|e| e.to_string())?;
    if !dir.starts_with(root) {
        return Err("Image directory escapes package".into());
    }
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() && recurse {
            list(root, &entry.path(), true, files)?;
        }
        if kind.is_file() && supported(&entry.path()) {
            files.push(entry.path());
        }
    }
    Ok(())
}
fn relative(root: &Path, path: &Path) -> Result<String, String> {
    Ok(path
        .strip_prefix(root)
        .map_err(|_| "Image escapes package")?
        .to_str()
        .ok_or("Expected UTF-8 image path")?
        .replace('\\', "/"))
}
pub(super) fn source(
    file: &Path,
    entry: &Path,
    literal: Option<&str>,
    resolver: Option<&ImageResolver>,
    inputs: &mut BTreeSet<PathBuf>,
) -> Result<Source, String> {
    let file = file.canonicalize().map_err(|e| e.to_string())?;
    let dir = file.parent().ok_or("Missing image base")?;
    let scope = if let Some(resolve) = resolver {
        resolve(&file)?
    } else {
        let root = entry
            .canonicalize()
            .map_err(|e| e.to_string())?
            .parent()
            .unwrap()
            .to_owned();
        ImageScope {
            assets: root.join("assets"),
            root,
            namespace: String::new(),
            mode: "embed".into(),
        }
    };
    let mut result = Source {
        literal: literal.map(str::to_owned),
        entries: BTreeMap::new(),
        paths: BTreeMap::new(),
    };
    let mut add = |name: String, path: &Path| -> Result<(), String> {
        let path = path
            .canonicalize()
            .map_err(|_| format!("Missing image '{name}'"))?;
        if !path.is_file() || !supported(&path) {
            return Err(format!("Expected PNG, JPEG, WebP or SVG image '{name}'"));
        }
        let id = format!("{}{}", scope.namespace, relative(&scope.root, &path)?);
        if name.starts_with("@assets/") && !path.starts_with(&scope.assets) {
            return Err("Image escapes asset root".into());
        }
        let expr = if path.starts_with(&scope.assets) && scope.mode != "embed" {
            let key = format!(
                "{}@assets/{}",
                scope.namespace,
                relative(&scope.assets, &path)?
            );
            if scope.mode == "copy" {
                format!("ruvue_asset({key:?}).ok_or_else(||String::from(\"Missing copied image\"))")
            } else {
                format!("external_image({key:?})")
            }
        } else {
            format!("Ok(std::borrow::Cow::Borrowed(&include_bytes!({path:?})[..]))")
        };
        if !expr.starts_with("external_image(") {
            result
                .paths
                .insert(name.clone(), (id.clone(), path.clone()));
        }
        inputs.insert(path);
        result.entries.insert(name, (id, expr));
        Ok(())
    };
    if let Some(name) = literal {
        if name.is_empty() || name.contains(['\\', '\0']) {
            return Err("Expected an image source".into());
        }
        if let Some(rel) = name.strip_prefix("@assets/") {
            if rel.split('/').any(|p| matches!(p, "" | "." | "..")) {
                return Err("Invalid @assets image path".into());
            }
            add(name.into(), &scope.assets.join(rel))?;
        } else if name.starts_with("./") || name.starts_with("../") {
            add(name.into(), &dir.join(name))?;
        } else if !name.contains("://") || name.to_ascii_lowercase().starts_with("file:") {
            return Err("Use @assets/, a relative image path or a registered loader URL".into());
        }
    } else {
        let mut files = Vec::new();
        list(&scope.root, &scope.assets, true, &mut files)?;
        list(&scope.root, dir, false, &mut files)?;
        for path in files {
            if path.starts_with(&scope.assets) {
                add(
                    format!("@assets/{}", relative(&scope.assets, &path)?),
                    &path,
                )?;
            }
            if path.starts_with(dir) {
                add(format!("./{}", relative(dir, &path)?), &path)?;
            }
        }
    }
    Ok(result)
}

pub(super) fn spec(link: &Link, node: &StaticNode) -> String {
    let Some(image) = &link.image else {
        return "None".into();
    };
    let mut arms = String::new();
    for (name, (id, expr)) in &image.entries {
        write!(arms, "{name:?}=>Some(({id:?},||{expr})),").unwrap();
    }
    let styles = node
        .live_styles
        .iter()
        .map(|s| s.image_style())
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "Some(ImageSpec{{src:{:?},load:{:?},error:{:?},lookup:|s|match s{{{arms}_=>None}},styles:&[{styles}]}})",
        image.literal, link.load, link.error
    )
}
