//! Preserve stylesheet origins after the Rust compiler expands the component tree.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
pub(super) fn prepare_styles(
    c: &mut ruvue_compiler::Component,
    mut next_offset: usize,
) -> BTreeMap<usize, (PathBuf, String)> {
    let mut sources = BTreeMap::new();
    crate::style::prepare(&mut c.styles);
    let mut offsets = BTreeMap::new();
    let mut file_base = |file: &Path| {
        *offsets.entry(file.to_owned()).or_insert_with(|| {
            let base = next_offset;
            let src = std::fs::read_to_string(file).unwrap_or_default();
            next_offset += src.len() + 1;
            sources.insert(base, (file.to_owned(), src));
            base
        })
    };
    for rule in &mut c.styles {
        if let Some(file) = rule.origin.as_ref().or(rule.component_source.as_deref()) {
            rule.declaration_base = file_base(file);
        }
        for decl in &mut rule.values {
            decl.byte += rule.declaration_base;
            for set in decl.keyframes.iter_mut().flatten() {
                if let Some(file) = set.origin.as_ref().or(rule.component_source.as_deref()) {
                    set.declaration_base = file_base(file);
                }
                set.byte += set.declaration_base;
                for frame in &mut set.frames {
                    frame.byte += set.declaration_base;
                }
            }
        }
    }
    sources
}
