use super::*;

#[derive(Default)]
pub struct Options {
    pub command: String,
    pub engine: String,
    pub backend: String,
    pub policies: std::collections::BTreeMap<String, String>,
    pub entry: PathBuf,
    pub tag: Option<String>,
    pub release: bool,
    pub json: bool,
    pub libraries: Vec<String>,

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
            backend: "slint".into(),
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
                if let Some(rt) = config.get("runtime") {
                    if let Some(map) = rt.get("events") {
                        opts.policies = serde_json::from_value(map.clone())?;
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
                if let Some(value) = config.get("libraries") {
                    for (name, path) in value.as_object().ok_or("Expected a libraries object")? {
                        opts.libraries.push(format!(
                            "{name}={}",
                            dir.join(path.as_str().ok_or("Invalid library path")?)
                                .display()
                        ));
                    }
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
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(USAGE);
            match arg.as_str() {
                "--backend" => opts.backend = value()?,
                "--engine" => opts.engine = value()?,
                "--lib" => opts.libraries.push(value()?),

                "--target" if value()? == "slint" => {}
                "--release" if matches!(command.as_str(), "build" | "run") => opts.release = true,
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
                    if matches!(command.as_str(), "render" | "tree" | "test") =>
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
        if opts.backend != "slint" {
            return Err(format!("Unavailable UI backend {}. Choose slint", opts.backend).into());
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
pub fn create(dir: &Path) -> Result<Value> {
    if dir.exists() {
        return Err("Choose a new project directory. Existing files are never overwritten".into());
    }
    fs::create_dir_all(dir)?;
    builder::notices(dir)?;
    fs::write(dir.join("ruvue.json"), "{\n  \"entry\": \"App.ruvue\"\n}\n")?;
    fs::write(dir.join(".gitignore"), "/target/\n/preview.png\n")?;
    fs::write(
        dir.join("Counter.ruvue"),
        r#"<script setup lang="ts">
const count = ref(0)
function increment() { count.value++ }
</script>
<template>
  <VerticalLayout class="panel">
    <Text horizontal-alignment="center">{{ count }}</Text>
    <Button @click="increment">Increment</Button>
  </VerticalLayout>
</template>
<style scoped>
.panel { padding: 24px; gap: 12px; }
</style>
"#,
    )?;
    fs::write(
        dir.join("App.ruvue"),
        r#"<script setup>
import Counter from './Counter.ruvue'
</script>
<template>
  <Window title="Counter" width="360px" height="200px">
    <Counter/>
  </Window>
</template>
"#,
    )?;
    fs::write(
        dir.join("smoke.json"),
        r#"[{"assertVisible":"0"},{"click":"Increment"},{"assertVisible":"1"}]
"#,
    )?;
    Ok(
        json!({"project":dir,"entry":"App.ruvue","next":["ruvue context","ruvue check","ruvue test --scenario smoke.json"]}),
    )
}
