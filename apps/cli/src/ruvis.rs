use super::*;
use ruvue_backend_ruvis::{Program, compile_program};
use std::{
    fmt::Write,
    hash::{DefaultHasher, Hash, Hasher},
};

const COMMANDS: &[&str] = &[
    "new",
    "context",
    "capabilities",
    "list",
    "inspect",
    "themes",
    "ir",
    "check",
    "emit",
    "build",
    "run",
    "preview",
    "tree",
    "render",
    "test",
];
pub(super) const TAGS: &[&str] = &[
    "window", "switch", "div", "text", "input", "label", "dialog", "svg",
];

fn capabilities() -> Value {
    let protocol: Value =
        serde_json::from_str(include_str!("ruvis_protocol.json")).expect("valid protocol");
    let actions = protocol["examples"]
        .as_object()
        .unwrap()
        .keys()
        .collect::<Vec<_>>();

    let renderers: &[&str] = if cfg!(windows) {
        &["software", "gles"]
    } else {
        &["software"]
    };
    json!({"backend":"ruvis","contract":1,"desktopRenderers":renderers,"commands":COMMANDS,"elements":TAGS,"engines":["native","quickjs","v8"],"cssLite":{"parser":"cssparser","selectors":["class","descendant"],"pseudoClasses":["hover","active","focus","focus-visible","focus-within","disabled"],"media":["min-width","max-width"],"units":["px","%","rem","vw","vh"],"transitions":["color","background-color","opacity","transform","height"]},"actions":actions,"scenario":protocol,"themes":["system","light","dark"],"modules":{"ruvue/timers":["setInterval","clearInterval","setTimeout","clearTimeout"]},"components":["defineProps","withDefaults","defineModel","defineEmits","defineExpose","slot","$slots","onUnmounted","useTemplateRef","useId","provide","inject"],"directives":["v-bind","v-on","v-model","v-if","v-for","v-show"],"accessibility":["aria-label","accessible-label","role","aria-expanded","aria-selected","aria-checked","aria-controls","aria-haspopup","aria-disabled","aria-valuetext","aria-invalid","id","for","required","aria-required","aria-labelledby","aria-describedby","aria-orientation","aria-valuemin","aria-valuemax","aria-valuenow","tabindex"],"keyboard":{"events":["keydown","keyup"],"modifiers":["prevent"],"keys":["arrow-down","arrow-up","arrow-left","arrow-right","escape","home","end","page-down","page-up","enter","space","tab","backspace","delete"]},"dynamicStyles":{"keys":["camelCase","kebab-case"],"arrays":true,"paint":["color","background","background-color"],"lengthUnits":["px","%"],"numericLength":"logical-px"}})
}

