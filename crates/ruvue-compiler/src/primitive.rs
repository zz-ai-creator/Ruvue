pub fn primitive(ty: &str) -> Option<&'static str> {
    match ty.trim() {
        "string" => Some("string"),
        "boolean" => Some("bool"),
        "number" | "float" => Some("float"),
        "int" => Some("int"),
        _ => None,
    }
}
