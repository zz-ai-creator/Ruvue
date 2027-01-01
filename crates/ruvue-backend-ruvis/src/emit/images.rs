//! Resolve image identifiers before generating the host. Runtime names are
//! matched against a finite table, never joined to arbitrary filesystem paths.
use super::*;

use ruvue_compiler::ResourceKind;
#[derive(Serialize, PartialEq)]
pub(super) struct Source {
    pub(super) literal: Option<String>,
    #[serde(skip)]
    pub(super) paths: BTreeMap<String, (String, Option<PathBuf>)>,
    #[serde(skip)]
    entries: BTreeMap<String, (String, String)>,
}
impl Source {
    pub(super) fn merge(&mut self, other: Self) -> Result<(), String> {
        if other.paths.iter().any(|(name, path)| {
            self.paths
                .get(name)
                .is_some_and(|existing| existing != path)
        }) {
            return Err("Ambiguous CSS resource from multiple declaring files".into());
        }
        self.literal = None;
        self.paths.extend(other.paths);
        self.entries.extend(other.entries);
        Ok(())
    }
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
        let id = scope.resource_key(&path)?;
        let packaged = path.starts_with(&scope.assets);
        let external = packaged && scope.mode == "external";
        let expr = if packaged && scope.mode != "embed" {
            let key = &id;
            if scope.mode == "copy" {
                format!("ruvue_asset({key:?}).ok_or_else(||String::from(\"Missing copied image\"))")
            } else {
                format!("ruvue_runtime::images::external_image({key:?},_cancelled)")
            }
        } else {
            format!("Ok(std::borrow::Cow::Borrowed(&include_bytes!({path:?})[..]))")
        };
        inputs.insert(path.clone());
        result
            .paths
            .insert(name.clone(), (id.clone(), (!external).then_some(path)));
        result.entries.insert(name, (id, expr));
        Ok(())
    };
    if let Some(name) = literal {
        if name.is_empty() || name.contains(['\\', '\0']) {
            return Err("Expected an image source".into());
        }
        if let ruvue_compiler::Resource::Package(key) = ruvue_compiler::resolve_resource(name)? {
            add(key.into_owned())?;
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

pub(super) fn spec(source: Option<&Source>, node: &StaticNode) -> String {
    let Some(image) = source else {
        return "None".into();
    };
    let mut arms = String::new();
    for (name, (id, expr)) in &image.entries {
        let external = image.paths[name].1.is_none();
        write!(
            arms,
            "{name:?}=>Some(({id:?},{external},|_cancelled|{expr})),"
        )
        .unwrap();
    }
    let styles = node
        .live_styles
        .iter()
        .map(|s| s.image_style())
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "Some(ImageSpec{{src:{:?},lookup:|s|match s{{{arms}_=>None}},styles:&[{styles}]}})",
        image.literal
    )
}

pub(super) fn font(
    file: &Path,
    url: &str,
    resolver: &Resolver,
    inputs: &mut BTreeSet<PathBuf>,
) -> Result<ruvue_view::binary::FontFile, String> {
    let (key, path, copy) = match ruvue_compiler::resolve_resource(url)? {
        ruvue_compiler::Resource::External(url) => (url.into_owned(), None, false),
        ruvue_compiler::Resource::Package(name) => {
            let dir = file.parent().ok_or("Missing font base")?;
            let name = if !name.contains('/') {
                format!("./{name}").into()
            } else {
                name
            };
            let path = resolver.resolve(dir, ResourceKind::Font, &name)?;
            let owner = resolver.package(&path)?;
            let key = owner.resource_key(&path)?;
            let asset = path.starts_with(&owner.assets);
            let external = asset && owner.mode == "external";
            if !external && path.metadata().map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
                return Err("Font exceeds 16 MiB".into());
            }
            inputs.insert(path.clone());
            (
                key,
                (!external).then_some(path.to_str().ok_or("Expected UTF-8 font path")?.to_owned()),
                asset && owner.mode == "copy",
            )
        }
    };
    Ok(ruvue_view::binary::FontFile { key, path, copy })
}
pub(super) fn font_specs(fonts: &[ruvue_view::binary::FontSource]) -> String {
    let mut out = String::from("&[");
    for font in fonts {
        write!(
            out,
            "FontSpec{{family:{:?},alias:{:?},files:&[",
            font.family,
            font.alias()
        )
        .unwrap();
        for font in &font.files {
            let key = &font.key;
            let load = match &font.path {
                None => format!("ruvue_runtime::resources::external_font({key:?},_cancelled)"),
                Some(_) if font.copy => {
                    format!(
                        "ruvue_asset({key:?}).ok_or_else(||String::from(\"Missing copied font\"))"
                    )
                }
                Some(file) => {
                    format!("Ok(std::borrow::Cow::Borrowed(&include_bytes!({file:?})[..]))")
                }
            };
            write!(out, "({key:?},{},|_cancelled|{load}),", font.path.is_none()).unwrap();
        }
        out.push_str("]},");
    }
    out.push(']');
    out
}
