//! Private debug CLI input. Fixtures share a fixed build configuration within a batch.
//! Only the scenario, theme and document may vary. No application is run here.
use super::*;
use std::{collections::BTreeMap, time::Instant};

// Verification restores only attested pooled executables. Recompute the final
// source and resolve dependencies on this runner before accepting any of them.
pub(super) fn restored(host: &Path, hash: &str) -> Option<PathBuf> {
    let root = PathBuf::from(env::var_os("RUVUE_VERIFIED_POOL")?);
    let index = fs::read(root.join(format!("{hash}.json"))).ok()?;
    let expected: BTreeMap<String, String> = serde_json::from_slice(&index).ok()?;
    let matches = |name: &str, file: PathBuf| {
        let data = fs::read(file).ok()?;
        (expected.get(name)? == &format!("{:x}", Sha256::digest(data))).then_some(())
    };
    for name in ["main.rs", "Cargo.toml"] {
        matches(name, host.join(name))?;
    }
    let api = host.join("ruvue_api.rs");
    if api.exists() || expected.contains_key("ruvue_api.rs") {
        matches("ruvue_api.rs", api)?;
    }
    let binary = root.join(format!("{hash}.exe"));
    matches("exe", binary.clone())?;
    #[cfg(windows)]
    matches("icudtl.dat", root.join("icudtl.dat"))?;
    let lock = host.join("Cargo.lock");
    if !lock.exists() {
        let status = Command::new("cargo")
            .args(["generate-lockfile", "--manifest-path"])
            .arg(host.join("Cargo.toml"))
            .status()
            .ok()?;
        if !status.success() {
            return None;
        }
    }
    matches("Cargo.lock", lock)?;
    Some(binary)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    id: String,
    files: Vec<PathBuf>,
    scenario: PathBuf,
    theme: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Target {
    #[default]
    View,
    Rust,
    Static,
    Script,
}

// A module's catalog includes its canonical path. Reuse one *empty* slot
// across fixtures instead of rewriting the catalog or weakening its checks.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    slot: PathBuf,
    cases: Vec<Fixture>,
    #[serde(default)]
    target: Target,
}

struct Stage<'a>(&'a PathBuf, Vec<PathBuf>);

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        for file in &self.1 {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(self.0);
    }
}

#[derive(Default)]
pub(super) struct OfflinePool {
    pub(super) target: Target,
    remaining: usize,
    modules: String,
    arms: String,
    hosts: BTreeMap<(String, [u8; 32]), Value>,
}

