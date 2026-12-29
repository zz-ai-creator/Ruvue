//! Resolve a single immutable Ruvis profile for lowering and host generation.
use crate::Result;
use ruvue_backend_ruvis::RendererFeatures;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
};

pub const RUVIS_REV: &str = "1e48f5220a5675af9ee790430e84cf640c16cc89";
pub const RUVIS_GIT: &str = "https://github.com/zz-ai-creator/Ruvis.git";

/// The development backend is not yet a published revision. Pin its source
/// files separately from Cargo.lock (which belongs to the consuming project).
pub const RUVIS_SNAPSHOT: &str = include_str!("ruvis-snapshot.sha256");

fn check_snapshot(root: &Path) -> Result<()> {
    use sha2::{Digest, Sha256};
    let mut expected = RUVIS_SNAPSHOT
        .lines()
        .map(|s| s.split_once("  ").expect("Ruvis snapshot manifest"))
        .map(|(digest, name)| (root.join(name), digest))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut files = vec![
        root.join("Cargo.toml"),
        root.join("crates"),
        root.join("vendor"),
    ];
    for input in [
        ".cargo",
        "build.rs",
        "rust-toolchain",
        "rust-toolchain.toml",
    ] {
        if root.join(input).symlink_metadata().is_ok() {
            return Err(format!("Unexpected {input} in Ruvis snapshot").into());
        }
    }
    while let Some(path) = files.pop() {
        let metadata = path.symlink_metadata()?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err(format!("Unexpected Ruvis reparse point {}", path.display()).into());
            }
        }
        let kind = metadata.file_type();
        if kind.is_dir() {
            for child in fs::read_dir(path)? {
                files.push(child?.path());
            }
            continue;
        }
        let Some(digest) = expected.remove(&path) else {
            return Err(format!("Unexpected Ruvis file {}", path.display()).into());
        };
        if !kind.is_file() || format!("{:x}", Sha256::digest(fs::read(&path)?)) != digest {
            return Err(format!("Unexpected or modified Ruvis file {}", path.display()).into());
        }
    }
    if let Some((missing, _)) = expected.first_key_value() {
        return Err(format!("Missing Ruvis file {}", missing.display()).into());
    }
    Ok(())
}

