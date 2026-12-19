//! Shared CLI host cache. Only marked hosts and their exact Cargo units are disposable.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    io,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default, Deserialize)]
struct Config {
    #[serde(default)]
    cache: Settings,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
struct Settings {
    directory: Option<PathBuf>,
    max_size: Option<String>,
    max_age: Option<String>,
    auto_prune: Option<bool>,
}
pub struct Cache {
    pub root: PathBuf,
    pub config: PathBuf,
    max_size: u64,
    max_age: u64,
    auto: bool,
}
fn quantity(s: &str, units: &[(&str, u64)]) -> Result<u64> {
    let s = s.trim().to_ascii_lowercase();
    for &(unit, factor) in units {
        if let Some(raw) = s.strip_suffix(unit)
            && let Ok(n) = raw.trim().parse::<u64>()
            && let Some(value) = n.checked_mul(factor)
        {
            return Ok(value);
        }
    }
    Err(format!("Invalid cache limit: {s}").into())
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn linked(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.is_symlink()
    }
}
fn regular_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !linked(&m))
}
fn directory(p: &Path) -> Result<()> {
    fs::create_dir_all(p)?;
    if !regular_dir(p) {
        return Err(format!("Unsafe cache directory {}", p.display()).into());
    }
    Ok(())
}
fn lock_file(p: &Path) -> Result<fs::File> {
    if fs::symlink_metadata(p).is_ok_and(|m| linked(&m) || !m.is_file()) {
        return Err("Invalid cache lock".into());
    }
    Ok(fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(p)?)
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    engine: String,
    release: bool,
    #[serde(default)]
    static_crt: bool,
    last_used: u64,
    #[serde(default)]
    mode: String,
    bytes: u64,
}
const MARK: &str = ".ruvue-host-v1.json";
fn valid_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn children(p: &Path) -> io::Result<Vec<PathBuf>> {
    if !regular_dir(p) {
        return Ok(vec![]);
    }
    fs::read_dir(p)?.map(|e| e.map(|f| f.path())).collect()
}
fn size(p: &Path) -> io::Result<u64> {
    let m = fs::symlink_metadata(p)?;
    if linked(&m) {
        return Ok(0);
    }
    if !m.is_dir() {
        return Ok(m.len());
    }
    children(p)?
        .iter()
        .try_fold(0u64, |n, f| Ok(n.saturating_add(size(f)?)))
}
impl Cache {
    pub fn load() -> Result<Self> {
        let home = env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let base = env::var_os(if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "XDG_CACHE_HOME"
        })
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".cache")))
        .unwrap_or(env::current_dir()?.join("target"))
        .join("Ruvue");
        let config = env::var_os("RUVUE_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|| base.join("config.toml"));
        let settings = match fs::read_to_string(&config) {
            Ok(s) => toml::from_str::<Config>(&s)?.cache,
            Err(e)
                if e.kind() == io::ErrorKind::NotFound && env::var_os("RUVUE_CONFIG").is_none() =>
            {
                Settings::default()
            }
            Err(e) => return Err(e.into()),
        };
        let root = env::var_os("RUVUE_CACHE_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                settings
                    .directory
                    .map(|p| config.parent().unwrap_or(Path::new(".")).join(p))
            })
            .unwrap_or(base);
        if root.as_os_str().is_empty() {
            return Err("Empty cache directory".into());
        }
        Ok(Self {
            root: env::current_dir()?.join(root),
            config,
            max_size: quantity(
                settings.max_size.as_deref().unwrap_or("10GB"),
                &[
                    ("gib", 1 << 30),
                    ("mib", 1 << 20),
                    ("gb", 1_000_000_000),
                    ("mb", 1_000_000),
                    ("kb", 1000),
                    ("b", 1),
                ],
            )?,
            max_age: quantity(
                settings.max_age.as_deref().unwrap_or("7d"),
                &[("d", 86400), ("h", 3600), ("m", 60), ("s", 1)],
            )?,
            auto: settings.auto_prune.unwrap_or(true),
        })
    }
    pub fn target(&self, engine: &str) -> PathBuf {
        if engine == "v8" {
            if let Some(path) = env::var_os("RUVUE_V8_TARGET_DIR") {
                return PathBuf::from(path);
            }
            // rusty_v8 creates gn_root with symlink_dir across drives. On
            // Windows this can require privileges that CLI builds should not need.
            #[cfg(windows)]
            {
                let cargo = env::var_os("CARGO_HOME").map(PathBuf::from);
                let registry = cargo
                    .clone()
                    .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from));
                if let Some(registry) = registry
                    && registry.components().next() != self.root.components().next()
                {
                    // Cargo injects CARGO_HOME for child commands even when it
                    // is the default. Use the same pool for direct invocations.
                    if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from)
                        && local.components().next() == registry.components().next()
                    {
                        return local.join("Ruvue/v8-cargo");
                    }
                    if let Some(home) = cargo {
                        return home.join("ruvue-v8-target");
                    }
                    return registry.join(".cargo/ruvue-v8-target");
                }
            }
            return self.root.join("v8-cargo");
        }
        self.root.join("ruvis/cargo")
    }
    pub fn host(&self, id: &str) -> PathBuf {
        self.root.join("hosts").join(id)
    }
    fn lock(&self) -> Result<fs::File> {
        directory(&self.root)?;
        directory(&self.root.join("hosts"))?;
        lock_file(&self.root.join(".ruvue-cache.lock"))
    }
    pub fn lease(&self, id: &str) -> Result<fs::File> {
        let lock = self.lock()?;
        if self.auto && lock.try_lock().is_ok() {
            if let Err(e) = self.sweep(false, false, Some(id)) {
                eprintln!("Cache maintenance skipped: {e}")
            }
            lock.unlock()?;
        }
        lock.lock_shared()?;
        Ok(lock)
    }
    pub fn open(&self, id: &str) -> Result<fs::File> {
        let host = self.host(id);
        directory(&host)?;
        let file = lock_file(&host.join("build.lock"))?;
        file.lock()?;
        Ok(file)
    }
    pub fn record(
        &self,
        id: &str,
        engine: &str,
        release: bool,
        static_crt: bool,
        mode: &str,
        extra: u64,
    ) -> Result<()> {
        let host = self.host(id);
        let entry = Entry {
            id: id.into(),
            engine: engine.into(),
            release,
            static_crt,
            last_used: now(),
            mode: mode.to_owned(),
            bytes: size(&host)?
                .saturating_sub(fs::metadata(host.join(MARK)).map_or(0, |m| m.len()))
                .saturating_add(extra),
        };
        fs::write(host.join(MARK), serde_json::to_vec(&entry)?)?;
        Ok(())
    }
    fn entries(&self) -> Result<Vec<Entry>> {
        let mut all = Vec::new();
        for dir in children(&self.root.join("hosts"))? {
            if !regular_dir(&dir) {
                continue;
            }
            let p = dir.join(MARK);
            if fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && !linked(&m) && m.len() < 4096)
                && let Ok(bytes) = fs::read(p)
                && let Ok(e) = serde_json::from_slice::<Entry>(&bytes)
                && valid_id(&e.id)
                && dir == self.host(&e.id)
                && matches!(e.engine.as_str(), "quickjs" | "v8" | "native")
            {
                all.push(e)
            }
        }
        all.sort_by_key(|e| e.last_used);
        Ok(all)
    }
    fn sweep(&self, clean: bool, dry: bool, keep: Option<&str>) -> Result<Value> {
        let entries = self.entries()?;
        let mut total = entries.iter().fold(0u64, |s, e| s.saturating_add(e.bytes));
        let before = total;
        let mut selected = vec![];
        let mut skipped = vec![];
        for e in entries {
            if keep == Some(&e.id)
                || (!clean
                    && now().saturating_sub(e.last_used) < self.max_age
                    && total <= self.max_size)
            {
                continue;
            }
            if let Err(err) = self.evict(&e, dry) {
                skipped.push(json!({"id":e.id,"reason":err.to_string()}));
                continue;
            }
            total = total.saturating_sub(e.bytes);
            selected.push(e.id);
        }
        Ok(
            json!({"dryRun":dry,"selected":selected,"skipped":skipped,"selectedBytes":before-total,"remainingBytes":total}),
        )
    }
    fn evict(&self, e: &Entry, dry: bool) -> Result<()> {
        let host = self.host(&e.id);
        check_tree(&host)?;
        let guard = fs::File::open(host.join("build.lock"))?;
        guard.try_lock()?;
        let name = format!("ruvue-{}", e.id);
        let manifest = fs::read_to_string(host.join("Cargo.toml"))?;
        if !manifest.starts_with(&format!("[workspace]\n[package]\nname=\"{name}\"\n")) {
            return Err("Unrecognized host".into());
        }
        let target = self.target(&e.engine);
        let target = if e.static_crt {
            let crt = target.join("static-crt");
            if regular_dir(&crt) {
                crt.join(crate::project::crt_target()?)
            } else {
                crt
            }
        } else {
            target
        };
        let profile = target.join(if e.release { "release" } else { "debug" });
        let mut paths = vec![];
        // Never sweep arbitrary Cargo projects or a separately configured external target.
        if regular_dir(&target)
            && regular_dir(&profile)
            && !(e.engine == "v8" && env::var_os("RUVUE_V8_TARGET_DIR").is_some())
            && (e.engine == "v8" || regular_dir(&self.root.join("ruvis")))
        {
            paths = units(&profile, &name)?;
        }
        for p in children(&host)? {
            let f = p.file_name().unwrap().to_string_lossy();
            if !matches!(
                f.as_ref(),
                MARK | "build.lock"
                    | "Cargo.toml"
                    | "Cargo.lock"
                    | "main.rs"
                    | "app.exe"
                    | "app"
                    | ".linked"
                    | "LICENSE-Ruvue.txt"
                    | "LICENSE-Ruvis.txt"
                    | "resources.json"
                    | "libEGL.dll"
                    | "libGLESv2.dll"
                    | "assets"
            ) {
                return Err("Unrecognized file in host directory".into());
            }
            if f == "assets" {
                for asset in children(&p)? {
                    let key = asset.file_name().unwrap().to_string_lossy();
                    if !asset.is_file()
                        || key.len() != 64
                        || !key.bytes().all(|x| x.is_ascii_hexdigit())
                    {
                        return Err("Unknown asset file".into());
                    }
                }
            } else if !p.is_file() {
                return Err("Invalid host entry".into());
            }
        }
        paths.push(host);
        for p in &paths {
            if p != &self.host(&e.id) {
                check_tree(p)?;
            }
        }
        drop(guard);
        if !dry {
            for p in paths {
                if p.is_dir() {
                    fs::remove_dir_all(p)?
                } else {
                    fs::remove_file(p)?
                }
            }
        }
        Ok(())
    }
}
fn units(profile: &Path, name: &str) -> Result<Vec<PathBuf>> {
    let mut paths = vec![];
    let rust = name.replace('-', "_");
    for leaf in [
        format!("{name}{}", env::consts::EXE_SUFFIX),
        format!("{name}.d"),
        format!("{rust}.pdb"),
        format!("{name}.pdb"),
    ] {
        let path = profile.join(leaf);
        if path.is_file() {
            paths.push(path)
        }
    }
    let build = profile.join("build");
    if regular_dir(&build) && regular_dir(&build.join(name)) {
        paths.push(build.join(name))
    }
    for sub in ["deps", ".fingerprint", "incremental"] {
        for p in children(&profile.join(sub))? {
            let f = p.file_name().unwrap().to_string_lossy();
            let suffix = f
                .strip_prefix(&format!("{rust}-"))
                .or_else(|| f.strip_prefix(&format!("{name}-")));
            if suffix.is_some_and(|s| {
                let tag = s.split('.').next().unwrap_or_default();
                if sub == "incremental" {
                    tag.len() == 13 && tag.bytes().all(|x| x.is_ascii_alphanumeric())
                } else {
                    tag.len() == 16 && tag.bytes().all(|x| x.is_ascii_hexdigit())
                }
            }) {
                paths.push(p)
            }
        }
    }

    Ok(paths)
}
fn check_tree(p: &Path) -> Result<()> {
    let m = fs::symlink_metadata(p)?;
    if linked(&m) {
        return Err("Linked cache entry".into());
    }
    if m.is_dir() {
        for file in children(p)? {
            check_tree(&file)?
        }
    }
    #[cfg(windows)]
    if m.is_file() && p.extension().is_some_and(|e| e == "exe") {
        fs::OpenOptions::new().write(true).open(p)?;
    }
    Ok(())
}
pub fn command(args: &[String]) -> Result<Value> {
    let cache = Cache::load()?;
    let cmd = args.get(1).map(String::as_str).unwrap_or("info");
    let legacy = args.iter().any(|s| s == "--legacy");
    if legacy && cmd != "prune" {
        return Err(USAGE.into());
    }
    let dry = args.iter().any(|x| x == "--dry-run");
    if args
        .iter()
        .skip(2)
        .any(|x| x != "--json" && x != "--dry-run" && x != "--legacy")
    {
        return Err(USAGE.into());
    }
    let lock = cache.lock()?;
    let mut result = match cmd {
        "info" | "list" => {
            lock.lock_shared()?;
            let entries = cache.entries()?;
            let bytes = entries.iter().fold(0u64, |s, e| s.saturating_add(e.bytes));
            let mut v = json!({"count":entries.len(),"managedBytes":bytes,"maxBytes":cache.max_size,"maxAgeSeconds":cache.max_age,"autoPrune":cache.auto,"config":cache.config,"cargo":cache.target("native"),"v8":cache.target("v8")});
            if cmd == "list" {
                v["entries"] = json!(entries)
            } else {
                v["logicalBytes"] = size(&cache.root)?.into()
            }
            v
        }
        "clean" | "prune" => {
            lock.try_lock()
                .map_err(|_| "Cache busy, retry when active applications exit")?;
            if legacy {
                legacy_v8(&cache.root, dry)?
            } else {
                cache.sweep(cmd == "clean", dry, None)?
            }
        }
        _ => return Err(USAGE.into()),
    };
    result["directory"] = json!(cache.root);
    Ok(result)
}

