use super::*;
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Clone, Default)]
pub struct Module {
    pub name: String,
    pub origins: Offsets,
    pub inputs: Props,
    pub slot: bool,
    pub state: crate::reactive::State,
}
#[derive(Default)]
pub struct Graph {
    pub imports: BTreeSet<(String, PathBuf)>,
    pub sources: Vec<diagnostics::Source>,
    pub current: usize,
    pub components: Vec<serde_json::Value>,
    pub definitions: Vec<(usize, Element)>,
    active: BTreeSet<PathBuf>,
    done: BTreeMap<PathBuf, Module>,
}

pub(crate) fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl Graph {
    fn load(&mut self, path: &Path, reg: &Registry, at: usize) -> Result<Module> {
        let err = |e: std::io::Error| Error::new(at, format!("{}: {e}", path.display()));
        let path = path.canonicalize().map_err(err)?;
        if let Some(m) = self.done.get(&path) {
            return Ok(m.clone());
        }
        if self.active.len() >= 64 || !self.active.insert(path.clone()) {
            return Err(Error::new(
                at,
                format!(
                    "Import cycle or dependency depth exceeding 64 at {}",
                    path.display()
                ),
            ));
        }
        let src = fs::read_to_string(&path).map_err(err)?;
        let name = format!("RuvueLocal{}", self.done.len() + self.active.len());
        let file = self.sources.len();
        let parent = self.current;
        self.sources.push(diagnostics::Source::new(
            &path,
            &src,
            Some(diagnostics::Origin {
                file: parent,
                offset: at,
            }),
        ));
        self.current = file;
        let (root, m) = lower_file(&src, reg, path.parent().unwrap(), self, name)
            .map_err(|e| e.imported(at, &path, &src))?;
        self.current = parent;
        self.definitions.push((file, root));
        self.active.remove(&path);
        self.done.insert(path, m.clone());
        Ok(m)
    }

    pub fn setup(
        &mut self,
        body: &str,
        base: usize,
        dir: &Path,
        reg: &Registry,
        m: &mut Module,
    ) -> Result<BTreeMap<String, Module>> {
        let mut locals = BTreeMap::new();
        let mut pending = BTreeMap::new();
        let mut functions = vec![];
        let mut props = false;
        let mut rest = body.trim_start();
        while !rest.is_empty() {
            let at = base + body.len() - rest.len();
            let bad = || {
                Error::new(
                    at,
                    "Expected a local import, declaration or handler in script setup",
                )
            };
            if rest.starts_with("//") {
                rest = rest.split_once('\n').map_or("", |(_, r)| r.trim_start());
                continue;
            }
            if let Some(line) = rest.strip_prefix("import ") {
                let (alias, line) = line.split_once(" from ").ok_or_else(bad)?;
                let alias = alias.trim();
                let line = line.trim_start();
                let quote = line
                    .chars()
                    .next()
                    .filter(|x| matches!(x, '\'' | '"'))
                    .ok_or_else(bad)?;
                let (path, tail) = line[1..].split_once(quote).ok_or_else(bad)?;
                if !ident(alias)
                    || !alias.starts_with(|c: char| c.is_ascii_uppercase())
                    || reg.get(alias).is_some()
                    || alias == "App"
                    || locals.contains_key(alias)
                {
                    return Err(Error::new(
                        at,
                        format!("Invalid or duplicate component name {alias}"),
                    ));
                }
                if !(path.starts_with("./") || path.starts_with("../"))
                    || !(path.ends_with(".ruvue") || path.ends_with(".vue"))
                {
                    return Err(bad());
                }
                let child = self.load(&dir.join(path), reg, at)?;
                self.components.push(serde_json::json!({
                    "alias":alias,"file":dir.join(path),"definition":child.name,"importedBy":self.sources[self.current].path,
                    "inputs":child.inputs,"events":child.state.events,"slot":child.slot,
                    "required":child.inputs.keys().filter(|k|!child.state.modes.contains_key(*k)).collect::<Vec<_>>(),
                    "outputs":child.state.types.iter().filter(|(k,_)|matches!(child.state.modes.get(*k).map(String::as_str),Some("model"|"output"))).collect::<std::collections::BTreeMap<_,_>>()
                }));
                locals.insert(alias.to_owned(), child);
                rest = tail;
            } else if rest.starts_with("function ")
                || rest.starts_with("const ") && !rest.starts_with("const props = defineProps")
            {
                if rest.starts_with("function ") {
                    let (_, body) = rest.split_once('{').ok_or_else(bad)?;
                    let (_, tail) = crate::rows::body(body, at)?;
                    functions.push((&rest[..rest.len() - tail.len()], at));
                    rest = tail;
                } else {
                    rest = m.statement(rest, at, &mut pending)?;
                }
            } else {
                if m.name.is_empty() || props {
                    return Err(bad());
                }
                props = true;
                let line = rest.strip_prefix("const props = ").unwrap_or(rest);
                let line = line
                    .strip_prefix("defineProps")
                    .ok_or_else(bad)?
                    .trim_start();
                let (open, close) = if line.starts_with('<') {
                    ("<{", "}>()")
                } else {
                    ("({", "})")
                };
                let (fields, tail) = line
                    .strip_prefix(open)
                    .and_then(|s| s.split_once(close))
                    .ok_or_else(bad)?;
                for field in fields
                    .split([',', ';', '\n'])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let (key, ty) = field.split_once(':').ok_or_else(bad)?;
                    let key = key.trim();
                    m.origins.insert(
                        key.into(),
                        base + (key.as_ptr() as usize - body.as_ptr() as usize),
                    );
                    let ty = match ty.trim() {
                        "String" | "string" => "string",
                        "Boolean" | "boolean" => "bool",
                        "Number" | "number" | "float" => "float",
                        "int" => "int",
                        _ => return Err(bad()),
                    };
                    if !ident(key)
                        || pending.contains_key(key)
                        || m.state.events.contains_key(key)
                        || m.ty(key).is_some()
                        || matches!(key, "class" | "ref")
                        || m.inputs.insert(key.into(), ty.into()).is_some()
                    {
                        return Err(bad());
                    }
                }
                rest = tail;
            }
            if !rest.is_empty() && !rest.starts_with([';', '\n', '\r', ' ', '\t']) {
                return Err(bad());
            }
            rest = rest
                .trim_start()
                .strip_prefix(';')
                .unwrap_or(rest.trim_start())
                .trim_start();
        }
        crate::expression::resolve(pending, m)?;
        for (src, at) in functions {
            m.statement(src, at, &mut BTreeMap::new())?;
        }
        Ok(locals)
    }
}

impl Module {
    pub fn value(&self, key: &str, v: &str, at: usize) -> Result<String> {
        match self.inputs.get(key).map(String::as_str) {
            Some("string") => Ok(literal(v)),
            Some("bool") if matches!(v, "true" | "false") => Ok(v.into()),
            Some(ty @ ("int" | "float")) => crate::expression::number(v, ty, at),
            _ => Err(Error::new(
                at,
                format!("Unknown property or type mismatch for {key}"),
            )),
        }
    }
}
