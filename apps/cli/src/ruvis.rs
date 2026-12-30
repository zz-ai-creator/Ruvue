mod test_matrix;
use super::*;
use ruvue_backend_ruvis::{Program, binary};
use sha2::{Digest, Sha256};
use std::fmt::Write;

use crate::capabilities::{COMMANDS, capabilities};
use ruvue_compiler::elements::TAGS;

fn reject_vm(o: &Options, chain: Vec<PathBuf>, mixed: bool) -> Result<Value> {
    let file = chain.last().unwrap_or(&o.entry);
    let source = fs::read_to_string(file)?;
    let offset = ruvue_parser::parse(&source)
        .ok()
        .and_then(|s| s.script)
        .map_or(0, |s| s.body.as_ptr() as usize - source.as_ptr() as usize);
    let prefix = &source[..offset];
    let line = prefix.matches('\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    let path = chain
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(" -> ");
    let message = if mixed {
        format!(
            "Mixed component {} requires quickjs or v8: {path}",
            file.display()
        )
    } else {
        format!("A Ruvis script requires quickjs or v8: {path}")
    };
    let suggestion = "Migrate the reachable script components to Rust or select --engine quickjs or --engine v8.";
    let rendered = format!(
        "{}:{line}:{column}: RV9003 {message}\n{suggestion}",
        file.display()
    );
    if !o.json {
        return Err(rendered.into());
    }
    let pos = editor::position(prefix);
    Ok(json!({"ok":false,"backend":"ruvis","diagnostics":[{
        "code":"RV9003","severity":"error","file":file,"byte":offset,
        "line":line,"column":column,"range":{"start":pos,"end":pos},
        "chain":chain,"message":message,"suggestion":suggestion,"rendered":rendered
    }]}))
}

#[cfg(windows)]
mod icu;
mod inputs;
mod prepare;
use prepare::OfflinePool;
pub(crate) use prepare::prepare_offline;

pub fn execute(o: &Options) -> Result<Value> {
    execute_one(o, None)
}

fn execute_one(o: &Options, pool: Option<&mut OfflinePool>) -> Result<Value> {
    if o.mount {
        let mut run = o.clone();
        run.mount = false;
        let scenario = !o.preview["scenario"].is_null();
        run.command = if scenario { "test" } else { "tree" }.to_owned();
        run.preview["command"] = json!(run.command);
        let mut data = execute(&run)?;
        data["checkMode"] = json!(if scenario { "scenario" } else { "mount" });
        return Ok(data);
    }
    let cmd = o.command.as_str();
    let matrix = if let Some(path) = &o.matrix {
        if cmd != "test" || o.watch || o.ui || !o.preview["scenario"].is_null() {
            return Err("--matrix requires test without --scenario, --ui or --watch".into());
        }
        Some(test_matrix::read(path, &o.preview)?)
    } else {
        None
    };
    if cmd == "test" && matrix.is_none() && o.preview["scenario"].is_null() {
        return Err("Pass --scenario FILE.json".into());
    }
    if !COMMANDS.contains(&cmd) {
        return Err(USAGE.into());
    }
    match cmd {
        "editor" => return editor::module(o),
        "capabilities" => {
            let mut data = capabilities();
            data["cssContract"] = crate::css_contract::contract();
            return Ok(data);
        }
        "api" => {
            return web_api::lookup(o.tag.as_deref(), &capabilities()["scriptHost"]["document"]);
        }
        "list" => {
            return Ok(if o.json {
                json!({"backend":"ruvis","registered":TAGS,"cssContract":crate::css_contract::index()})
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
            return elements::inspect(tag)
                .ok_or_else(|| format!("Unknown Ruvue tag {tag}. Run ruvue list --json.").into());
        }
        _ => {}
    }
    let selection = env::var("RUVUE_DEV_HOST").unwrap_or_else(|_| "auto".into());
    if !matches!(selection.as_str(), "auto" | "required" | "off") {
        return Err("Expected RUVUE_DEV_HOST=auto, required or off".into());
    }
    let eligible = matches!(cmd, "run" | "preview" | "tree" | "render" | "test")
        && !o.release
        && env::var_os("RUVUE_OUTPUT_DIR").is_none()
        && selection != "off";
    if o.watch && !eligible {
        return Err("--watch requires the development host".into());
    }
    let watching = o.watch || o.ui;
    // A package may set its own renderer. Only standalone inputs may share
    // the immutable profile that the batch verifies again at EOF.
    let resolved;
    let renderer = if o.project.is_none()
        && let Some(profile) = o.batch_renderer.as_deref()
    {
        profile
    } else {
        resolved = ruvue_build::Renderer::resolve(o.ruvis_path.as_deref())?;
        &resolved
    };
    let compiled = ruvue_backend_ruvis::compile_for_renderer(
        &o.entry,
        cmd == "test" && !watching,
        o.project.as_ref().map(|p| p.resolver()),
        eligible || watching,
        watching,
        renderer.features,
    );
    let program = match compiled {
        Ok(p) => p,
        Err(e) if o.json || o.css_reference => {
            let mut diagnostic = json!({
                "code":"RV9001","severity":"error","file":e.file,"byte":e.byte,
                "line":e.line,"column":e.column,"message":e.message,"rendered":e.to_string()
            });
            if e.message
                .starts_with("Unavailable Ruvis primitive or component ")
            {
                diagnostic["suggestion"] = "Check ruvue list --json for built-in tags or import a component. Run ruvue inspect TAG --json for content rules.".into();
            }
            let mut result = json!({"ok":false,"backend":"ruvis","diagnostics":[diagnostic]});
            if o.css_reference {
                css_reference::attach(&mut result, &o.entry, std::slice::from_ref(&e.file))?;
            }
            if cmd == "context" && o.batch_renderer.is_none() {
                result["capabilities"] = capabilities();
                result["registered"] = json!(TAGS);
            }
            return Ok(result);
        }
        Err(e) => return Err(e.to_string().into()),
    };
    let rust = program.behavior.is_some();

    let has_rs = !program.native.is_empty();
    if has_rs && eligible && selection == "required" {
        return Err("Rust modules require a compiled host".into());
    }
    let eligible = eligible && !has_rs;
    let script_component = program.behavior.as_ref().and_then(|root| {
        root.declarations()
            .position(|d| d.adapter.is_some())
            .map(|id| (root, id))
    });
    let mixed = script_component.is_some();
    let engine = if let Some((root, module)) = script_component {
        if !matches!(o.engine.as_str(), "quickjs" | "v8") {
            let declarations = root.declarations().collect::<Vec<_>>();
            let sites = &root.plan.sites;
            let mut chain = Vec::new();
            if let Some(mut i) = sites.iter().position(|s| s.module == module) {
                while i != 0 {
                    chain.push(declarations[sites[i].module].path.clone());
                    i = sites[i].parent;
                }
            } else if module != 0 {
                chain.push(declarations[module].path.clone());
            }
            chain.push(o.entry.clone());
            chain.reverse();
            return reject_vm(o, chain, true);
        }
        &o.engine[..]
    } else if let Some(js) = &program.script {
        if o.engine == "native" {
            let path = if program.script_chain.is_empty() {
                vec![o.entry.clone()]
            } else {
                program.script_chain.clone()
            };
            return reject_vm(o, path, false);
        }
        if !eligible
            && !o.fast
            && !has_rs
            && matches!(
                cmd,
                "check" | "build" | "run" | "preview" | "render" | "tree" | "test"
            )
        {
            dynamic::check(&o.entry, js, &o.engine)?
        }
        &o.engine[..]
    } else {
        "native"
    };
    let mut result = json!({"backend":"ruvis","engine":engine,"entry":o.entry,"diagnostics":[]});
    if o.css_reference {
        css_reference::attach(&mut result, &o.entry, &program.sources)?;
        if result["ok"] == false {
            return Ok(result);
        }
    }
    if o.json
        && (o.batch_renderer.is_none() || o.emit_rust)
        && matches!(
            cmd,
            "context" | "check" | "run" | "preview" | "render" | "test" | "tree" | "build"
        )
    {
        result["toolchain"] = toolchain::application(o);
    }
    if rust {
        result["behavior"] = json!(if mixed { "mixed" } else { "rust" });
        if o.batch_renderer.is_none() || o.emit_rust {
            result["catalog"] = json!(program.behavior.as_ref().unwrap().catalog());
        }
    }
    result["requiresVm"] = json!(engine != "native");
    result["vmSources"] = if let Some(root) = &program.behavior {
        json!(
            root.declarations()
                .filter(|m| m.adapter.is_some())
                .map(|m| if m.path.as_os_str().is_empty() {
                    &o.entry
                } else {
                    &m.path
                })
                .collect::<Vec<_>>()
        )
    } else if program.script.is_some() {
        if program.script_chain.is_empty() {
            json!([o.entry])
        } else {
            json!(program.script_chain)
        }
    } else {
        json!([])
    };
    if !rust {
        result["behavior"] = json!(if program.script.is_some() {
            "script"
        } else {
            "static"
        });
    }
    for warning in &program.layout_warnings {
        let mut d = json!(warning);
        d["severity"] = json!("warning");
        d["code"] = json!("RV9101");
        d["suggestion"] =
            json!("Set display: flex on the container or remove the flex container declaration.");
        result["diagnostics"].as_array_mut().unwrap().push(d);
        if !o.json && cmd == "check" {
            eprintln!("warning RV9101: {warning}. Set display: flex or remove the declaration.");
        }
    }
    if let Some(request) = &o.host_features {
        ruvue_build::host_features::check_program(&program, request)?;
        if cmd == "render" && !request.iter().any(|f| f == "png") {
            return Err("PNG output requires host feature png".into());
        }
    }
    let offline = matches!(cmd, "tree" | "render" | "test");
    let assets = if o.emit_rust
        || matches!(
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
    let compiled = rust && o.release && !o.dynamic_view;
    let generate = |probe: bool| -> Result<String> {
        let mut code = source(
            &program,
            offline,
            probe,
            &o.renderer,
            engine,
            o.release || (o.dynamic_view && !o.watch),
            compiled,
        );
        if o.release && !offline && !o.console {
            code.insert_str(0, "#![cfg_attr(windows, windows_subsystem=\"windows\")]\n");
        }
        ruvue_build::bindings::install(o.project.as_ref(), &program.native, &mut code, true)?;
        if rust {
            return Ok(code);
        }
        if let Some(project) = &o.project {
            project.decorate(&mut code, &assets, !offline)?;
        }
        Ok(code)
    };
    // Both commands lower the same checked program. The desktop source differs
    // from the offline source used by the native type check.
    let emit_rust =
        || -> Result<String> { Ok(renderer.features.assemble(&generate(false)?).into_owned()) };
    match cmd {
        "context" if o.batch_renderer.is_some() => {}
        "context" => {
            result["files"] = json!(program.sources);
            result["components"] = json!(program.contracts);
            result["capabilities"] = capabilities();
            result["manifest"] = json!(o.manifest);
            result["registered"] = json!(TAGS);
        }
        "check" if o.ui => {
            if has_rs
                || o.project
                    .as_ref()
                    .map(|p| p.native())
                    .transpose()?
                    .flatten()
                    .is_some()
            {
                return Err("Native extensions require a compiled host".into());
            }
            let view =
                serde_json::to_vec(&program.development_ir(engine, &o.renderer, "desktop")?)?;
            if view.len() > 128 << 20 {
                return Err("Development document exceeds 128 MiB".into());
            }
            let host = if rust {
                generate(false)?
            } else {
                desktop_script_host(&program, engine, &o.renderer)
            };
            let mut hash = Sha256::new();
            hash.update(serde_json::to_vec(&(
                binary::FORMAT,
                binary::IR_VERSION,
                &renderer.root,
                ruvue_build::RUVIS_SNAPSHOT,
                icu_settings(),
                renderer.features,
            ))?);
            if let Some(request) = &o.host_features {
                hash.update(serde_json::to_vec(&ruvue_build::host_features::resolve(
                    request, false,
                )?)?);
            }
            for field in [engine, &o.renderer, &host] {
                hash.update(field.as_bytes());
                hash.update([0]);
            }
            let fingerprint = format!("{:x}", hash.finalize());
            result["hostFingerprint"] = json!(fingerprint);
            result["viewFingerprint"] = json!(format!("{:x}", Sha256::digest(&view)));
            result["checkMode"] = json!("ui");
            result["nativeChecked"] = json!(false);
            if let Some(before) = &o.expect_host {
                if before.len() != 64 || !before.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err("Expected a SHA256 hostFingerprint".into());
                }
                let same = before.eq_ignore_ascii_case(&fingerprint);
                result["hostMatches"] = json!(same);
                if !same {
                    result["ok"] = json!(false);
                    let error = json!({
                        "code": "RV9017",
                        "severity": "error",
                        "message": "Development host changed. Review Rust, bindings and engine before restarting."
                    });
                    result["diagnostics"].as_array_mut().unwrap().push(error);
                }
            }
        }
        "check" => {
            if rust {
                program.development_ir(engine, "software", "inspect")?;
            }
            result["checkMode"] = json!(if o.fast { "contracts" } else { "full" });
            result["nativeChecked"] = json!(false);
            if !o.fast && (rust || has_rs || o.complex_scripts || o.host_features.is_some()) {
                let mut code = source(&program, true, false, "software", engine, o.release, false);
                ruvue_build::bindings::install(
                    o.project.as_ref(),
                    &program.native,
                    &mut code,
                    true,
                )?;
                let (_, report) = build(
                    o,
                    renderer,
                    engine,
                    &code,
                    true,
                    false,
                    &[],
                    Some(&program),
                    HostSource::Standalone,
                )?;
                result["toolchain"]["host"] = report;
                result["nativeChecked"] = json!(true);
            }
            if o.emit_rust {
                if o.batch_renderer.is_some() && o.project.is_none() {
                    // Only standalone requests use the batch's fixed renderer.
                    batch::stage(&mut result, generate(false)?);
                } else {
                    result["rust"] = emit_rust()?.into();
                }
            }
            if !o.json && !o.strict && !o.css_reference {
                return Ok(Value::Null);
            }
        }
        "ir" => {
            result["irVersion"] = 1.into();
            result["sources"] = json!(program.sources);
            result["program"] = json!(program);
        }
        "prepare" => {
            let root = &o
                .project
                .as_ref()
                .ok_or("prepare requires a Cargo project")?
                .package()
                .root;
            if compiled {
                result["source"] = json!(ruvue_build::prepare_release(
                    root,
                    &o.entry,
                    &program,
                    &o.renderer,
                    engine
                )?);
                result["execution"] = json!("static-rust");
            } else {
                let path = ruvue_build::prepare_with_engine(
                    root,
                    &o.entry,
                    &program,
                    &o.renderer,
                    engine,
                )?;
                result["source"] = json!(path);
                result["view"] = json!(path.with_extension("rvui"));
                let mut header = [0; 8];
                std::io::Read::read_exact(
                    &mut std::fs::File::open(path.with_extension("rvui"))?,
                    &mut header,
                )?;
                binary::check_prefix(&header)?;
                result["viewFormat"] = json!(binary::format_name());
            }
        }
        "emit" => {
            let code = emit_rust()?;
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
            if rust && !compiled {
                result["view"] = program.development_ir(engine, &o.renderer, "desktop")?;
            }
            result["javascript"] = json!(program.script);
        }
        _ => {
            let probe = !offline
                && cmd == "build"
                && match env::var("RUVUE_DESKTOP_PROBE").as_deref() {
                    Ok("motion" | "timeline") => program.behavior.is_some(),
                    Ok("counter") => program.behavior.is_some() || program.script.is_some(),
                    Ok("1") => program.script.is_some() && program.behavior.is_none(),
                    _ => false,
                };
            let mode = if offline { "inspect" } else { "desktop" };
            let mut document = None;
            if rust && !compiled {
                let renderer = if offline { "software" } else { &o.renderer };
                // Watch uses line-framed JSON. Packaged views never pass through UTF-8.
                let bytes = if !o.watch && o.dynamic_view {
                    let bytes = program.binary_view(engine, renderer, mode)?;
                    binary::check_prefix(&bytes)?;
                    result["viewFormat"] = json!(binary::format_name());
                    bytes
                } else {
                    serde_json::to_vec(&program.development_ir(engine, renderer, mode)?)?
                };
                if bytes.len() > 128 << 20 {
                    return Err("Rust view exceeds 128 MiB".into());
                }
                document = Some(bytes);
            } else if eligible {
                let native = o
                    .project
                    .as_ref()
                    .map(|p| p.native())
                    .transpose()?
                    .flatten();
                let ir = if native.is_some() {
                    Err("Native extensions require a compiled host".to_owned())
                } else {
                    program.development_ir(engine, &o.renderer, mode)
                };
                match ir {
                    Ok(value) => {
                        let bytes = serde_json::to_vec(&value)?;
                        if bytes.len() <= 128 << 20 {
                            document = Some(bytes)
                        } else if selection == "required" {
                            return Err("Development document exceeds 128 MiB".into());
                        } else {
                            result["fallbackReason"] = json!("Document exceeds 128 MiB")
                        }
                    }
                    Err(reason) if selection == "required" => return Err(reason.into()),
                    Err(reason) => result["fallbackReason"] = json!(reason),
                }
            }
            let shared = document.is_some();
            if eligible
                && !shared
                && let Some(js) = &program.script
            {
                dynamic::check(&o.entry, js, engine)?;
            }
            let code = if rust {
                generate(probe)?
            } else if shared && !offline {
                desktop_script_host(&program, engine, &o.renderer)
            } else if shared {
                let tail = host_tail(&program, offline, false, true);
                format!(
                    "#![allow(dead_code, unused_imports)]\n{}",
                    program.development_host(engine, &o.renderer, mode, &tail)
                )
            } else {
                generate(probe)?
            };
            if let Some(pool) = pool {
                use prepare::Target;
                if pool.target != Target::View {
                    let compatible = match pool.target {
                        Target::Rust => compiled && engine == "native",
                        Target::Static => {
                            !rust
                                && engine == "native"
                                && !program
                                    .ui
                                    .nodes()
                                    .iter()
                                    .any(|node| node.primitive == "img")
                        }
                        Target::Script => !rust && engine == "quickjs",
                        Target::View => unreachable!(),
                    };
                    if !compatible || has_rs || !assets.is_empty() || shared {
                        return Err(
                            "Generated batches require compatible standalone fixtures".into()
                        );
                    }
                    result["offline"] = pool.prepare_generated(o, renderer, &program, &code)?;
                    return Ok(result);
                }
                let view = document
                    .as_deref()
                    .ok_or("Batch requires a development view")?;
                let frame =
                    pool.prepare(o, renderer, engine, &code, rust.then_some(&program), view)?;
                result["offline"] = frame;
                return Ok(result);
            }
            let (artifact, report) = build(
                o,
                renderer,
                engine,
                &code,
                offline,
                probe,
                if shared { &[] } else { &assets },
                (rust || !shared).then_some(&program),
                HostSource::Standalone,
            )?;
            result["toolchain"]["host"] = report;
            let Built {
                fingerprint,
                binary,
                cached,
                cache_info,
                rebuilt,
                _lease,
                _lock,
            } = artifact.ok_or("Missing build artifact")?;
            if rust && !compiled && cmd == "build" {
                let view = binary.with_extension("rvui");
                builder::update_bytes(&view, document.as_deref().unwrap())?;
                result["view"] = json!(view);
            }
            result["execution"] = json!(if compiled {
                "static-rust"
            } else if rust {
                "rust-view"
            } else if shared {
                "shared"
            } else {
                "compiled"
            });
            if shared {
                result["irBytes"] = json!(document.as_ref().unwrap().len());
            }
            if probe {
                result["desktopProbe"] = true.into();
            }
            result["executable"] = json!(binary);
            result["executableDirectory"] = json!(binary.parent());
            result["cached"] = cached.into();
            result["hostCache"] = cache_info;
            if rust {
                result["rebuilt"] = json!(rebuilt);
            }
            if !offline {
                result["requestedRenderer"] = json!(o.renderer);
            }
            if offline {
                let run = |preview: &Value, mut result: Value| -> Result<Value> {
                    let mut command = Command::new(&binary);
                    command.arg(preview.to_string());
                    let output = execute_host(&mut command, document.as_deref(), true)?;
                    if !output.status.success() {
                        return Err(String::from_utf8_lossy(&output.stderr)
                            .trim()
                            .to_string()
                            .into());
                    }
                    // Private verification capture. Keep the normal execution and its result.
                    if cfg!(debug_assertions)
                        && env::var("RUVUE_CAPTURE_OFFLINE").as_deref() == Ok("1")
                        && let (Some(host), Some(view)) =
                            (fingerprint.as_ref(), document.as_deref())
                    {
                        result["offline"] = json!({"host":host,"options":preview,"view":serde_json::from_slice::<Value>(view)?});
                    }
                    let data: Value = serde_json::from_slice(&output.stdout)?;
                    for (key, v) in data.as_object().ok_or("Invalid Ruvis response")? {
                        if key == "diagnostics" {
                            let entries = v.as_array().ok_or("Invalid Ruvis diagnostics")?;
                            result[key]
                                .as_array_mut()
                                .ok_or("Missing CLI diagnostics")?
                                .extend(entries.iter().cloned());
                        } else {
                            result[key] = v.clone();
                        }
                    }
                    Ok(result)
                };
                if let Some(cases) = matrix {
                    let mut reports = Vec::with_capacity(cases.len());
                    let mut ok = true;
                    for (id, preview) in cases {
                        let mut report=run(&preview,result.clone()).unwrap_or_else(|err|json!({
                            "ok":false,"diagnostics":[{"severity":"error","code":"RV0001","message":err.to_string()}]
                        }));
                        let passed = report["ok"] != false;
                        report["ok"] = passed.into();
                        report["schemaVersion"] = 1.into();
                        ok &= passed;
                        reports
                            .push(json!({"id":id,"exitCode":if passed{0}else{1},"result":report}));
                    }
                    return Ok(json!({"ok":ok,"cases":reports}));
                }
                result = run(&o.preview, result)?;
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
                    let status = if o.watch {
                        watch(
                            o,
                            &mut child,
                            program,
                            &code,
                            engine,
                            document.as_ref().unwrap(),
                        )?
                    } else {
                        execute_host(&mut child, document.as_deref(), false)?.status
                    };
                    if !status.success() {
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

fn rust_api(desktop: bool, engine: &str) -> String {
    let mut api = String::from(
        "pub use ruvis;\npub use ruvue_runtime;\n\
         pub use ruvue_runtime::{Handle, app, events, graphics, serde, serde_json, surface};\n\
         pub use ruvue_runtime::images::{ImageLoader, external_image, set_image_loader};\n",
    );
    if desktop {
        api.push_str("pub type Context = ruvue_runtime::NativeContext<ruvis::desktop::Wake>;\n");
    }
    if matches!(engine, "quickjs" | "v8") {
        writeln!(api, "pub use ruvue_{engine};").unwrap();
    }
    api
}

fn source(
    p: &Program,
    offline: bool,
    probe: bool,
    renderer: &str,
    engine: &str,
    release: bool,
    compiled: bool,
) -> String {
    let mut out = String::from("#![allow(dead_code, unused_imports)]\n");
    if let Some(module) = &p.behavior {
        let tail = host_tail(p, offline, probe, !compiled);
        out.push_str("use ::ruvue_runtime;\n");
        out.push_str(&module.marker(&p.sources[0]));
        let host = if compiled {
            Program::static_host
        } else if release {
            Program::release_host
        } else {
            Program::development_host
        };
        out.push_str(&host(
            p,
            engine,
            if offline { "software" } else { renderer },
            if offline { "inspect" } else { "desktop" },
            &tail,
        ));
        return out;
    }
    out.push_str(&p.native_source());
    out.push_str(&host_tail(p, offline, probe, false));
    out
}
fn watch(
    o: &Options,
    cmd: &mut Command,
    program: Program,
    code: &str,
    engine: &str,
    initial: &[u8],
) -> Result<std::process::ExitStatus> {
    use ruvue_backend_ruvis::WatchRevision;
    use std::time::Instant;
    use std::{io::Write, process::Stdio, time::Duration};
    let audit = env::var_os("RUVUE_WATCH_AUDIT").is_some();
    let mut styles = WatchRevision::default();
    let indexes = o
        .project
        .as_ref()
        .map(|p| p.watch_indexes())
        .unwrap_or_default();
    let mut project = o.project.clone();
    let mut tracked = inputs::Inputs::new(&program.sources, &indexes);
    let features = program.ui.features;
    let behavior = program.watch_behavior(engine);
    let mut accepted = program
        .watch_frame(engine, &o.renderer, &mut styles)?
        .accept(initial.len());
    let session = format!(
        "{}-{:x}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos(),
        ruvue_backend_ruvis::watch_wire::checksum(code.as_bytes())
    );
    let mut revision = 0;
    let mut invalidated = false;
    let mut invalid = String::new();
    let child = std::sync::Arc::new(shared_child::SharedChild::spawn(
        cmd.env("RUVUE_VIEW_WATCH", "1")
            .env("RUVUE_WATCH_SESSION", &session)
            .stdout(Stdio::piped())
            .stdin(Stdio::piped()),
    )?);
    let result = (|| {
        use std::io::{BufRead, BufReader};
        let output = child.take_stdout().unwrap();
        let prefix = format!("@ruvue-watch {session} ");
        use notify::{RecursiveMode, Watcher};
        let (wake, changed) = std::sync::mpsc::sync_channel(1);
        let eof = wake.clone();
        let ended = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let exited = ended.clone();
        let (send, acks) = std::sync::mpsc::channel();
        let tracked_indexes = indexes.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                // Retain creation/rename events for unresolved imports. Ignore unrelated
                // build output and log writes even when the previous compile failed.
                if let Ok(e) = &event
                    && !inputs::wakes(e, &tracked_indexes)
                {
                    return;
                }
                if let Err(err) = event {
                    eprintln!("Watch error {err}");
                }
                let _ = wake.try_send(());
            })?;
        // Subscribe before the initial snapshot. The resolver's package boundary
        // includes imports that are currently missing or in a sibling directory.
        let mut roots = std::collections::BTreeSet::new();
        if let Some(p) = &o.project {
            for id in p.reachable() {
                roots.insert(p.packages[id].root.clone());
            }
        } else {
            let dir = o.entry.parent().unwrap_or(Path::new("."));
            let resolver = ruvue_compiler::Resolver::standalone(dir);
            roots.insert(resolver.package(dir)?.root.clone());
        }
        for root in roots
            .iter()
            .filter(|r| !r.ancestors().skip(1).any(|p| roots.contains(p)))
        {
            watcher.watch(root, RecursiveMode::Recursive)?;
        }
        let process = child.clone();
        let exit_tx = send.clone();
        std::thread::spawn(move || {
            let _ = process.wait();
            exited.store(true, std::sync::atomic::Ordering::Release);
            let _ = exit_tx.send(None);
            let _ = eof.try_send(());
        });
        std::thread::spawn(move || {
            for row in BufReader::new(output)
                .split(b'\n')
                .map_while(std::result::Result::ok)
            {
                if let Some(status) = row.strip_prefix(prefix.as_bytes()) {
                    if send
                        .send(Some(String::from_utf8_lossy(status).trim().to_string()))
                        .is_err()
                    {
                        break;
                    }
                } else {
                    let mut out = std::io::stdout().lock();
                    let _ = out.write_all(&row);
                    let _ = out.write_all(b"\n");
                }
            }
        });
        let mut input = child.take_stdin().unwrap();
        input.write_all(initial)?;
        input.write_all(b"\n")?;
        loop {
            if !ended.load(std::sync::atomic::Ordering::Acquire) {
                tracked.wait(&changed)?;
            }
            if ended.load(std::sync::atomic::Ordering::Acquire) {
                return Ok(child.wait()?);
            }
            let start = Instant::now();
            let Some(changes) = tracked.scan(invalidated) else {
                continue;
            };
            invalidated = true;
            let failed = |stage: &str| {
                if audit {
                    eprintln!(
                        "ruvue-compile {}",
                        json!({"changes":changes,"accepted":false,"failed":stage,"elapsed_us":start.elapsed().as_micros()})
                    );
                }
            };
            if changes.indexes
                && let Some(base) = &o.project
            {
                match base.refresh_indexes() {
                    Ok(next) => {
                        project = Some(next);
                    }
                    Err(error) => {
                        if invalid != error.to_string() {
                            invalid = error.to_string();
                            eprintln!("{error}");
                        }
                        tracked.retry_indexes();
                        failed("indexes");
                        continue;
                    }
                }
            }
            let scanned = start.elapsed();
            let empty = WatchRevision::default();
            let prior = if changes.reset { &empty } else { &styles };
            let (p, mut next) =
                match prior.compile(&o.entry, project.as_ref().map(|p| p.resolver()), features) {
                    Ok(result) => result,
                    Err(e) => {
                        // A missing import may be created without another edit to its importer.
                        if invalid != e.to_string() {
                            invalid = e.to_string();
                            eprintln!("{e}");
                        }
                        failed("compile");
                        continue;
                    }
                };
            invalid.clear();
            let compiled = start.elapsed();
            if behavior.is_none() || behavior != p.watch_behavior(engine) {
                let mut candidate = source(&p, false, false, &o.renderer, engine, false, false);
                if let Err(e) = ruvue_build::bindings::install(
                    o.project.as_ref(),
                    &p.native,
                    &mut candidate,
                    true,
                ) {
                    eprintln!("{e}");
                    failed("bindings");
                    continue;
                }
                if p.behavior.is_none() || candidate != code {
                    eprintln!(
                        "Rust declarations or implementation changed. Restart to rebuild the application."
                    );
                    failed("restart");
                    continue;
                }
            }
            let prepared = start.elapsed();
            tracked.stage_images(&p.sources);
            let frame_data = match p.watch_frame(engine, &o.renderer, &mut next) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    failed("view");
                    continue;
                }
            };
            let built = start.elapsed();
            let direct = if tracked.images_pending {
                None
            } else {
                frame_data.changes(&accepted)
            };
            let compared = start.elapsed();
            let mut snapshot = None;
            let size;
            let mut patch;
            let encode = || -> std::result::Result<Vec<u8>, String> {
                let mut view =
                    frame_data
                        .program()
                        .development_ir(engine, &o.renderer, "desktop")?;
                tracked.version_images(&mut view);
                serde_json::to_vec(&view).map_err(|e| e.to_string())
            };
            if let Some((payload, full_size)) = direct {
                patch = Some(payload);
                size = full_size;
            } else {
                let data = encode()?;
                size = data.len();
                snapshot = Some(data);
                patch = None;
            }
            if size > 128 << 20 {
                eprintln!("Rust view exceeds 128 MiB");
                failed("limit");
                continue;
            }
            let changed_view = patch.as_ref().is_none_or(|v| !v.is_empty());
            let encoded = start.elapsed();
            let mut bytes = 0;
            let mut local = false;
            let mut success = true;
            if changed_view {
                'send: loop {
                    let payload = patch.as_deref().or(snapshot.as_deref()).unwrap();
                    let frame = ruvue_backend_ruvis::watch_wire::header(
                        &session,
                        revision,
                        revision + 1,
                        payload,
                    );
                    let mut transmit = || -> std::io::Result<()> {
                        bytes += payload.len();
                        write!(input, "{frame} ")?;
                        input.write_all(payload)?;
                        input.write_all(b"\n")?;
                        input.flush()
                    };
                    transmit()?;
                    let mut sent = std::time::Instant::now();
                    // One outstanding revision. A save during processing is
                    // picked up by the next source scan, including a revert.
                    loop {
                        match acks
                            .recv_timeout(Duration::from_secs(3).saturating_sub(sent.elapsed()))
                        {
                            Ok(Some(reply)) if reply == format!("{frame} ok") => {
                                revision += 1;
                                local = patch.is_some();
                                break 'send;
                            }
                            Ok(Some(reply))
                                if patch.is_some() && reply == format!("{frame} snapshot") =>
                            {
                                let data = encode()?;
                                if data.len() != size {
                                    return Err("Watch document length mismatch".into());
                                }
                                snapshot = Some(data);
                                patch = None;
                                continue 'send;
                            }
                            Ok(Some(reply)) if reply == format!("{frame} reject") => {
                                success = false;
                                break 'send;
                            }
                            Ok(None) => return Ok(child.wait()?),
                            Ok(Some(reply)) => {
                                eprintln!("Unexpected view reply {reply}");
                            }
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                transmit()?;
                                sent = std::time::Instant::now();
                            }
                            Err(_) => return Ok(child.wait()?),
                        }
                    }
                }
            }
            if audit {
                eprintln!(
                    "ruvue-compile {}",
                    json!({"changes":changes,"revision":revision,"accepted":success,"sent":changed_view,
                    "bytes":bytes,"local":local,"snapshot":snapshot.is_some(),"full_bytes":size,"scan_us":scanned.as_micros(),"compile_us":(compiled-scanned).as_micros(),
                    "lower":next.timings,"host_us":(prepared-compiled).as_micros(),"view_us":(built-prepared).as_micros(),
                    "encode_us":(encoded-compared).as_micros(),"compare_us":(compared-built).as_micros(),
                    "ack_us":if changed_view{(start.elapsed()-encoded).as_micros()}else{0}})
                );
            }
            if success {
                styles = next;
                // The compiler rereads sources after scanning. A queued edit
                // followed by a revert can have the same digest as the scan
                // while the candidate was built from the intermediate text.
                invalidated = changed.try_recv().is_ok();
                tracked.accept(&frame_data.program().sources, invalidated);
                accepted = frame_data.accept(size);
            }
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
fn execute_host(
    cmd: &mut Command,
    data: Option<&[u8]>,
    capture: bool,
) -> Result<std::process::Output> {
    use std::{io::Write, process::Stdio};
    if capture {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    if data.is_some() {
        cmd.env("RUVUE_VIEW_STDIN", "1").stdin(Stdio::piped());
    }
    let mut child = cmd.spawn()?;
    if let Some(bytes) = data
        && let Err(err) = child.stdin.take().unwrap().write_all(bytes)
    {
        let _ = child.wait_with_output();
        return Err(err.into());
    }
    Ok(child.wait_with_output()?)
}
fn desktop_script_host(program: &Program, engine: &str, renderer: &str) -> String {
    let tail = host_tail(program, false, false, true);
    format!(
        "#![allow(dead_code, unused_imports)]\n{}",
        program.development_host(engine, renderer, "desktop", &tail)
    )
}

fn host_tail(p: &Program, offline: bool, probe: bool, shared: bool) -> String {
    let mut out = String::new();
    out.push_str("fn external_image(_: &str) -> Result<std::borrow::Cow<'static,[u8]>,String>{Err(String::from(\"No external image loader\"))}\n");
    if offline {
        if !shared {
            let tags: Vec<_> = p.ui.nodes().iter().map(|n| n.primitive.as_str()).collect();
            writeln!(out, "const TAGS:&[&str]=&{tags:?};").unwrap();
        }
        if !shared && p.ui.nodes().iter().any(|node| node.primitive == "surface") {
            out.push_str(&include_str!("ruvis_preview.inc").replace("// @surface_geometry",r#"
            if let Some(l)=self.scene.surface_layout(h) {
                if let Some(d)=self.scene.surface_diagnostics(h) {
                    result["surfaceDiagnostics"]=json!({"visible":d.visible,"clipped":d.clipped,"occluded":d.occluded,"overlap":d.overlap,"transformed":d.transformed,"translucent":d.translucent,"rounded":d.rounded});
                }
                result["surface"]=json!({"content":l.content,"fitted":l.fitted,"clip":l.clip,"scale":l.scale,"visible":l.visible,"intrinsic":l.intrinsic,"pixels":l.pixels(),"localClip":l.local_clip()});
            }"#));
        } else {
            out.push_str(include_str!("ruvis_preview.inc"));
        }
        if let Some(root) = &p.behavior {
            let mut names = String::new();
            let mut public = String::new();
            for (module, m) in root.declarations().enumerate() {
                for (name, label) in m.scenario_emission_names() {
                    if name != label {
                        writeln!(public, "({module},{name:?}) => {label:?},").unwrap();
                    }
                }
                for (name, (index, _)) in &m.forwarded {
                    let fields = m
                        .event_records
                        .get(name)
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    writeln!(
                        names,
                        "({module},{name:?}) => Some(({index}, &{fields:?})),"
                    )
                    .unwrap();
                }
            }
            out.push_str(
                &include_str!("ruvis_native_events.inc")
                    .replace("// @forwarded_args", &names)
                    .replace("// @emitted_name", &public),
            );
        } else {
            out.push_str(include_str!("ruvis_script_events.inc"));
        }
        out.push_str(include_str!("ruvis_events.inc"));
        out.push_str(include_str!("ruvis_inspect.inc"));
        out.push_str(include_str!("ruvis_visual.inc"));
        out.push_str(include_str!("ruvis_input.inc"));
    } else {
        out.push_str(&ruvue_build::desktop(
            p.script.is_some() || p.behavior.is_some(),
            probe.then_some((
                if env::var("RUVUE_DESKTOP_PROBE").as_deref() == Ok("motion") {
                    include_str!("ruvis_motion.inc")
                } else if env::var("RUVUE_DESKTOP_PROBE").as_deref() == Ok("counter") {
                    include_str!("ruvis_counter.inc")
                } else if p.behavior.is_some() {
                    include_str!("ruvis_timeline.inc")
                } else {
                    include_str!("ruvis_probe.inc")
                },
                include_str!("ruvis_probe_main.inc"),
            )),
        ));
    }
    out
}

fn icu_settings() -> [Option<String>; 2] {
    ["RUVIS_ICU_PROFILE", "RUVIS_ICU_LANGUAGES"].map(|name| env::var(name).ok())
}

fn toml_path(path: &Path) -> Result<String> {
    Ok(serde_json::to_string(
        path.to_str().ok_or("Expected a UTF-8 crate path")?,
    )?)
}

fn renderer_features(
    requested: &str,
    renderer: &ruvue_build::Renderer,
    defaults: &mut Vec<&'static str>,
) -> Result<&'static str> {
    match requested {
        "software" => Ok("gpu=[]"),
        "gpu" if renderer.cargo_features.contains("gpu") => {
            defaults.push("gpu");
            Ok(r#"gpu=["ruvis/gpu"]"#)
        }
        "gpu" => Err(ruvue_build::GPU_UNVERIFIED.into()),
        _ => Err("Expected renderer software or gpu".into()),
    }
}

struct Built {
    fingerprint: Option<String>,
    binary: PathBuf,
    cached: bool,
    cache_info: Value,
    rebuilt: Vec<String>,
    _lease: fs::File,
    _lock: Option<fs::File>,
}

#[derive(Debug)]
pub(crate) struct RustFailure {
    pub diagnostics: Vec<Value>,
}
impl std::fmt::Display for RustFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for diagnostic in &self.diagnostics {
            writeln!(f, "{}", diagnostic["rendered"].as_str().unwrap_or_default())?;
            if let Some(raw) = diagnostic["rustc"]["rendered"].as_str() {
                write!(f, "{raw}")?;
            }
        }
        Ok(())
    }
}
impl std::error::Error for RustFailure {}

fn rust_diagnostic(
    o: &Options,
    module: &ruvue_compiler::rust::Module,
    host: &str,
    span: &Value,
) -> Option<Value> {
    if span["file_name"] != "main.rs" {
        return None;
    }
    let start = span["byte_start"].as_u64()? as usize;
    let length = (span["byte_end"].as_u64()? as usize).checked_sub(start)?;
    let (module, relative, end) = module.declarations().enumerate().find_map(|(i, m)| {
        let suffix = if i == 0 {
            String::new()
        } else {
            format!("_{i}")
        };
        let prefix = format!("\nmod rv_component{suffix} {{\n");
        let body = host.find(&prefix)? + prefix.len();
        // The generated host uses LF so changing an editor's line endings
        // doesn't rebuild the script. Diagnostics still use original bytes.
        let normalized = m.source.replace("\r\n", "\n");
        // emit_factory places an optional view_columns macro and a newline
        // before the user source. Neither belongs to the editor buffer.
        let generated = host.get(body..)?;
        let source_offset = generated.find(&format!("\n{normalized}\n"))? + 1;
        let relative = start.checked_sub(body + source_offset)?;
        let before = normalized.get(..relative)?;
        let lines = before.bytes().filter(|b| *b == b'\n').count();
        let extra = m
            .source
            .split_inclusive('\n')
            .take(lines)
            .filter(|line| line.ends_with("\r\n"))
            .count();
        let selected = normalized.get(relative..relative.checked_add(length)?)?;
        let begin = relative + extra;
        let mut end = begin;
        for c in selected.chars() {
            if c == '\n' && m.source.as_bytes().get(end) == Some(&b'\r') {
                end += 1;
            }
            end += c.len_utf8();
        }
        Some((m, begin, end))
    })?;
    let (path, byte) = match &module.external {
        Some(path) => (path, relative),
        None => (
            if module.path.as_os_str().is_empty() {
                &o.entry
            } else {
                &module.path
            },
            module.offset + relative,
        ),
    };
    let input = fs::read_to_string(path).ok()?;
    let before = input.get(..byte)?;
    let end_byte = byte + (end - relative);
    use editor::position;
    Some(json!({"file":path,"byte":byte,"endByte":end_byte,
        "line":before.bytes().filter(|&c|c==b'\n').count()+1,
        "column":before.rsplit('\n').next()?.chars().count()+1,
        "range":{"start":position(before),"end":position(input.get(..end_byte)?)},
        "label":span["label"],"primary":span["is_primary"]}))
}

#[derive(Clone, Copy, PartialEq)]
enum HostSource {
    Standalone,
    Pooled,
    AssembledModules,
}

#[allow(clippy::too_many_arguments)]
fn build(
    o: &Options,
    renderer: &ruvue_build::Renderer,
    engine: &str,
    source: &str,
    offline: bool,
    probe: bool,
    assets: &[packages::Asset],
    program: Option<&Program>,
    kind: HostSource,
) -> Result<(Option<Built>, Value)> {
    let checking = o.command == "check";
    let rust = program.and_then(|p| p.behavior.as_ref());
    let shared = program.is_none() || rust.is_some();
    let imports = program.map(|p| &p.native);
    let policy = cache::Cache::load()?;
    let stem = o.entry.file_stem().and_then(|s| s.to_str()).ok_or(USAGE)?;
    let mode = if offline {
        "preview"
    } else if probe {
        "probe"
    } else {
        "app"
    };
    let ruvis = renderer.root.as_ref();
    let generated = match kind {
        HostSource::AssembledModules => std::borrow::Cow::Borrowed(source),
        _ => renderer.features.assemble(source),
    };
    let source = generated.as_ref();
    let native = if !offline {
        o.project
            .as_ref()
            .map(|p| p.native())
            .transpose()?
            .flatten()
    } else {
        None
    };
    let ui_only = offline && imports.is_none_or(|i| i.is_empty());
    let mut api = if ui_only {
        vec!["ui".to_string()]
    } else {
        vec!["desktop".to_string()]
    };
    let explicit = o.host_features.is_some();
    let specialized;
    let source = if let Some(request) = &o.host_features {
        if o.renderer == "gpu" || o.complex_scripts {
            return Err(
                "Explicit --host-features currently requires software without --complex-scripts"
                    .into(),
            );
        }
        api = ruvue_build::host_features::resolve(request, ui_only)?;
        if ruvis.is_some() {
            for f in &api {
                if !renderer.cargo_features.contains(f) {
                    return Err(format!(
                        "Selected Ruvis lacks feature {f}. Use a modular --ruvis-path"
                    )
                    .into());
                }
            }
        }
        specialized = ruvue_build::host_features::specialize(source, &api);
        specialized.as_str()
    } else {
        source
    };
    let inspector = o.command == "build"
        && !offline
        && !probe
        && env::var("RUVUE_INSPECTOR_BUILD").as_deref() == Ok("1");
    let instrumented;
    let source = if inspector {
        if o.release
            || !renderer.inspector_provider
            || !renderer.cargo_features.contains("inspector-live")
        {
            return Err("Inspector requires a debug desktop build and Ruvis inspector-live with inspector-provider revision 1".into());
        }
        instrumented = ruvue_backend_ruvis::inspector_host(source, program, &o.entry)
            .ok_or("Inspector requires a reactive desktop host")?;
        api.push("inspector-live".into());
        &instrumented
    } else {
        source
    };
    let mut target = policy.target(engine);
    if o.static_crt {
        target.push("static-crt");
    }
    // Identical generated programs share a Cargo unit regardless of their source directory.
    let mut digest = Sha256::new();
    digest.update(serde_json::to_vec(&(
        if engine == "quickjs" && !o.release {
            "host-v2-qjs"
        } else {
            "host-v1"
        },
        o.network_images,
        engine,
        mode,
        &o.renderer,
        o.release,
        &ruvis,
        &native,
        (dynamic::root(), dynamic::VERSION),
        &target,
        &policy.root,
    ))?);
    digest.update(serde_json::to_vec(&(
        binary::FORMAT,
        binary::IR_VERSION,
        renderer.features,
    ))?);
    if inspector {
        digest.update(b"inspector-provider-v1");
        digest.update(source.as_bytes());
    }
    digest.update(ruvue_build::RUVIS_SNAPSHOT.as_bytes());
    digest.update(serde_json::to_vec(&icu_settings())?);
    if explicit {
        digest.update(b"host-features-v1");
        digest.update(serde_json::to_vec(&api)?);
    }
    if o.complex_scripts {
        digest.update(b"complex-scripts");
    }
    for a in assets {
        digest.update(serde_json::to_vec(&(&a.key, &a.mode, &a.sha256))?);
    }
    let (extra, facade) = if rust.is_some() {
        let deps = packages::direct_dependencies(o, None)?;
        (deps.extra, deps.facade)
    } else if let Some(bindings) = imports.filter(|v| !v.is_empty()) {
        (packages::native_dependencies(o, bindings)?, None)
    } else {
        (toml::Table::new(), None)
    };
    // Cargo puts a sibling library in the binary's extern prelude. Re-export
    // the exact runtime and renderer already selected for this host, without
    // pulling the application's desktop features into offline rendering.
    let facade = facade.map(|name| (name, rust_api(!ui_only, engine)));
    if let Some(api) = &facade {
        digest.update(b"rust-host-api-v1");
        digest.update(serde_json::to_vec(api)?);
    }
    if !extra.is_empty() {
        digest.update(serde_json::to_vec(&extra)?);
    }
    if kind != HostSource::Standalone {
        // Only standalone test fixtures, without project dependencies or native extensions.
        digest.update(b"offline-batch");
        digest.update(source.as_bytes());
    } else if rust.is_some() {
        digest.update(o.entry.canonicalize()?.to_string_lossy().as_bytes());
    } else {
        digest.update(source.as_bytes());
    }
    digest.update([o.dynamic_view as u8, o.console as u8, o.size as u8]);
    let hash = format!("{:x}", digest.finalize())[..32].to_owned();
    let name = format!("ruvue-{hash}");
    let lease = policy.lease(&hash)?;
    let host = policy.host(&hash);
    let lock = policy.open(&hash)?;
    let export = env::var_os("RUVUE_OUTPUT_DIR")
        .map(|d| PathBuf::from(d).join(format!("ruvis-{mode}-{stem}-{engine}-{hash}")));
    let mut features = vec![];
    let renderer_feature = renderer_features(&o.renderer, renderer, &mut features)?;
    if o.network_images {
        features.push("network-images");
    }
    if o.complex_scripts {
        features.push("ruvis/complex-scripts");
    }
    let defaults = if explicit {
        "default-features=false,"
    } else {
        ""
    };
    let feature_list = serde_json::to_string(&api)?;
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
incremental=false
[dependencies]
ruvis={{path={},{defaults}features={feature_list}}}
"#,
        toml_path(ruvis.ok_or("Missing verified Ruvis source")?)?
    );

    if let Some((package, path)) = native {
        writeln!(
            manifest,
            "ruvue-host={{package={package:?},path={}}}",
            toml_path(&path)?
        )?;
    }
    if offline {
        manifest.push_str("tiny-skia=\"0.12\"\n");
    }
    if shared {
        manifest.push_str("serde={version=\"1\", features=[\"derive\"]}\n");
    }
    if shared || offline || engine != "native" {
        manifest.push_str("serde_json=\"1\"\n")
    }
    // Even script-free native hosts use the shared range and SVG implementations.
    if engine == "native" {
        let (key, value) = dynamic::dependency("ruvue-runtime")?;
        writeln!(
            manifest,
            "ruvue-runtime={{{key}={}}}",
            toml::Value::String(value)
        )?;
    }
    if rust.is_some() && engine == "native" {
        features.push("script");
        manifest = manifest.replace("incremental=false", "incremental=true");
    }
    if engine != "native" {
        features.push("script");
        if engine == "v8" {
            features.push("v8")
        }
        for name in ["runtime", engine] {
            let (key, value) = dynamic::dependency(&format!("ruvue-{name}"))?;
            writeln!(
                manifest,
                "ruvue-{name}={{{key}={}}}",
                toml::Value::String(value)
            )?;
        }
    }
    writeln!(
        manifest,
        "[features]\nscript=[]\nv8=[]\ndefault={features:?}"
    )?;
    writeln!(manifest, "{renderer_feature}")?;
    if o.network_images {
        writeln!(
            manifest,
            "network-images=[\"ruvue-runtime/network-images\"]"
        )?;
    }
    if let Some((name, _)) = &facade {
        writeln!(manifest, "[lib]\nname={name:?}\npath=\"ruvue_api.rs\"")?;
    }
    let aliases = packages::merge_native(&mut manifest, extra)?;
    if let Some(path) = ruvis {
        writeln!(
            manifest,
            "[patch.{:?}]\nruvis={{path={}}}",
            ruvue_build::RUVIS_GIT,
            toml_path(path)?
        )?;
    }
    if o.size {
        manifest.push_str(include_str!("../size-profile.toml"));
    }
    // Give debug QuickJS the same interpreter budget as a release host.
    if engine == "quickjs" && !o.release {
        writeln!(manifest, "[profile.dev.package.rquickjs-sys]\nopt-level=2")?;
    }
    builder::notices(&host)?;
    let notice = if let Some(path) = &ruvis {
        let license = path.join("LICENSE");
        fs::read_to_string(&license)
            .map_err(|e| format!("Cannot read Ruvis license {}: {e}", license.display()))?
    } else {
        include_str!("../LICENSE-Ruvis.txt").to_owned()
    };
    builder::update(&host.join("LICENSE-Ruvis.txt"), &notice)?;
    let path = host.join("Cargo.toml");
    let manifest_changed = builder::update_changed(&path, &manifest)?;
    // Seal the final assembled source, feature set, implementation and resolved manifest.
    let mut unit = format!("{source}{aliases}");
    let marker = r#"/* @offline_host */"""#;
    let fingerprint = if offline && shared && unit.contains(marker) {
        let mut key = Sha256::new();
        for part in [&hash, &unit, &manifest] {
            key.update(part.len().to_le_bytes());
            key.update(part.as_bytes());
        }
        let id = format!("{:x}", key.finalize());
        unit = if kind == HostSource::AssembledModules {
            unit.replace(marker, &format!("{id:?}"))
        } else {
            unit.replacen(marker, &format!("{id:?}"), 1)
        };
        Some(id)
    } else {
        None
    };
    let mut source_changed = builder::update_changed(&host.join("main.rs"), &unit)?;
    if let Some((_, api)) = &facade {
        source_changed |= builder::update_changed(&host.join("ruvue_api.rs"), api)?;
    }
    if (kind == HostSource::AssembledModules || kind == HostSource::Pooled && fingerprint.is_some())
        && assets.is_empty()
        && let Some(binary) = prepare::restored(&host, &hash)
    {
        let cache_info = json!({"key":hash,"mode":mode,"engine":engine,"renderer":o.renderer,
            "profile":if o.release {"release"}else{"dev"},"verifiedPool":true});
        return Ok((
            Some(Built {
                fingerprint,
                binary,
                cached: true,
                cache_info,
                rebuilt: Vec::new(),
                _lease: lease,
                _lock: None,
            }),
            Value::Null,
        ));
    }
    let mut cmd = Command::new("cargo");
    cmd.args([if checking { "check" } else { "rustc" }, "--manifest-path"])
        .arg(path)
        .arg("--target-dir")
        .arg(&target)
        .arg(if rust.is_some() {
            "--message-format=json"
        } else {
            "--message-format=json-render-diagnostics"
        })
        .arg("--bin")
        .arg(&name)
        .env(
            "CARGO_INCREMENTAL",
            if rust.is_some() && !o.release {
                "1"
            } else {
                "0"
            },
        );
    if o.release {
        cmd.arg("--release");
    }
    if o.static_crt {
        let triple = crate::project::crt_target()?;
        cmd.args(["--target", triple])
            .env("RUVUE_INTERNAL_CRT_TARGET", triple)
            .env("RUSTC_WRAPPER", env::current_exe()?);
        if let Some(wrapper) = env::var_os("RUSTC_WRAPPER").filter(|v| !v.is_empty()) {
            cmd.env("RUVUE_INTERNAL_CRT_NEXT", wrapper);
        }
    }
    if !checking && cfg!(target_env = "msvc") && !o.release {
        cmd.args([
            "--",
            "-C",
            "link-arg=/DEBUG:NONE",
            "-C",
            "link-arg=/INCREMENTAL:NO",
        ]);
    }
    // Keep failed hosts discoverable so they can be pruned after an interrupted build.
    if !host.join(".ruvue-host-v1.json").is_file() {
        policy.record(&hash, engine, o.release, o.static_crt, mode, 0)?;
    }
    let out = cmd.output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let messages = || {
        stdout
            .lines()
            .filter_map(|s| serde_json::from_str::<Value>(s).ok())
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        if o.complex_scripts && err.contains("complex-scripts") && err.contains("feature") {
            return Err(format!("The selected renderer must provide ruvis/complex-scripts. Use --ruvis-path with a compatible Ruvis checkout or omit --complex-scripts.\n{err}").into());
        }
        if let Some(m) = rust {
            let mut diagnostics = vec![];
            for diag in messages().filter(|v| v["message"]["level"] == "error") {
                let msg = &diag["message"];
                let mut spans = msg["spans"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|_| diag["target"]["name"] == name)
                    .filter_map(|s| rust_diagnostic(o, m, &unit, s))
                    .collect::<Vec<_>>();
                let code = msg["code"]["code"].as_str().unwrap_or("rustc");
                let text = format!("{code} {}", msg["message"].as_str().unwrap_or_default());
                let mut d = if let Some(i) = spans.iter().position(|s| s["primary"] == true) {
                    let mut d = spans.remove(i);
                    d["rendered"] = json!(format!(
                        "{}:{}:{} {text}",
                        d["file"].as_str().unwrap_or_default(),
                        d["line"],
                        d["column"]
                    ));
                    d
                } else {
                    json!({"rendered":text})
                };
                d["code"] = json!("RV9002");
                d["severity"] = json!("error");
                d["rustcCode"] = json!(code);
                d["message"] = json!(text);
                d["related"] = json!(spans);
                d["rustc"] = msg.clone();
                diagnostics.push(d);
            }
            if !diagnostics.is_empty() {
                diagnostics.sort_by_key(|d| d["file"].is_null());
                return Err(RustFailure { diagnostics }.into());
            }
        }
        return Err(err.trim().to_owned().into());
    }
    if explicit {
        let mut artifacts = messages()
            .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"] == "ruvis");
        let first = artifacts.next().ok_or("Missing Ruvis feature report")?;
        if artifacts.next().is_some() {
            return Err("Multiple Ruvis artifacts. Check application dependencies with cargo tree -e features".into());
        }
        let actual: Vec<String> = serde_json::from_value(first["features"].clone())?;
        ruvue_build::host_features::verify(&api, &actual)?;
    }
    #[cfg(windows)]
    let icu = icu::Data::from_cargo(messages())?;
    let report = if o.json {
        let mut report = toolchain::host(messages());
        #[cfg(windows)]
        {
            report["icuData"] = icu.report();
        }
        if explicit {
            report["hostFeatures"] = json!(api);
        }
        report
    } else {
        Value::Null
    };
    if checking {
        return Ok((None, report));
    }
    let rebuilt: Vec<String> = messages()
        .filter(|v| v["reason"] == "compiler-artifact" && v["fresh"] == false)
        .filter_map(|v| v["target"]["name"].as_str().map(str::to_owned))
        .collect();
    let msg = messages()
        .find(|v| v["target"]["name"] == name && v["executable"].is_string())
        .ok_or("Missing Ruvis executable")?;
    let artifact = PathBuf::from(msg["executable"].as_str().unwrap());
    let binary = host.join(format!("app{}", env::consts::EXE_SUFFIX));
    #[cfg(windows)]
    let icu_fresh = icu.stage(&host)?;
    let fresh = msg["fresh"] == true;
    let mut linked = host.join(".linked").is_file();
    let missing = !binary.is_file();
    if !fresh || missing {
        if binary.exists() {
            fs::remove_file(&binary)?;
        }
        linked = fs::hard_link(&artifact, &binary).is_ok();
        if linked {
            fs::write(host.join(".linked"), "")?;
        } else {
            if host.join(".linked").exists() {
                fs::remove_file(host.join(".linked"))?;
            }
            fs::copy(&artifact, &binary)?;
        }
    }
    let mut assets_fresh = packages::stage(&host, assets)?;
    #[cfg(windows)]
    {
        assets_fresh &= icu_fresh;
    }
    if !shared && o.project.is_some() {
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
    let extra = if linked {
        0
    } else {
        artifact.metadata()?.len()
    };
    policy.record(&hash, engine, o.release, o.static_crt, mode, extra)?;
    let binary = if let Some(dest) = export {
        fs::create_dir_all(&dest)?;
        #[cfg(windows)]
        icu.stage(&dest)?;
        let executable = dest.join(format!("{stem}{}", env::consts::EXE_SUFFIX));
        for file in ["LICENSE-Ruvue.txt", "LICENSE-Ruvis.txt", "resources.json"] {
            if host.join(file).is_file() {
                builder::copy_changed(&host.join(file), &dest.join(file))?;
            }
        }
        packages::stage(&dest, assets)?;
        builder::copy_changed(&binary, &executable)?;
        executable
    } else {
        binary
    };
    let mut reasons = Vec::new();
    if manifest_changed {
        reasons.push("manifest-written");
    }
    if source_changed {
        reasons.push("host-source-written");
    }
    if missing {
        reasons.push("host-executable-absent");
    }
    if !fresh {
        reasons.push("cargo-rebuilt-host");
    }
    if rebuilt.iter().any(|target| target != &name) {
        reasons.push("cargo-rebuilt-dependencies");
    }
    if !assets_fresh {
        reasons.push("assets-staged");
    }
    Ok((
        Some(Built {
            fingerprint,
            binary,
            cached: fresh && assets_fresh && !missing,
            cache_info: json!({"key":hash,"mode":mode,"engine":engine,"renderer":o.renderer,
            "profile":if o.size {"size"}else if o.release {"release"}else{"dev"},"staticCrtRequested":o.static_crt,"cargoFresh":fresh,"changes":reasons}),
            rebuilt,
            _lease: lease,
            _lock: rust.is_some().then_some(lock),
        }),
        report,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_override_requires_a_real_crate_and_never_falls_back() {
        let absent = env::temp_dir().join(format!("ruvue-missing-renderer-{}", std::process::id()));
        assert!(!absent.exists());
        assert!(ruvue_build::Renderer::resolve(Some(&absent)).is_err());
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/ruvue");
        assert!(ruvue_build::Renderer::resolve(Some(&local)).is_err());
    }

    #[test]
    fn renderer_features_require_the_selected_ruvis_backend() {
        let mut renderer = ruvue_build::Renderer::default();
        let mut defaults = Vec::new();
        assert!(renderer_features("gpu", &renderer, &mut defaults).is_err());
        assert!(renderer_features("auto", &renderer, &mut defaults).is_err());
        renderer.cargo_features.insert("gpu".into());
        assert_eq!(
            renderer_features("software", &renderer, &mut defaults).unwrap(),
            "gpu=[]"
        );
        assert!(defaults.is_empty());
        assert_eq!(
            renderer_features("gpu", &renderer, &mut defaults).unwrap(),
            r#"gpu=["ruvis/gpu"]"#
        );
        assert_eq!(defaults, ["gpu"]);
    }
}
