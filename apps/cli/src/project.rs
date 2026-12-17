use super::*;

#[derive(Default)]
pub struct Options {
    pub command: String,
    pub engine: String,
    pub renderer: String,
    pub backend: String,
    pub ruvis_path: Option<PathBuf>,
    pub entry: PathBuf,
    pub tag: Option<String>,
    pub release: bool,
    pub json: bool,
    pub manifest: Option<PathBuf>,
    pub preview: Value,
}
impl Options {
    pub fn parse() -> Result<Self> {
        let mut args = env::args().skip(1).filter(|s| s != "--json");
        let command = args.next().ok_or(USAGE)?;
        let mut opts = Self {
            json: env::args().any(|a| a == "--json"),
            command: command.clone(),
            engine: "quickjs".into(),
            renderer: "software".into(),
            backend: "ruvis".into(),
            preview: json!({"command":command}),
            ..Self::default()
        };
        let cwd = env::current_dir()?;
        if command != "new" {
            opts.manifest = cwd
                .ancestors()
                .map(|d| d.join("ruvue.json"))
                .find(|p| p.is_file());
            if let Some(path) = &opts.manifest {
                let dir = path.parent().unwrap();
                let config: Value = serde_json::from_slice(&fs::read(path)?)?;
                if let Some(value) = config.get("backend") {
                    opts.backend = value.as_str().ok_or("Expected a backend name")?.into();
                }
                if let Some(v) = config.get("ruvisPath") {
                    opts.ruvis_path =
                        Some(dir.join(v.as_str().ok_or("Expected ruvisPath string")?));
                }
                if let Some(rt) = config.get("runtime") {
                    if rt.get("events").is_some() {
                        return Err("Unsupported manifest option runtime.events".into());
                    }
                    opts.engine = rt["engine"]
                        .as_str()
                        .ok_or("Expected runtime.engine")?
                        .into();
                }
                opts.entry = dir.join(
                    config["entry"]
                        .as_str()
                        .ok_or("ruvue.json requires a string entry")?,
                );
                if config.get("libraries").is_some() {
                    return Err("Import components directly from script setup".into());
                }
            } else {
                opts.entry = ["App.ruvue", "App.vue"]
                    .iter()
                    .map(PathBuf::from)
                    .find(|p| p.is_file())
                    .unwrap_or_default();
            }
        }
        let mut explicit = false;
        let mut target = None;
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(USAGE);
            match arg.as_str() {
                "--backend" => opts.backend = value()?,
                "--engine" => opts.engine = value()?,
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
                "--release" if matches!(command.as_str(), "build" | "run" | "tree") => {
                    opts.release = true
                }
                "--smoke" if matches!(command.as_str(), "preview" | "run") => {
                    opts.preview["smoke"] = true.into()
                }
                "--scenario" if command == "test" => opts.preview["scenario"] = value()?.into(),
                "--output" if command == "render" => opts.preview["output"] = value()?.into(),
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
                _ if !arg.starts_with('-') && command == "inspect" && opts.tag.is_none() => {
                    opts.tag = Some(arg)
                }
                _ if !arg.starts_with('-') && !explicit => {
                    opts.entry = arg.into();
                    explicit = true;
                }
                _ => return Err(USAGE.into()),
            }
        }
        if command == "test" && opts.preview["scenario"].is_null() {
            return Err("Pass --scenario FILE.json".into());
        }
        if command == "render" && opts.preview["output"].is_null() {
            opts.preview["output"] = "preview.png".into();
        }
        if command == "new" && !explicit {
            return Err("Pass a new project directory".into());
        }
        if opts.backend != "ruvis" {
            return Err(format!("Unavailable UI backend {}. Use ruvis", opts.backend).into());
        }
        if target.is_some_and(|name| name != "rust") {
            return Err("Ruvis requires --target rust".into());
        }
        if !matches!(opts.engine.as_str(), "native" | "quickjs" | "v8") {
            return Err(format!(
                "Unavailable engine '{}'. Choose native, quickjs or v8",
                opts.engine
            )
            .into());
        }
        Ok(opts)
    }
}
pub fn create_ruvis(dir: &Path) -> Result<Value> {
    if dir.exists() {
        return Err("Choose a new project directory".into());
    }
    fs::create_dir_all(dir)?;
    builder::notices(dir)?;
    fs::write(dir.join("ruvue.json"), "{\"entry\":\"App.ruvue\"}\n")?;
    fs::write(dir.join(".gitignore"), "/target/\n/preview.png\n")?;
    fs::write(
        dir.join("App.ruvue"),
        r#"<script setup>
const count = ref(0)
function increment() { count.value++ }
</script>
<template>
  <Window title="Counter" width="320px" height="180px">
    <div class="stack">
      <Text>{{ count }}</Text>
      <div class="action" accessible-label="Increment" @click="increment"><Text>Increment</Text></div>
    </div>
  </Window>
</template>
<style scoped>
.stack { display: flex; flex-direction: column; padding: 24px; gap: 16px; }
.action { padding: 10px; background: #5242bc; color: #fff; border-radius: 8px; }
</style>
"#,
    )?;
    fs::write(
        dir.join("smoke.json"),
        r#"[{"assertVisible":"0"},{"click":"Increment"},{"assertVisible":"1"}]"#,
    )?;
    Ok(json!({"backend":"ruvis","project":dir,"entry":"App.ruvue"}))
}
