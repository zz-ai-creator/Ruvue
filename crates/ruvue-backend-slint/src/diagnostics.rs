//! Line-level origins for the generated Slint file. Each emitted statement
//! occupies one line. Locations in Ruvue files use Unicode scalar columns.
use super::*;
use i_slint_compiler::{
    CompilerConfiguration, compile_syntax_node,
    diagnostics::{BuildDiagnostics, DiagnosticLevel},
    generator::OutputFormat,
    parser,
    project_file::SlintEdition,
    source_path::SourcePath,
};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Origin {
    pub file: usize,
    pub offset: usize,
}

pub(crate) struct Source {
    pub(crate) path: PathBuf,
    text: String,
    lines: Vec<usize>,
    parent: Option<Origin>,
}
impl Source {
    pub fn new(path: &Path, text: &str, parent: Option<Origin>) -> Self {
        let lines = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(n, _)| n + 1))
            .collect();
        Self {
            path: path.into(),
            text: text.into(),
            lines,
            parent,
        }
    }
    fn position(&self, offset: usize) -> (usize, usize) {
        let offset = self.text.floor_char_boundary(offset.min(self.text.len()));
        let line = self.lines.partition_point(|&n| n <= offset);
        (
            line,
            self.text[self.lines[line - 1]..offset].chars().count() + 1,
        )
    }
    fn snippet(&self, offset: usize) -> String {
        use unicode_width::UnicodeWidthStr;
        let (line, _) = self.position(offset);
        let start = self.lines[line - 1];
        let text = self.text[start..]
            .split('\n')
            .next()
            .unwrap_or("")
            .trim_end_matches('\r');
        let end = self
            .text
            .floor_char_boundary(offset.min(start + text.len()));
        let pad = self.text[start..end]
            .split('\t')
            .map(|s| " ".repeat(s.width()))
            .collect::<Vec<_>>()
            .join("\t");
        format!("  {text}\n  {pad}^")
    }
    fn location(&self, offset: usize) -> String {
        let (line, col) = self.position(offset);
        format!("{}:{line}:{col}", self.path.display())
    }
}

pub struct Generated {
    pub ir: std::collections::BTreeMap<usize, ruvue_compiler::Component>,
    pub javascript: Option<String>,
    pub scripts: Vec<PathBuf>,
    pub models: std::collections::BTreeMap<String, String>,
    pub events: std::collections::BTreeMap<String, Vec<String>>,
    pub slint: String,
    pub components: Vec<serde_json::Value>,
    pub structure: serde_json::Value,
    pub(crate) sources: Vec<Source>,
    pub(crate) lines: Vec<Option<Origin>>,
}
impl Generated {
    pub fn ir_sources(&self) -> Vec<&Path> {
        self.sources.iter().map(|s| s.path.as_path()).collect()
    }

