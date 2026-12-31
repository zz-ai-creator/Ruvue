use ruvue::ruvue_runtime::images::ImageCancellation;
use ruvue::{ImageLoader, ruvue_runtime::images::decode_external, set_image_loader};

struct Custom;
impl ImageLoader for Custom {
    fn load_cancellable(
        &self,
        source: &str,
        flag: &std::sync::atomic::AtomicBool,
    ) -> Result<Vec<u8>, String> {
        if source == "@assets/abort" {
            flag.store(true, std::sync::atomic::Ordering::Release);
        }
        self.load(source)
    }
    fn load(&self, source: &str) -> Result<Vec<u8>, String> {
        if source.ends_with("allowed") {
            Ok(vec![42])
        } else {
            Err("private diagnostic".into())
        }
    }
}

#[test]
fn registered_loader_is_authoritative() {
    let flag = ImageCancellation::default();
    assert_eq!(
        decode_external("https://example.invalid/allowed", &flag, |_| Some(1)).unwrap_err(),
        "Missing ImageLoader. Register ruvue::set_image_loader before run()."
    );
    assert_eq!(
        ruvue::ruvue_runtime::images::external_image("@assets/allowed", &flag).unwrap_err(),
        "Missing ImageLoader. Register ruvue::set_image_loader before run()."
    );
    set_image_loader(Custom).unwrap();
    let cancelled = ImageCancellation::default();
    cancelled.cancel();
    assert_eq!(
        decode_external("app://allowed", &cancelled, |_| Some(1)).unwrap_err(),
        "Cancelled"
    );
    let ticket = ImageCancellation::default();
    assert!(ruvue::ruvue_runtime::images::external_image("@assets/abort", &ticket).is_err());
    assert!(ticket.is_cancelled());
    assert!(set_image_loader(Custom).is_err());
    for url in ["app://allowed", "https://example.invalid/allowed"] {
        assert_eq!(
            decode_external(url, &flag, |b| b.first().copied()).unwrap(),
            42
        );
    }
    assert_eq!(
        decode_external("http://127.0.0.1:1/denied", &flag, |_| Some(1)).unwrap_err(),
        "Custom image loader failed"
    );
    assert_eq!(
        ruvue::ruvue_runtime::images::external_image("@assets/allowed", &flag)
            .unwrap()
            .as_ref(),
        &[42]
    );
}
