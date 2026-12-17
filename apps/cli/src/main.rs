mod builder;
mod dynamic;
mod project;
mod ruvis;
use project::Options;
#[cfg(feature = "slint")]
use ruvue_backend_slint::{Registry, capabilities};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str =
    "ruvue new DIR | context [FILE] | capabilities | list | themes | inspect TAG [--entry FILE]
ruvue ir|check|emit|build|run|preview|tree|render|test [FILE] [--json]
Use --backend slint|ruvis, --ruvis-path CRATE, --engine native|quickjs|v8, --lib [NS=]PATH. Build/run and Ruvis tree accept --release.
Ruvis preview accepts --width N --height N. Ruvis run/preview accept --smoke.
Tree/render/test accept --width N --height N --scale N --theme light|dark|system.
render [--output preview.png] | test --scenario FILE.json
Default entry: ruvue.json, App.ruvue or App.vue.";
fn execute(o: &Options) -> Result<Value> {
    if o.backend == "ruvis" {
        return ruvis::execute(o);
    }
    #[cfg(feature = "slint")]
    return slint(o);
    #[cfg(not(feature = "slint"))]
    Err("This CLI build only includes Ruvis".into())
}
#[cfg(feature = "slint")]
fn slint(o: &Options) -> Result<Value> {
    let cmd = o.command.as_str();
    match cmd {
        "new" => return project::create(&o.entry),
        "capabilities" => return Ok(capabilities()),
        "ir" | "context" | "themes" | "list" | "inspect" | "emit" | "build" | "run" | "tree"
        | "render" | "test" | "check" => {}
        _ => return Err(USAGE.into()),
    }
    let mut reg = Registry::new().map_err(|e| e.message)?;
    for spec in &o.libraries {
        let (ns, path) = spec.split_once('=').unwrap_or(("", spec));
        reg.add(ns, Path::new(path)).map_err(|e| e.message)?;
    }
    let names = reg.names().collect::<Vec<_>>();
    if cmd == "themes" {
        return Ok(reg.themes());
    }
    if cmd == "list" && !o.json {
        return Ok(Value::String(names.join("\n")));
    }
    if cmd == "inspect" {
        let tag = o.tag.as_deref().ok_or("Expected a component name")?;
        if let Some(info) = reg.metadata(tag) {
            return Ok(if o.json {
                info
            } else {
                reg.describe(tag).unwrap().into()
            });
        }
    }
    let mut context = json!({"backend":o.backend,"engine":o.engine,"entry":o.entry,"manifest":o.manifest,"libraries":o.libraries,
        "capabilities":capabilities(),"themes":reg.themes(),"registered":names,"components":[],
        "commands":["ruvue ir --json","ruvue inspect TAG --json","ruvue check --json","ruvue render","ruvue tree --json","ruvue test --scenario FILE","ruvue build --release"]});
    if o.entry.as_os_str().is_empty() {
        return match cmd {
            "context" => Ok(context),
            "list" => Ok(json!({"registered":names,"components":[]})),
            "inspect" => Err("Unknown component. Pass --entry FILE for local imports".into()),
            _ => Err("Pass an entry file or create ruvue.json".into()),
        };
    }
    let src = fs::read_to_string(&o.entry).map_err(|e| format!("{}: {e}", o.entry.display()))?;

    let preview = matches!(cmd, "tree" | "render" | "test").then(|| ruvue_backend_slint::Preview {
        resize_width: o.preview["width"].is_number(),
        resize_height: o.preview["height"].is_number(),
        theme: o.preview["theme"].as_str().map(String::from),
    });
    let g = match ruvue_backend_slint::compile_for_target(&src, &reg, &o.entry, preview) {
        Ok(g) => g,
        Err(e) => {
            if cmd == "context" || cmd == "list" {
                context["diagnostics"] = json!([e.structured(&o.entry, &src)]);
                context["ok"] = false.into();
                return Ok(context);
            }
            if o.json {
                return Ok(json!({"ok":false,"diagnostics":[e.structured(&o.entry,&src)]}));
            }
            return Err(e.render(&o.entry, &src).into());
        }
    };
    let js = g.javascript.as_deref();
    if js.is_some() && o.engine == "native" {
        return Err("Script setup requires QuickJS or V8. Remove --engine native.".into());
    }
    let engine = if js.is_some() {
        o.engine.as_str()
    } else {
        "native"
    };
    if let Some(code) = js {
        for (name, policy) in &o.policies {
            let types = g
                .events
                .get(name)
                .ok_or_else(|| format!("Unknown runtime event {name}"))?;
            match policy.as_str() {
                "latest" | "ordered" => {}
                "accumulate"
                    if !types.is_empty()
                        && types.iter().all(|t| matches!(t.as_str(), "int" | "float")) => {}
                _ => {
                    return Err(format!("Invalid runtime event policy for {name}: {policy}").into());
                }
            }
        }
        context["script"] = json!({"file":o.entry,"models":g.models,"events":g.events,"dispatch":"worker","policies":o.policies});
        if matches!(cmd, "check" | "build" | "run" | "tree" | "render" | "test") {
            dynamic::check(&o.entry, code, engine)?;
        }
    }
    context["effectiveEngine"] = engine.into();
    match cmd {
        "inspect" => {
            let items = g
                .components
                .iter()
                .filter(|c| c["alias"] == o.tag.as_deref().unwrap())
                .collect::<Vec<_>>();
            if items.is_empty() {
                return Err("Unknown component".into());
            }
            return Ok(json!({"components":items}));
        }
        "list" => return Ok(json!({"registered":names,"components":g.components})),
        "context" => {
            context["components"] = json!(g.components);
            context["files"] = json!(
                std::iter::once(o.entry.display().to_string())
                    .chain(
                        g.components
                            .iter()
                            .filter_map(|c| c["file"].as_str().map(String::from))
                    )
                    .collect::<std::collections::BTreeSet<_>>()
            );
            for path in &g.scripts {
                context["files"].as_array_mut().unwrap().push(json!(path));
            }
            return Ok(context);
        }
        "ir" => {
            return Ok(
                json!({"irVersion":1,"backend":o.backend,"engine":engine,"entry":0,"sources":g.ir_sources(),"components":g.ir,"models":g.models,"events":g.events}),
            );
        }
        "emit" => {
            return Ok(if o.json {
                json!({"backend":o.backend,"slint":g.slint,"javascript":js,"engine":engine})
            } else {
                g.slint.into()
            });
        }
        _ => {}
    }
    let (failed, diagnostics) = g.diagnostics();
    if !o.json {
        for d in &diagnostics {
            eprintln!("{}", d["rendered"].as_str().unwrap());
        }
        if failed {
            return Err("Slint validation failed".into());
        }
    }
    if failed || cmd == "check" {
        return Ok(if o.json {
            json!({"backend":o.backend,"engine":engine,"ok":!failed,"diagnostics":diagnostics})
        } else {
            Value::Null
        });
    }
    let (binary, cached) = builder::build(o, &g, js)?;
    if matches!(cmd, "test" | "render" | "tree") {
        let result = Command::new(&binary).arg(o.preview.to_string()).output()?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr)
                .trim()
                .to_owned()
                .into());
        }
        let mut data: Value = serde_json::from_slice(&result.stdout)?;
        if cmd == "tree" {
            data["structure"] = g.structure;
        }
        data["backend"] = o.backend.clone().into();
        data["engine"] = engine.into();
        data["cached"] = cached.into();
        return Ok(data);
    }
    if cmd == "run" && !Command::new(&binary).status()?.success() {
        return Err("Native application exited unsuccessfully".into());
    }
    Ok(if o.json {
        json!({"backend":o.backend,"engine":engine,"executable":binary,"cached":cached,"diagnostics":diagnostics})
    } else {
        binary.display().to_string().into()
    })
}
fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|x| matches!(x.as_str(), "--help" | "-h")) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let json = args.iter().any(|x| x == "--json");
    let mut data = match Options::parse().and_then(|o| execute(&o)) {
        Ok(v) => v,
        Err(e) if json => {
            json!({"ok":false,"diagnostics":[{"code":"RV0001","severity":"error","message":e.to_string(),"suggestion":"Check command options, project paths and the reported operation."}]})
        }
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let ok = data["ok"] != false;
    if json {
        data["schemaVersion"] = 1.into();
        data["ok"] = ok.into();
        println!("{data}");
    } else if let Some(s) = data.as_str() {
        print!("{s}");
        if !s.ends_with('\n') {
            println!();
        }
    } else if !data.is_null() {
        println!("{}", serde_json::to_string_pretty(&data).unwrap());
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