fn check_checkout(dir: &Path) -> Result<()> {
    if let Some(root) = dir.parent().and_then(Path::parent)
        && root.join("crates/ruvis") == dir
        && root.join("crates/ruvis-skia").is_dir()
    {
        return check_snapshot(root);
    }
    let git = |args: &[&str]| -> Result<String> {
        let output = std::process::Command::new("git")
            .current_dir(dir)
            .args(args)
            .output()?;
        if !output.status.success() {
            return Err(format!("Cannot verify Ruvis checkout at {}", dir.display()).into());
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    };
    if git(&["rev-parse", "HEAD"])? != RUVIS_REV
        || PathBuf::from(git(&["rev-parse", "--show-toplevel"])?)
            .join("crates/ruvis")
            .canonicalize()?
            != dir
        || !git(&[
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--",
            ":(top)crates",
            ":(top)vendor",
            ":(top)Cargo.toml",
            ":(top)Cargo.lock",
            ":(top).cargo",
        ])?
        .is_empty()
    {
        return Err(format!("Expected clean Ruvis {RUVIS_REV} at {}", dir.display()).into());
    }
    Ok(())
}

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
        let root = requested
            .map(Path::to_owned)
            .or_else(|| env::var_os("RUVIS_PATH").map(PathBuf::from))
            .or_else(|| {
                let sibling = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Ruvis-current");
                sibling.is_dir().then_some(sibling)
            });
        let (root, doc) = if let Some(root) = root {
            let dir = [root.join("crates/ruvis"), root.clone()]
                .into_iter()
                .find(|p| p.join("Cargo.toml").is_file() && p.join("src/lib.rs").is_file())
                .ok_or_else(|| format!("Ruvis development crate missing at {}", root.display()))?
                .canonicalize()?;
            check_checkout(&dir)?;
            let doc = fs::read_to_string(dir.join("Cargo.toml"))?.parse::<toml::Table>()?;
            (Some(dir), doc)
        } else {
            // The published software pin and the local snapshot share all
            // capabilities consumed by parse(). Never advertise snapshot-only
            // Cargo features for the older Git dependency.
            let mut doc = include_str!("registry-ruvis.toml").parse::<toml::Table>()?;
            doc["features"].as_table_mut().unwrap().retain(|name, _| {
                !name.starts_with("skia-")
                    && !matches!(name, "gpu" | "vulkan" | "animation" | "avif" | "apng")
            });
            (None, doc)
        };
        let features = parse(&doc)?;
        let cargo_features = doc
            .get("features")
            .and_then(toml::Value::as_table)
            .into_iter()
            .flat_map(|t| t.keys().cloned())
            .collect();
        Ok(Self {
            root,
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
        || package.get("version").and_then(|v| v.as_str()) != Some("0.2.6")
    {
        return Err("Expected Ruvis 0.2.6".into());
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
        "overlay-physical-placement",
        "overlay-candidates",
        "positioned-stacking",
        "frame-callbacks",
        "clip-bounds",
        "list-navigation",
        "listener-lifecycle",
        "desktop-events",
        "motion-tracks",
        "motion-translate3d-zero",
    ] {
        if !supports(cap) {
            return Err(format!("Ruvis 0.2.6 requires {cap} revision 1").into());
        }
    }
    Ok(RendererFeatures {
        run_styles: supports("run-styles"),
        paragraph_style: supports("paragraph-style"),
        run_typography: supports("run-typography"),
        editor_typography: supports("editor-typography"),
        editor_selectable: supports("editor-selectable"),
        inline_bidi: supports("inline-bidi")
            && supports("inline-direction")
            && supports("inline-context"),
        run_paragraphs: supports("run-paragraphs") && supports("paragraph-style"),
        inline_direction: supports("inline-direction") && supports("inline-context"),
        text_language: supports("text-language"),
        positioned_paint: supports("positioned-paint"),
        keyboard_escape: supports("keyboard-escape"),
        overlay_gap: supports("overlay-gap"),
        alert_dialog: supports("alert-dialog"),
        active_descendant: supports("active-descendant"),
        list_box: supports("list-box"),
        toolbar: supports("toolbar"),
        note: supports("note"),
        editable_combobox: supports("editable-combobox"),
        search_box: supports("search-box"),
        search_clear: supports("search-clear"),
        accessible_disabled: supports("accessible-disabled"),
        grid_button: supports("grid-button"),
        data_grid: supports("data-grid"),
        tree: supports("tree"),
        data_grid_selection: supports("data-grid-selection"),
        semantic_ancestor: supports("semantic-ancestor"),
        grid_zero: supports("grid-zero"),
        link_activation: supports("link-activation"),
        border_pattern: supports("border-pattern"),
        background_image: supports("background-image"),
        button_activation: supports("button-activation"),
        retained_hover: supports("retained-hover"),
        style_press: supports("style-press"),
        paragraph_direction: supports("paragraph-direction"),
        fixed_table: supports("fixed-table"),
        reparent: supports("reparent"),
        empty_text_collapse: supports("empty-text-collapse"),
        input_columns: supports("input-columns"),
        inline_prefix: supports("inline-prefix"),
        inline_prefix_sources: supports("inline-prefix-sources"),
        client_size: supports("client-size"),
        scroll_width: supports("scroll-width"),
        scroll_navigation: supports("scroll-navigation"),
        modal_restore_focus: supports("modal-restore-focus"),
        tab_origin: supports("tab-origin"),
        preedit_offsets: supports("preedit-offsets"),
        editor_value: supports("editor-value") && supports("key-value-requests"),
        composing_key_preview: supports("composing-key-preview"),
        composing_key_decision: supports("composing-key-decision"),
        tab_origin_end: supports("tab-origin-end"),
        disabled_blur: supports("disabled-blur"),
        pointer_tab_origin: supports("tab-origin-before"),
        backdrop_focus: supports("backdrop-focus"),
        overlay_pixel_snap: supports("overlay-pixel-snap"),
        overlay_trap_focus: supports("overlay-trap-focus"),
        overlay_tab_anchor: supports("overlay-tab-anchor"),
        overlay_top_start: supports("overlay-top-start"),
        overlay_cross_offset: supports("overlay-cross-offset"),
        overlay_manual: supports("overlay-manual"),
        overlay_tab: supports("overlay-tab"),
        focus_eligibility: supports("focus-eligibility"),
        clip_polygon: supports("clip-polygon"),
        compositing_hint: supports("compositing-hint"),
        native_indicator: supports("native-indicator"),
        border_paint: supports("border-paint"),
        visibility: supports("visibility"),
        text_background: supports("text-background"),
        scroll_axes: supports("scroll-chain-axes"),
        pointer_events: supports("pointer-events"),
        accessible_selected: supports("accessible-selected"),
        carousel: supports("carousel"),
        aria_owns: supports("aria-owns"),
        editor_metrics: supports("editor-metrics"),
        separator_click: supports("separator-click"),
        element_blur: supports("element-blur"),
        element_behavior: supports("element-behavior"),
        raw_input: supports("raw-input"),
        slider: supports("slider"),
        relative_background: supports("relative-background"),
        motion_max_height: supports("motion-max-height"),
        inert: supports("inert"),
        aria_sort: supports("aria-sort"),
        aria_busy: supports("aria-busy"),
        precise_layers: supports("layer-effects"),
        underline_style: supports("underline-style"),
        clipboard: supports("clipboard-preview"),
        selection: supports("selection-events"),
        parent: supports("node-parent"),
        popup: supports("popup-events"),
        drag: supports("drag-events"),
        drag_effects: supports("drag-effects"),
        drag_empty: supports("drag-empty"),
        drag_modifiers: supports("drag-source-modifiers"),
        drag_move_preview: supports("drag-move-preview"),
        composition_start: supports("composition-start"),
        composition_cancel_replacement: supports("composition-cancel-replacement"),
        standard_input: STANDARD_INPUT.iter().all(|cap| supports(cap)),
        observer_geometry: supports("layout-boxes") && supports("intersection-geometry"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_matches_supported_backend() {
        let doc = include_str!("registry-ruvis.toml")
            .parse::<toml::Table>()
            .unwrap();
        parse(&doc).unwrap();
        assert!(doc["features"].get("gpu").is_some());
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Ruvis-current");
        if root.is_dir() {
            check_snapshot(&root).unwrap();
            let backend = Renderer::resolve(Some(&root)).unwrap();
            assert_eq!(
                backend.cargo_features,
                doc["features"]
                    .as_table()
                    .unwrap()
                    .keys()
                    .cloned()
                    .collect()
            );
        }
    }

    #[test]
    fn manifest_and_assembly_agree() {
        let mut doc = r#"[package]
name="ruvis"
version="0.2.6"
[package.metadata.ruvis.capabilities]
physical-key-listener=1
activation-modifiers=1
overlay-point=1
overlay-physical-placement=1
overlay-candidates=1
positioned-stacking=1
frame-callbacks=1
clip-bounds=1
list-navigation=1
listener-lifecycle=1
desktop-events=1
motion-tracks=1
motion-translate3d-zero=1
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
        assert!(parse(&next).is_err());
        next["package"]["version"] = "0.2.7".into();
        assert!(parse(&next).is_err());
        let mut without_candidates = doc.clone();
        without_candidates["package"]["metadata"]["ruvis"]["capabilities"]
            .as_table_mut()
            .unwrap()
            .remove("overlay-candidates");
        assert!(parse(&without_candidates).is_err());
        let mut without_stacking = doc.clone();
        without_stacking["package"]["metadata"]["ruvis"]["capabilities"]
            .as_table_mut()
            .unwrap()
            .remove("positioned-stacking");
        assert!(parse(&without_stacking).is_err());
        let mut without_depth = doc.clone();
        without_depth["package"]["metadata"]["ruvis"]["capabilities"]
            .as_table_mut()
            .unwrap()
            .remove("motion-translate3d-zero");
        assert!(parse(&without_depth).is_err());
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
        let markers = "// @run_styles\n// @run_typography\n// @editor_selection_style\n// @paragraph\n// @inline_direction\n// @inline_bidi\n// @run_paragraphs\n// @text_language";
        assert_eq!(partial.assemble(markers), markers);
        for name in [
            "run-styles",
            "run-typography",
            "editor-selectable",
            "paragraph-style",
            "inline-direction",
            "inline-bidi",
            "run-paragraphs",
            "text-language",
        ] {
            caps.insert(name.into(), 1.into());
        }
        caps.insert("motion-events".into(), 1.into());
        caps.insert("intersection-geometry".into(), 1.into());
        let full = parse(&doc).unwrap();
        assert!(full.standard_input && full.observer_geometry);
        assert!(!full.inline_direction && !full.inline_bidi && full.run_paragraphs);
        doc["package"]["metadata"]["ruvis"]["capabilities"]
            .as_table_mut()
            .unwrap()
            .insert("inline-context".into(), 1.into());
        let text = parse(&doc).unwrap();
        let code = text.assemble(markers);
        for method in [
            "set_run_styles",
            "set_run_typography",
            "set_editor_selectable",
            "set_paragraph_style",
            "set_inline_direction",
            "set_inline_bidi",
            "set_run_paragraphs",
            "set_text_language",
        ] {
            assert!(code.contains(method), "{method}");
        }
        doc["package"]["metadata"]["ruvis"]["capabilities"]["clip-bounds"] = 0.into();
        assert!(parse(&doc).is_err());
    }
}
