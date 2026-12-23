use super::*;

impl Module {
    // Only expressions valid in the caller may cross a component boundary.
    // Loop offsets are lexical. Read indices, by contrast, are site-relative.
    pub(crate) fn slot_bindings(
        &self,
        pattern: &str,
        props: &[Attribute],
        at: usize,
    ) -> Result<BTreeMap<String, Expr>> {
        let invalid = || Error::new(at, "Expected { prop, other: alias } in scoped slot");
        let body = pattern
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .ok_or_else(invalid)?;
        let mut bindings = BTreeMap::new();
        let mut names = BTreeSet::new();
        let body = body.trim_end();
        for item in body.strip_suffix(',').unwrap_or(body).split(',') {
            let (name, alias) = item.split_once(':').unwrap_or((item, item));
            let (name, alias) = (name.trim(), alias.trim());
            if !template::ident(name) || !template::ident(alias) || !names.insert(alias) {
                return Err(invalid());
            }
            let mut attrs = props
                .iter()
                .filter(|a| a.name == name && a.role != Role::Event);
            let a = attrs
                .next()
                .ok_or_else(|| Error::new(at, format!("Missing scoped slot property {name}")))?;
            if attrs.next().is_some() {
                return Err(Error::new(a.byte, "Duplicate scoped slot property"));
            }
            let src = a.value.trim();
            if a.role == Role::Literal {
                bindings.insert(alias.into(), Expr::Const(Scalar::String(a.value.clone())));
                continue;
            }
            if let Some(row) = self.scope.rows.iter().rev().find(|row| {
                row.site == self.scope.site
                    && (row.alias == src || row.index.as_deref() == Some(src))
            }) && row.alias == src
            {
                for (i, field) in row.fields.iter().enumerate() {
                    bindings.insert(
                        format!("{alias}.{}", field.name),
                        Expr::Local(row.offset + i, field.ty),
                    );
                }
                continue;
            }
            let value = self.parse_expr(src, a.byte)?;
            let mut reads = false;
            value.visit_reads(&mut |_| reads = true);
            let value = if reads {
                let port = self.current().props.keys().position(|k| k == src);
                let site = &self.plan.sites[self.scope.site];
                match port.and_then(|i| site.props.get(i)) {
                    Some(v) if !matches!(v, Expr::Const(Scalar::Absent(_))) => v.clone(),
                    _ => return Err(Error::new(a.byte, "Expected a supplied prop or row value")),
                }
            } else {
                value
            };
            bindings.insert(alias.into(), value);
        }
        Ok(bindings)
    }

    pub(super) fn has_slot_name(&self, key: &str) -> bool {
        !matches!(self.slot_value(key, 0), Ok(None))
    }

    pub(super) fn slot_value(&self, key: &str, at: usize) -> Result<Option<Expr>> {
        let root = key.split('.').next().unwrap();
        for (site, values) in self.scope.slot_data.iter().rev() {
            if *site != self.scope.site {
                continue;
            }
            if let Some(value) = values.get(key) {
                return Ok(Some(value.clone()));
            }
            if values.keys().any(|k| k.split('.').next() == Some(root)) {
                return Err(Error::new(at, format!("Invalid scoped slot access {key}")));
            }
        }
        Ok(None)
    }
}
