//! URL and its live form parameters share one record. Parsing grants no I/O.
use parsec_url::{SearchParams, Url as Record};
use std::{
    fmt,
    sync::{Arc, Mutex},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeError;
impl fmt::Display for TypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Invalid URL")
    }
}
impl std::error::Error for TypeError {}

#[derive(Default)]
struct State {
    url: Option<Record>,
    params: Option<SearchParams>,
}
impl State {
    fn params(&mut self) -> &mut SearchParams {
        self.params.get_or_insert_with(|| {
            self.url
                .as_ref()
                .map_or_else(SearchParams::new, Record::search_params)
        })
    }
}
pub(crate) fn parse_record(url: &str, base: Option<&str>) -> Result<Record, TypeError> {
    match base {
        Some(base) => Record::parse_with_base(url, &Record::parse(base).map_err(|_| TypeError)?),
        None => Record::parse(url),
    }
    .map_err(|_| TypeError)
}

/// Clone shares the live address and the associated parameter list.
#[derive(Clone)]
pub struct Url(UrlSearchParams);
impl Url {
    pub fn new(url: &str, base: Option<&str>) -> Result<Self, TypeError> {
        let record = parse_record(url, base)?;
        Ok(Self(UrlSearchParams(Arc::new(Mutex::new(State {
            url: Some(record),
            params: None,
        })))))
    }
    pub fn parse(url: &str, base: Option<&str>) -> Option<Self> {
        Self::new(url, base).ok()
    }
    pub fn can_parse(url: &str, base: Option<&str>) -> bool {
        parse_record(url, base).is_ok()
    }
    fn read<T>(&self, f: impl FnOnce(&Record) -> T) -> T {
        f(self.0.0.lock().unwrap().url.as_ref().unwrap())
    }
    fn write(&self, f: impl FnOnce(&mut Record)) {
        let mut state = self.0.0.lock().unwrap();
        f(state.url.as_mut().unwrap());
    }
    pub fn origin(&self) -> String {
        self.read(Record::origin)
    }
    pub fn href(&self) -> String {
        self.read(|u| u.href().into())
    }
    pub fn protocol(&self) -> String {
        self.read(|u| u.protocol().into())
    }
    pub fn username(&self) -> String {
        self.read(|u| u.username().into())
    }
    pub fn password(&self) -> String {
        self.read(|u| u.password().into())
    }
    pub fn host(&self) -> String {
        self.read(|u| u.host().into())
    }
    pub fn hostname(&self) -> String {
        self.read(|u| u.hostname().into())
    }
    pub fn port(&self) -> String {
        self.read(|u| u.port().into())
    }
    pub fn pathname(&self) -> String {
        self.read(|u| u.pathname().into())
    }
    pub fn search(&self) -> String {
        self.read(|u| u.search().into())
    }
    pub fn hash(&self) -> String {
        self.read(|u| u.hash().into())
    }
    pub fn to_json(&self) -> String {
        self.href()
    }
    pub fn search_params(&self) -> &UrlSearchParams {
        &self.0
    }
    pub fn set_href(&self, value: &str) -> Result<(), TypeError> {
        let record = parse_record(value, None)?;
        let mut s = self.0.0.lock().unwrap();
        s.url = Some(record);
        s.params = None;
        Ok(())
    }
    pub fn set_search(&self, value: &str) {
        let mut s = self.0.0.lock().unwrap();
        s.url.as_mut().unwrap().set_search(value);
        s.params = None;
    }
    pub fn set_protocol(&self, value: &str) {
        self.write(|u| u.set_protocol(value))
    }
    pub fn set_username(&self, value: &str) {
        self.write(|u| u.set_username(value))
    }
    pub fn set_password(&self, value: &str) {
        self.write(|u| u.set_password(value))
    }
    pub fn set_host(&self, value: &str) {
        self.write(|u| u.set_host(value))
    }
    pub fn set_hostname(&self, value: &str) {
        self.write(|u| u.set_hostname(value))
    }
    pub fn set_port(&self, value: &str) {
        self.write(|u| u.set_port(value))
    }
    pub fn set_pathname(&self, value: &str) {
        self.write(|u| u.set_pathname(value))
    }
    pub fn set_hash(&self, value: &str) {
        self.write(|u| u.set_hash(value))
    }
}
impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.href())
    }
}

