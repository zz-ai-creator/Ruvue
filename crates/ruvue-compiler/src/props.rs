use super::*;
pub fn props(rest: &str, at: usize) -> Result<(Vec<(&str, &'static str)>, &str)> {
    let bad = || {
        Error::new(
            at,
            "Expected a valid defineProps declaration in script setup",
        )
    };
    let mut entries = vec![];
    let line = rest.strip_prefix("const props = ").unwrap_or(rest);
    let line = line
        .strip_prefix("defineProps")
        .ok_or_else(bad)?
        .trim_start();
    let (open, close) = if line.starts_with('<') {
        ("<{", "}>()")
    } else {
        ("({", "})")
    };
    let (fields, tail) = line
        .strip_prefix(open)
        .and_then(|s| s.split_once(close))
        .ok_or_else(bad)?;
    for field in fields
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let (key, ty) = field.split_once(':').ok_or_else(bad)?;
        let key = key.trim();
        let ty = match ty.trim() {
            "String" | "string" => "string",
            "Boolean" | "boolean" => "bool",
            "Number" | "number" | "float" => "float",
            "int" => "int",
            _ => return Err(bad()),
        };

        entries.push((key, ty));
    }
    Ok((entries, tail))
}