// Older Windows V8 hosts predate the index. Require both the Cargo unit identity
// and a matching generated host in its dep-info. Never delete the source host.
fn legacy_v8(root: &Path, dry: bool) -> Result<Value> {
    let target = root.join("v8-cargo");
    if !regular_dir(&target) {
        return Err("No legacy V8 cache under this root".into());
    }
    let mut locks = vec![];
    let mut selected = vec![];
    let mut skipped = vec![];
    let mut bytes = 0u64;
    for profile in ["debug", "release"] {
        let dir = target.join(profile);
        if !regular_dir(&dir) {
            continue;
        }
        for name in [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"] {
            let p = dir.join(name);
            if p.is_file() {
                let file = fs::OpenOptions::new().read(true).write(true).open(p)?;
                file.try_lock().map_err(|_| "Cargo is using the V8 cache")?;
                locks.push(file);
            }
        }
    }
    for profile in ["debug", "release"] {
        let dir = target.join(profile);
        for dep in children(&dir)? {
            let Some(name) = dep.file_stem().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(id) = name.strip_prefix("ruvue-") else {
                continue;
            };
            if id.len() != 16
                || !id.bytes().all(|x| x.is_ascii_hexdigit())
                || dep.extension().is_none_or(|s| s != "d")
            {
                continue;
            }
            // Older CLIs have no shared session lease. A recent dep-info stamp
            // also protects the gap between successive commands in a test run.
            if !dep
                .metadata()?
                .modified()?
                .elapsed()
                .is_ok_and(|age| age.as_secs() >= 600)
            {
                skipped.push(name.to_owned());
                continue;
            }
            let source = fs::read_to_string(&dep)?.replace('\\', "/");
            let proof = format!("-v8-{id}/main.rs");
            if !source.lines().next().is_some_and(|line| {
                line.contains(&format!("/{name}{}: ", env::consts::EXE_SUFFIX))
                    && line.split("/ruvis-").skip(1).any(|tail| {
                        ["app-", "preview-", "probe-"]
                            .iter()
                            .any(|m| tail.starts_with(m))
                            && tail.contains(&proof)
                    })
            }) {
                skipped.push(name.to_owned());
                continue;
            }
            let paths = units(&dir, name)?;
            if paths.iter().any(|p| check_tree(p).is_err()) {
                skipped.push(name.to_owned());
                continue;
            }
            for p in &paths {
                // Top-level Cargo outputs are also linked from build or deps.
                if p.parent() == Some(dir.as_path()) || p.starts_with(dir.join("incremental")) {
                    bytes += size(p)?;
                }
            }
            selected.push(format!("{profile}/{name}"));
            if !dry {
                for p in paths {
                    if p.is_dir() {
                        fs::remove_dir_all(p)?
                    } else {
                        fs::remove_file(p)?
                    }
                }
            }
        }
    }
    Ok(
        json!({"legacy":true,"dryRun":dry,"selected":selected,"skipped":skipped,"estimatedBytes":bytes}),
    )
}
