//! Explicit foreign row schemas. The compiler only reads this module's declarations.
//! rustc checks each field against the consumer's resolved crate.
use super::*;
use syn::{
    Token, braced,
    parse::{Parse, ParseStream},
};

struct Schema(String, Vec<Column>);
fn key(path: &syn::Path) -> String {
    quote::quote!(#path).to_string().replace(' ', "")
}

impl Parse for Schema {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let path = input.call(syn::Path::parse_mod_style)?;
        let fields;
        braced!(fields in input);
        let mut columns = Vec::<Column>::new();
        while !fields.is_empty() {
            let source = fields.parse::<syn::Ident>()?;
            let alias = if fields.peek(Token![as]) {
                fields.parse::<Token![as]>()?;
                fields.parse::<syn::Ident>()?
            } else {
                source.clone()
            };
            fields.parse::<Token![:]>()?;
            let ty = fields.parse::<SynType>()?;
            let ty = owned(&ty)
                .ok_or_else(|| syn::Error::new_spanned(ty, "Expected a scalar column"))?;
            let name = alias.to_string();
            let source_name = source.to_string();
            if columns
                .iter()
                .any(|c| c.name == name || c.projected.as_deref() == Some(source_name.as_str()))
            {
                return Err(syn::Error::new_spanned(
                    alias,
                    "Duplicate projected field or alias",
                ));
            }
            columns.push(Column {
                name,
                ty,
                projected: Some(source_name),
                children: vec![],
            });
            if !fields.is_empty() {
                fields.parse::<Token![,]>()?;
            }
        }
        if columns.is_empty() {
            return Err(input.error("Expected at least one column"));
        }
        Ok(Self(key(&path), columns))
    }
}

pub(super) fn schemas(file: &syn::File, at: usize) -> Result<BTreeMap<String, Vec<Column>>> {
    let mut map = BTreeMap::new();
    for item in &file.items {
        let Item::Macro(m) = item else { continue };
        if !m.mac.path.is_ident("view_columns") {
            continue;
        }
        if conditional(&m.attrs) {
            return Err(Error::new(
                at,
                "Conditional view_columns! declarations are not supported",
            ));
        }
        let Schema(name, columns) = m
            .mac
            .parse_body()
            .map_err(|e| Error::new(at, e.to_string()))?;
        if map.insert(name.clone(), columns).is_some() {
            return Err(Error::new(
                at,
                format!("Duplicate view_columns! for {name}"),
            ));
        }
    }
    Ok(map)
}

pub(super) fn item_name(ty: &SynType) -> Option<String> {
    let SynType::Path(p) = ty else { return None };
    let seg = p.path.segments.last()?;
    if seg.ident != "Vec" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    let syn::GenericArgument::Type(SynType::Path(row)) = args.args.first()? else {
        return None;
    };
    Some(key(&row.path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualified_schema_matches_the_exact_vector_item() {
        let file = syn::parse_quote! {
            view_columns!(library::data::Row { id: String, title as label: String, });
        };
        let table = schemas(&file, 0).unwrap();
        let row = item_name(&syn::parse_quote!(std::vec::Vec<library::data::Row>)).unwrap();
        assert_eq!(table[&row][1].name, "label");
        assert_eq!(table[&row][1].projected.as_deref(), Some("title"));
        assert!(!table.contains_key("Row"));
        assert!(!table.contains_key("other::Row"));
    }

    #[test]
    fn invalid_schemas_are_rejected() {
        for declaration in [
            "view_columns!(a::Row {});",
            "view_columns!(a::Row { a: String, a as b: String });",
            "view_columns!(a::Row { a: String, b as a: String });",
            "view_columns!(a::Row { a: Vec<String> });",
            "view_columns!(a::Row { a: String }); view_columns!(a::Row { b: String });",
            "#[cfg(test)] view_columns!(a::Row { a: String });",
        ] {
            assert!(
                schemas(&syn::parse_file(declaration).unwrap(), 12).is_err(),
                "{declaration}"
            );
        }
    }
}
