use super::*;
use std::{borrow::Cow, sync::Arc};

/// An application-supplied binary face. Decode is deferred until insertion.
#[derive(Clone)]
pub struct FontFace(Arc<(String, Cow<'static, [u8]>)>);

impl std::fmt::Debug for FontFace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FontFace").field(&self.family()).finish()
    }
}
impl PartialEq for FontFace {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for FontFace {}

impl FontFace {
    pub const MAX_BYTES: usize = 16 * 1024 * 1024;
    /// One non-generic ASCII identifier, no CSS syntax, URLs or descriptors.
    pub fn new(family: String, source: Vec<u8>) -> Result<Self, WebError> {
        Self::from_bytes(family, Cow::Owned(source))
    }
    pub(crate) fn from_bytes(family: String, source: Cow<'static, [u8]>) -> Result<Self, WebError> {
        if source.len() > Self::MAX_BYTES {
            return Err(WebError::ResourceLimit);
        }
        if source.is_empty() || !ruvue_web::valid_font_family(&family) {
            return Err(WebError::InvalidFont);
        }
        Ok(Self(Arc::new((family, source))))
    }
    pub fn family(&self) -> &str {
        &self.0.0
    }
    #[doc(hidden)]
    pub fn source(&self) -> impl AsRef<[u8]> + Send + 'static + use<> {
        struct Source(FontFace);
        impl AsRef<[u8]> for Source {
            fn as_ref(&self) -> &[u8] {
                &self.0.0.1
            }
        }
        Source(self.clone())
    }
}

/// A live view of this document's application font registrations.
#[derive(Clone)]
pub struct FontFaceSet(Host);

impl Document {
    pub fn fonts(&self) -> FontFaceSet {
        FontFaceSet(self.0.clone())
    }
}

impl FontFaceSet {
    pub const CAPACITY: usize = 16;
    fn call(&self, op: WebOp) -> Result<bool, WebError> {
        match self.0.invoke(0, op) {
            WebValue::Bool(value) => Ok(value),
            WebValue::Failure(e) => Err(e),
            _ => Err(WebError::Disconnected),
        }
    }
    pub fn add(&self, face: &FontFace) -> Result<&Self, WebError> {
        self.call(WebOp::AddFont(face.clone()))?;
        Ok(self)
    }
    pub fn has(&self, face: &FontFace) -> Result<bool, WebError> {
        self.call(WebOp::HasFont(face.clone()))
    }
    pub fn delete(&self, face: &FontFace) -> Result<bool, WebError> {
        self.call(WebOp::DeleteFont(face.clone()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_bytes_and_disconnection() {
        let bytes = vec![1, 2];
        let ptr = bytes.as_ptr();
        let f = FontFace::new("Brand".into(), bytes).unwrap();
        assert_eq!(f.source().as_ref().as_ptr(), ptr);
        assert_eq!(f, f.clone());
        assert_eq!(f.family(), "Brand");
        let fonts = Host::default().document().fonts();
        assert!(matches!(fonts.add(&f), Err(WebError::Disconnected)));
        assert_eq!(fonts.delete(&f), Err(WebError::Disconnected));
        assert_ne!(f, FontFace::new("Brand".into(), vec![1, 2]).unwrap());
        for name in ["", "Arial", "serif", "SYSTEM-UI", "url(x)", "a,b"] {
            assert!(FontFace::new(name.into(), vec![1]).is_err());
        }
        assert_eq!(
            Host::default().document().fonts().has(&f),
            Err(WebError::Disconnected)
        );
    }
}