pub fn execute(o: &Options) -> Result<Value> {
    let cmd = o.command.as_str();
    if cmd == "test" && o.preview["scenario"].is_null() {
        return Err("Pass --scenario FILE.json".into());
    }
    if !COMMANDS.contains(&cmd) {
        return Err(USAGE.into());
    }
    match cmd {
        "capabilities" => return Ok(capabilities()),
        "list" => {
            return Ok(if o.json {
                json!({"backend":"ruvis","registered":TAGS})
            } else {
                TAGS.join("\n").into()
            });
        }
        "themes" => {
            return Ok(
                json!({"backend":"ruvis","themes":["light","dark"],"requires":"dark switch"}),
            );
        }
        "inspect" => {
            let tag = o.tag.as_deref().ok_or("Expected a component name")?;
            let fields = match tag {
                "window" => "title width height",
                "text" => "text id",
                "label" => "for id aria-label accessible-label",
                "svg" => "class :class viewBox",
                "input" => {
                    "v-model aria-label accessible-label required readonly placeholder aria-invalid id aria-labelledby aria-describedby aria-required tabindex"
                }
                "switch" => "v-model",
                "dialog" => "v-model width height popover gap @close",
                "div" => {
                    "class :class :style v-show @click @keydown @keyup aria-label accessible-label role aria-expanded aria-selected aria-controls aria-haspopup aria-disabled aria-checked aria-orientation aria-valuemin aria-valuemax aria-valuenow aria-valuetext aria-invalid id aria-labelledby aria-describedby aria-required tabindex"
                }
                _ => return Err(format!("Unknown Ruvis tag {tag}").into()),
            };
            return Ok(
                json!({"backend":"ruvis","name":tag,"attributes":fields.split_whitespace().collect::<Vec<_>>() }),
            );
        }
        _ => {}
    }
    let compile = if cmd == "test" {
        ruvue_backend_ruvis::compile_test_program
    } else {
        compile_program
    };
    let compiled = if let Some(project) = &o.project {
        ruvue_backend_ruvis::compile_resolved(&o.entry, cmd == "test", project.resolver())
    } else {
        compile(&o.entry)
    };
    let program = match compiled {
        Ok(p) => p,
        Err(e) if o.json => {
            return Ok(
                json!({"ok":false,"backend":"ruvis","diagnostics":[{"code":"RV9001","severity":"error","file":e.file,"byte":e.byte,"line":e.line,"column":e.column,"message":e.message,"rendered":e.to_string()}]}),
            );
        }
        Err(e) => return Err(e.to_string().into()),
    };
    let engine = if let Some(js) = &program.script {
        if o.engine == "native" {
            return Err("A Ruvis script requires quickjs or v8".into());
        }
        if matches!(
            cmd,
            "check" | "build" | "run" | "preview" | "render" | "tree" | "test"
        ) {
            dynamic::check(&o.entry, js, &o.engine)?
        }
        &o.engine[..]
    } else {
        "native"
    };
    let mut result = json!({"backend":"ruvis","engine":engine,"entry":o.entry,"diagnostics":[]});
    let offline = matches!(cmd, "tree" | "render" | "test");
    let assets = if matches!(
        cmd,
        "emit" | "build" | "tree" | "test" | "render" | "run" | "preview"
    ) {
        o.project
            .as_ref()
            .map(|p| p.assets())
            .transpose()?
            .unwrap_or_default()
    } else {
        vec![]
    };
    let generate = |probe: bool| -> Result<String> {
        let mut code = source(&program, offline, probe);
        if let Some(project) = &o.project {
            project.decorate(&mut code, &assets, !offline)?;
        }
        Ok(code)
    };
    match cmd {
        "context" => {
            result["files"] = json!(program.sources);
            result["components"] = json!(program.contracts);
            result["capabilities"] = capabilities();
            result["manifest"] = json!(o.manifest);
            result["registered"] = json!(TAGS);
        }
        "check" => {
            if !o.json {
                return Ok(Value::Null);
            }
        }
        "ir" => {
            result["irVersion"] = 1.into();
            result["sources"] = json!(program.sources);
            result["program"] = json!(program);
        }
        "emit" => {
            let code = generate(false)?;
            let mut inputs = program.sources.clone();
            if let Some(project) = &o.project {
                inputs.extend(project.inputs());
            }
            result["inputs"] = json!(inputs);
            result["assets"] = json!(assets);
            if !o.json {
                return Ok(code.into());
            }
            result["rust"] = code.into();
            result["javascript"] = json!(program.script);
        }
        _ => {
            let probe = !offline
                && cmd == "build"
                && program.script.is_some()
                && env::var("RUVUE_DESKTOP_PROBE").as_deref() == Ok("1");
            let (binary, cached) = build(o, engine, &generate(probe)?, offline, probe, &assets)?;
            if probe {
                result["desktopProbe"] = true.into();
            }
            result["executable"] = json!(binary);
            result["cached"] = cached.into();
            if !offline {
                result["requestedRenderer"] = json!(o.renderer);
            }
            if offline {
                let output = Command::new(&binary).arg(o.preview.to_string()).output()?;
                if !output.status.success() {
                    return Err(String::from_utf8_lossy(&output.stderr)
                        .trim()
                        .to_string()
                        .into());
                }
                let data: Value = serde_json::from_slice(&output.stdout)?;
                for (key, v) in data.as_object().ok_or("Invalid Ruvis response")? {
                    result[key] = v.clone()
                }
                if cmd == "tree" {
                    result["structure"] = json!(
                        program
                            .ui
                            .nodes()
                            .iter()
                            .map(|n| json!({"id":n.id,"parent":n.parent,"type":n.primitive}))
                            .collect::<Vec<_>>()
                    )
                }
            } else {
                if matches!(cmd, "run" | "preview") {
                    let mut child = Command::new(&binary);
                    if o.preview["smoke"] == true {
                        child.arg("--smoke");
                    }
                    for key in ["width", "height"] {
                        if let Some(n) = o.preview[key].as_f64() {
                            child
                                .arg(format!("--{key}"))
                                .arg((n.round() as u32).to_string());
                        }
                    }
                    if !child.status()?.success() {
                        return Err("Ruvis window failed".into());
                    }
                }
                if !o.json {
                    return Ok(binary.display().to_string().into());
                }
            }
        }
    }
    Ok(result)
}