/// Ordered form parameters. A clone keeps its URL alive without a reference cycle.
#[derive(Default, Clone)]
pub struct UrlSearchParams(Arc<Mutex<State>>);
impl UrlSearchParams {
    pub fn new(init: &str) -> Self {
        Self(Arc::new(Mutex::new(State {
            url: None,
            params: Some(SearchParams::parse(init)),
        })))
    }
    fn read<T>(&self, f: impl FnOnce(&SearchParams) -> T) -> T {
        f(self.0.lock().unwrap().params())
    }
    fn update(&self, f: impl FnOnce(&mut SearchParams)) {
        let mut s = self.0.lock().unwrap();
        f(s.params());
        if let State {
            url: Some(record),
            params: Some(params),
        } = &mut *s
        {
            record.set_search_params(params)
        }
    }
    pub fn size(&self) -> usize {
        self.read(SearchParams::len)
    }
    pub fn append(&self, name: &str, value: &str) {
        self.update(|p| p.append(name, value))
    }
    pub fn get(&self, name: &str) -> Option<String> {
        self.read(|p| p.get(name).map(str::to_owned))
    }
    pub fn get_all(&self, name: &str) -> Vec<String> {
        self.read(|p| p.get_all(name).into_iter().map(str::to_owned).collect())
    }
    pub fn has(&self, name: &str, value: Option<&str>) -> bool {
        self.read(|p| p.has(name, value))
    }
    pub fn delete(&self, name: &str, value: Option<&str>) {
        self.update(|p| p.delete(name, value))
    }
    pub fn set(&self, name: &str, value: &str) {
        self.update(|p| p.set(name, value))
    }
    pub fn sort(&self) {
        self.update(SearchParams::sort)
    }
}
impl fmt::Display for UrlSearchParams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.read(ToString::to_string))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check(u: &Url, t: &serde_json::Value) {
        if let Some(v) = t["origin"].as_str() {
            assert_eq!(u.origin(), v, "origin {t}");
        }
        if let Some(v) = t["href"].as_str() {
            assert_eq!(u.href(), v, "href {t}");
        }
        if let Some(v) = t["protocol"].as_str() {
            assert_eq!(u.protocol(), v, "protocol {t}");
        }
        if let Some(v) = t["username"].as_str() {
            assert_eq!(u.username(), v, "username {t}");
        }
        if let Some(v) = t["password"].as_str() {
            assert_eq!(u.password(), v, "password {t}");
        }
        if let Some(v) = t["host"].as_str() {
            assert_eq!(u.host(), v, "host {t}");
        }
        if let Some(v) = t["hostname"].as_str() {
            assert_eq!(u.hostname(), v, "hostname {t}");
        }
        if let Some(v) = t["port"].as_str() {
            assert_eq!(u.port(), v, "port {t}");
        }
        if let Some(v) = t["pathname"].as_str() {
            assert_eq!(u.pathname(), v, "pathname {t}");
        }
        if let Some(v) = t["search"].as_str() {
            assert_eq!(u.search(), v, "search {t}");
        }
        if let Some(v) = t["hash"].as_str() {
            assert_eq!(u.hash(), v, "hash {t}");
        }
    }
    #[test]
    fn url_vectors() {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../tests/wpt/urltestdata.json")).unwrap();
        let mut count = 0;
        for t in data.as_array().unwrap() {
            if t.is_string() {
                continue;
            }
            count += 1;
            let input = t["input"].as_str().unwrap();
            let base = t["base"].as_str();
            let success = t["failure"] != true;
            assert_eq!(Url::can_parse(input, base), success, "{t}");
            assert_eq!(Url::parse(input, base).is_some(), success, "{t}");
            let result = Url::new(input, base);
            assert_eq!(result.is_ok(), success, "{t}");
            if let Ok(u) = result {
                check(&u, t);
                assert_eq!(u.to_json(), u.to_string())
            }
        }
        assert_eq!(count, 987);
    }
    #[test]
    fn setters() {
        let mut count = 0;
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../tests/wpt/setters_tests.json")).unwrap();
        for (k, rows) in data.as_object().unwrap() {
            if k == "comment" {
                continue;
            }
            for t in rows.as_array().unwrap() {
                count += 1;
                let u = Url::new(t["href"].as_str().unwrap(), None).unwrap();
                let v = t["new_value"].as_str().unwrap();
                match k.as_str() {
                    "href" => {
                        let _ = u.set_href(v);
                    }
                    "protocol" => u.set_protocol(v),
                    "username" => u.set_username(v),
                    "password" => u.set_password(v),
                    "host" => u.set_host(v),
                    "hostname" => u.set_hostname(v),
                    "port" => u.set_port(v),
                    "pathname" => u.set_pathname(v),
                    "search" => u.set_search(v),
                    "hash" => u.set_hash(v),
                    _ => panic!("{k}"),
                }
                check(&u, &t["expected"]);
            }
        }
        assert_eq!(count, 284);
    }
    #[test]
    fn form() {
        let p = UrlSearchParams::new("?=first&&=second&bad=%FF&x=%2B+%26&n");
        assert_eq!(p.size(), 5);
        assert_eq!(p.get_all(""), ["first", "second"]);
        assert_eq!(p.get("bad").as_deref(), Some("�"));
        assert_eq!(p.get("x").as_deref(), Some("+ &"));
        assert_eq!(p.to_string(), "=first&=second&bad=%EF%BF%BD&x=%2B+%26&n=");
        p.set("", "only");
        assert_eq!(p.get_all(""), ["only"]);
        assert!(!p.has("n", Some("missing")));
        p.delete("", None);
        assert!(!p.has("", None));
    }
    #[test]
    fn live() {
        assert!(!Url::can_parse("https://example.org", Some("")));
        let u = Url::new("asset:///a?x=1&x=2", None).unwrap();
        let p = u.search_params();
        assert!(std::ptr::eq(p, u.search_params()));
        assert_eq!(p.get_all("x"), ["1", "2"]);
        p.delete("x", Some("1"));
        p.append("a", "~ +");
        p.sort();
        assert_eq!(u.search(), "?a=%7E+%2B&x=2");
        u.set_search("??k=a+b&z=1&z=2");
        assert_eq!(p.get("?k").as_deref(), Some("a b"));
        p.set("z", "3");
        assert_eq!(p.size(), 2);
        assert!(u.set_href("relative").is_err());
        assert!(p.has("z", Some("3")));
        u.set_href("https://example.org/?q").unwrap();
        assert!(p.has("q", None));
        p.delete("q", None);
        assert_eq!(u.href(), "https://example.org/");
        let p = UrlSearchParams::new("？=a&😀=1&😀=2");
        p.sort();
        assert_eq!(p.to_string(), "%F0%9F%98%80=1&%F0%9F%98%80=2&%EF%BC%9F=a");
    }
}
