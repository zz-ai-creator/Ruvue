use super::*;

#[derive(Default, Clone)]
pub struct Options {
    pub command: String,
    pub package: Option<String>,
    pub git: Option<String>,
    pub lang: Option<String>,
    pub workspace: bool,
    pub project: Option<packages::Project>,
    pub engine: String,
    pub renderer: String,
    pub texture: bool,
    pub network_images: bool,
    pub complex_scripts: bool,
    pub host_features: Option<Vec<String>>,
    pub backend: String,
    pub ruvis_path: Option<PathBuf>,
    pub entry: PathBuf,
    pub tag: Option<String>,
    pub release: bool,
    pub dynamic_view: bool,
    pub console: bool,
    pub size: bool,
    pub static_crt: bool,
    pub watch: bool,
    pub fast: bool,
    pub strict: bool,
    pub css_reference: bool,
    pub emit_rust: bool,
    pub batch_renderer: Option<std::sync::Arc<ruvue_build::Renderer>>,
    pub mount: bool,
    pub ui: bool,
    pub expect_host: Option<String>,
    pub stdin: bool,
    pub format: bool,
    pub json: bool,
    pub manifest: Option<PathBuf>,
    pub preview: Value,
    pub matrix: Option<PathBuf>,
}
impl Options {
    pub fn parse() -> Result<Self> {
        let mut args = env::args().skip(1).filter(|s| s != "--json");
        let command = args.next().ok_or(USAGE)?;
        let mut opts = Self {
            json: env::args().any(|a| a == "--json"),
            command: command.clone(),

            backend: "ruvis".into(),
            preview: json!({"command":command}),
            ..Self::default()
        };
        let mut batch = false;
        let mut explicit = false;
        let mut target = None;
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(USAGE);
            match arg.as_str() {
                "--stdin" if command == "editor" && !opts.stdin => opts.stdin = true,
                "--format" if command == "editor" && !opts.format => opts.format = true,
                "--ui" if command == "check" && !opts.ui => opts.ui = true,
                "--expect-host" if command == "check" && opts.expect_host.is_none() => {
                    opts.expect_host = Some(value()?);
                }
                "--batch" if matches!(command.as_str(), "context" | "check") && !batch => {
                    batch = true
                }
                "--css-reference" if command == "check" && !opts.css_reference => {
                    opts.css_reference = true
                }
                "--strict" if command == "check" && !opts.strict => opts.strict = true,
                "--fast" if command == "check" && !opts.fast => opts.fast = true,
                "--manifest-path" => opts.manifest = Some(value()?.into()),
                "--package" | "-p" => opts.package = Some(value()?),
                "--workspace" => opts.workspace = true,
                "--git" if command == "new" && opts.git.is_none() => {
                    let url = value()?;
                    if url.trim().is_empty()
                        || url.starts_with('-')
                        || url.chars().any(char::is_control)
                    {
                        return Err("Expected a Cargo Git URL".into());
                    }
                    opts.git = Some(url);
                }
                "--backend" => opts.backend = value()?,
                "--lang" if command == "new" && opts.lang.is_none() => opts.lang = Some(value()?),
                "--engine" => opts.engine = value()?,
                "--texture-d3d11"
                    if matches!(
                        command.as_str(),
                        "build" | "run" | "tree" | "test" | "render"
                    ) =>
                {
                    opts.texture = true
                }
                "--host-features"
                    if matches!(
                        command.as_str(),
                        "check" | "run" | "build" | "preview" | "render" | "test" | "tree"
                    ) && opts.host_features.is_none() =>
                {
                    opts.host_features = Some(ruvue_build::host_features::normalize(
                        value()?.split(',').map(str::to_owned),
                    )?);
                }
                "--complex-scripts"
                    if matches!(
                        command.as_str(),
                        "check" | "run" | "build" | "preview" | "render" | "test" | "tree"
                    ) && !opts.complex_scripts =>
                {
                    opts.complex_scripts = true
                }
                "--network-images"
                    if matches!(
                        command.as_str(),
                        "run" | "build" | "preview" | "render" | "test" | "tree"
                    ) =>
                {
                    opts.network_images = true
                }
                "--renderer" => {
                    if !matches!(command.as_str(), "build" | "run") {
                        return Err("--renderer requires build or run".into());
                    }
                    opts.renderer = match value()?.as_str() {
                        "software" => "software",
                        "gles" if cfg!(windows) => "gles",
                        "gles" => {
                            return Err("GLES desktop rendering requires Windows ANGLE".into());
                        }
                        _ => return Err("Expected renderer software or gles".into()),
                    }
                    .into();
                }
                "--ruvis-path" => opts.ruvis_path = Some(value()?.into()),
                "--target" => target = Some(value()?),
                "--dynamic-view"
                    if matches!(
                        command.as_str(),
                        "build" | "run" | "tree" | "test" | "emit" | "render"
                    ) =>
                {
                    opts.dynamic_view = true
                }
                "--console" if matches!(command.as_str(), "build" | "run" | "emit") => {
                    opts.console = true
                }
                "--static-crt" if command == "build" => opts.static_crt = true,
                "--size" if matches!(command.as_str(), "build" | "run") => {
                    opts.size = true;
                    opts.release = true;
                }
                "--release"
                    if matches!(
                        command.as_str(),
                        "build" | "run" | "tree" | "test" | "emit" | "render" | "prepare"
                    ) =>
                {
                    opts.release = true
                }
                "--watch" if matches!(command.as_str(), "run" | "preview") => opts.watch = true,
                "--smoke" if matches!(command.as_str(), "preview" | "run") => {
                    opts.preview["smoke"] = true.into()
                }
                "--emit-rust" if command == "check" && !opts.emit_rust => opts.emit_rust = true,
                "--mount" if command == "check" => opts.mount = true,
                "--matrix" if command == "test" => {
                    if opts.matrix.replace(PathBuf::from(value()?)).is_some() {
                        return Err("Pass only one --matrix file".into());
                    }
                }
                "--scenario" if matches!(command.as_str(), "test" | "check") => {
                    opts.preview["scenario"] = value()?.into();
                    opts.mount = command == "check";
                }
                "--output" if command == "render" => opts.preview["output"] = value()?.into(),
                "--advance-ms" if matches!(command.as_str(), "render" | "tree") => {
                    let ms = value()?
                        .parse::<u64>()
                        .ok()
                        .filter(|ms| *ms <= 3_600_000)
                        .ok_or("Expected 0..3600000 ms")?;
                    opts.preview["advanceMs"] = ms.into();
                }
                "--motion" if matches!(command.as_str(), "render" | "tree" | "test") => {
                    let mode = value()?;
                    if !matches!(mode.as_str(), "reduce" | "no-preference" | "system") {
                        return Err("Expected reduce, no-preference or system".into());
                    }
                    opts.preview["motion"] = mode.into();
                }
                "--theme" if matches!(command.as_str(), "render" | "tree" | "test") => {
                    let theme = value()?;
                    if !matches!(theme.as_str(), "light" | "dark" | "system") {
                        return Err("Expected light, dark or system".into());
                    }
                    opts.preview["theme"] = theme.into();
                }
                "--width" | "--height" | "--scale"
                    if matches!(command.as_str(), "render" | "tree" | "test")
                        || (command == "preview" && arg != "--scale") =>
                {
                    let n = value()?.parse::<f64>()?;
                    if !n.is_finite() || n <= 0. || n > if arg == "--scale" { 8. } else { 16384. } {
                        return Err("Invalid dimensions or scale".into());
                    }
                    opts.preview[&arg[2..]] = n.into();
                }
                "--entry" => {
                    opts.entry = value()?.into();
                    explicit = true;
                }
                _ if !arg.starts_with('-')
                    && matches!(command.as_str(), "inspect" | "api" | "task" | "exports")
                    && opts.tag.is_none() =>
                {
                    opts.tag = Some(arg)
                }
                _ if !arg.starts_with('-') && !explicit => {
                    opts.entry = arg.into();
                    explicit = true;
                }
                _ => return Err(USAGE.into()),
            }
        }
        if opts.emit_rust
            && (!opts.json || opts.fast || opts.ui || opts.mount || opts.workspace || opts.strict)
        {
            return Err("Use check --emit-rust --json for a full check without --strict".into());
        }
        if batch {
            if !opts.json
                || explicit
                || opts.workspace
                || opts.manifest.is_some()
                || opts.package.is_some()
                || opts.ui
                || opts.mount
                || opts.css_reference
                || (command == "check" && !opts.fast && !opts.emit_rust)
            {
                return Err("Use --batch --json with context, check --fast or check --emit-rust and entries on stdin".into());
            }
            opts.batch_renderer = Some(std::sync::Arc::new(ruvue_build::Renderer::resolve(
                opts.ruvis_path.as_deref(),
            )?));
        }
        if command == "render" && opts.preview["output"].is_null() {
            opts.preview["output"] = "preview.png".into();
        }
        if command == "new" && !explicit {
            return Err("Pass a new project directory".into());
        }
        if opts.expect_host.is_some() && !opts.ui {
            return Err("--expect-host requires check --ui".into());
        }
        if opts.ui {
            if opts.fast || opts.release || opts.texture || opts.workspace {
                return Err("Use check --ui on one development application without --fast, --release or textures".into());
            }
            opts.fast = true;
        }
        if opts.mount && (opts.fast || opts.workspace) {
            return Err("Mounted checks require one application without --fast or --ui".into());
        }
        if opts.host_features.is_some() && opts.fast {
            return Err("--host-features requires a generated host".into());
        }
        if opts.complex_scripts && opts.fast {
            return Err(
                "--complex-scripts needs a generated host, unavailable with --fast or --ui".into(),
            );
        }
        if opts.backend != "ruvis" {
            return Err(format!("Unavailable UI backend {}. Use ruvis", opts.backend).into());
        }
        if target.is_some_and(|name| name != "rust") {
            return Err("Ruvis requires --target rust".into());
        }
        if opts.workspace && (explicit || opts.package.is_some()) {
            return Err("Cannot combine --workspace with a file or -p".into());
        }
        if command == "init" && !explicit {
            opts.entry = env::current_dir()?
        }
        if opts.static_crt {
            if !opts.release {
                return Err("--static-crt requires build --release or build --size".into());
            }
            crt_target()?;
        }
        Ok(opts)
    }
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.engine.as_str(), "native" | "quickjs" | "v8") {
            return Err(format!(
                "Unavailable engine '{}'. Choose native, quickjs or v8",
                self.engine
            )
            .into());
        }
        if self.texture
            && (!cfg!(windows)
                || (matches!(self.command.as_str(), "run" | "build") && self.renderer != "gles"))
        {
            return Err("D3D11 texture presentation requires Windows and --renderer gles".into());
        }
        if self.renderer != "software" && !(cfg!(windows) && self.renderer == "gles") {
            return Err("Unavailable desktop renderer".into());
        }
        Ok(())
    }
}
pub fn create_ruvis(options: &Options) -> Result<Value> {
    let dir = &options.entry;
    let init = options.command == "init";
    let git = options.git.as_deref();
    let lang = options
        .lang
        .as_deref()
        .unwrap_or(if init { "js" } else { "rust" });
    let engine = match (lang, options.engine.as_str()) {
        ("rust", "" | "native") => "native",
        ("js" | "ts", "" | "quickjs") => "quickjs",
        ("js" | "ts", "v8") => "v8",
        _ => {
            return Err(
                "Use --lang rust with --engine native or --lang js|ts with --engine quickjs|v8"
                    .into(),
            );
        }
    };
    if !init && dir.exists() {
        return Err("Choose a new project directory".into());
    }
    if init && !dir.is_dir() {
        return Err("Expected an existing directory".into());
    }
    fs::create_dir_all(dir)?;
    let dir = &dir.canonicalize()?;
    let manifest = dir.join("Cargo.toml");
    let existing = manifest.is_file();
    let mut text = if existing {
        let text = fs::read_to_string(&manifest)?;
        let data: toml::Value = toml::from_str(&text)?;
        let pkg = data
            .get("package")
            .ok_or("Initialize a Cargo package, not a virtual workspace")?;
        if pkg.get("metadata").and_then(|m| m.get("ruvue")).is_some() {
            return Err("Already initialized".into());
        }
        text
    } else {
        let name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Expected a package name")?;
        if name.is_empty()
            || name.starts_with(|c: char| c.is_ascii_digit())
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err("Invalid Cargo package name".into());
        }
        format!("[package]\nname = {name:?}\nversion = \"0.1.0\"\nedition = \"2024\"\n")
    };
    let entry = [
        "src/App.rv",
        "src/App.vue",
        "src/App.ruvue",
        "App.rv",
        "App.vue",
        "App.ruvue",
    ]
    .into_iter()
    .find(|p| dir.join(p).is_file());
    let app = entry.unwrap_or("src/App.rv").to_owned();
    text.push_str(&format!("\n[package.metadata.ruvue]\nentry = {app:?}\n"));
    if entry.is_none() && !dir.join("smoke.json").exists() {
        text.push_str("scenario = \"smoke.json\"\n")
    }
    let native = !existing
        && !dir.join("build.rs").exists()
        && !dir.join("src/main.rs").exists()
        && !dir.join("src/lib.rs").exists();
    if native {
        if !init {
            text.push_str(&format!(
                "\n[package.metadata.ruvue.runtime]\nengine = {engine:?}\n"
            ));
        }
        for (kind, name) in [
            ("dependencies", "ruvue"),
            ("build-dependencies", "ruvue-build"),
        ] {
            if lang == "rust" && name == "ruvue-build" {
                continue;
            }
            let (key, source) = if let Some(url) = git {
                ("git", url.to_owned())
            } else {
                dynamic::dependency(name)?
            };
            let value = toml::Value::String(source);
            let features = match name {
                "ruvue" if lang == "rust" => ", default-features = false".to_string(),
                "ruvue" => format!(", default-features = false, features = [{engine:?}]"),
                _ => String::new(),
            };
            text.push_str(&format!(
                "\n[{kind}]\n{name} = {{ {key} = {value}{features} }}\n"
            ));
        }
    }
    if native {
        text.push_str("\n[features]\nconsole = []\n");
        if lang == "rust" {
            text.push_str("dynamic-view = []\n");
        }
        if engine == "v8" {
            text.push_str("default = [\"v8\"]\nv8 = [\"ruvue/v8\"]\n");
        }
    }
    let data: toml::Value = toml::from_str(&text)?;
    for d in ["src", "assets"] {
        fs::create_dir_all(dir.join(d))?
    }
    if !init {
        fs::write(dir.join("AGENTS.md"), include_str!("starter-agents.md"))?;
    }
    if native && lang == "rust" {
        fs::write(
            dir.join("src/main.rs"),
            "#![cfg_attr(all(windows, not(debug_assertions), not(feature = \"console\")), windows_subsystem = \"windows\")]\nruvue::prepared!();\n\nfn main() {\n    run();\n}\n",
        )?;
    } else if native {
        fs::write(
            dir.join("build.rs"),
            "fn main() -> Result<(), Box<dyn std::error::Error>> {\n    ruvue_build::compile()\n}\n",
        )?;
        fs::write(
            dir.join("src/main.rs"),
            "#![cfg_attr(all(windows, not(debug_assertions), not(feature = \"console\")), windows_subsystem = \"windows\")]\nfn main() {\n    ruvue::run!();\n}\n",
        )?;
    } else if data.get("lib").is_none()
        && !dir.join("src/lib.rs").exists()
        && !dir.join("src/main.rs").exists()
    {
        fs::write(
            dir.join("src/lib.rs"),
            "//! Component sources are exported through Cargo metadata.\n",
        )?;
    }
    if !dir.join("LICENSE-Ruvue.txt").exists() {
        builder::notices(dir)?;
    }
    if !dir.join(".gitignore").exists() {
        fs::write(dir.join(".gitignore"), "/target/\n/preview.png\n")?;
    }
    if entry.is_none() {
        let script = if lang == "rust" {
            r#"<script lang="rust">
type State = i32;

fn init() -> State {
    0
}

fn increment(n: &mut State) {
    *n = n.saturating_add(1);
}
</script>"#
                .to_string()
        } else {
            r#"<script setup>
const count = ref(0)
function increment() { count.value++ }
</script>"#
                .replace(
                    "<script setup>",
                    if lang == "ts" {
                        r#"<script setup lang="ts">"#
                    } else {
                        "<script setup>"
                    },
                )
        };
        let view = r#"
<template>
  <window title="Counter" width="320px" height="180px">
    <div class="stack">
      <text>{{ count }}</text>
      <button class="action" @click="increment()">Increment</button>
    </div>
  </window>
</template>
<style scoped>
.stack { display: flex; flex-direction: column; padding: 24px; gap: 16px; }
.action { display: flex; padding: 10px; background: #5242bc; color: #fff; border-radius: 8px; }
</style>
"#
        .replace(
            "{{ count }}",
            if lang == "rust" {
                "{{ state }}"
            } else {
                "{{ count }}"
            },
        );
        fs::write(dir.join(&app), script + &view)?;
        if !dir.join("smoke.json").exists() {
            fs::write(
                dir.join("smoke.json"),
                r#"[{"assertVisible":"0"},{"click":"Increment"},{"assertVisible":"1"}]"#,
            )?;
        }
    }
    fs::write(&manifest, &text)?;
    if !existing
        && dir
            .ancestors()
            .skip(1)
            .any(|d| d.join("Cargo.toml").is_file())
    {
        // Honor wildcard membership. Keep an unlisted nested app self-contained.
        let out = Command::new("cargo")
            .current_dir(dir)
            .args(["metadata", "--format-version", "1", "--no-deps"])
            .output()?;
        if !out.status.success() {
            let message = String::from_utf8_lossy(&out.stderr);
            if !message.contains("believes it's in a workspace") {
                return Err(message.to_string().into());
            }
            text.push_str("\n[workspace]\n");
            fs::write(&manifest, text)?;
        }
    }
    Ok(json!({"backend":"ruvis","project":dir,"entry":app}))
}

