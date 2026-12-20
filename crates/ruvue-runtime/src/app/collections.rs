//! Commands for a native, empty viewport. All grid ranges are half-open.
use super::*;
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Collection {
    /// Replace the whole keyed sequence (key, logical height, text).
    Rows(Vec<(u32, f32, String)>),
    /// Apply a batch of measured logical heights without retransmitting labels.
    MeasureRows(Vec<(u32, f32)>),
    Row(u32),
    Seek(u32),
    SeekIndex(usize),
    Grid {
        name: String,
        size: [usize; 2],
        tracks: [f64; 2],
    },
    /// Create a grid with disjoint half-open regions. Members share the top-left value.
    MergedGrid {
        name: String,
        size: [usize; 2],
        tracks: [f64; 2],
        merges: Vec<[[usize; 2]; 2]>,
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
            Self::MeasureRows(changes) => {
                let mut keys = std::collections::HashSet::new();
                changes.len() <= 4096
                    && changes
                        .iter()
                        .all(|(key, h)| keys.insert(key) && (1.0..=1e6).contains(h))
            }
            Self::Rows(rows) => {
                let mut keys = std::collections::HashSet::new();
                rows.len() <= 100_000
                    && rows.iter().all(|(k, h, t)| {
                        keys.insert(k) && (1.0..=1e6).contains(h) && t.len() <= 4096
                    })
                    && rows.iter().map(|r| r.2.len()).sum::<usize>() <= 4_194_304
            }
            Self::Grid { name, size, tracks }
            | Self::MergedGrid {
                name, size, tracks, ..
            } => {
                if let Self::MergedGrid { merges, .. } = self
                    && (merges.len() > 1024
                        || merges.iter().any(|[start, end]| {
                            (0..2).any(|axis| start[axis] >= end[axis] || end[axis] > size[axis])
                        }))
                {
                    return false;
                }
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
        assert!(Collection::MeasureRows(vec![(7, 23.5)]).valid());
        assert!(!Collection::MeasureRows(vec![(7, 23.5), (7, 42.)]).valid());
        assert!(!Collection::MeasureRows(vec![(1, f32::NAN)]).valid());
        assert!(!Collection::MeasureRows((0..4097).map(|i| (i, 1.)).collect()).valid());
        assert!(!Collection::Rows(vec![row.clone(), row]).valid());
        assert!(!Collection::Resize(0, 0, f64::NAN).valid());
        let cmd: Collection =
            serde_json::from_str(r#"{"grid":{"name":"g","size":[10,20],"tracks":[20,30]}}"#)
                .unwrap();
        assert!(cmd.valid());
        let merged = |merges| Collection::MergedGrid {
            name: "sheet".into(),
            size: [20, 4],
            tracks: [24., 64.],
            merges,
        };
        let region = [[18, 2], [20, 4]];
        assert!(merged(vec![region]).valid());
        assert!(!merged(vec![region; 1025]).valid());
        assert!(!merged(vec![[[18, 2], [21, 4]]]).valid());
        assert!(!merged(vec![[[18, 2], [18, 4]]]).valid());
        assert!(!Collection::Cells(vec![([1, 2], "a".repeat(4097))]).valid());
    }
}
