use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};
#[derive(Default)]
pub(super) struct Files {
    root: Option<PathBuf>,
    files: BTreeMap<PathBuf, Option<Source>>,
}
pub(super) struct Source {
    name: String,
    text: String,
}
impl Files {
    pub fn new() -> Self {
        let root = std::env::var_os("RUVUE_INSPECTOR_SOURCE_ROOT")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .and_then(|p| p.canonicalize().ok());
        Self {
            root,
            ..Default::default()
        }
    }
    pub fn load(&mut self, path: &Path) -> Option<&Source> {
        let root = self.root.as_ref()?;
        self.files
            .entry(path.to_owned())
            .or_insert_with(|| Source::read(root, path))
            .as_ref()
    }
}
impl Source {
    fn read(root: &Path, path: &Path) -> Option<Self> {
        let p = path.canonicalize().ok()?;
        let rel = p.strip_prefix(root).ok()?;
        if rel.extension()? != "rv" {
            return None;
        }
        for c in rel.components() {
            let Component::Normal(s) = c else { return None };
            let s = s.to_str()?;
            if s.starts_with('.') || s.contains([':', '\\']) || s.contains(char::is_control) {
                return None;
            }
        }
        Some(Self {
            name: rel.to_str()?.replace('\\', "/"),
            text: std::fs::read_to_string(p).ok()?,
        })
    }
    pub fn position(&self, at: usize, token: &str, tag: bool) -> Option<Value> {
        if token.is_empty() || token.starts_with('$') {
            return None;
        }
        let after = self.text.get(at..)?;
        if tag {
            let suffix = after.strip_prefix('<')?.strip_prefix(token)?;
            if !suffix.starts_with([' ', '>', '/', '\r', '\n', '\t']) {
                return None;
            }
        } else if !after.strip_prefix(token)?.trim_start().starts_with(':') {
            return None;
        }
        let prefix = &self.text[..at];
        Some(
            json!({"file":self.name,"line":prefix.matches('\n').count()+1,"column":prefix.rsplit('\n').next()?.chars().count()+1}),
        )
    }
}
pub(super) fn dependencies(slots: &[ruvue_view::Slot], site: usize, count: usize) -> Value {
    fn walk(
        slots: &[ruvue_view::Slot],
        site: usize,
        count: usize,
        path: &mut Vec<usize>,
        out: &mut Vec<Value>,
    ) {
        use ruvue_view::ListSource;
        for (index, s) in slots.iter().enumerate() {
            path.push(index);
            if s.site == site {
                let mut reads = BTreeSet::new();
                let mut read = |i| {
                    if i < count {
                        reads.insert(format!("field{i}"));
                    }
                };
                s.expr.visit_reads(&mut read);
                if let Some(each) = &s.each {
                    match &each.source {
                        ListSource::Field(i) => read(*i),
                        ListSource::Range(expr) => expr.visit_reads(&mut read),
                        _ => {}
                    }
                }
                if !reads.is_empty() {
                    let mut dep = json!({"slot":path[0],"columns":&path[1..],"fields":reads});
                    if let ruvue_view::Expr::Read(field) = s.expr {
                        dep["directRead"] = json!(field);
                    }
                    if let Some(ListSource::Field(field)) = s.each.as_ref().map(|e| &e.source) {
                        dep["listRead"] = json!(field);
                    }
                    out.push(dep);
                }
            }
            if let Some(each) = &s.each {
                walk(&each.columns, site, count, path, out);
            }
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(slots, site, count, &mut Vec::new(), &mut out);
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verify_coordinates() {
        let file = Source {
            name: "X.rv".into(),
            text: "x\r\n\u{4e2d}\u{6587}<button> width:123px".into(),
        };
        assert_eq!(
            file.position(9, "button", true),
            Some(json!({"file":"X.rv","line":2,"column":3}))
        );
        assert!(file.position(4, "button", true).is_none());
        assert!(file.position(9, "but", true).is_none());
        assert!(file.position(18, "width", false).is_some());
        assert!(file.position(18, "height", false).is_none());
    }
    #[test]
    fn reject_outside_root() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/m38")
            .canonicalize()
            .unwrap();
        let path = project.join("CounterRow.rv");
        assert!(Files::default().load(&path).is_none());
        assert!(Source::read(&project, &path).is_some());
        assert!(Source::read(&project.join("private"), &path).is_none());
        assert!(
            Source::read(&project, &project.join("../../examples/counter/Counter.rv")).is_none()
        );
    }
}
