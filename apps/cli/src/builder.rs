use super::*;
pub(super) fn update(path: &Path, data: &str) -> std::io::Result<()> {
    update_changed(path, data).map(|_| ())
}
pub(super) fn update_changed(path: &Path, data: &str) -> std::io::Result<bool> {
    update_bytes(path, data.as_bytes())
}
pub(super) fn update_bytes(path: &Path, data: &[u8]) -> std::io::Result<bool> {
    if fs::read(path).as_deref().ok() == Some(data) {
        return Ok(false);
    }
    fs::write(path, data)?;
    Ok(true)
}
/// Accompany copied templates without setting a license for the user's application.
pub fn notices(dir: &Path) -> std::io::Result<()> {
    update(
        &dir.join("LICENSE-Ruvue.txt"),
        &format!(
            "{}\n{}",
            include_str!("../LICENSE"),
            ruvue_backend_ruvis::IMAGE_NOTICE
        ),
    )
}

pub(super) fn copy_changed(src: &Path, dst: &Path) -> std::io::Result<()> {
    use std::io::{BufRead, BufReader};
    if fs::metadata(dst).is_ok_and(|m| m.len() == fs::metadata(src).map_or(u64::MAX, |f| f.len())) {
        let mut a = BufReader::new(fs::File::open(src)?);
        let mut b = BufReader::new(fs::File::open(dst)?);
        loop {
            let x = a.fill_buf()?;
            let y = b.fill_buf()?;
            if x != y {
                break;
            }
            if x.is_empty() {
                return Ok(());
            }
            let n = x.len();
            a.consume(n);
            b.consume(n);
        }
    }
    fs::copy(src, dst)?;
    Ok(())
}
