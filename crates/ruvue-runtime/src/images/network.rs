use reqwest::{
    Client, Url,
    header::{self, HeaderMap},
};
use std::{
    collections::VecDeque,
    future::Future,
    time::{Duration, Instant},
};
use tokio::{runtime::Runtime, time::timeout};

const LIMIT: usize = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 128;
const DEADLINE: Duration = Duration::from_secs(10);

struct Entry {
    url: Url,
    bytes: Vec<u8>,
    expires: Instant,
}

#[derive(Default)]
struct Cache {
    entries: VecDeque<Entry>,
    used: usize,
}
impl Cache {
    fn take(&mut self, url: &Url) -> Option<Entry> {
        let pos = self.entries.iter().position(|e| &e.url == url)?;
        let entry = self.entries.remove(pos)?;
        self.used -= entry.bytes.len();
        (entry.expires > Instant::now()).then_some(entry)
    }
    fn keep(&mut self, entry: Entry) {
        if entry.expires <= Instant::now() || entry.bytes.len() > LIMIT {
            return;
        }
        while self.entries.len() >= MAX_ENTRIES || self.used + entry.bytes.len() > LIMIT {
            self.used -= self.entries.pop_front().unwrap().bytes.len();
        }
        self.used += entry.bytes.len();
        self.entries.push_back(entry);
    }
}

pub(super) struct Network {
    runtime: Runtime,
    client: Client,
    cache: Cache,
}

fn check_url(mut url: Url) -> Result<Url, String> {
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.as_str().len() > 8192
    {
        return Err("Invalid image URL".into());
    }
    url.set_fragment(None);
    Ok(url)
}

fn freshness(headers: &HeaderMap) -> Option<Duration> {
    if headers.contains_key(header::VARY)
        || headers.contains_key(header::SET_COOKIE)
        || headers.contains_key(header::PRAGMA)
    {
        return None;
    }
    let mut seconds = None;
    for header in headers.get_all(header::CACHE_CONTROL) {
        for part in header.to_str().ok()?.split(',') {
            let part = part.trim();
            let (key, value) = part.split_once('=').unwrap_or((part, ""));
            match key.trim().to_ascii_lowercase().as_str() {
                "no-cache" | "no-store" | "private" => return None,
                "max-age" if seconds.is_none() => seconds = Some(value.trim().parse::<u64>().ok()?),
                "max-age" => return None,
                _ => {}
            }
        }
    }
    let age = match headers.get(header::AGE) {
        Some(a) => a.to_str().ok()?.parse::<u64>().ok()?,
        None => 0,
    };
    let ttl = seconds?.saturating_sub(age).min(300);
    (ttl > 0).then_some(Duration::from_secs(ttl))
}

fn transport_error(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "Image request timed out"
    } else if e.is_connect() {
        "Image connection or TLS failed"
    } else {
        "Image transfer failed"
    }
    .into()
}

async fn fetch(client: &Client, mut url: Url) -> Result<Entry, String> {
    for hop in 0..=5 {
        let mut response = client
            .get(url.clone())
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status().as_u16();
        let headers = response.headers();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let next = headers
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| url.join(s).ok())
                .ok_or("Invalid image redirect")?;
            if url.scheme() == "https" && next.scheme() != "https" {
                return Err("Insecure image redirect".into());
            }
            url = check_url(next)?;
            continue;
        }
        if status != 200 {
            return Err(format!("Image HTTP {status}"));
        }
        if let Some(content) = headers.get(header::CONTENT_TYPE) {
            let mime = content
                .to_str()
                .unwrap_or("")
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if !matches!(
                mime.as_str(),
                "image/png"
                    | "image/jpeg"
                    | "image/webp"
                    | "image/svg+xml"
                    | "application/octet-stream"
            ) {
                return Err("Unsupported image content type".into());
            }
        }
        if response.content_length().is_some_and(|n| n > LIMIT as u64) {
            return Err("Image too large".into());
        }
        let expires = Instant::now()
            + if hop == 0 {
                freshness(headers).unwrap_or_default()
            } else {
                Duration::ZERO
            };
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
            if chunk.len() > LIMIT - bytes.len() {
                return Err("Image too large".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        if bytes.is_empty() {
            return Err("Empty image response".into());
        }
        return Ok(Entry {
            url,
            bytes,
            expires,
        });
    }
    Err("Too many image redirects".into())
}

impl Network {
    pub(super) fn new() -> Result<Self, String> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(4))
            .timeout(DEADLINE)
            .pool_max_idle_per_host(1)
            .pool_idle_timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| "Image client initialization failed")?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "Image runtime initialization failed")?;
        Ok(Self {
            client,
            runtime,
            cache: Cache::default(),
        })
    }
    pub(super) fn decode<T>(
        &mut self,
        source: &str,
        cancelled: &super::ImageCancellation,
        decode: impl FnOnce(&[u8]) -> Option<T>,
    ) -> Result<T, String> {
        if source.len() > 8192 || source.chars().any(char::is_control) {
            return Err("Invalid image URL".into());
        }
        let url = check_url(Url::parse(source).map_err(|_| "Invalid image URL")?)?;
        let entry = if let Some(hit) = self.cache.take(&url) {
            hit
        } else {
            self.runtime.block_on(async {
                let mut request = std::pin::pin!(timeout(DEADLINE, fetch(&self.client, url)));
                let result = std::future::poll_fn(|cx| {
                    *cancelled.waiter.lock().unwrap() = Some(cx.waker().clone());
                    if cancelled.is_cancelled() {
                        return std::task::Poll::Ready(Err("Cancelled".into()));
                    }
                    request
                        .as_mut()
                        .poll(cx)
                        .map(|r| r.unwrap_or_else(|_| Err("Image request timed out".into())))
                })
                .await;
                cancelled.waiter.lock().unwrap().take();
                result
            })?
        };
        if cancelled.is_cancelled() {
            return Err("Cancelled".into());
        }
        let image = decode(&entry.bytes).ok_or("Invalid image")?;
        if cancelled.is_cancelled() {
            return Err("Cancelled".into());
        }
        self.cache.keep(entry);
        Ok(image)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