impl OfflinePool {
    // Compile each unmodified generated entry in its own module. The child
    // process selects an index, never a user-supplied Rust identifier.
    pub(super) fn prepare_generated(
        &mut self,
        o: &Options,
        renderer: &ruvue_build::Renderer,
        program: &Program,
        code: &str,
    ) -> Result<Value> {
        let engine = if self.target == Target::Script {
            "quickjs"
        } else {
            "native"
        };
        // Renderer specialization edits unique sections in one generated host.
        // Assemble each module before joining so every fixture gets all hooks.
        let code = renderer.features.assemble(code);
        self.remaining -= 1;
        let index = self.remaining;
        writeln!(
            self.modules,
            "mod case_{index} {{
{code}
pub(super) fn launch() {{ main() }}
}}"
        )?;
        writeln!(self.arms, "Ok(\"{index}\") => case_{index}::launch(),")?;
        if index == 0 {
            let code = format!("{}
fn main() {{ match std::env::var(\"RUVUE_STATIC_CASE\").as_deref() {{ {} _ => panic!(\"Invalid static case\") }} }}",self.modules,self.arms);
            let start = Instant::now();
            let (artifact, _) = build(
                o,
                renderer,
                engine,
                &code,
                true,
                false,
                &[],
                Some(program),
                HostSource::AssembledModules,
            )?;
            let built = artifact.ok_or("Missing generated test host")?;
            self.hosts.insert(
                (engine.into(), Sha256::digest(code.as_bytes()).into()),
                json!({"executable":built.binary,"cache":built.cache_info,
                "buildUs":start.elapsed().as_micros(),"rebuilt":built.rebuilt}),
            );
        }
        Ok(json!({"index":index,"options":o.preview}))
    }

    pub(super) fn prepare(
        &mut self,
        o: &Options,
        renderer: &ruvue_build::Renderer,
        engine: &str,
        code: &str,
        rust: Option<&Program>,
        view: &[u8],
    ) -> Result<Value> {
        let key = (engine.to_owned(), Sha256::digest(code.as_bytes()).into());
        if let std::collections::btree_map::Entry::Vacant(slot) = self.hosts.entry(key.clone()) {
            let start = Instant::now();
            let (artifact, _) = build(
                o,
                renderer,
                engine,
                code,
                true,
                false,
                &[],
                rust,
                HostSource::Pooled,
            )?;
            let built = artifact.ok_or("Missing offline artifact")?;
            let host = built.fingerprint.ok_or("Missing offline seal")?;
            slot.insert(
                json!({"host":host, "executable":built.binary, "cache":built.cache_info,
                "buildUs":start.elapsed().as_micros(),"rebuilt":built.rebuilt}),
            );
        }
        Ok(json!({"host":self.hosts[&key]["host"],"options":o.preview,
                  "view":serde_json::from_slice::<Value>(view)?}))
    }
}

pub(crate) fn prepare_offline() -> Result<Value> {
    let engine = env::var("RUVUE_PREPARE_OFFLINE")?;
    let Request {
        slot,
        cases: fixtures,
        target,
    } = serde_json::from_reader(std::io::stdin().lock())?;
    let selection = if target == Target::View {
        "required"
    } else {
        "off"
    };
    if env::var("RUVUE_DEV_HOST").as_deref() != Ok(selection)
        || env::var_os("RUVUE_OUTPUT_DIR").is_some()
    {
        return Err("Offline preparation requires matching isolated hosts".into());
    }
    if fixtures.is_empty() {
        return Err("No offline inputs".into());
    }
    let mut pool = OfflinePool {
        remaining: fixtures.len(),
        target,
        ..Default::default()
    };
    let mut records = BTreeMap::new();
    for fixture in fixtures {
        let id = fixture.id;
        if id.is_empty() || records.contains_key(&id) {
            return Err(format!("Duplicate or empty case: {id}").into());
        }
        fs::create_dir(&slot)?;
        let mut stage = Stage(&slot, Vec::new());
        for src in fixture.files {
            let name = src.file_name().ok_or("Missing fixture name")?;
            if name != "App.rv" && src.extension().is_none_or(|e| e != "css") {
                return Err("Only App.rv and sibling CSS files are supported".into());
            }
            let dest = slot.join(name);
            let mut file = fs::File::create_new(&dest)?;
            stage.1.push(dest);
            std::io::copy(&mut fs::File::open(src)?, &mut file)?;
        }
        let mut o = Options {
            command: "test".into(),
            engine: engine.clone(),
            renderer: "software".into(),
            entry: slot.join("App.rv"),
            json: true,
            release: target == Target::Rust,
            preview: json!({"command":"test","scenario":fixture.scenario}),
            ..Options::default()
        };
        if let Some(theme) = fixture.theme {
            if !matches!(theme.as_str(), "light" | "dark" | "system") {
                return Err("Invalid theme".into());
            }
            o.preview["theme"] = theme.into();
        }
        o.validate()?;
        let mut result = execute_one(&o, Some(&mut pool)).map_err(|e| format!("{id}: {e}"))?;
        if result["offline"].is_null() {
            return Err(format!("{id}: {}", result["diagnostics"]).into());
        }
        records.insert(id,json!({"frame":result["offline"].take(),"engine":result["engine"],
            "behavior":result["behavior"],"requiresVm":result["requiresVm"],"diagnostics":result["diagnostics"]}));
    }
    Ok(json!({"cases":records, "hosts":pool.hosts.into_values().collect::<Vec<_>>() }))
}
