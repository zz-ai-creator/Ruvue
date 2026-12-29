//! Feature selection for Ruvis hosts with full defaults or an explicit subset.
use crate::Result;

const COMPONENTS: &[&str] = &[
    "ui-core",
    "window",
    "svg",
    "png",
    "jpeg",
    "webp",
    "clipboard",
    "clipboard-files",
    "clipboard-image",
    "accessibility",
];

pub fn defaults() -> Vec<String> {
    COMPONENTS.iter().map(|s| s.to_string()).collect()
}

pub fn normalize(names: impl IntoIterator<Item = String>) -> Result<Vec<String>> {
    let mut result = Vec::new();
    for raw in names {
        let name = raw.trim();
        if !COMPONENTS.contains(&name) {
            return Err(format!(
                "Invalid host feature {name:?}. Choose from {}",
                COMPONENTS.join(", ")
            )
            .into());
        }
        result.push(name.to_owned());
    }
    result.sort();
    result.dedup();
    if result.is_empty() {
        return Err("Empty host-features. Omit for full defaults".into());
    }
    Ok(result)
}

pub fn resolve(request: &[String], offline: bool) -> Result<Vec<String>> {
    let mut features = normalize(request.iter().cloned())?;
    let has = |name: &str| features.iter().any(|f| f == name);
    if !offline && has("ui-core") && !has("window") {
        return Err("Desktop hosts require window, not a ui-core only profile".into());
    }
    if offline {
        features.retain(|f| {
            !matches!(f.as_str(), "window" | "accessibility") && !f.starts_with("clipboard")
        });
    }
    features.push(if offline { "ui-core" } else { "window" }.into());
    normalize(features)
}

pub fn verify(selected: &[String], actual: &[String]) -> Result<()> {
    let allowed = |f: &str| {
        selected.iter().any(|s| s == f)
            || f == "ui-core"
            || (f == "clipboard" && selected.iter().any(|s| s.starts_with("clipboard-")))
    };
    if selected.iter().any(|s| !actual.contains(s))
        || actual.iter().any(|s| {
            matches!(
                s.as_str(),
                "ui" | "desktop" | "gpu" | "skia-gpu" | "vulkan" | "media" | "complex-scripts"
            ) || (COMPONENTS.contains(&s.as_str()) && !allowed(s))
        })
    {
        return Err(format!("Ruvis feature mismatch: requested {selected:?}, resolved {actual:?}. Check cargo tree -e features -i ruvis, including ruvue and application dependencies").into());
    }
    Ok(())
}

pub fn check_program(program: &ruvue_backend_ruvis::Program, features: &[String]) -> Result<()> {
    if !features.iter().any(|v| v == "svg")
        && program.ui.nodes().iter().any(|n| n.primitive == "svg")
    {
        return Err("Inline SVG requires host feature svg".into());
    }
    Ok(())
}

/// Reject unsupported inline artwork before constructing visuals, including
/// views received through the watch protocol. Clipboard requests still get
/// completion errors when the native clipboard type was compiled out.
pub fn specialize(source: &str, features: &[String]) -> String {
    let mut code = source.to_owned();
    if !features.iter().any(|f| f == "svg") {
        code = code.replacen(
            "data.validate_tables()?;",
            r#"data.validate_tables()?;
    if data.styles.iter().any(|style|style.svg.is_some()){
        return Err("Inline SVG requires host feature svg".into());
    }"#,
            1,
        );
    }
    if features.iter().any(|f| f.starts_with("clipboard")) {
        return code;
    }
    // Only replace the generated service. Do not rewrite user Rust, JS or labels.
    let Some(start) = code.find("        bridge.app.service_file_clipboard(|op| {") else {
        return code;
    };
    let Some(length) = code[start..].find("        bridge.app.service_clipboard(&mut transfer);")
    else {
        return code;
    };
    code.replace_range(
        start..start + length,
        r#"        let _ = clipboard;
        bridge.app.service_file_clipboard(|_| Err("Host feature clipboard-files disabled".into()));
        let mut transfer=|_| Err("Host feature clipboard disabled".into());
"#,
    );
    code.replacen(
        "clipboard: Option<desktop::SystemClipboard>,",
        "clipboard: Option<()>,",
        1,
    )
}

