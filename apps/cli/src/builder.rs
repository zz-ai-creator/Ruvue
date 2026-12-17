use super::*;
pub(super) fn update(path: &Path, data: &str) -> std::io::Result<()> {
    if fs::read_to_string(path).as_deref().ok() != Some(data) {
        fs::write(path, data)?;
    }
    Ok(())
}
/// Accompany copied templates without setting a license for the user's application.
pub fn notices(dir: &Path) -> std::io::Result<()> {
    update(
        &dir.join("LICENSE-Ruvue.txt"),
        include_str!("../../../LICENSE"),
    )
}
