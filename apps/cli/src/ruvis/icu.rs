//! Windows SkParagraph reads its data beside the final executable. Cargo can
//! put build outputs on a different drive, so follow the linked package's OUT_DIR.
use super::*;
use std::io::Write;

pub(super) struct Data {
    bytes: Vec<u8>,
    hash: String,
}

impl Data {
    pub(super) fn from_cargo(messages: impl Iterator<Item = Value>) -> Result<Self> {
        let mut id = None;
        let mut outputs = std::collections::BTreeMap::new();
        for msg in messages {
            if msg["reason"] == "compiler-artifact" && msg["target"]["name"] == "ruvis" {
                let package = msg["package_id"]
                    .as_str()
                    .ok_or("Missing Ruvis package ID")?;
                if id.replace(package.to_owned()).is_some() {
                    return Err("Ambiguous Ruvis ICU provider".into());
                }
            } else if msg["reason"] == "build-script-executed"
                && let (Some(key), Some(dir)) =
                    (msg["package_id"].as_str(), msg["out_dir"].as_str())
            {
                outputs
                    .entry(key.to_owned())
                    .or_insert_with(Vec::new)
                    .push(PathBuf::from(dir));
            }
        }
        let dirs = outputs
            .get(&id.ok_or("Missing Ruvis artifact")?)
            .ok_or("Missing Ruvis ICU build output")?;
        let [dir] = dirs.as_slice() else {
            return Err("Ambiguous Ruvis ICU build output".into());
        };
        let bytes = fs::read(dir.join("icudtl.dat"))
            .map_err(|e| format!("Missing Ruvis icudtl.dat in {}: {e}", dir.display()))?;
        let hash = format!("{:x}", Sha256::digest(&bytes));
        if bytes.is_empty() || fs::read_to_string(dir.join(".ruvis-icu.sha256"))? != hash {
            return Err("Ruvis icudtl.dat failed SHA-256 verification".into());
        }
        Ok(Self { bytes, hash })
    }

    pub(super) fn report(&self) -> Value {
        json!({"file":"icudtl.dat","sha256":self.hash,"bytes":self.bytes.len()})
    }

    // Different profiles cannot safely share a directory. Never replace data
    // belonging to a previously exported executable, even through a symlink.
    pub(super) fn stage(&self, folder: &Path) -> Result<bool> {
        let file = folder.join("icudtl.dat");
        match fs::File::create_new(&file) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(&self.bytes).and_then(|_| f.flush()) {
                    drop(f);
                    let _ = fs::remove_file(file);
                    return Err(e.into());
                }
                Ok(false)
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if fs::symlink_metadata(&file)?.is_file() && fs::read(&file)? == self.bytes {
                    return Ok(true);
                }
                Err(format!("Conflicting icudtl.dat in {}. Use a separate output directory for this ICU profile.",folder.display()).into())
            }
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_stage_matching_package_data() {
        let dir = env::temp_dir().join(format!("ruvue-icu-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let target = dir.join("export");
        fs::create_dir(&target).unwrap();
        let read = || {
            let messages = [
                json!({"reason":"build-script-executed","package_id":"other","out_dir":target}),
                json!({"reason":"build-script-executed","package_id":"r","out_dir":dir}),
                json!({"reason":"compiler-artifact","package_id":"r","target":{"name":"ruvis"},"fresh":true}),
            ];
            Data::from_cargo(messages.into_iter())
        };
        assert!(read().is_err());
        fs::write(
            dir.join(".ruvis-icu.sha256"),
            format!("{:x}", Sha256::digest(b"expected")),
        )
        .unwrap();
        fs::write(dir.join("icudtl.dat"), b"wrong").unwrap();
        assert!(read().is_err());
        fs::write(dir.join("icudtl.dat"), b"expected").unwrap();
        let data = read().unwrap();
        assert!(!data.stage(&target).unwrap());
        assert!(data.stage(&target).unwrap());
        fs::write(target.join("icudtl.dat"), b"existing").unwrap();
        assert!(data.stage(&target).is_err());
        assert_eq!(fs::read(target.join("icudtl.dat")).unwrap(), b"existing");
        fs::remove_dir_all(dir).unwrap();
    }
}
