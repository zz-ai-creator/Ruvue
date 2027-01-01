//! CLI-only reuse. Cargo build scripts still track their own complete input set.
use super::*;
use ruvue_backend_ruvis::LibraryPart;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    files: BTreeMap<PathBuf, [u8; 32]>,
    part: LibraryPart,
    getter: Option<(PathBuf, String, String)>,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Cache {
    context: Vec<u8>,
    entries: BTreeMap<String, Entry>,
}

fn read(path: &Path) -> Option<Cache> {
    let bytes = fs::read(path).ok()?;
    let (checksum, body) = bytes.split_at_checked(32)?;
    if checksum != &Sha256::digest(body)[..] {
        return None;
    }
    serde_json::from_slice(body).ok()
}

fn redirected(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            // FILE_ATTRIBUTE_REPARSE_POINT
            return true;
        }
    }
    metadata.is_symlink()
}

fn snapshot(dir: &Path, files: &mut BTreeMap<PathBuf, [u8; 32]>) -> Result<bool> {
    if redirected(&fs::symlink_metadata(dir)?) {
        return Ok(false);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;
        if redirected(&meta) {
            return Ok(false);
        }
        if meta.is_dir() {
            if !snapshot(&path, files)? {
                return Ok(false);
            }
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                ["rv", "css", "vue", "ruvue"]
                    .iter()
                    .any(|v| ext.eq_ignore_ascii_case(v))
            })
        {
            files.insert(path.clone(), hash(&path)?);
        }
    }
    Ok(true)
}

fn hash(file: &Path) -> Result<[u8; 32]> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(file)?, &mut hash)?;
    Ok(hash.finalize().into())
}

pub(super) fn generate(project: &project::Project) -> Result<(String, usize, Value)> {
    let package = project.package();
    let path = package.root.join("target/ruvue/exports.cache");
    let mut key = Sha256::new();
    key.update(hash(&env::current_exe()?)?);
    // The CLI batch can shrink to a single affected consumer on the next edit.
    // Use the same dependency closure as Project::resolver, excluding sibling roots.
    key.update(project.id.as_bytes());
    for id in project.reachable() {
        let pkg = &project.packages[id];
        key.update(serde_json::to_vec(&(id, pkg, &pkg.rust_names))?);
    }
    let mut initial = BTreeMap::new();
    let src = package.root.join("src");
    if !src.is_dir() || !snapshot(&src, &mut initial)? {
        let code = super::library_source(project, &mut BTreeSet::new())?;
        return indexed(code, 0, BTreeMap::new(), Vec::new());
    }
    // Additions and removals can change which local import resolves.
    key.update(serde_json::to_vec(&initial.keys().collect::<Vec<_>>())?);
    for file in project.inputs() {
        if file.is_file() {
            key.update(hash(&file)?);
        }
    }
    let context = key.finalize().to_vec();
    let mut cache = read(&path)
        .filter(|c| c.context == context)
        .unwrap_or_default();
    cache.context = context;
    let mut parts = BTreeMap::new();
    let resolver = project.resolver();
    let mut reused = 0;
    for (name, file) in &package.exports {
        if !ruvue_compiler::rust::valid_marker(name) {
            return Err(format!("Invalid Rust component name {name}").into());
        }
        if let Some(e) = cache.entries.get(name)
            && e.files.contains_key(file)
            && e.files.iter().all(|(p, h)| initial.get(p) == Some(h))
        {
            reused += 1;
            continue;
        }
        cache.entries.remove(name);
        let mut seen = BTreeSet::new();
        let module = project.export_module(file, &mut seen, &resolver)?;
        let part = LibraryPart::new(&module);
        // load_library records transitive component paths and stylesheet inputs.
        // Reject external scripts, redirected paths and incomplete local closures.
        if module
            .declarations()
            .all(|m| m.external.is_none() && m.library.is_empty() && seen.contains(&m.path))
            && seen
                .iter()
                .all(|p| initial.contains_key(p) && p.canonicalize().as_ref().ok() == Some(p))
        {
            let files = seen
                .into_iter()
                .map(|p| Ok((p.clone(), initial[&p])))
                .collect::<Result<_>>()?;
            let getter = module
                .getter_contract(&fs::read_to_string(file)?)
                .map(|digest| (file.clone(), digest, module.factory.clone()));
            cache.entries.insert(
                name.clone(),
                Entry {
                    files,
                    part,
                    getter,
                },
            );
        } else {
            parts.insert(name.clone(), part);
        }
    }
    if package.exports.is_empty() {
        return Err("No Rust or static component exports".into());
    }
    let mut final_files = BTreeMap::new();
    if !snapshot(&src, &mut final_files)? || initial != final_files {
        return Err("Component changed during prepare, retry".into());
    }
    if reused != cache.entries.len() {
        let mut bytes = vec![0; 32];
        serde_json::to_writer(&mut bytes, &cache)?;
        let digest = Sha256::digest(&bytes[32..]);
        bytes[..32].copy_from_slice(&digest);
        fs::create_dir_all(path.parent().unwrap())?;
        let _ = fs::write(path, bytes);
    }
    let getters: Vec<_> = cache
        .entries
        .values()
        .filter_map(|e| e.getter.clone())
        .collect();
    parts.extend(cache.entries.into_iter().map(|(n, e)| (n, e.part)));
    let (code, ranges) = LibraryPart::indexed(&parts);
    indexed(code, reused, ranges, getters)
}

fn indexed(
    code: String,
    reused: usize,
    ranges: BTreeMap<String, (usize, usize)>,
    getters: Vec<(PathBuf, String, String)>,
) -> Result<(String, usize, Value)> {
    let digest = format!("{:x}", Sha256::digest(code.as_bytes()));
    Ok((
        code,
        reused,
        json!({"ranges":ranges,"getters":getters,"sha256":digest}),
    ))
}
