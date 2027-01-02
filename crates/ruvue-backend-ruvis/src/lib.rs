//! Portable contract checks and static Rust generation for Ruvis.
pub use ruvue_view::binary;
mod elements;
mod emit;
pub use emit::LibraryPart;
mod renderer;
mod style;
pub use renderer::RendererFeatures;
/// Keep with source and binary distributions containing the density-specific indicators.
pub const IMAGE_NOTICE: &str = concat!(
    include_str!("../assets/chromium/NOTICE"),
    include_str!("../assets/chromium/LICENSE")
);
pub use style::STATIC_MATH_FUNCTIONS;
pub mod watch_wire;
pub use emit::{
    Program, StaticNode, StaticProperty, StaticUi, WatchFrame, WatchRevision, WatchState,
    WatchTimings, compile_development, compile_for_renderer, compile_live, compile_program,
    compile_project, compile_static, compile_test_program, compile_watch, compile_with_switches,
};
mod validate;
use ruvue_compiler::{Access, Backend, Component, Contract, ValueType};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::{Path, PathBuf},
};

/// Adapter contract revision, independent of any engine package version.
pub const CAPABILITY_VERSION: u32 = 1;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Primitive {
    pub contract: Contract,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Capabilities {
    pub version: u32,
    pub roots: BTreeSet<String>,
    pub primitives: BTreeMap<String, Primitive>,
}
pub struct Adapter {
    catalog: Capabilities,
}
fn concrete(ty: &ValueType) -> bool {
    match ty {
        ValueType::Inferred => false,
        ValueType::List(item) => concrete(item),
        ValueType::Named(name) => !name.trim().is_empty(),
        _ => true,
    }
}

impl Adapter {
    pub fn new(catalog: Capabilities) -> Result<Self, String> {
        if catalog.version != CAPABILITY_VERSION {
            return Err(format!(
                "Unsupported Ruvis capability version {} (expected {CAPABILITY_VERSION})",
                catalog.version
            ));
        }
        if catalog.roots.is_empty()
            || catalog
                .roots
                .iter()
                .any(|key| !catalog.primitives.contains_key(key))
        {
            return Err("Expected at least one root and a contract for every root".into());
        }
        for (name, p) in &catalog.primitives {
            if name.is_empty() || name == "slot" {
                return Err(format!("Invalid primitive name {name}"));
            }
            if let Some(key) = &p.default_model
                && p.contract.binding(key, true, 0).is_err()
            {
                return Err(format!("Invalid default model {name}.{key}"));
            }
            if let Some(key) = &p.content
                && p.contract.binding(key, false, 0).ok() != Some(&ValueType::String)
            {
                return Err(format!("Invalid content property {name}.{key}"));
            }
            for (key, args) in &p.contract.events {
                if key.trim().is_empty() || !args.iter().all(concrete) {
                    return Err(format!("Invalid event {name}.{key}"));
                }
            }
            for (key, prop) in &p.contract.properties {
                if matches!(prop.access, Access::Computed | Access::Private)
                    || key.trim().is_empty()
                    || !concrete(&prop.ty)
                    || prop.required && prop.access == Access::Output
                {
                    return Err(format!("Invalid public property {name}.{key}"));
                }
            }
        }
        Ok(Self { catalog })
    }
    /// Check the version before attempting to decode a potentially different schema.
    #[cfg(feature = "json")]
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let data: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if data["version"].as_u64() != Some(CAPABILITY_VERSION.into()) {
            return Err(format!(
                "Unsupported Ruvis capability version {} (expected {CAPABILITY_VERSION})",
                data["version"]
            ));
        }
        Self::new(serde_json::from_slice(bytes).map_err(|e| e.to_string())?)
    }
    pub fn resolve(&self, entry: &Path) -> Result<Graph, Diagnostic> {
        let root = entry
            .canonicalize()
            .map_err(|e| Diagnostic::new(entry, "", 0, e.to_string()))?;
        let mut loader = Loader {
            adapter: self,
            stack: vec![],
            graph: Graph {
                entry: root.clone(),
                modules: BTreeMap::new(),
            },
        };
        loader.load(&root)?;
        Ok(loader.graph)
    }
}
#[derive(Debug, Serialize)]
pub struct Diagnostic {
    pub file: PathBuf,
    pub byte: usize,
    pub line: usize,
    pub column: usize,
    pub message: String,
}
impl Diagnostic {
    fn new(path: &Path, src: &str, byte: usize, message: String) -> Self {
        let byte = src.floor_char_boundary(byte.min(src.len()));
        let prefix = &src[..byte];
        Self {
            file: path.into(),
            byte,
            line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
            column: prefix.rsplit('\n').next().unwrap().chars().count() + 1,
            message,
        }
    }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{} {}",
            self.file.display(),
            self.line,
            self.column,
            self.message
        )
    }
}
impl std::error::Error for Diagnostic {}
#[derive(Serialize)]
pub struct Graph {
    pub entry: PathBuf,
    pub modules: BTreeMap<PathBuf, Module>,
}
#[derive(Serialize)]
pub struct Module {
    pub imports: BTreeMap<String, PathBuf>,
    pub component: Component,
}
struct Loader<'a> {
    adapter: &'a Adapter,
    stack: Vec<PathBuf>,
    graph: Graph,
}
impl Loader<'_> {
    fn load(&mut self, path: &Path) -> Result<(), Diagnostic> {
        if self.graph.modules.contains_key(path) {
            return Ok(());
        }
        let src =
            fs::read_to_string(path).map_err(|e| Diagnostic::new(path, "", 0, e.to_string()))?;
        let dir = path.parent().unwrap_or(Path::new("."));
        let component = ruvue_compiler::compile_with_resolver(
            &src,
            dir,
            &ruvue_compiler::Resolver::standalone(self.graph.entry.parent().unwrap()),
        )
        .map_err(|e| Diagnostic::new(path, &src, e.offset, e.message))?;
        self.stack.push(path.into());
        let module = Target {
            path,
            src: &src,
            loader: self,
        }
        .lower(component)?;
        self.stack.pop();
        self.graph.modules.insert(path.into(), module);
        Ok(())
    }
}
struct Target<'a, 'b> {
    path: &'a Path,
    src: &'a str,
    loader: &'a mut Loader<'b>,
}
impl Backend for Target<'_, '_> {
    type Output = Module;
    type Failure = Diagnostic;
    fn lower(self, component: Component) -> Result<Module, Diagnostic> {
        let error = |at, msg| Diagnostic::new(self.path, self.src, at, msg);
        let mut imports = BTreeMap::new();
        let catalog = &self.loader.adapter.catalog;
        for site in &component.setup.component_imports {
            let bad = |msg| error(site.byte, msg);
            let source = &site.source;
            let Some(alias) = site.alias.as_ref().filter(|_| site.imported.is_none()) else {
                return Err(bad("Expected a default component import".into()));
            };
            if alias == "slot"
                || catalog.primitives.contains_key(alias)
                || imports.contains_key(alias)
            {
                return Err(bad(format!("Duplicate or reserved component name {alias}")));
            }
            let next =
                ruvue_compiler::Resolver::standalone(self.loader.graph.entry.parent().unwrap())
                    .resolve(
                        self.path.parent().unwrap(),
                        ruvue_compiler::ResourceKind::Component,
                        source,
                    )
                    .map_err(bad)?;
            if self.loader.stack.contains(&next) {
                return Err(bad(format!("Component import cycle through {source}")));
            }
            if self.loader.stack.len() >= 64 {
                return Err(bad("Component import depth exceeds 64".into()));
            }
            self.loader.load(&next)?;
            imports.insert(alias.clone(), next);
        }
        let locals = imports
            .iter()
            .map(|(key, path)| {
                (
                    key.as_str(),
                    &self.loader.graph.modules[path].component.interface,
                )
            })
            .collect();
        validate::check(
            &component,
            catalog,
            &locals,
            self.path == self.loader.graph.entry,
        )
        .map_err(|(at, msg)| error(at, msg))?;
        Ok(Module { imports, component })
    }
}

