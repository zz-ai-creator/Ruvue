// Only binding symbols cross the static listener ABI. Share them across
// versions. Never retain the JSON, view tables or decoded paint objects here.
fn symbol(s: &str) -> &'static str {
    // Split off disjoint immutable prefixes. Even after a slab fills, previous
    // references keep their addresses. Large symbols do not waste a short tail.
    #[derive(Default)]
    struct Pool {
        names: std::collections::HashSet<&'static str>,
        bytes: usize,
        unused: &'static mut [u8],
    }
    static POOL: std::sync::LazyLock<std::sync::Mutex<Pool>> =
        std::sync::LazyLock::new(Default::default);
    let mut pool=POOL.lock().unwrap();
    if let Some(&old)=pool.names.get(s){return old}
    let size=s.len()+64;
    if pool.bytes+size > 16<<20 {drop(pool);panic!("Development binding symbol budget exceeded")}
    pool.bytes+=size;
    let value: &'static str=if s.len()>1024 {
        Box::leak(s.to_owned().into_boxed_str())
    } else {
        if pool.unused.len()<s.len(){pool.unused=Box::leak(vec![0u8;4096].into_boxed_slice());}
        let (prefix,rest)=std::mem::take(&mut pool.unused).split_at_mut(s.len());
        pool.unused=rest;
        prefix.copy_from_slice(s.as_bytes());
        std::str::from_utf8(prefix).unwrap()
    };
    pool.names.insert(value);
    value
}
