//! Direct template mappings to Slint. No runtime helper library.
use super::*;
impl Context<'_> {
    pub(super) fn native_method(&self, s: &str, at: usize) -> Result<String> {
        let bad = || {
            Error::new(
                at,
                "Expected a supported native method on an unconditional template ref",
            )
        };
        let (id, method) = s
            .trim()
            .strip_suffix("()")
            .and_then(|v| v.split_once('.'))
            .ok_or_else(bad)?;
        let tag = self.refs.get(id).ok_or_else(bad)?;
        match (tag.as_str(), method) {
            ("PopupWindow", "show" | "close")
            | ("Timer", "start" | "stop" | "restart")
            | ("FocusScope" | "TextInput" | "LineEdit", "focus") => {
                Ok(format!("=> rv-child-{id}.{method}();"))
            }
            _ => Err(bad()),
        }
    }
    pub(super) fn translation(&self, s: &str, at: usize) -> Result<String> {
        // Context | singular | plural | count. Literal strings stay extractable.
        let parts = s.split('|').map(str::trim).collect::<Vec<_>>();
        let invalid = || {
            Error::new(
                at,
                "Expected message or context | singular | plural | count",
            )
        };
        if parts.iter().any(|s| s.is_empty()) {
            return Err(invalid());
        }
        let text = match parts.as_slice() {
            [msg] => literal(msg),
            [ctx, msg] => format!("{} => {}", literal(ctx), literal(msg)),
            [ctx, one, many, count] => format!(
                "{} => {} | {} % {}",
                literal(ctx),
                literal(one),
                literal(many),
                self.template_binding(count, Some("int"), at)?
            ),
            _ => return Err(invalid()),
        };
        Ok(format!("@tr({text})"))
    }
}
