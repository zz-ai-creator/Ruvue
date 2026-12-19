//! Local pipe framing. Checksums detect stale or damaged frames, not authentication.
pub fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
pub fn header(session: &str, base: u64, next: u64, content: &[u8]) -> String {
    format!("rv1/{session}/{base}/{next}/{:016x}", checksum(content))
}
