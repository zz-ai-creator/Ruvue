use super::*;
#[derive(Clone, Debug)]
pub struct ComponentImport {
    pub alias: Option<String>,
    pub imported: Option<String>,
    pub source: String,
    pub byte: usize,
}
#[derive(Default, Clone)]
pub struct Setup {
    pub template_refs: BTreeMap<String, String>,
    pub timers: BTreeSet<String>,
    pub component_imports: Vec<ComponentImport>,
    pub interface: Contract,
    pub imports: BTreeMap<String, String>,
    pub functions: BTreeMap<String, Vec<String>>,
    pub files: Vec<std::path::PathBuf>,
    pub native: crate::native::Imports,
    pub derived: BTreeSet<String>,
    /// Conservative dependencies for pure scalar expressions over readonly props.
    pub prop_dependencies: BTreeMap<String, BTreeSet<String>>,
    pub props_object: bool,
    pub props_name: Option<String>,
    pub defaults: BTreeMap<String, String>,
    pub models: BTreeMap<String, String>,
    pub exposed: BTreeMap<String, String>,
    pub emitter: Option<String>,
    pub(crate) untyped_events: BTreeSet<String>,
    pub(crate) style_imports: Vec<(String, usize)>,
}
impl Setup {
    pub fn untyped_event(&self, name: &str) -> bool {
        self.untyped_events.contains(name)
    }
}
