mod batch;
mod builder;
mod cache;
mod capabilities;
mod css_contract;
mod css_reference;
mod dynamic;
mod editor;
mod elements;
mod event_contract;
mod lite;
mod packages;
mod project;
mod ruvis;
mod toolchain;
mod web_api;
use project::Options;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str =
    "ruvue new DIR [--lang rust] [--engine native] [--git URL] | init [DIR] | metadata | schema | task NAME | inspect project|assets\nCargo selection: --manifest-path Cargo.toml, -p NAME, --workspace\nruvue cache info|list|prune|clean [--dry-run] [--json]
ruvue exports [PACKAGE] [--json]\nruvue context [FILE] | capabilities | api [lite | event.NAME | rust.TYPE.MEMBER | METHOD | (native|web|electron).OWNER.MEMBER[.PARAMETER]] [--platform windows|linux|macos] [--arguments JSON_ARRAY] [--json] | list | themes | inspect TAG [--entry FILE]
Use inspect TAG --json for defaults, content rules, attributes and limitations.\nExample: ruvue inspect textarea --json. Use input for single-line text and textarea for multiline text.
ruvue ir|check|emit|prepare|build|run|preview|tree|render|test [FILE] [--json]
ruvue editor FILE [--stdin] [--format] --json returns a mapped Rust module and optional edit.\ncheck --ui [--expect-host SHA256] compares development host source without building.\ncheck --mount runs an offline application tree. check --scenario FILE.json mounts and replays a scenario. Both execute application code.\ncontext --batch --json and check --fast --batch --json read {\"id\":0,\"entry\":\"App.rv\"} lines from stdin and return ordered diagnostics.\ncheck --emit-rust --json includes generated desktop Rust after a successful full check.\ncheck --emit-rust --batch --json returns full check headers followed by rustBytes bytes of Rust. Reuse identical sources by rustSha256.\ncheck --css-reference also checks component styles with the standalone Stylo tool (RUVUE_CSS_REFERENCE).\ncheck --strict fails on reported CSS and layout warnings.\ncheck --fast validates structure and contracts only. Plain check also type-checks Rust with Cargo.
Use prepare -p NAME --json --library-input only with a verified local library receipt on stdin.
Use prepare -p LIBRARY -p APPLICATION --json to share Cargo resolution in request order.
Ruvis is the default. Use --ruvis-path CRATE, --engine native. Build/run, prepare, emit, test, render and tree accept --release. Rust native Release defaults to static UI. Use --dynamic-view for binary RVUI, emit --json for debug JSON, --console for Windows console or --size for a compact release.
Windows MSVC: build --release or build --size accepts --static-crt for portable apps. Otherwise Cargo controls CRT linkage.
Use --host-features window,svg,png,clipboard-files,accessibility or ui-core,svg,png with registry Ruvis or a modular --ruvis-path. Omit for full defaults.\nUse --complex-scripts with a renderer offering compiled segmentation dictionaries.\nDesktop build/run accept --renderer software|gpu (default software). GPU rendering requires per-frame hardware evidence from the selected Ruvis renderer. See capabilities desktopRenderers.
Ruvis preview accepts --width N --height N. Ruvis run/preview accept --smoke and Rust and script --watch.
Tree/render/test accept --width N --height N --scale N --theme light|dark|system --motion system|reduce|no-preference. Tree and render also accept --advance-ms N.
render [--output preview.png] | test (--scenario FILE.json | --matrix CASES.json)
RUVUE_DEV_HOST=auto|required|off selects the development host.
Default entry: Cargo.toml [package.metadata.ruvue], App.rv or App.vue.";
fn main() -> ExitCode {
    if let Some(target) = env::var_os("RUVUE_INTERNAL_CRT_TARGET") {
        return project::wrap_rustc(target);
    }
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|x| matches!(x.as_str(), "--help" | "-h")) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let json = args.iter().any(|x| x == "--json");
    let result = if cfg!(debug_assertions)
        && args == ["--json"]
        && env::var_os("RUVUE_PREPARE_OFFLINE").is_some()
    {
        ruvis::prepare_offline()
    } else if args.first().is_some_and(|s| s == "cache") {
        cache::command(&args)
    } else {
        match Options::parse() {
            Ok(o) if o.batch_renderer.is_some() => return batch::run(o),
            options => options.and_then(packages::dispatch),
        }
    };
    let mut data = match result {
        Ok(v) => v,
        Err(e) if json => json_error(e),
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

fn json_error(error: Box<dyn std::error::Error>) -> Value {
    match error {
        e if e.is::<ruvis::RustFailure>() => {
            let report = e.downcast_ref::<ruvis::RustFailure>().unwrap();
            json!({"ok":false,"diagnostics":report.diagnostics})
        }
        e if e.is::<ruvue_backend_ruvis::Diagnostic>() => {
            let d = e.downcast_ref::<ruvue_backend_ruvis::Diagnostic>().unwrap();
            json!({"ok":false,"diagnostics":[{"code":"RV9002","severity":"error","file":d.file,"line":d.line,"column":d.column,"byte":d.byte,"message":d.message,"rendered":d.to_string()}]})
        }
        e => {
            json!({"ok":false,"diagnostics":[{"code":"RV0001","severity":"error","message":e.to_string(),"suggestion":"Check command options, project paths and the reported operation."}]})
        }
    }
}