/// Prepared applications with explicit features import their own dependencies.
/// The prepared! macro package provides the full desktop profile.
pub(crate) fn cargo_source(root: &std::path::Path, source: String) -> Result<String> {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml"))?.parse::<toml::Table>()?;
    let raw = manifest
        .get("package")
        .and_then(|p| p.get("metadata"))
        .and_then(|p| p.get("ruvue"))
        .and_then(|p| p.get("runtime"))
        .and_then(|p| p.get("host-features"));
    let requested: Vec<String> = raw
        .cloned()
        .map(toml::Value::try_into)
        .transpose()?
        .unwrap_or_else(defaults);
    let selected = resolve(&requested, false)?;
    let deps = manifest
        .get("dependencies")
        .and_then(|v| v.as_table())
        .ok_or("Missing direct dependencies")?;
    if deps.contains_key("ruvue") && raw.is_none() {
        return Ok(specialize(&source, &selected));
    }
    for name in ["ruvis", "ruvue-runtime", "serde", "serde_json"] {
        if !deps.contains_key(name) {
            return Err(format!("Modular Cargo host requires direct dependency {name}").into());
        }
    }
    if deps.contains_key("ruvue") {
        return Err(
            "Use direct dependencies for a modular Cargo host. The ruvue facade enables desktop"
                .into(),
        );
    }
    let source = source.replacen(
        "use ::ruvue::*;",
        "use ::ruvis; use ::ruvue_runtime; use ::serde; use ::serde_json;",
        1,
    );
    Ok(specialize(&source, &selected))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn granular_selection() {
        let selected =
            normalize(["window", "svg", "clipboard-files", "svg"].map(String::from)).unwrap();
        assert_eq!(resolve(&selected, true).unwrap(), ["svg", "ui-core"]);
        assert_eq!(resolve(&selected, false).unwrap(), selected);
        let mut actual = selected.clone();
        actual.extend(["clipboard".into(), "ui-core".into()]);
        verify(&selected, &actual).unwrap();
        for invalid in [
            "desktop",
            "ui",
            "png",
            "accessibility",
            "clipboard-image",
            "gpu",
            "skia-gpu",
            "vulkan",
        ] {
            let mut expanded = actual.clone();
            expanded.push(invalid.into());
            assert!(verify(&selected, &expanded).is_err());
        }
        assert!(normalize(["".into()]).is_err());
        assert!(normalize(["../feature".into()]).is_err());
        assert!(resolve(&["ui-core".into()], false).is_err());
        assert!(verify(&selected, &[]).is_err());
    }

    #[test]
    fn clipboard_is_removed_only_for_window_without_clipboard() {
        let host = ruvue_backend_ruvis::desktop_host(true);
        let lean = specialize(host, &["window".into()]);
        assert!(!lean.contains("desktop::SystemClipboard"));
        assert!(lean.contains("Host feature clipboard-files disabled"));
        assert!(lean.contains("Host feature clipboard disabled"));
        for feature in ["clipboard", "clipboard-files", "clipboard-image"] {
            assert_eq!(specialize(host, &[feature.into()]), host);
        }
        let sample = "let message = \"desktop::SystemClipboard\";";
        assert_eq!(specialize(sample, &["window".into()]), sample);
    }

    #[test]
    fn project_and_cli_use_same_feature_names() {
        let config: crate::project::Runtime =
            toml::from_str("host-features = ['window','svg','svg','png']").unwrap();
        let requested = config.host_features.unwrap();
        assert_eq!(
            resolve(&requested, false).unwrap(),
            ["png", "svg", "window"]
        );
        assert_eq!(
            resolve(&requested, true).unwrap(),
            ["png", "svg", "ui-core"]
        );
        assert!(toml::from_str::<crate::project::Runtime>("host-features = 'svg'").is_err());
        assert!(normalize(["desktop".into()]).is_err());
        assert!(verify(&["window".into()], &["window".into(), "ui-core".into()]).is_ok());
    }
}