/// Opt-in instrumentation for a reactive desktop host only.
pub fn inspector_host(
    source: &str,
    program: Option<&Program>,
    entry: &std::path::Path,
) -> Option<String> {
    if !["code", "state", "sync", "init"]
        .iter()
        .all(|marker| source.contains(&format!("// @provider_{marker}")))
    {
        return None;
    }
    Some(
        source
            .replace("// @provider_buffer","provider_changes:Option<BTreeMap<Key,Vec<&'static str>>>,")
            .replace("// @provider_default","provider_changes:None,")
            .replace("// @provider_diff",include_str!("emit/provider_diff.inc"))
            .replace("// @provider_state", "provider:bool,provider_history:ProviderHistory,")
            .replace("// @provider_init", "provider:start_provider(&mut scene),provider_history:Default::default(),")
            .replace(
                "// @provider_sync",
                "if self.provider {if result.is_ok(){publish_provider(scene,&mut self.live,&mut self.provider_history);}else{self.live.provider_changes=Some(Default::default());}}",
            )
            .replace(
                "// @provider_code",
                &include_str!("emit/provider.inc").replace(
                    "/* @schema */",
                    &format!(
                        "{:?}",
                        program
                            .map_or(serde_json::Value::Null, |p| p.inspector_schema(entry))
                            .to_string()
                    ),
                ),
            ),
    )
}

#[test]
fn inspector_is_opt_in_for_reactive_hosts() {
    let ordinary = desktop_host(true);
    assert!(!ordinary.contains("scene.start_inspector()"));
    assert!(!ordinary.contains("set_inspector_provider("));
    let enabled = inspector_host(ordinary, None, "App.rv".as_ref()).unwrap();
    assert_eq!(enabled.matches("scene.start_inspector()").count(), 1);
    assert!(enabled.contains("RUVUE_INSPECTOR_PIPE"));
    assert!(enabled.contains("Scene::inspector_sink("));
    assert!(enabled.contains("desktop::capabilities()"));
    for source in [
        enabled.as_str(),
        desktop_host(false),
        include_str!("emit/raw_input.rs"),
    ] {
        for direct in [
            "cfg(windows)",
            "cfg!(windows)",
            "target_os",
            "std::os::",
            "os::windows::",
        ] {
            assert!(
                !source.contains(direct),
                "platform dispatch belongs in Ruvis: {direct}"
            );
        }
    }
    assert!(!enabled.contains("// @provider_"));
    assert!(inspector_host(desktop_host(false), None, "App.rv".as_ref()).is_none());
}

/// Rust desktop host for a generated program.
pub fn desktop_host(script: bool) -> &'static str {
    if script {
        concat!(
            include_str!("emit/desktop.inc"),
            include_str!("emit/desktop_events.inc")
        )
    } else {
        include_str!("emit/native.inc")
    }
}
