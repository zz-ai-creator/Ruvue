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
impl StyleEdit {
    pub fn valid(&self) -> bool {
        !self.slots.is_empty()
            && (!self.edges.is_empty() || self.background.is_some())
            && self.background.is_none_or(|rgb| rgb <= 0xffffff)
            && self.edges.iter().all(|(key, value)| {
                matches!(
                    key.split_once('.'),
                    Some(
                        ("margin" | "padding", "left" | "right" | "top" | "bottom")
                            | ("gap" | "min_size", "width" | "height")
                    )
                ) && (!key.starts_with("min_size.") || value.is_some())
                    && value.as_deref().is_none_or(|s| {
                        s.strip_prefix("length(")
                            .and_then(|v| v.strip_suffix(')'))
                            .and_then(|v| v.parse::<f32>().ok())
                            .is_some_and(|v| (0.0..=4096.).contains(&v))
                    })
            })
    }
}
