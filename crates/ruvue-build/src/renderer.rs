//! Resolve a single immutable Ruvis profile for lowering and host generation.
use crate::Result;
use ruvue_backend_ruvis::RendererFeatures;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
};

/// Complete native subscription group, also consumed by CLI contract generation.
pub const STANDARD_INPUT: &[&str] = &[
    "raw-input",
    "edit-preview",
    "motion-events",
    "activation-preview",
];

#[derive(Default, Debug)]
pub struct Renderer {
    pub root: Option<PathBuf>,
    pub features: RendererFeatures,
    pub cargo_features: BTreeSet<String>,
    pub inspector_provider: bool,
}

impl Renderer {
    pub fn resolve(requested: Option<&Path>) -> Result<Self> {
        let Some(root) = requested
            .map(Path::to_owned)
            .or_else(|| env::var_os("RUVIS_PATH").map(PathBuf::from))
        else {
            let doc = include_str!("registry-ruvis.toml").parse::<toml::Table>()?;
            return Ok(Self {
                features: parse(&doc)?,
                ..Default::default()
            });
        };
        let dir = [root.join("crates/ruvis"), root.clone()]
            .into_iter()
            .find(|p| p.join("Cargo.toml").is_file() && p.join("src/lib.rs").is_file())
            .ok_or_else(|| {
                format!(
                    "Ruvis development crate missing at {}. Set --ruvis-path or RUVIS_PATH",
                    root.display()
                )
            })?
            .canonicalize()?;
        let doc = fs::read_to_string(dir.join("Cargo.toml"))?.parse::<toml::Table>()?;
        let features = parse(&doc)?;
        let cargo_features = doc
            .get("features")
            .and_then(toml::Value::as_table)
            .into_iter()
            .flat_map(|t| t.keys().cloned())
            .collect();
        Ok(Self {
            root: Some(dir),
            features,
            cargo_features,
            inspector_provider: doc["package"]["metadata"]["ruvis"]["capabilities"]
                .get("inspector-provider")
                .and_then(toml::Value::as_integer)
                == Some(1),
        })
    }
}

pub(crate) fn cargo_inputs() -> Result<RendererFeatures> {
    println!("cargo:rerun-if-env-changed=RUVIS_PATH");
    let selected = Renderer::resolve(None)?;
    if let Some(dir) = selected.root {
        println!(
            "cargo:rerun-if-changed={}",
            dir.join("Cargo.toml").display()
        );
    }
    Ok(selected.features)
}

fn parse(doc: &toml::Table) -> Result<RendererFeatures> {
    let package = doc.get("package").ok_or("Missing Ruvis package")?;
    if package.get("name").and_then(|v| v.as_str()) != Some("ruvis")
        || !matches!(
            package.get("version").and_then(|v| v.as_str()),
            Some("0.2.4" | "0.2.5")
        )
    {
        return Err("Expected Ruvis 0.2.4 or 0.2.5".into());
    }
    let caps = package
        .get("metadata")
        .and_then(|m| m.get("ruvis"))
        .and_then(|m| m.get("capabilities"))
        .ok_or("Missing Ruvis capabilities")?;
    let supports = |name: &str| {
        caps.get(name)
            .and_then(|v| v.as_integer())
            .is_some_and(|n| n >= 1)
    };
    for cap in [
        "physical-key-listener",
        "activation-modifiers",
        "overlay-point",
        "frame-callbacks",
        "clip-bounds",
        "list-navigation",
        "listener-lifecycle",
        "desktop-events",
        "motion-tracks",
    ] {
        if !supports(cap) {
            return Err(format!("Ruvis 0.2.4 requires {cap} revision 1").into());
        }
    }
    Ok(RendererFeatures {
        visibility: supports("visibility"),
        text_background: supports("text-background"),
        scroll_axes: supports("scroll-chain-axes"),
        pointer_events: supports("pointer-events"),
        element_blur: supports("element-blur"),
        element_behavior: supports("element-behavior"),
        raw_input: supports("raw-input"),
        slider: supports("slider"),
        clipboard: supports("clipboard-preview"),
        selection: supports("selection-events"),
        parent: supports("node-parent"),
        popup: supports("popup-events"),
        drag: supports("drag-events"),
        drag_effects: supports("drag-effects"),
        drag_empty: supports("drag-empty"),
        drag_modifiers: supports("drag-source-modifiers"),
        standard_input: STANDARD_INPUT.iter().all(|cap| supports(cap)),
        observer_geometry: supports("layout-boxes") && supports("intersection-geometry"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_and_assembly_agree() {
        let mut doc = r#"[package]
name="ruvis"
version="0.2.4"
[package.metadata.ruvis.capabilities]
physical-key-listener=1
activation-modifiers=1
overlay-point=1
frame-callbacks=1
clip-bounds=1
list-navigation=1
listener-lifecycle=1
desktop-events=1
motion-tracks=1
slider=1
raw-input=1
edit-preview=1
activation-preview=1
layout-boxes=1
"#
        .parse::<toml::Table>()
        .unwrap();
        let mut next = doc.clone();
        next["package"]["version"] = "0.2.5".into();
        assert!(parse(&next).is_ok());
        next["package"]["version"] = "0.2.6".into();
        assert!(parse(&next).is_err());
        let partial = parse(&doc).unwrap();
        assert!(!partial.standard_input && !partial.observer_geometry);
        let stage = "// @slider_role\n/* @media_scale */ None";
        let source = partial.assemble(stage);
        assert_eq!(source.matches("Role::Slider").count(), 1);
        assert!(source.contains("scale_factor"));
        assert_eq!(RendererFeatures::default().assemble(stage), stage);
        let caps = doc["package"]["metadata"]["ruvis"]["capabilities"]
            .as_table_mut()
            .unwrap();
        caps.insert("motion-events".into(), 1.into());
        caps.insert("intersection-geometry".into(), 1.into());
        let full = parse(&doc).unwrap();
        assert!(full.standard_input && full.observer_geometry);
        doc["package"]["metadata"]["ruvis"]["capabilities"]["clip-bounds"] = 0.into();
        assert!(parse(&doc).is_err());
    }
}
