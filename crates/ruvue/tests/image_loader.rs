use ruvue::ruvue_runtime::images::ImageCancellation;
use ruvue::{ImageLoader, ruvue_runtime::images::Transport, set_image_loader};

struct Custom;
impl ImageLoader for Custom {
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
    let mut worker = Transport::default();
    let flag = ImageCancellation::default();
    #[cfg(not(feature = "network-images"))]
    assert_eq!(
        worker
            .decode("https://example.invalid/allowed", &flag, |_| Some(1))
            .unwrap_err(),
        "Network images disabled"
    );
    set_image_loader(Custom).unwrap();
    assert!(set_image_loader(Custom).is_err());
    for url in ["app://allowed", "https://example.invalid/allowed"] {
        assert_eq!(
            worker.decode(url, &flag, |b| b.first().copied()).unwrap(),
            42
        );
    }
    assert_eq!(
        worker
            .decode("http://127.0.0.1:1/denied", &flag, |_| Some(1))
            .unwrap_err(),
        "Custom image loader failed"
    );
    assert_eq!(
        ruvue::external_image("@assets/allowed").unwrap().as_ref(),
        &[42]
    );
}
