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
const TEXT: &[&str] = &["ruvis", "skia-safe", "skia-bindings"];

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
        if !FRAMEWORK.contains(&name.as_str()) && !TEXT.contains(&name.as_str()) {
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
        // Generated hosts publish their local API as a library named
        // "ruvue". Its package version belongs to the executable.
        if target == "ruvue"
            && msg["target"]["src_path"]
                .as_str()
                .is_some_and(|path| path.rsplit(['/', '\\']).next() == Some("ruvue_api.rs"))
            && id.rsplit_once('#').is_some_and(|(_, tail)| {
                tail.split_once('@').is_some_and(|(pkg, _)| pkg != "ruvue")
            })
        {
            record["kind"] = json!("generated-facade");
            record["matchesCli"] = Value::Null;
        }
        if matches!(target, "skia_safe" | "skia_bindings") {
            record["features"] = msg["features"].clone();
            record["complexScripts"] = json!(msg["features"].as_array().map(|fs| {
                fs.iter().any(|v| v == "textlayout") && !fs.iter().any(|v| v == "embed-icudtl")
            }));
        }
        if target == "ruvis" {
            record["features"] = msg["features"].clone();
            let manifest = msg["manifest_path"]
                .as_str()
                .and_then(|p| fs::read_to_string(p).ok())
                .and_then(|s| s.parse::<toml::Table>().ok());
            record["offersComplexScripts"] = json!(manifest.map(|m| {
                m.get("package")
                    .and_then(|p| p.get("metadata"))
                    .and_then(|m| m.get("ruvis"))
                    .and_then(|r| r.get("capabilities"))
                    .is_some_and(|c| {
                        ["skia-paragraph", "skia-icu-data"].iter().all(|name| {
                            c.get(*name)
                                .and_then(toml::Value::as_integer)
                                .is_some_and(|v| v >= 1)
                        })
                    })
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
    let enabled = available
        .zip(one("skia_safe", "complexScripts"))
        .zip(one("skia_bindings", "complexScripts"))
        .map(|((paragraph, safe), bindings)| paragraph && safe && bindings);
    let suggestion = match enabled {
        Some(true) => None,
        Some(false) => Some(
            "Check Ruvis SkParagraph and ICU data capabilities and Skia textlayout without embed-icudtl.",
        ),
        None => Some("Inspect the active Ruvis and Skia dependencies with cargo tree -e features."),
    };
    json!({"packages":packages,"evidence":"compiler-artifact",
        "complexScripts":{"available":available,"enabled":enabled,"suggestion":suggestion,
        "scope":"SkParagraph build support. Available dictionaries depend on the ICU profile.",
        "runtimeVerified":false}})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_api_is_not_a_framework_version() {
        let sample = |pkg: &str, path: &str| {
            let msg = json!({"reason":"compiler-artifact",
                "package_id":format!("path+file:///tmp/host#{pkg}@0.0.0"),
                "target":{"name":"ruvue","src_path":path}});
            host([msg].into_iter())["packages"][0].clone()
        };
        for path in ["host/ruvue_api.rs", "host\\ruvue_api.rs"] {
            let api = sample("ruvue-host", path);
            assert_eq!(api["kind"], "generated-facade");
            assert!(api["matchesCli"].is_null());
            assert_eq!(api["version"], "0.0.0");
            assert_eq!(sample("ruvue", path)["matchesCli"], false);
        }
        assert_eq!(sample("ruvue", "src/lib.rs")["matchesCli"], false);
    }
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
        let mut renderer = artifact("ruvis", "0.2.6", &["ui"]);
        renderer["manifest_path"] = json!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/ruvis/crates/ruvis/Cargo.toml"
        ));
        let features = &["textlayout"];
        let safe = artifact("skia_safe", "0.157.0", features);
        let bindings = artifact("skia_bindings", "0.157.0", features);
        let report = |packages: Vec<Value>| host(packages.into_iter())["complexScripts"].clone();
        let complete = report(vec![renderer.clone(), safe.clone(), bindings.clone()]);
        assert_eq!(complete["enabled"], true);
        assert_eq!(complete["runtimeVerified"], false);
        assert!(report(vec![renderer.clone(), safe.clone()])["enabled"].is_null());
        let embedded = artifact("skia_bindings", "0.157.0", &["textlayout", "embed-icudtl"]);
        assert_eq!(
            report(vec![renderer.clone(), safe.clone(), embedded])["enabled"],
            false
        );
        let other = artifact("skia_safe", "0.156.0", features);
        assert!(report(vec![renderer, safe, other, bindings])["enabled"].is_null());
    }
}
