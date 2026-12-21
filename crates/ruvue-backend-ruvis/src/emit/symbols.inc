// Only binding symbols cross the static listener ABI. Share them across
// versions. Never retain the JSON, view tables or decoded paint objects here.
fn symbol(s: &str) -> &'static str {
    static POOL: std::sync::Mutex<(std::collections::BTreeSet<&'static str>,usize)> =
        std::sync::Mutex::new((std::collections::BTreeSet::new(),0));
    let mut pool=POOL.lock().unwrap();
    if let Some(&old)=pool.0.get(s){return old}
    let size=s.len()+64;
    if pool.1+size > 16<<20 {drop(pool);panic!("Development binding symbol budget exceeded")}
    pool.1+=size;
    let value:&'static str=Box::leak(s.to_owned().into_boxed_str());
    pool.0.insert(value);
    value
}
