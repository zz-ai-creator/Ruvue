use super::*;
use crate::images::ImageCancellation;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
    thread,
};

#[test]
fn conservative_cache_policy() {
    let mut h = HeaderMap::new();
    assert_eq!(freshness(&h), None);
    for value in [
        "max-age=1, no-store",
        "private, max-age=20",
        "no-cache, max-age=20",
        "max-age=0",
        "max-age=1, max-age=2",
    ] {
        h.insert(header::CACHE_CONTROL, value.parse().unwrap());
        assert_eq!(freshness(&h), None);
    }
    h.insert(header::CACHE_CONTROL, "max-age=999".parse().unwrap());
    assert_eq!(freshness(&h), Some(Duration::from_secs(300)));
    h.insert(header::AGE, "998".parse().unwrap());
    assert_eq!(freshness(&h), Some(Duration::from_secs(1)));
    h.insert(header::VARY, "Accept".parse().unwrap());
    assert_eq!(freshness(&h), None);
}

#[test]
fn lru_eviction_and_expiry() {
    let mut cache = Cache::default();
    let url = |n| Url::parse(&format!("https://example.invalid/{n}")).unwrap();
    for n in 0..=MAX_ENTRIES {
        cache.keep(Entry {
            url: url(n),
            bytes: vec![1],
            expires: Instant::now() + Duration::from_secs(30),
        });
    }
    assert!(cache.take(&url(0)).is_none());
    assert_eq!(cache.used, MAX_ENTRIES);
    cache.entries[0].expires = Instant::now();
    assert!(cache.take(&url(1)).is_none());
    assert_eq!(cache.used, MAX_ENTRIES - 1);
    assert!(cache.take(&url(2)).is_some());
}

#[test]
fn cancelled_body_does_not_block_the_next_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let cancelled = Arc::new(ImageCancellation::default());
    let stop = cancelled.clone();
    let server = thread::spawn(move || {
        let mut stream = listener.accept().unwrap().0;
        let mut buf = [0; 2048];
        assert!(stream.read(&mut buf).unwrap() > 0);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\na")
            .unwrap();
        thread::sleep(Duration::from_millis(50));
        stop.cancel();
        let mut next = listener.accept().unwrap().0;
        assert!(next.read(&mut buf).unwrap() > 0);
        next.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nCache-Control: max-age=60\r\n\r\nok",
        )
        .unwrap();
    });
    let mut net = Network::new().unwrap();
    let instant = Instant::now();
    assert_eq!(
        net.decode(&url, &cancelled, |_| Some(1)).unwrap_err(),
        "Cancelled"
    );
    assert!(instant.elapsed() < Duration::from_secs(3));
    for _ in 0..2 {
        assert_eq!(
            net.decode(&url, &ImageCancellation::default(), |b| Some(b.to_vec()))
                .unwrap(),
            b"ok"
        );
    }
    server.join().unwrap();
}

#[test]
#[ignore = "Run with tools/network-images.py and its temporary loopback CA"]
fn loopback_tls() {
    let url = std::env::var("IMAGE_TEST_URL").unwrap();
    let pem = std::fs::read(std::env::var("IMAGE_TEST_CA").unwrap()).unwrap();
    let mut net = Network::new().unwrap();
    let flag = ImageCancellation::default();
    assert!(net.decode(&url, &flag, |b| Some(b.len())).is_err());
    net.client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .add_root_certificate(reqwest::Certificate::from_pem(&pem).unwrap())
        .build()
        .unwrap();
    assert!(
        net.decode(&url, &flag, |b| b.starts_with(b"<svg").then_some(()))
            .is_ok()
    );
    assert_eq!(
        net.decode(&format!("{url}downgrade"), &flag, |_| Some(()))
            .unwrap_err(),
        "Insecure image redirect"
    );
}