fn source(p: &Program, offline: bool, probe: bool) -> String {
    let mut out = String::from("#![allow(dead_code, unused_imports)]\n");
    out.push_str(&p.rust);
    if offline {
        let tags: Vec<_> = p.ui.nodes().iter().map(|n| n.primitive.as_str()).collect();
        writeln!(out, "const TAGS:&[&str]=&{tags:?};").unwrap();
        out.push_str(include_str!("ruvis_preview.inc"));
        out.push_str(include_str!("ruvis_events.inc"));
        out.push_str(include_str!("ruvis_inspect.inc"));
        out.push_str(include_str!("ruvis_visual.inc"));
        out.push_str(include_str!("ruvis_input.inc"));
    } else {
        out.push_str(include_str!("ruvis_hardware.inc"));
        if p.script.is_some() {
            if probe {
                out.push_str(include_str!("ruvis_probe.inc"));
            }
            out.push_str(include_str!(
                "../../../crates/ruvue-backend-ruvis/src/emit/desktop.inc"
            ));
        } else {
            out.push_str(include_str!(
                "../../../crates/ruvue-backend-ruvis/src/emit/native.inc"
            ));
        }
        out.push_str(if probe {
            include_str!("ruvis_probe_main.inc")
        } else {
            include_str!("ruvis_main.inc")
        });
    }
    out
}

fn crate_dir(o: &Options) -> Result<PathBuf> {
    let root = o
        .ruvis_path
        .clone()
        .or_else(|| env::var_os("RUVIS_PATH").map(PathBuf::from))
        .unwrap_or_else(|| dynamic::root().parent().unwrap().join("Ruvis"));
    for path in [root.clone(), root.join("crates/ruvis")] {
        if path.join("Cargo.toml").is_file() && path.join("src/lib.rs").is_file() {
            return Ok(path.canonicalize()?);
        }
    }
    Err(format!(
        "Ruvis development crate missing at {}. Set --ruvis-path or RUVIS_PATH",
        root.display()
    )
    .into())
}
fn toml_path(path: &Path) -> Result<String> {
    Ok(serde_json::to_string(
        path.to_str().ok_or("Expected a UTF-8 crate path")?,
    )?)
}

// Use only an explicitly supplied pair, never ambient PATH DLLs.
fn stage_angle(dir: &Path, host: &Path) -> Result<()> {
    if dir.as_os_str().is_empty() {
        return Err("RUVUE_ANGLE_DIR must name a trusted ANGLE directory".into());
    }
    let mut pair = Vec::new();
    for name in ["libEGL.dll", "libGLESv2.dll"] {
        let source = dir.join(name);
        let bytes = fs::read(&source)
            .map_err(|e| format!("Cannot stage ANGLE from {}: {e}", source.display()))?;
        if bytes.is_empty() {
            return Err(format!("Empty ANGLE library {}", source.display()).into());
        }
        pair.push((host.join(name), bytes));
    }
    for (dest, bytes) in pair {
        if fs::read(&dest).as_deref().ok() != Some(&bytes) {
            fs::write(dest, bytes)?;
        }
    }
    Ok(())
}

