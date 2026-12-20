//! Commands for a native, empty viewport. All grid ranges are half-open.
use super::*;
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Collection {
    /// Replace the whole keyed sequence (key, logical height, text).
    Rows(Vec<(u32, f32, String)>),
    Row(u32),
    Seek(u32),
    SeekIndex(usize),
    Grid {
        name: String,
        size: [usize; 2],
        tracks: [f64; 2],
    },
    Cells(Vec<([usize; 2], String)>),
    Freeze([usize; 2]),
    Resize(usize, usize, f64),
    Select(Option<[[usize; 2]; 2]>),
    Reveal([usize; 2]),
    Cell([usize; 2]),
    Hit([i32; 2]),
}
impl Collection {
    pub(super) fn valid(&self) -> bool {
        match self {
            Self::Rows(rows) => {
                let mut keys = std::collections::HashSet::new();
                rows.len() <= 100_000
                    && rows.iter().all(|(k, h, t)| {
                        keys.insert(k) && (1.0..=1e6).contains(h) && t.len() <= 4096
                    })
                    && rows.iter().map(|r| r.2.len()).sum::<usize>() <= 4_194_304
            }
            Self::Grid { name, size, tracks } => {
                !name.trim().is_empty()
                    && name.len() <= 4096
                    && size.iter().all(|v| (1..=1_000_000).contains(v))
                    && tracks.iter().all(|v| (1.0..=1e6).contains(v))
            }
            Self::Cells(c) => c.len() <= 4096 && c.iter().all(|(_, v)| v.len() <= 4096),
            Self::Resize(axis, _, v) => *axis < 2 && (1.0..=1e6).contains(v),
            _ => true,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_collection_commands() {
        let row = (1, 20.0, "one".into());
        assert!(Collection::Rows(vec![]).valid());
        assert!(!Collection::Rows(vec![row.clone(), row]).valid());
        assert!(!Collection::Resize(0, 0, f64::NAN).valid());
        let cmd: Collection =
            serde_json::from_str(r#"{"grid":{"name":"g","size":[10,20],"tracks":[20,30]}}"#)
                .unwrap();
        assert!(cmd.valid());
        assert!(!Collection::Cells(vec![([1, 2], "a".repeat(4097))]).valid());
    }
}
