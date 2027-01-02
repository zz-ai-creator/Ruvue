//! Local pipe framing. Checksums detect stale or damaged frames, not authentication.
pub fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
pub fn header(session: &str, base: u64, next: u64, content: &[u8]) -> String {
    format!("rv1/{session}/{base}/{next}/{:016x}", checksum(content))
}

// Only scalar edits. A revision never changes pool membership or any reference.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleEdit {
    pub slots: Vec<usize>,
    pub edges: std::collections::BTreeMap<String, Option<String>>,
    pub background: Option<u32>,
}
// Wire spelling, CSS longhand. Only these slots can be patched without
// rebuilding the layout program. Absence of a minimum means auto, not zero.
pub(crate) const LAYOUT_EDGES: &[(&str, &str)] = &[
    ("min_size.width", "min-width"),
    ("min_size.height", "min-height"),
    ("gap.width", "column-gap"),
    ("gap.height", "row-gap"),
    ("padding.left", "padding-left"),
    ("padding.top", "padding-top"),
    ("padding.right", "padding-right"),
    ("padding.bottom", "padding-bottom"),
    ("margin.left", "margin-left"),
    ("margin.top", "margin-top"),
    ("margin.right", "margin-right"),
    ("margin.bottom", "margin-bottom"),
];

pub(crate) fn pixels(value: &str) -> Option<f32> {
    let n = value
        .strip_prefix("length(")?
        .strip_suffix(')')?
        .parse::<f32>()
        .ok()?;
    (0.0..=4096.).contains(&n).then_some(n)
}

impl StyleEdit {
    pub fn valid(&self) -> bool {
        self.visit_edges(|_, _, _| {})
    }

    pub(crate) fn visit_edges(
        &self,
        mut visit: impl FnMut(&'static str, &'static str, f32),
    ) -> bool {
        !self.slots.is_empty()
            && (!self.edges.is_empty() || self.background.is_some())
            && self.background.is_none_or(|rgb| rgb <= 0xffffff)
            && self.edges.iter().all(|(key, value)| {
                let Some(&(path, name)) = LAYOUT_EDGES.iter().find(|(path, _)| *path == key) else {
                    return false;
                };
                let n = match value {
                    Some(v) => {
                        let Some(n) = pixels(v) else { return false };
                        n
                    }
                    None if path.starts_with("min_size.") => return false,
                    None => 0.,
                };
                visit(path, name, n);
                true
            })
    }
}