    pub(crate) fn mark(&mut self, file: usize, offset: usize) {
        self.lines.push(Some(Origin { file, offset }))
    }
    fn location(&self, o: Origin) -> String {
        let src = &self.sources[o.file];
        src.location(o.offset)
    }
    pub fn source_location(&self, line: usize) -> Option<String> {
        Some(self.location((*self.lines.get(line.checked_sub(1)?)?)?))
    }
    pub fn source_map(&self) -> String {
        let point = |o: Origin| {
            let (line, column) = self.sources[o.file].position(o.offset);
            serde_json::json!({"source":o.file,"line":line,"column":column,"byte":o.offset})
        };
        let sources=self.sources.iter().map(|s|serde_json::json!({"path":s.path.to_string_lossy(),"importedFrom":s.parent.map(point)})).collect::<Vec<_>>();
        let lines = self.lines.iter().map(|x| x.map(point)).collect::<Vec<_>>();
        serde_json::json!({"format":"ruvue-line-map-v1","generated":"App.slint","sources":sources,"lines":lines}).to_string()
    }
    fn report(&self, origin: Origin, severity: &str, message: &str) -> String {
        let src = &self.sources[origin.file];
        let mut out = format!(
            "{}: {severity}: {message}\n{}",
            self.location(origin),
            src.snippet(origin.offset)
        );
        let mut trace = src.parent;
        while let Some(parent) = trace {
            write!(out, "\n  imported from {}", self.location(parent)).unwrap();
            trace = self.sources[parent.file].parent;
        }
        out
    }
    /// Run Slint's semantic passes without invoking Cargo. The caller decides
    /// whether warnings should be displayed and whether to continue building.
    pub fn check(&self) -> (bool, Vec<String>) {
        let (failed, items) = self.diagnostics();
        (
            failed,
            items
                .into_iter()
                .map(|item| item["rendered"].as_str().unwrap().to_owned())
                .collect(),
        )
    }
    pub fn diagnostics(&self) -> (bool, Vec<serde_json::Value>) {
        let mut diag = BuildDiagnostics::default();
        let file = Path::new("App.slint");
        let syntax = parser::parse(self.slint.clone(), Some(SourcePath::new(file)), &mut diag);
        if !diag.has_errors() {
            let mut config = CompilerConfiguration::new(OutputFormat::Interpreter);
            config.edition = Some(SlintEdition::V1_19);
            (_, diag, _) = spin_on::spin_on(compile_syntax_node(syntax, diag, config));
        }
        let messages = diag
            .iter()
            .map(|d| {
                let level = match d.level() {
                    DiagnosticLevel::Error => "error",
                    DiagnosticLevel::Warning => "warning",
                    DiagnosticLevel::Note => "note",
                    _ => "info",
                };
                let (line, col) = d.line_column();
                let message = d.message();
                if d.source_file() == Some(file)
                    && line > 0
                    && let Some(Some(origin)) = self.lines.get(line - 1)
                {
                    let rendered=format!(
                        "{}\n  generated at App.slint:{line}:{col}",
                        self.report(*origin, level, message)
                    );
                    let source=&self.sources[origin.file];
                    let (row,column)=source.position(origin.offset);
                    return serde_json::json!({"code":"RV2000","file":source.path,"line":row,"column":column,"severity":level,"message":message,"rendered":rendered,"generated":{"line":line,"column":col},"suggestion":"Inspect the mapped property and native component signature."});
                }
                let name = d
                    .source_file()
                    .map(|p| p.display().to_string())
                    .or_else(|| d.source_url())
                    .unwrap_or_else(|| "Slint".into());
                serde_json::json!({"code":"RV2000","file":name,"line":line,"column":col,"severity":level,"message":message,"rendered":format!("{name}:{line}:{col}: {level}: {message}"),"suggestion":"Check the reported Slint declaration."})
            })
            .collect();
        (diag.has_errors(), messages)
    }
}

impl Error {
    pub fn render(&self, path: &Path, src: &str) -> String {
        let source = Source::new(path, src, None);
        let location = source.location(self.offset);
        if let Some(report) = &self.child_report {
            return format!("{report}\n  imported from {location}");
        }
        format!(
            "{location}: error: {}\n{}",
            self.message,
            source.snippet(self.offset)
        )
    }
    pub fn structured(&self, path: &Path, src: &str) -> serde_json::Value {
        let mut item = if let Some(item) = &self.child_detail {
            (**item).clone()
        } else {
            let (line, column) = Source::new(path, src, None).position(self.offset);
            let (code, hint) = if self.message.contains("Unknown component") {
                ("RV1001", "Check imports, namespaces and ruvue list.")
            } else if self.message.contains("Property must be public")
                || self.message.contains("Missing property")
            {
                (
                    "RV1002",
                    "Use ruvue inspect to check required and writable properties.",
                )
            } else if self.message.contains("Undeclared") || self.message.contains("Unknown row") {
                ("RV1003", "Check the declaration and loop scope.")
            } else if self.message.contains("type mismatch") {
                ("RV1004", "Match the declared type and unit.")
            } else if self.message.contains("CSS") {
                ("RV1005", "Check the CSS Lite properties and units.")
            } else {
                (
                    "RV1000",
                    "Check the source location and ruvue capabilities.",
                )
            };
            serde_json::json!({"code":code,"file":path,"line":line,"column":column,"severity":"error","message":self.message,"suggestion":hint})
        };
        item["rendered"] = self.render(path, src).into();
        item
    }
    pub(crate) fn imported(self, at: usize, path: &Path, src: &str) -> Self {
        let report = self.render(path, src);
        Self {
            offset: at,
            message: format!("{}:{}", path.display(), self.diagnostic(src)),
            child_report: Some(report),
            child_detail: Some(Box::new(self.structured(path, src))),
        }
    }
}
