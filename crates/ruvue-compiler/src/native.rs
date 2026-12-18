//! Explicit native source modules. The export marker is consumed before rustc.
use quote::ToTokens;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};
use syn::{FnArg, Item, Pat, ReturnType, Type, Visibility};
pub type Imports = std::collections::BTreeSet<(std::path::PathBuf, String)>;
#[derive(Clone, serde::Serialize)]
pub struct Function {
    pub parameters: Vec<(String, String)>,
    pub returns: String,
    pub fallible: bool,
    pub context: bool,
    pub asynchronous: bool,
    #[serde(skip)]
    pub borrowed: bool,
}
pub struct Native {
    pub id: String,
    pub source: String,
    pub functions: BTreeMap<String, Function>,
}
fn bridge_type(t: &Type, name: &str) -> bool {
    let Type::Path(p) = t else { return false };
    p.qself.is_none()
        && (p.path.segments.len() == 1
            || (p.path.segments.len() == 2 && p.path.segments[0].ident == "ruvue"))
        && p.path.segments.last().is_some_and(|s| s.ident == name)
}
fn output_type(t: &Type) -> Result<String, String> {
    if let Type::Path(p) = t
        && p.qself.is_none()
        && p.path.segments.iter().all(|s| s.arguments.is_empty())
        && (p.path.is_ident("SurfaceSource")
            || p.path.segments.iter().map(|s| s.ident.to_string()).eq([
                "ruvue",
                "surface",
                "SurfaceSource",
            ]))
    {
        return Ok("SurfaceSource".to_string());
    }
    external(t)
}
fn external(t: &Type) -> Result<String, String> {
    if bridge_type(t, "Handle") {
        Ok(t.to_token_stream().to_string())
    } else {
        ty(t)
    }
}
fn ty(t: &Type) -> Result<String, String> {
    match t {
        Type::Tuple(v) => {
            for e in &v.elems {
                ty(e)?;
            }
        }
        Type::Path(p)
            if p.path.get_ident().is_some_and(|i| {
                matches!(
                    i.to_string().as_str(),
                    "String" | "bool" | "i8" | "i16" | "i32" | "u8" | "u16" | "u32" | "f32" | "f64"
                )
            }) => {}
        _ => {
            return Err(format!(
                "Unsupported bridge type {}. Use owned strings, bool, small integers, floats or tuples",
                t.to_token_stream()
            ));
        }
    }
    Ok(t.to_token_stream().to_string())
}
impl Native {
    pub fn parse(file: &Path) -> Result<Self, String> {
        let file = file.canonicalize().map_err(|e| e.to_string())?;
        let id = format!(
            "rvmod_{:x}",
            Sha256::digest(file.to_string_lossy().as_bytes())
        );
        let mut ast = syn::parse_file(&std::fs::read_to_string(file).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let mut functions = BTreeMap::new();
        for item in &mut ast.items {
            let Item::Fn(f) = item else { continue };
            let n = f.attrs.len();
            f.attrs.retain(|a| {
                !(matches!(a.meta, syn::Meta::Path(_))
                    && a.path().to_token_stream().to_string() == "ruvue :: export")
            });
            if f.attrs.len() == n {
                continue;
            }
            let sig = &f.sig;
            let name = sig.ident.to_string();
            if !matches!(f.vis, Visibility::Public(_))
                || sig.unsafety.is_some()
                || sig.abi.is_some()
                || !sig.generics.params.is_empty()
                || sig.variadic.is_some()
                || name.starts_with("r#")
            {
                return Err(format!("Expected safe public concrete function {name}"));
            }
            let mut parameters = vec![];
            let mut context = false;
            let mut borrowed = false;
            let asynchronous = sig.asyncness.is_some();
            for arg in &sig.inputs {
                let FnArg::Typed(a) = arg else {
                    return Err("Expected free function".into());
                };
                let Pat::Ident(p) = a.pat.as_ref() else {
                    return Err("Use simple parameter names".into());
                };
                let inner = match &*a.ty {
                    Type::Reference(r) if r.mutability.is_none() => &*r.elem,
                    t => t,
                };
                if bridge_type(inner, "Context") {
                    if context || !parameters.is_empty() {
                        return Err("Put a single ruvue::Context first".into());
                    }
                    context = true;
                    borrowed = matches!(&*a.ty, Type::Reference(_));
                    continue;
                }
                parameters.push((p.ident.to_string(), external(&a.ty)?));
            }
            let mut fallible = false;
            let returns = match &sig.output {
                ReturnType::Default => "()".into(),
                ReturnType::Type(_, out) => {
                    if let Type::Path(p) = out.as_ref()
                        && let Some(s) = p.path.segments.last()
                        && s.ident == "Result"
                        && let syn::PathArguments::AngleBracketed(a) = &s.arguments
                        && let Some(syn::GenericArgument::Type(t)) = a.args.first()
                    {
                        fallible = true;
                        output_type(t)?
                    } else {
                        output_type(out)?
                    }
                }
            };
            if functions
                .insert(
                    name.clone(),
                    Function {
                        parameters,
                        returns,
                        fallible,
                        context,
                        borrowed,
                        asynchronous,
                    },
                )
                .is_some()
            {
                return Err(format!("Duplicate native export {name}"));
            }
        }
        if functions.is_empty() {
            return Err("Expected #[ruvue::export] pub fn in .rs module".into());
        }
        Ok(Self {
            id,
            source: ast.into_token_stream().to_string(),
            functions,
        })
    }
}

/// Collect identifiers from Rust syntax, including nested macro arguments.
/// String literals and comments cannot select a dependency.
pub fn identifiers(file: &Path) -> Result<std::collections::BTreeSet<String>, String> {
    fn visit(tokens: proc_macro2::TokenStream, names: &mut std::collections::BTreeSet<String>) {
        for t in tokens {
            match t {
                proc_macro2::TokenTree::Ident(i) => {
                    names.insert(i.to_string().trim_start_matches("r#").into());
                }
                proc_macro2::TokenTree::Group(g) => visit(g.stream(), names),
                _ => (),
            }
        }
    }
    let src = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let mut names = std::collections::BTreeSet::new();
    visit(
        syn::parse_file(&src)
            .map_err(|e| e.to_string())?
            .into_token_stream(),
        &mut names,
    );
    Ok(names)
}
