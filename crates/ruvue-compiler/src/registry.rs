//! The only adapter to the version-pinned Slint compiler internals.
use crate::{Error, Result, literal};
use i_slint_compiler::{
    CompilerConfiguration,
    diagnostics::BuildDiagnostics,
    element_type::{ElementType, PropertyLookupMode},
    generator::OutputFormat,
    langtype::Type,
    native_class::PropertyVisibility as Vis,
    project_file::SlintEdition,
    source_path::SourcePath,
    typeloader::TypeLoader,
    typeregister::TypeRegister,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

pub struct Registry {
    loader: TypeLoader,
    builtins: std::rc::Rc<std::cell::RefCell<TypeRegister>>,
    entries: BTreeMap<String, Entry>,
}
pub(crate) struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub local: String,
    ty: ElementType,
    pub slot: bool,
}

fn err(s: impl Into<String>) -> Error {
    Error::new(0, s)
}
fn normalized(s: &str) -> String {
    s.replace('_', "-")
}

impl Registry {
    pub fn new() -> Result<Self> {
        let mut config = CompilerConfiguration::new(OutputFormat::Interpreter);
        config.edition = Some(SlintEdition::V1_19);
        let mut diag = BuildDiagnostics::default();
        let mut loader = TypeLoader::new(config, &mut diag);
        const STD: &str = "std-widgets.slint";
        spin_on::spin_on(loader.import_component(STD, "Button", &mut diag));
        if diag.has_errors() {
            return Err(err(diag.to_string_vec().join("\n")));
        }
        let mut entries = BTreeMap::new();
        let builtins = TypeRegister::builtin();
        for (name, ty) in builtins.borrow().all_elements() {
            let ElementType::Builtin(ref builtin) = ty else {
                continue;
            };
            if builtin.is_internal || builtin.is_global {
                continue;
            }
            let name = name.to_string();
            entries.insert(
                name.clone(),
                Entry {
                    path: "<builtin>".into(),
                    name: name.clone(),
                    local: name,
                    ty,
                    slot: true,
                },
            );
        }
        let mut reg = Self {
            loader,
            builtins,
            entries,
        };
        let sp = reg
            .loader
            .resolve_import_path(None, STD)
            .ok_or_else(|| err("Cannot resolve std-widgets.slint"))?;
        reg.register_exports("", Path::new(STD), &sp)?;
        Ok(reg)
    }
    /// Import only explicit entry points. A directory registers its immediate .slint files.
    pub fn add(&mut self, prefix: &str, path: &Path) -> Result<()> {
        if !prefix.is_empty()
            && (!prefix.starts_with(|c: char| c.is_ascii_alphabetic())
                || !prefix.bytes().all(|c| c.is_ascii_alphanumeric()))
        {
            return Err(err(
                "Component namespaces must start with an ASCII letter and contain only ASCII letters and digits",
            ));
        }
        let io = |e: std::io::Error| err(format!("{}: {e}", path.display()));
        let mut paths = if path.is_dir() {
            fs::read_dir(path)
                .map_err(io)?
                .map(|e| e.map(|v| v.path()))
                .collect::<std::io::Result<Vec<_>>>()
                .map_err(io)?
        } else {
            vec![path.to_owned()]
        };
        paths.retain(|p| p.extension().is_some_and(|e| e == "slint") && !p.is_dir());
        paths.sort();
        if paths.is_empty() {
            return Err(err(format!("No .slint entry point in {}", path.display())));
        }
        for p in paths {
            let p = p.canonicalize().map_err(io)?;
            let sp = SourcePath::new(&p);
            if self.loader.get_document(&sp).is_none() {
                let mut diag = BuildDiagnostics::default();
                let code = fs::read_to_string(&p).map_err(io)?;
                spin_on::spin_on(self.loader.load_file(&sp, code, false, &mut diag));
                if diag.has_errors() {
                    return Err(err(format!(
                        "{}: {}",
                        p.display(),
                        diag.to_string_vec().join("\n")
                    )));
                }
            }
            self.register_exports(prefix, &p, &sp)?;
        }
        Ok(())
    }
    fn register_exports(&mut self, prefix: &str, p: &Path, sp: &SourcePath) -> Result<()> {
        let doc = self
            .loader
            .get_document(sp)
            .ok_or_else(|| err(format!("Cannot load {}", p.display())))?;
        for comp in doc.exported_roots() {
            for name in doc.export_names(&comp) {
                let name = name.to_string();
                let tag = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}.{name}")
                };
                if let Some(prev) = self.entries.get(&tag) {
                    if prev.path == p || prev.ty == ElementType::Component(comp.clone()) {
                        continue;
                    }
                    return Err(err(format!(
                        "Duplicate component {tag}. Use --lib Name=entry to distinguish {} and {}",
                        prev.path.display(),
                        p.display()
                    )));
                }
                if tag == "div" {
                    return Err(err(format!("Reserved tag {tag}. Use a namespace")));
                }
                let ty = ElementType::Component(comp.clone());
                let mut base = ty.clone();
                let mut slot = false;
                while let ElementType::Component(c) = base {
                    slot |= c.child_insertion_points.borrow().contains_key("@children");
                    base = c.root_element.borrow().base_type.clone();
                }
                let local = if prefix.is_empty()
                    && !name.starts_with("RuvueLib")
                    && !matches!(
                        name.as_str(),
                        "App"
                            | "F"
                            | "Window"
                            | "Rectangle"
                            | "VerticalLayout"
                            | "HorizontalLayout"
                    ) {
                    name.clone()
                } else {
                    format!("RuvueLib{}X{}", prefix.len(), tag.replace('.', "-"))
                };
                self.entries.insert(
                    tag,
                    Entry {
                        path: p.to_owned(),
                        name,
                        local,
                        ty,
                        slot,
                    },
                );
            }
        }
        Ok(())
    }
    pub(crate) fn get(&self, tag: &str) -> Option<&Entry> {
        let key = normalized(tag);
        self.entries.get(&key)
    }
    // Row, Tab and path commands are valid only in their Slint parent context.
    pub(crate) fn contextual(&self, parent: &Entry, tag: &str) -> Option<Entry> {
        let ty = parent
            .ty
            .lookup_type_for_child_element(tag, &self.builtins.borrow())
            .ok()?;
        let ElementType::Builtin(ref b) = ty else {
            return None;
        };
        if b.is_global || b.experimental_feature.is_some() {
            return None;
        }
        Some(Entry {
            path: "<builtin>".into(),
            name: tag.into(),
            local: tag.into(),
            ty,
            slot: true,
        })
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
    pub fn themes(&self) -> serde_json::Value {
        let tokens = crate::style::PALETTE
            .iter()
            .map(|k| format!("--palette-{k}"))
            .collect::<Vec<_>>();
        serde_json::json!({"schemes":["system","light","dark"],"tokens":tokens})
    }
    pub fn metadata(&self, tag: &str) -> Option<serde_json::Value> {
        use serde_json::json;
        let entry = self.get(tag)?;
        let mut data = json!({"name":entry.name,"tag":tag,"source":entry.path,"children":entry.slot,"properties":{},"events":{},"methods":{}});
        let keys = entry
            .ty
            .property_list()
            .into_iter()
            .map(|(k, _)| k.to_string())
            .chain(
                i_slint_compiler::typeregister::reserved_properties()
                    .map(|(k, _, _)| k.to_string()),
            )
            .collect::<BTreeSet<_>>();
        for key in keys {
            let m = entry
                .ty
                .lookup_property(&key, PropertyLookupMode::FromOutside);
            if matches!(
                m.property_visibility,
                Vis::Private | Vis::Protected | Vis::Fake
            ) {
                continue;
            }
            if m.property_type == Type::Invalid {
                continue;
            }
            let k = key.to_string();
            let mut item = json!({"type":m.property_type.to_string(),"visibility":m.property_visibility.to_string()});
            let group = match &m.property_type {
                Type::Callback(signature) => {
                    item["arguments"] = json!(
                        signature
                            .args
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                    );
                    item["returns"] = json!(signature.return_type.to_string());
                    item["bindable"] = json!(entry.callback(&k, 0).is_ok());
                    "events"
                }
                Type::Function(_) => "methods",
                Type::Enumeration(e) => {
                    item["choices"] =
                        json!(e.values.iter().map(|v| v.as_str()).collect::<Vec<_>>());
                    "properties"
                }
                _ => "properties",
            };
            data[group][k] = item;
        }
        Some(data)
    }
    pub fn describe(&self, tag: &str) -> Option<String> {
        let entry = self.get(tag)?;
        let mut s = format!("{} from {}\n", entry.name, entry.path.display());
        if entry.slot && !entry.builtin() {
            s.push_str("  @children\n")
        }
        let names: BTreeSet<_> = entry
            .ty
            .property_list()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        for k in names {
            let m = entry
                .ty
                .lookup_property(&k, PropertyLookupMode::FromOutside);
            if matches!(
                m.property_visibility,
                Vis::Private | Vis::Protected | Vis::Fake
            ) {
                continue;
            }
            let choices = if let Type::Enumeration(e) = &m.property_type {
                format!(
                    " [{}]",
                    e.values
                        .iter()
                        .map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                String::new()
            };
            writeln!(
                s,
                "  {} {}: {}{}",
                m.property_visibility, k, m.property_type, choices
            )
            .unwrap();
        }
        Some(s)
    }
}

impl Entry {
    pub fn builtin(&self) -> bool {
        matches!(self.ty, ElementType::Builtin(_))
    }
    pub(crate) fn callback(
        &self,
        name: &str,
        at: usize,
    ) -> Result<(Vec<String>, Option<&'static str>)> {
        let prop = self
            .ty
            .lookup_property(name, PropertyLookupMode::FromOutside);
        let bad = |msg: &str| Error::new(at, format!("{}.{} {msg}", self.name, name));
        let Type::Callback(signature) = prop.property_type else {
            return Err(bad("Unknown or inaccessible event"));
        };
        if !matches!(prop.property_visibility, Vis::InOut | Vis::Input) {
            return Err(bad("Cannot bind this event"));
        }
        let result = if signature.return_type == Type::Void {
            None
        } else {
            Some(
                Self::scalar(signature.return_type.clone())
                    .ok_or_else(|| bad("Unsupported synchronous return value"))?,
            )
        };
        let args = signature
            .args
            .iter()
            .map(|ty| {
                Self::scalar(ty.clone())
                    .map(String::from)
                    .ok_or_else(|| bad(&format!("Unsupported event argument type {ty}")))
            })
            .collect::<Result<_>>()?;
        Ok((args, result))
    }
    pub(crate) fn logical_length(&self, key: &str) -> bool {
        matches!(self.input(key), Some(Type::LogicalLength))
    }
    pub(crate) fn binding_type(&self, k: &str) -> Option<&'static str> {
        let p = self.ty.lookup_property(k, PropertyLookupMode::FromOutside);
        matches!(p.property_visibility, Vis::Input | Vis::InOut)
            .then(|| Self::scalar(p.property_type))
            .flatten()
    }
    pub(crate) fn model_type(&self, k: &str) -> Option<&'static str> {
        let p = self.ty.lookup_property(k, PropertyLookupMode::FromOutside);
        if !matches!(p.property_visibility, Vis::InOut) {
            return None;
        }
        Self::scalar(p.property_type)
    }
    pub(crate) fn readable_type(&self, k: &str) -> Option<&'static str> {
        let p = self.ty.lookup_property(k, PropertyLookupMode::FromOutside);
        if !matches!(p.property_visibility, Vis::Output | Vis::InOut) {
            return None;
        }
        Self::scalar(p.property_type)
    }
    fn scalar(ty: Type) -> Option<&'static str> {
        Some(match ty {
            Type::String => "string",
            Type::Bool => "bool",
            Type::Float32 => "float",
            Type::Int32 => "int",
            _ => return None,
        })
    }
    fn input(&self, k: &str) -> Option<Type> {
        let p = self.ty.lookup_property(k, PropertyLookupMode::FromOutside);
        matches!(
            p.property_visibility,
            Vis::Input | Vis::InOut | Vis::Constexpr
        )
        .then_some(p.property_type)
    }
    pub fn adapt_style(&self, k: &str, v: &str) -> Option<(String, String)> {
        if k == "weight" && matches!(self.input("font-weight"), Some(Type::Int32)) {
            return Some((
                "font-weight".into(),
                match v {
                    "regular" => "400",
                    "medium" => "500",
                    "semibold" => "600",
                    "bold" => "700",
                    _ => return None,
                }
                .into(),
            ));
        }
        if k == "align"
            && matches!(self.input("horizontal-alignment"),Some(Type::Enumeration(e)) if e.values.iter().any(|x|x.as_str()==v))
        {
            return Some(("horizontal-alignment".into(), v.into()));
        }
        self.accepts_style(k, v).then(|| (k.into(), v.into()))
    }
    fn accepts_style(&self, k: &str, v: &str) -> bool {
        let Some(ty) = self.input(k) else {
            return false;
        };
        match k {
            "visible" | "clip" => ty == Type::Bool,
            "opacity" => ty == Type::Float32,
            "background" | "color" | "border-color" => matches!(ty, Type::Color | Type::Brush),
            "align" | "weight" => {
                matches!(ty,Type::Enumeration(e) if e.values.iter().any(|x|x.as_str()==v))
            }
            "font-size" | "border-radius" | "border-width" | "spacing" | "padding"
            | "padding-top" | "padding-left" | "padding-right" | "padding-bottom" => {
                matches!(ty, Type::LogicalLength)
            }
            _ => false,
        }
    }
    pub fn content_key(&self) -> Option<&'static str> {
        ["text", "label"]
            .into_iter()
            .find(|k| matches!(self.input(k), Some(Type::String)))
    }
    pub fn attr(&self, k: &str, v: &str, at: usize, source_dir: &Path) -> Result<String> {
        let bad = |why: &str| Error::new(at, format!("{}.{} {why}", self.name, k));
        let ty = self
            .input(k)
            .ok_or_else(|| bad("Property must be public and writable"))?;
        let decimal = |s: &str| {
            s.parse::<f32>().is_ok()
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-')
                && !s.ends_with('.')
                && !s.trim_start_matches('-').starts_with('.')
        };
        let units = |list: &[&str]| -> Result<bool> {
            for unit in list {
                if let Some(n) = v.strip_suffix(unit)
                    && decimal(n)
                {
                    crate::expression::number(n, "float", at)?;
                    return Ok(true);
                }
            }
            Ok(false)
        };
        if k == "opacity" && !v.parse::<f64>().is_ok_and(|n| (0.0..=1.0).contains(&n)) {
            return Err(bad("Opacity must be between 0 and 1"));
        }
        let valid = match &ty {
            Type::Image => {
                let path = source_dir.join(v);
                if !path.is_file() {
                    return Err(bad(&format!("Image not found at {}", path.display())));
                }
                let path = path.canonicalize().map_err(|e| bad(&e.to_string()))?;
                let path = path
                    .to_str()
                    .ok_or_else(|| bad("Image path must be UTF-8"))?;
                let normal = path
                    .strip_prefix(r"\\?\")
                    .unwrap_or(path)
                    .replace('\\', "/");
                return Ok(format!("@image-url({})", literal(&normal)));
            }
            Type::String => return Ok(literal(v)),
            Type::Bool => matches!(v, "true" | "false"),
            Type::Int32 => v.parse::<i32>().is_ok() && !v.starts_with('+'),
            Type::Float32 if decimal(v) => return crate::expression::number(v, "float", at),
            Type::LogicalLength => units(&["px", "rem"])?,
            Type::PhysicalLength => units(&["phx"])?,
            Type::Duration => units(&["s", "ms"])?,
            Type::Angle => units(&["deg", "rad", "turn"])?,
            Type::Percent => units(&["%"])?,
            Type::Color | Type::Brush => v.strip_prefix('#').is_some_and(|s| {
                matches!(s.len(), 3 | 4 | 6 | 8) && s.bytes().all(|b| b.is_ascii_hexdigit())
            }),
            Type::Enumeration(e) => {
                let value = normalized(v);
                if e.values.iter().any(|x| x.as_str() == value) {
                    return Ok(value);
                }
                return Err(bad(&format!(
                    "Invalid enum value {v}. Expected one of {:?}",
                    e.values
                )));
            }
            _ => return Err(bad(&format!("Unsupported static assignment to {ty}"))),
        };
        if !valid {
            return Err(bad(&format!("Expected {ty}, found {v}")));
        }
        Ok(v.to_owned())
    }
}