pub fn crt_target() -> crate::Result<&'static str> {
    match (cfg!(all(windows, target_env = "msvc")), env::consts::ARCH) {
        (true, "x86_64") => Ok("x86_64-pc-windows-msvc"),
        (true, "x86") => Ok("i686-pc-windows-msvc"),
        (true, "aarch64") => Ok("aarch64-pc-windows-msvc"),
        _ => Err("--static-crt requires Windows MSVC".into()),
    }
}

// Cargo has already resolved encoded, environment and configuration flags.
// Apply the override to target probes and dependencies, never host proc macros.
pub fn wrap_rustc(target: std::ffi::OsString) -> std::process::ExitCode {
    use std::process::{Command, ExitCode};
    let mut args = env::args_os().skip(1);
    let Some(compiler) = args.next() else {
        return ExitCode::FAILURE;
    };
    let mut cmd = if let Some(next) = env::var_os("RUVUE_INTERNAL_CRT_NEXT") {
        let mut wrapper = Command::new(next);
        wrapper.arg(compiler);
        wrapper
    } else {
        Command::new(compiler)
    };
    let mut flags: Vec<_> = args.collect();
    append_crt(&mut flags, &target);
    cmd.args(flags)
        .env_remove("RUVUE_INTERNAL_CRT_TARGET")
        .env_remove("RUVUE_INTERNAL_CRT_NEXT");
    match cmd.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("Could not run Rust compiler: {error}");
            ExitCode::FAILURE
        }
    }
}

fn append_crt(flags: &mut Vec<std::ffi::OsString>, target: &std::ffi::OsStr) {
    if flags
        .windows(2)
        .any(|w| w[0] == "--target" && w[1] == target)
    {
        flags.push("-Ctarget-feature=+crt-static".into());
    }
}

#[cfg(test)]
#[test]
fn crt_override_preserves_target_flags_and_skips_host() {
    use std::ffi::{OsStr, OsString};
    let target = OsStr::new("x86_64-pc-windows-msvc");
    let mut args = vec![
        OsString::from("--cfg"),
        "value=\"a b\"".into(),
        "-Ctarget-feature=-crt-static".into(),
    ];
    let host = args.clone();
    append_crt(&mut args, target);
    assert_eq!(args, host);
    args.extend([OsString::from("--target"), target.into()]);
    let original = args.clone();
    append_crt(&mut args, target);
    assert_eq!(&args[..original.len()], original);
    assert_eq!(args.last().unwrap(), "-Ctarget-feature=+crt-static");
}
