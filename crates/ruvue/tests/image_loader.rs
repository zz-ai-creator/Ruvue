use ruvue::ruvue_runtime::resources::Cancellation;
use ruvue::{ImageLoader, ruvue_runtime::images::external_image, set_image_loader};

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
    let flag = Cancellation::default();
    assert_eq!(
        external_image("https://example.invalid/allowed", &flag).unwrap_err(),
        "Missing ImageLoader. Register ruvue::set_image_loader before run()."
    );
    assert_eq!(
        external_image("@assets/allowed", &flag).unwrap_err(),
        "Missing ImageLoader. Register ruvue::set_image_loader before run()."
    );
    set_image_loader(Custom).unwrap();
    let cancelled = Cancellation::default();
    cancelled.cancel();
    assert_eq!(
        external_image("app://allowed", &cancelled).unwrap_err(),
        "Cancelled"
    );
    let ticket = Cancellation::default();
    assert!(external_image("@assets/abort", &ticket).is_err());
    assert!(ticket.is_cancelled());
    assert!(set_image_loader(Custom).is_err());
    for url in ["app://allowed", "https://example.invalid/allowed"] {
        assert_eq!(external_image(url, &flag).unwrap()[0], 42);
    }
    assert_eq!(
        external_image("http://127.0.0.1:1/denied", &flag).unwrap_err(),
        "Custom image loader failed"
    );
    assert_eq!(
        external_image("@assets/allowed", &flag).unwrap().as_ref(),
        &[42]
    );
}
