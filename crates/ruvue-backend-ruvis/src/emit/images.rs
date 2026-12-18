//! Resolve image identifiers before generating the host. Runtime names are
//! matched against a finite table, never joined to arbitrary filesystem paths.
use super::*;

use ruvue_compiler::ResourceKind;
#[derive(Serialize)]
pub(super) struct Source {
    pub(super) literal: Option<String>,
    #[serde(skip)]
    pub(super) paths: BTreeMap<String, (String, PathBuf)>,
    #[serde(skip)]
    entries: BTreeMap<String, (String, String)>,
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
        if kind.is_file() && ResourceKind::Image.accepts(&entry.path()) {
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
    literal: Option<&str>,
    resolver: &Resolver,
    inputs: &mut BTreeSet<PathBuf>,
) -> Result<Source, String> {
    let file = file.canonicalize().map_err(|e| e.to_string())?;
    let dir = file.parent().ok_or("Missing image base")?;
    let owner = resolver.package(&file)?;
    let mut result = Source {
        literal: literal.map(str::to_owned),
        entries: BTreeMap::new(),
        paths: BTreeMap::new(),
    };
    let mut add = |name: String| -> Result<(), String> {
        let path = resolver.resolve(dir, ResourceKind::Image, &name)?;
        let scope = resolver.package(&path)?;
        let id = format!("{}{}", scope.namespace, relative(&scope.root, &path)?);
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
        if !name.contains("://") || name.to_ascii_lowercase().starts_with("file:") {
            add(name.into())?;
        }
    } else {
        // Resolve every possible runtime key through the same package boundary.
        let mut names = BTreeSet::new();
        let mut files = vec![];
        list(&owner.root, dir, false, &mut files)?;
        for file in files {
            names.insert(format!("./{}", relative(dir, &file)?));
        }
        for (alias, base) in owner.directories() {
            if !base.is_dir() {
                continue;
            }
            let base = base.canonicalize().map_err(|e| e.to_string())?;
            let mut files = vec![];
            list(&owner.root, &base, base != owner.root, &mut files)?;
            for file in files {
                if std::ptr::eq(owner, resolver.package(&file)?) {
                    names.insert(format!("{alias}/{}", relative(&base, &file)?));
                }
            }
        }
        names.extend(resolver.public_names(owner, ResourceKind::Image));
        for name in names {
            add(name)?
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
