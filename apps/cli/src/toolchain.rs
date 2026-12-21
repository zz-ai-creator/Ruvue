//! Evidence from the application lock and the generated host are kept separate.
use super::*;
use std::collections::BTreeMap;

const CLI: &str = env!("CARGO_PKG_VERSION");
const FRAMEWORK: &[&str] = &[
    "ruvue",
    "ruvue-runtime",
    "ruvue-view",
    "ruvue-web",
    "ruvue-build",
    "ruvue-css",
    "ruvue-compiler",
];
const TEXT: &[&str] = &["ruvis", "parley", "parley_engine", "icu_segmenter"];

pub fn application(o: &Options) -> Value {
    let lock = o.project.as_ref().map(|p| p.workspace.join("Cargo.lock"));
    let mut result = json!({"cli":CLI,"applicationLock":null,"host":null});
    if let Some(path) = lock {
        result["applicationLock"] = match fs::read_to_string(&path) {
            Ok(s) => match s.parse::<toml::Table>() {
                Ok(doc) => lock_report(&doc),
                Err(_) => json!({"status":"invalid"}),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({"status":"missing"}),
            Err(_) => json!({"status":"unreadable"}),
        };
    }
    result
}

fn lock_report(doc: &toml::Table) -> Value {
    let mut packages = Vec::new();
    for pkg in doc
        .get("package")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(name) = pkg.get("name").and_then(toml::Value::as_str) else {
            continue;
        };
        if !FRAMEWORK.contains(&name) && !TEXT.contains(&name) {
            continue;
        }
        let Some(version) = pkg.get("version").and_then(toml::Value::as_str) else {
            continue;
        };
        let source = pkg
            .get("source")
            .and_then(toml::Value::as_str)
            .and_then(|s| s.split_once('+'))
            .map_or("path", |(s, _)| s);
        packages.push(json!({"name":name,"version":version,"source":source,
            "matchesCli":FRAMEWORK.contains(&name).then_some(version==CLI)}));
    }
    json!({"status":"read","scope":"workspace","packages":packages})
}

/// Cargo emits these records for both fresh and newly compiled targets.
pub fn host(messages: impl Iterator<Item = Value>) -> Value {
    let mut packages = BTreeMap::new();
    for msg in messages.filter(|m| m["reason"] == "compiler-artifact") {
        let Some(target) = msg["target"]["name"].as_str() else {
            continue;
        };
        let name = target.replace('_', "-");
        if !FRAMEWORK.contains(&name.as_str()) && !TEXT.contains(&target) {
            continue;
        }
        let Some(id) = msg["package_id"].as_str() else {
            continue;
        };
        let version = id
            .rsplit_once('#')
            .map(|(_, tail)| tail.rsplit('@').next().unwrap_or(tail));
        let source = id.split_once('+').map(|(scheme, _)| scheme);
        let mut record = json!({"name":target,"version":version,"source":source,
            "matchesCli":if FRAMEWORK.contains(&name.as_str()) {version.map(|v|v==CLI)} else {None}});
        if matches!(target, "ruvis" | "parley" | "parley_engine") {
            record["complexScripts"] = json!(
                msg["features"]
                    .as_array()
                    .map(|fs| fs.iter().any(|v| v == "complex-scripts"))
            );
        }
        if target == "ruvis" {
            record["features"] = msg["features"].clone();
            let manifest = msg["manifest_path"]
                .as_str()
                .and_then(|p| fs::read_to_string(p).ok())
                .and_then(|s| s.parse::<toml::Table>().ok());
            record["offersComplexScripts"] = json!(manifest.map(|m| {
                m.get("features")
                    .is_some_and(|f| f.get("complex-scripts").is_some())
            }));
        }
        packages.insert(id.to_string(), record);
    }
    let packages: Vec<_> = packages.into_values().collect();
    let one = |name: &str, field: &str| {
        let mut entries = packages.iter().filter(|p| p["name"] == name);
        let value = entries.next()?[field].as_bool();
        if entries.next().is_some() {
            None
        } else {
            value
        }
    };
    let available = one("ruvis", "offersComplexScripts");
    let enabled = one("parley_engine", "complexScripts");
    let suggestion = match (enabled, available) {
        (Some(true), _) => None,
        (Some(false), Some(true)) => Some(
            "Rebuild with --complex-scripts to include word and line segmentation dictionaries.",
        ),
        (Some(false), Some(false)) => Some(
            "Use --ruvis-path with a Ruvis checkout offering complex-scripts, then rebuild with --complex-scripts.",
        ),
        _ => Some("Inspect the active Ruvis and Parley dependencies with cargo tree -e features."),
    };
    json!({"packages":packages,"evidence":"compiler-artifact",
        "complexScripts":{"available":available,"enabled":enabled,"suggestion":suggestion,
        "scope":"compiled dictionaries for word and line segmentation, including Chinese and Japanese",
        "runtimeVerified":false}})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_candidates_do_not_imply_a_host_version() {
        let doc = r#"[[package]]
name="ruvue-runtime"
version="0.0.1"
source="git+https://example.invalid/private"
[[package]]
name="ruvis"
version="0.2.2"
"#
        .parse()
        .unwrap();
        let report = lock_report(&doc);
        assert_eq!(report["packages"][0]["matchesCli"], false);
        assert!(report["packages"][1]["matchesCli"].is_null());
        assert!(!report.to_string().contains("private"));
    }

    #[test]
    fn distinguish_feature_unification_from_unknown_coverage() {
        let artifact = |name: &str, ver: &str, features: &[&str]| {
            json!({"reason":"compiler-artifact",
            "target":{"name":name},"features":features,"package_id":format!("registry+url#{name}@{ver}"),"fresh":true})
        };
        let engine = artifact("parley_engine", "0.14.0", &["complex-scripts"]);
        let v = host([artifact("ruvis", "0.2.2", &["ui"]), engine.clone()].into_iter());
        assert_eq!(v["complexScripts"]["enabled"], true);
        assert!(v["complexScripts"]["available"].is_null());
        let v = host([artifact("parley_engine", "0.13.0", &[]), engine].into_iter());
        assert!(v["complexScripts"]["enabled"].is_null());
    }
}