fn build(
    o: &Options,
    engine: &str,
    source: &str,
    offline: bool,
    probe: bool,
    assets: &[packages::Asset],
) -> Result<(PathBuf, bool)> {
    let base = env::var_os("RUVUE_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or(
            o.project
                .as_ref()
                .map(|p| p.target.join("ruvue"))
                .unwrap_or(env::current_dir()?.join("target/ruvue")),
        )
        .join("ruvis");
    let dest = env::var_os("RUVUE_OUTPUT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| base.clone());
    let stem = o.entry.file_stem().and_then(|s| s.to_str()).ok_or(USAGE)?;
    let mode = if offline {
        "preview"
    } else if probe {
        "probe"
    } else {
        "app"
    };
    // Cargo shares final artifacts by bin name even for distinct manifests.
    // Separate applications, profiles and output roots while sharing dependencies.
    let mut id = DefaultHasher::new();
    let ruvis = crate_dir(o)?;
    (
        &o.entry.canonicalize()?,
        &ruvis,
        engine,
        mode,
        &o.renderer,
        o.release,
        env::current_dir()?.join(&dest),
    )
        .hash(&mut id);
    let hash = id.finish();
    let name = format!("ruvue-{hash:016x}");
    let host = dest.join(format!("ruvis-{mode}-{stem}-{engine}-{hash:016x}"));
    fs::create_dir_all(&host)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(host.join("build.lock"))?;
    lock.lock()?;
    let mut features = vec![];
    if o.renderer == "gles" {
        features.push("gles");
    }
    let api = if offline { "ui" } else { "desktop" };
    let mut manifest = format!(
        r#"[workspace]
[package]
name="{name}"
version="0.0.0"
edition="2024"
publish=false
[[bin]]
name="{name}"
path="main.rs"
[profile.dev]
debug=0
[dependencies]
ruvis={{path={},features=["{api}"]}}
"#,
        toml_path(&ruvis)?
    );
    if !offline
        && let Some(project) = &o.project
        && let Some((package, path)) = project.native()?
    {
        writeln!(
            manifest,
            "ruvue-host={{package={package:?},path={}}}",
            toml_path(&path)?
        )?;
    }
    if offline {
        manifest.push_str("tiny-skia=\"0.12\"\n");
    }
    if offline || engine != "native" {
        manifest.push_str("serde_json=\"1\"\n")
    }
    if engine != "native" {
        features.push("script");
        if engine == "v8" {
            features.push("v8")
        }
        for name in ["runtime", engine] {
            let path = dynamic::root().join(format!("crates/ruvue-{name}"));
            writeln!(manifest, "ruvue-{name}={{path={}}}", toml_path(&path)?)?;
        }
    }
    writeln!(
        manifest,
        "[features]\nscript=[]\nv8=[]\ndefault={features:?}"
    )?;
    if !offline {
        writeln!(manifest, "gles=[\"ruvis/gles\"]")?;
    }
    builder::notices(&host)?;
    let license = ruvis.join("LICENSE");
    let notice = fs::read_to_string(&license)
        .map_err(|e| format!("Cannot read Ruvis license {}: {e}", license.display()))?;
    builder::update(&host.join("LICENSE-Ruvis.txt"), &notice)?;
    let path = host.join("Cargo.toml");
    builder::update(&path, &manifest)?;
    builder::update(&host.join("main.rs"), source)?;
    let cache = if engine == "v8" {
        dynamic::v8_cache()?
    } else {
        base.join("cargo")
    };
    let mut cmd = Command::new("cargo");
    cmd.args(["build", "--manifest-path"])
        .arg(path)
        .arg("--target-dir")
        .arg(cache)
        .arg("--message-format=json-render-diagnostics");
    if o.release {
        cmd.arg("--release");
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .trim()
            .to_owned()
            .into());
    }
    let msg = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .find(|v| v["target"]["name"] == name && v["executable"].is_string())
        .ok_or("Missing Ruvis executable")?;
    let artifact = PathBuf::from(msg["executable"].as_str().unwrap());
    let binary = host.join(format!("{stem}{}", env::consts::EXE_SUFFIX));
    if !binary.exists() || fs::read(&binary)? != fs::read(&artifact)? {
        fs::copy(artifact, &binary)?;
    }
    if o.renderer == "gles"
        && let Some(dir) = env::var_os("RUVUE_ANGLE_DIR")
    {
        stage_angle(Path::new(&dir), &host)?;
    }
    let mut assets_fresh = packages::stage(&host, assets)?;
    if o.project.is_some() {
        let resources = serde_json::to_string_pretty(
            &assets
                .iter()
                .map(|a| json!({"key":a.key,"mode":a.mode,"sha256":a.sha256}))
                .collect::<Vec<_>>(),
        )?;
        let index = host.join("resources.json");
        assets_fresh &= fs::read_to_string(&index).ok().as_ref() == Some(&resources);
        builder::update(&index, &resources)?;
    }
    Ok((binary, msg["fresh"] == true && assets_fresh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_staging_requires_both_files_before_writing() {
        let tmp = env::temp_dir().join(format!("ruvue-angle-{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let host = tmp.join("app");
        fs::create_dir(&host).unwrap();
        assert!(stage_angle(Path::new(""), &host).is_err());
        fs::write(tmp.join("libEGL.dll"), b"egl").unwrap();
        assert!(stage_angle(&tmp, &host).is_err());
        assert!(!host.join("libEGL.dll").exists());
        fs::write(tmp.join("libGLESv2.dll"), b"gles").unwrap();
        stage_angle(&tmp, &host).unwrap();
        assert_eq!(fs::read(host.join("libEGL.dll")).unwrap(), b"egl");
        assert_eq!(fs::read(host.join("libGLESv2.dll")).unwrap(), b"gles");
        fs::remove_dir_all(tmp).unwrap();
    }
}
