//! Portable contract checks and static Rust generation for Ruvis.
mod emit;
mod style;
pub use style::STATIC_MATH_FUNCTIONS;
pub mod watch_wire;
pub use emit::{
    Program, RendererFeatures, StaticNode, StaticProperty, StaticUi, compile_development,
    compile_for_renderer, compile_live, compile_program, compile_project, compile_static,
    compile_test_program, compile_watch, compile_with_switches,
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

/// Rust desktop host for a generated program.
pub fn desktop_host(script: bool) -> &'static str {
    if script {
        concat!(
            include_str!("emit/desktop.inc"),
            include_str!("emit/desktop_legacy.inc")
        )
    } else {
        include_str!("emit/native.inc")
    }
}

/// Select the compatibility runtime for the published Ruvis 0.2 dependency.
/// Native motion support is selected before hashing the generated host.
pub fn registry_02_host(source: &str) -> String {
    source.replace(
        include_str!("emit/motion.inc"),
        include_str!("emit/motion_compat.inc"),
    ).replace(include_str!("emit/script_motion.inc"),"fn motion(_: &mut Scene,_:Handle,_:&mut Slot,_:bool,_:app::Motion)->Option<(R,bool)>{Some((R::Unsupported,false))}")
}

/// Enable per-node hit testing only for pointer-events revision 1.
pub fn pointer_events_host(source: &str) -> String {
    source.replace(r#"/* @pointer_events */ if pointer_excluded { return Err("pointer-events requires renderer revision 1".into()); }"#,r#"scene.set_pointer_events(h,!pointer_excluded).map_err(|e|format!("Pointer events: {e:?}"))?;"#)
}

/// Raw-input revision 1 exposes the exact device scale before layout.
pub fn media_scale_host(source: &str) -> String {
    source.replace("/* @media_scale */ None", "Some(_scene.scale_factor())")
}

/// Prefer per-handle queries when the renderer advertises clip-bounds 1.
pub fn clip_bounds_host(source: &str) -> String {
    source
        .replace(
            &include_str!("emit/clip_index.inc").replace("\r\n", "\n"),
            "",
        )
        .replace(
            "/* @clip_lookup */ clips[&node.handle]",
            r#"scene.clip_bounds(node.handle)
            .map_err(|e| ScriptError::Script(format!("Clip query: {e:?}")))?
            .map(|clip|clip.edges()).unwrap_or_default()"#,
        )
}

/// Bind direct keyed navigation only for a renderer with list-navigation 1.
pub fn list_navigation_host(source: &str) -> String {
    source.replace(
        "/* @list_navigation */ return moved(s.scroll_to(h,*offset).ok()?)",
        r#"return moved(match cmd {
        SeekIndex(i)=>s.scroll_to_index(h,i,ui::ListAlign::Start),
        _=>s.scroll_to_key(h,u64::from(k),ui::ListAlign::Start)
    }.ok()?)"#,
    )
}

/// Upgrade generated input bindings only for renderers advertising listener-lifecycle 1.
pub fn listener_host(source: &str) -> String {
    source.replace(
        include_str!("emit/listeners_legacy.inc"),
        include_str!("emit/listeners_native.inc"),
    )
}

/// Bind native desktop observations only on renderers with desktop-events revision 1.
pub fn desktop_events_host(source: &str) -> String {
    source.replace(
        include_str!("emit/desktop_legacy.inc"),
        include_str!("emit/desktop_events.inc"),
    )
}
