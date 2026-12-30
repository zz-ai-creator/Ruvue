//! Source contracts across features. This does not claim target reachability.
use quote::{ToTokens, quote};
use syn::{Attribute, ImplItem, Item, Visibility};

fn attrs(list: &[Attribute]) -> String {
    let attrs = list.iter().filter(|a| !a.path().is_ident("doc"));
    quote!(#(#attrs)*).to_string()
}

fn public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn collect(items: Vec<Item>, prefix: &str, out: &mut Vec<String>) {
    for item in items {
        let record = match item {
            Item::Mod(m) => {
                let header = format!(
                    "{} {} mod {}",
                    attrs(&m.attrs),
                    m.vis.to_token_stream(),
                    m.ident
                );
                if public(&m.vis) {
                    out.push(format!("{prefix}{header}"));
                }
                if let Some((_, items)) = m.content {
                    collect(items, &format!("{prefix}{header}::"), out);
                }
                continue;
            }
            Item::Fn(f) if public(&f.vis) => {
                format!("{} {}", attrs(&f.attrs), f.sig.to_token_stream())
            }
            Item::Impl(mut i) => {
                let members = std::mem::take(&mut i.items);
                let trait_impl = i.trait_.is_some();
                let header = i.to_token_stream();
                if trait_impl {
                    out.push(format!("{prefix}{header}"));
                }
                for member in members {
                    let sig = match member {
                        ImplItem::Fn(f) if trait_impl || public(&f.vis) => {
                            format!("{} {}", attrs(&f.attrs), f.sig.to_token_stream())
                        }
                        ImplItem::Const(c) if trait_impl || public(&c.vis) => {
                            c.to_token_stream().to_string()
                        }
                        ImplItem::Type(t) if trait_impl || public(&t.vis) => {
                            t.to_token_stream().to_string()
                        }
                        ImplItem::Macro(m) => m.to_token_stream().to_string(),
                        _ => continue,
                    };
                    out.push(format!("{prefix}{header} {sig}"));
                }
                continue;
            }
            Item::Struct(mut s) if public(&s.vis) => {
                if let syn::Fields::Named(fields) = &mut s.fields {
                    fields.named = std::mem::take(&mut fields.named)
                        .into_iter()
                        .filter(|f| public(&f.vis))
                        .collect();
                }
                s.to_token_stream().to_string()
            }
            Item::Enum(e) if public(&e.vis) => e.to_token_stream().to_string(),
            Item::Trait(t) if public(&t.vis) => t.to_token_stream().to_string(),
            Item::Use(u) if public(&u.vis) => u.to_token_stream().to_string(),
            Item::Type(t) if public(&t.vis) => t.to_token_stream().to_string(),
            Item::Const(c) if public(&c.vis) => c.to_token_stream().to_string(),
            Item::Static(s) if public(&s.vis) => s.to_token_stream().to_string(),
            Item::Union(u) if public(&u.vis) => u.to_token_stream().to_string(),
            Item::Macro(m)
                if m.attrs.iter().any(|a| a.path().is_ident("macro_export"))
                    || m.ident.is_none() =>
            {
                m.to_token_stream().to_string()
            }
            _ => continue,
        };
        out.push(format!("{prefix}{record}"));
    }
}

fn declarations(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let file = syn::parse_file(source).unwrap();
    collect(file.items, &attrs(&file.attrs), &mut out);
    out
}

fn main() {
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let path = line.unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        for record in declarations(&source) {
            println!("{path}\t{record:?}");
        }
    }
}

#[test]
fn contract_changes() {
    for (source, before, after) in [
        ("pub struct ImageData { pub data: Vec<u8> }", "u8", "u16"),
        (
            "pub trait ScriptEngine { fn register_pixels(&self, x: Port); }",
            "Port",
            "Other",
        ),
        ("pub use runtime::{app, graphics};", ", graphics", ""),
        ("#[cfg(feature=\"ui\")] pub fn render() {}", "ui", "gpu"),
        (
            "#[macro_export] macro_rules! greet { () => { 1 } }",
            "1",
            "2",
        ),
    ] {
        assert_ne!(
            declarations(source),
            declarations(&source.replace(before, after))
        );
    }
}
