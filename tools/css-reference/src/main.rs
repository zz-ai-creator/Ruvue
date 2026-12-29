use blitz_dom::{DocumentConfig, StyleThreading};
use blitz_html::HtmlDocument;
use blitz_traits::shell::Viewport;
use cssparser::SourceLocation;
use selectors::matching::QuirksMode;
use serde::Deserialize;
use serde_json::{Value, json};
use servo_arc::Arc;
use std::{
    cell::RefCell,
    io::{self, BufRead},
    time::Instant,
};
use style::{
    error_reporting::{ContextualParseError, ParseErrorReporter},
    media_queries::MediaList,
    shared_lock::{Locked, SharedRwLock},
    stylesheets::{AllowImportRules, Origin, Stylesheet, UrlExtraData},
    stylesheets::{
        StylesheetLoader,
        import_rule::{ImportLayer, ImportRule, ImportSheet, ImportSupportsCondition},
    },
    values::CssUrl,
};

// The compiler supplies already resolved local files as separate requests.
// Ask Stylo to parse each import, without loading a URL or reading more files.
#[derive(Default)]
struct Imports(std::cell::Cell<usize>);
impl StylesheetLoader for Imports {
    fn request_stylesheet(
        &self,
        url: CssUrl,
        source_location: SourceLocation,
        lock: &SharedRwLock,
        _media: Arc<Locked<MediaList>>,
        supports: Option<ImportSupportsCondition>,
        layer: ImportLayer,
    ) -> Arc<Locked<ImportRule>> {
        self.0.set(self.0.get() + 1);
        Arc::new(lock.wrap(ImportRule {
            url,
            source_location,
            supports,
            layer,
            stylesheet: ImportSheet::new_refused(),
        }))
    }
}

#[derive(Default)]
struct Problems(RefCell<Vec<Value>>);
impl ParseErrorReporter for Problems {
    fn report_error(&self, _: &UrlExtraData, at: SourceLocation, err: ContextualParseError<'_>) {
        self.0
            .borrow_mut()
            .push(json!({"line":at.line+1,"column":at.column,"message":err.to_string()}));
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    css: String,
    #[serde(default)]
    html: String,
    #[serde(default)]
    queries: Vec<Query>,
    viewport: Option<(u32, u32)>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    selector: String,
    properties: Vec<String>,
}
fn reference(req: Request) -> Result<Value, String> {
    let viewport = req.viewport.unwrap_or((800, 600));
    if viewport.0 == 0 || viewport.1 == 0 {
        return Err("empty viewport".into());
    }
    if !req.queries.is_empty() && req.css.to_ascii_lowercase().contains("</style") {
        return Err("embedded style end tag".into());
    }
    let lock = SharedRwLock::new();
    let errors = Problems::default();
    let origin = url::Url::parse("about:blank").unwrap();
    let start = Instant::now();
    let imports = Imports::default();
    let sheet = Stylesheet::from_str(
        &req.css,
        origin.into(),
        Origin::Author,
        servo_arc::Arc::new(lock.wrap(MediaList::empty())),
        lock.clone(),
        Some(&imports),
        Some(&errors),
        QuirksMode::NoQuirks,
        AllowImportRules::Yes,
    );
    let rules = {
        let guard = lock.read();
        sheet.contents.read_with(&guard).rules(&guard).len()
    };
    let parser_ns = start.elapsed().as_nanos();
    let mut output = vec![];
    let start = Instant::now();
    if !req.queries.is_empty() {
        if imports.0.get() != 0 {
            return Err("inline imported sheets before comparing computed values".into());
        }
        let source = format!(
            "<!doctype html><html><head><style>{}</style></head><body>{}</body></html>",
            req.css, req.html
        );
        let mut dom = HtmlDocument::from_html(
            &source,
            DocumentConfig {
                viewport: Some(Viewport {
                    window_size: viewport,
                    ..Default::default()
                }),
                style_threading: StyleThreading::Sequential,
                ..Default::default()
            },
        );
        dom.resolve_at_time_origin();
        for query in req.queries {
            if query.properties.is_empty() {
                return Err("empty properties".into());
            }
            let nodes = dom
                .query_selector_all(&query.selector)
                .map_err(|_| format!("invalid selector {}", query.selector))?;
            if nodes.is_empty() {
                return Err(format!("unmatched selector {}", query.selector));
            }
            for (index, id) in nodes.into_iter().enumerate() {
                for prop in &query.properties {
                    let value = dom.resolved_style_value(id, prop);
                    output.push(json!({"selector":query.selector,"index":index,"property":prop,"value":value}));
                }
            }
        }
    }
    Ok(
        json!({"imports":imports.0.get(),"rules":rules,"diagnostics":errors.0.into_inner(),"observations":output,"parser_ns":parser_ns,"resolve_ns":start.elapsed().as_nanos()}),
    )
}
fn main() -> io::Result<()> {
    style_config::set_pref!("layout.css.has-selector.enabled", true);
    for line in io::stdin().lock().lines() {
        let result = serde_json::from_str(&line?)
            .map_err(|e| e.to_string())
            .and_then(reference);
        println!("{}", result.unwrap_or_else(|err| json!({"error":err})));
    }
    Ok(())
}
