use super::*;
#[derive(Debug, Serialize, Clone)]
pub enum Flow {
    Always,
    If(String),
    For {
        item: String,
        index: Option<String>,
        source: String,
    },
}
impl Flow {
    pub(crate) fn parse(attributes: &[Attribute], tag: &str, root: bool) -> Result<Self> {
        let find = |role| attributes.iter().find(|a| a.role == role);
        let Some(directive) = find(Role::Condition).or_else(|| find(Role::Repeat)) else {
            return Ok(Self::Always);
        };
        let at = directive.byte;
        let condition = find(Role::Condition);
        let repeat = find(Role::Repeat);
        if root || tag == "slot" || condition.is_some() && repeat.is_some() {
            return Err(Error::new(
                at,
                "Use v-if or v-for on separate non-root elements outside slot declarations",
            ));
        }
        if let Some(a) = condition {
            return Ok(Self::If(a.value.clone()));
        }
        let expr = &directive.value;
        let bad = || {
            Error::new(
                at,
                "v-for expects item in items or (item, index) in items with a model",
            )
        };
        let (lhs, rhs) = expr
            .split_once(" in ")
            .or_else(|| expr.split_once(" of "))
            .ok_or_else(bad)?;
        let source = rhs.trim();
        let lhs = lhs.trim();
        let (item, index) =
            if let Some(tuple) = lhs.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
                let (x, i) = tuple.split_once(',').ok_or_else(bad)?;
                (x.trim(), Some(i.trim()))
            } else {
                (lhs, None)
            };

        if item.is_empty() || source.is_empty() || index == Some(item) {
            return Err(bad());
        }
        Ok(Self::For {
            item: item.into(),
            index: index.map(str::to_string),
            source: source.into(),
        })
    }
}
