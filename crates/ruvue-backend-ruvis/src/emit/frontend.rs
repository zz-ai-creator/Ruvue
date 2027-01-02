//! Accepted input for external, layout-only stylesheet edits. The component
//! moves here once. Candidates borrow it and share the validated binding table.
use super::*;
use std::time::Instant;

pub(crate) struct Frontend {
    pub(super) src: String,
    pub(super) path: PathBuf,
    pub(super) component: Component,
    pub(super) features: RendererFeatures,
    pub(super) links: Arc<Vec<Link>>,
    pub(super) behavior: Option<ruvue_compiler::rust::Module>,
    pub(super) bridge: serde_json::Value,
}

impl Frontend {
    pub(super) fn eligible(c: &Component, ui: &StaticUi, len: usize) -> bool {
        // No component, resource, font, pseudo-element or relationship-dependent
        // preparation may be bypassed. Keep at most one bounded tree per session.
        len <= 2 * 1024 * 1024
            && ui.nodes.len() <= 16384
            && !c.styles.is_empty()
            && c.setup.component_imports.is_empty()
            && c.styles.iter().all(|r| {
                r.origin.is_some()
                    && r.class
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    && r.values.iter().all(|v| {
                        v.keyframes.is_none()
                            && (v.name.starts_with("--")
                                || matches!(
                                    v.name.as_str(),
                                    "width"
                                        | "height"
                                        | "min-width"
                                        | "min-height"
                                        | "padding"
                                        | "margin"
                                        | "gap"
                                ))
                    })
            })
            && ui
                .nodes
                .iter()
                .all(|n| matches!(n.source_tag.as_str(), "$viewport" | "html" | "body" | "div"))
    }

    pub(super) fn replay(
        self: &Arc<Self>,
        prior: &WatchRevision,
        path: &Path,
        resolver: Option<&Resolver>,
        features: RendererFeatures,
    ) -> Option<(Program, WatchRevision)> {
        let start = Instant::now();
        if self.path != path
            || self.features != features
            || fs::read(path).ok()? != self.src.as_bytes()
        {
            return None;
        }
        let dir = path.parent()?;
        let default;
        let resolver = match resolver {
            Some(r) => r,
            None => {
                default = Resolver::standalone(dir);
                &default
            }
        };
        let (mut rules, files) = ruvue_compiler::watch_styles(&self.src, dir, resolver)?;
        if files != self.component.setup.files || rules.iter().any(|r| r.font_face.is_some()) {
            return None;
        }
        components::prepare_styles(&mut rules, self.src.len() + 1);
        if rules.len() != self.component.styles.len()
            || !rules
                .iter()
                .zip(&self.component.styles)
                .all(|(a, b)| revision::same_dependencies(a, b))
        {
            return None;
        }
        let mut pass = revision::Pass::new(prior);
        pass.next.timings.reused_frontend = true;
        let lowering = Instant::now();
        let ui = super::super::lower_styles(
            &self.component,
            &rules,
            &[],
            |_, msg| Diagnostic::new(path, "", 0, msg),
            features,
            Some(&mut pass),
        )
        .ok()?;
        let finish = Instant::now();
        if pass.next.timings.css_warnings
            || pass.next.timings.budget_exceeded
            || ui.nodes.len() != self.links.len()
        {
            return None;
        }
        pass.next.frontend = Some(self.clone());
        let program = Program {
            layout_warnings: Vec::new(),
            rust: String::new(),
            behavior: self.behavior.clone(),
            bridge_data: self.bridge.clone(),
            deferred: true,
            sources: std::iter::once(path.to_owned()).chain(files).collect(),
            native: Default::default(),
            contracts: Default::default(),
            ui,
            links: self.links.clone(),
        };
        pass.next.timings.frontend_us = (lowering - start).as_micros();
        pass.next.timings.styles_us = (finish - lowering).as_micros();
        pass.next.timings.finish_us = finish.elapsed().as_micros();
        Some((program, pass.next))
    }
}
