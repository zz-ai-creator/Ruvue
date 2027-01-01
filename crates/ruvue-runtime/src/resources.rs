//! Byte acquisition only. No implicit network access or decoding.
use crate::{images::ImageLoader, web::FontFace};
use ruvue_web::resource::{Resource, resolve_resource};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{borrow::Cow, sync::OnceLock};
/// One signal per resource job.
#[derive(Default)]
pub struct Cancellation {
    flag: AtomicBool,
}
impl Cancellation {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Image,
    Font,
}
impl ResourceKind {
    pub fn max_bytes(self) -> usize {
        match self {
            Self::Image => 32 * 1024 * 1024,
            Self::Font => FontFace::MAX_BYTES,
        }
    }
}
/// Application transport. Authorize the destination and bound reads before allocation.
pub trait ResourceProvider: Send + Sync + 'static {
    fn load(
        &self,
        kind: ResourceKind,
        identity: &str,
        cancelled: &AtomicBool,
    ) -> Result<Vec<u8>, String>;
}
enum Provider {
    Images(Box<dyn ImageLoader>),
    Shared(Box<dyn ResourceProvider>),
}
static PROVIDER: OnceLock<Provider> = OnceLock::new();
pub fn set_resource_provider(provider: impl ResourceProvider) -> Result<(), &'static str> {
    PROVIDER
        .set(Provider::Shared(Box::new(provider)))
        .map_err(|_| "Resource provider already registered")
}
pub(crate) fn register_image_loader(loader: impl ImageLoader) -> Result<(), &'static str> {
    PROVIDER
        .set(Provider::Images(Box::new(loader)))
        .map_err(|_| "Resource provider already registered")
}
pub(crate) fn read_external(
    kind: ResourceKind,
    identity: &str,
    cancelled: &Cancellation,
) -> Result<Vec<u8>, String> {
    if cancelled.is_cancelled() {
        return Err("Cancelled".into());
    }
    let result = match (PROVIDER.get(), kind) {
        (Some(Provider::Shared(p)), _) => p.load(kind, identity, &cancelled.flag),
        (Some(Provider::Images(p)), ResourceKind::Image) => {
            p.load_cancellable(identity, &cancelled.flag)
        }
        (_, ResourceKind::Image) => {
            return Err(
                "Missing ImageLoader. Register ruvue::set_image_loader before run().".into(),
            );
        }
        (_, ResourceKind::Font) => return Err(
            "Missing font provider. Register ruvue::resources::set_resource_provider before run()."
                .into(),
        ),
    };
    if cancelled.is_cancelled() {
        return Err("Cancelled".into());
    }
    let bytes = result.map_err(|_| match kind {
        ResourceKind::Image => "Custom image loader failed",
        ResourceKind::Font => "Font provider failed",
    })?;
    if bytes.len() > kind.max_bytes() {
        return Err("Resource too large".into());
    }
    Ok(bytes)
}
/// Read a host-resolved manifest file, never an authored URL.
#[doc(hidden)]
pub fn read_bounded(path: &std::path::Path, kind: ResourceKind) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let max = kind.max_bytes();
    let size = file.metadata()?.len();
    let too_large = || std::io::Error::new(std::io::ErrorKind::InvalidData, "Resource too large");
    if size > max as u64 {
        return Err(too_large());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(max as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(too_large());
    }
    Ok(bytes)
}
#[doc(hidden)]
pub fn external_font(
    identity: &str,
    cancelled: &Cancellation,
) -> Result<Cow<'static, [u8]>, String> {
    read_external(ResourceKind::Font, identity, cancelled).map(Cow::Owned)
}
/// A font manifest entry. Only a declared external key grants provider access.
pub enum FontAsset {
    Bytes(Cow<'static, [u8]>),
    External(&'static str),
}
/// Synchronous. Use an application worker for blocking providers. Registration stays on the document.
pub fn font_face(
    family: String,
    source: &str,
    manifest: impl FnOnce(&str) -> Option<FontAsset>,
    cancelled: &Cancellation,
) -> Result<FontFace, String> {
    if !ruvue_web::valid_font_family(&family) {
        return Err("Invalid font family".into());
    }
    if cancelled.is_cancelled() {
        return Err("Cancelled".into());
    }
    let load = |id: &str| external_font(id, cancelled);
    let bytes = match resolve_resource(source)? {
        Resource::External(url) => load(&url)?,
        Resource::Package(key) => match manifest(&key).ok_or("Unknown packaged font")? {
            FontAsset::Bytes(data) => data,
            FontAsset::External(id) => load(id)?,
        },
    };
    if cancelled.is_cancelled() {
        return Err("Cancelled".into());
    }
    FontFace::from_bytes(family, bytes).map_err(|e| format!("Invalid font: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestProvider;
    impl ResourceProvider for TestProvider {
        fn load(&self, kind: ResourceKind, id: &str, _: &AtomicBool) -> Result<Vec<u8>, String> {
            assert!(matches!(
                (kind, id),
                (ResourceKind::Image, "https://example.org/icon")
                    | (ResourceKind::Font, "https://example.org/a.ttf")
                    | (ResourceKind::Font, "@assets/demo.ttf")
            ));
            Ok(vec![1, 2])
        }
    }
    #[test]
    fn reject_oversized_copy_before_allocating() {
        let file = std::env::temp_dir().join(format!("ruvue-font-bound-{}", std::process::id()));
        let f = std::fs::File::create_new(&file).unwrap();
        f.set_len(FontFace::MAX_BYTES as u64 + 1).unwrap();
        drop(f);
        let result = read_bounded(&file, ResourceKind::Font);
        std::fs::remove_file(file).unwrap();
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    }
    #[test]
    fn authorized_bytes_and_borrowed_fonts() {
        let c = Cancellation::default();
        let unknown = |_: &str| None;
        assert!(font_face("Brand".into(), "https://example.org/a.ttf", unknown, &c).is_err());
        set_resource_provider(TestProvider).unwrap();
        assert!(set_resource_provider(TestProvider).is_err());
        assert_eq!(
            crate::images::external_image("https://example.org/icon", &c)
                .unwrap()
                .as_ref(),
            &[1, 2]
        );
        for src in ["https://EXAMPLE.org:443/foo/../a.ttf", "asset:///demo.ttf"] {
            font_face(
                "Brand".into(),
                src,
                |key| {
                    assert_eq!(key, "@assets/demo.ttf");
                    Some(FontAsset::External("@assets/demo.ttf"))
                },
                &c,
            )
            .unwrap();
        }
        static FONT: &[u8] = &[1, 2, 3];
        let face = font_face(
            "Brand".into(),
            "/assets/a.ttf",
            |_| Some(FontAsset::Bytes(Cow::Borrowed(FONT))),
            &c,
        )
        .unwrap();
        assert_eq!(face.source().as_ref().as_ptr(), FONT.as_ptr());
        for src in [
            "file:///etc/passwd",
            "asset:///%2e%2e/a",
            "@assets/unknown.ttf",
            "https://user:pw@example.org/a.ttf",
        ] {
            assert!(font_face("Brand".into(), src, unknown, &c).is_err());
        }
        c.cancel();
        assert!(font_face("Brand".into(), "https://example.org/a.ttf", unknown, &c).is_err());
    }
}
