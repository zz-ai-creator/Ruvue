use super::*;

impl Context<'_> {
    pub(super) fn lower(
        &mut self,
        node: Node,
        depth: usize,
        parent: Option<&registry::Entry>,
        parent_layout: &str,
    ) -> Result<Element> {
        let at = self.base
            + node
                .attribute_node("v-if")
                .or_else(|| node.attribute_node("v-for"))
                .map_or(node.range().start, |a| a.range().start);
        let condition = node.attribute("v-if");
        let repeat = node.attribute("v-for");
        if (condition.is_some() || repeat.is_some())
            && (node.parent_element().is_none()
                || node.has_tag_name("slot")
                || condition.is_some() && repeat.is_some())
        {
            return Err(Error::new(
                at,
                "Use v-if or v-for on separate non-root elements outside slot declarations",
            ));
        }
        let mut prefix = String::new();
        let mut names = vec![];
        if let Some(expr) = condition {
            prefix = format!("if {} : ", self.condition(expr, at)?);
        }
        if let Some(expr) = repeat {
            let bad = || {
                Error::new(
                    at,
                    "v-for expects item in items or (item, index) in items with a model",
                )
            };
            let (lhs, rhs) = expr.split_once(" in ").ok_or_else(bad)?;
            let source = rhs.trim();
            let item_ty = self
                .module
                .ty(source)
                .and_then(|t| t.strip_prefix('['))
                .and_then(|t| t.strip_suffix(']'))
                .ok_or_else(bad)?;
            let lhs = lhs.trim();
            let (item, index) =
                if let Some(tuple) = lhs.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
                    let (x, i) = tuple.split_once(',').ok_or_else(bad)?;
                    (x.trim(), Some(i.trim()))
                } else {
                    (lhs, None)
                };
            for name in std::iter::once(item).chain(index) {
                if !modules::ident(name)
                    || self.module.ty(name).is_some()
                    || self.refs.contains_key(name)
                    || self.scope.contains_key(name)
                {
                    return Err(bad());
                }
                self.scope.insert(
                    name.into(),
                    if name == item {
                        item_ty.into()
                    } else {
                        "int".into()
                    },
                );
                names.push(name);
            }
            let index = index.map_or(String::new(), |x| format!("[rv-loop-{x}]"));
            prefix = format!("for rv-loop-{item}{index} in root.rv-{source} : ");
        }
        let mut el = self.lower_element(node, depth, parent, parent_layout)?;
        if let Some(child) = self
            .locals
            .get(node.tag_name().name())
            .filter(|child| child.script.active())
        {
            if node
                .ancestors()
                .any(|a| a.attribute("v-for").is_some() || a.attribute("v-if").is_some())
            {
                return Err(Error::new(
                    at,
                    "Scripted components need a stable instance outside v-if and v-for",
                ));
            }
            crate::script::link(&mut self.module, child, &mut el, node, self.xml)?;
        }
        for name in names {
            self.scope.remove(name);
        }
        if !prefix.is_empty() {
            el.at = at;
            el.kind.insert_str(0, &prefix);
        }
        if let Some(id) = node.attribute("ref") {
            el.kind = format!("rv-child-{id} := {}", el.kind);
        }
        Ok(el)
    }
    fn condition(&self, expr: &str, at: usize) -> Result<String> {
        let expr = expr.trim();
        let (op, key) = expr
            .strip_prefix('!')
            .map_or(("", expr), |s| ("!", s.trim()));
        let target = self.template_binding(key, Some("bool"), at)?;
        Ok(format!("{op}{target}"))
    }
    pub(super) fn template_binding(
        &self,
        expr: &str,
        expected: Option<&str>,
        at: usize,
    ) -> Result<String> {
        let (ty, value) = self.read_binding(expr, at)?;
        if expected != Some(&ty) {
            return Err(Error::new(
                at,
                format!(
                    "Binding type mismatch for {expr}, found {ty}, expected {}",
                    expected.unwrap_or("a writable scalar property")
                ),
            ));
        }
        Ok(value)
    }
    // Resolve instance names before lowering, so siblings can refer forward.
    pub(super) fn collect_refs(&mut self, doc: &Document) -> Result<()> {
        for node in doc.descendants().filter(|n| n.is_element()) {
            let Some(attr) = node.attribute_node("ref") else {
                continue;
            };
            let at = self.base + attr.range().start;
            let id = attr.value();
            let tag = node.tag_name().name();
            if &self.xml[attr.range_qname()] != "ref"
                || node.parent_element().is_none()
                || node
                    .ancestors()
                    .any(|n| n.has_attribute("v-if") || n.has_attribute("v-for"))
                || (!self.locals.contains_key(tag) && self.registry.get(tag).is_none())
            {
                return Err(Error::new(
                    at,
                    "ref requires an unconditional child component or native element outside loops",
                ));
            }
            if !modules::ident(id)
                || id == "props"
                || self.module.ty(id).is_some()
                || self.refs.insert(id.into(), tag.into()).is_some()
            {
                return Err(Error::new(
                    at,
                    format!("Invalid or duplicate template ref {id}"),
                ));
            }
        }
        Ok(())
    }
    pub(super) fn read_binding(&self, expr: &str, at: usize) -> Result<(String, String)> {
        let key = expr.trim();
        if let Some((id, k)) = key.split_once('.')
            && let Some(ty) = self.scope.get(id)
        {
            let t = crate::rows::field(ty, k)
                .ok_or_else(|| Error::new(at, format!("Unknown row field {key}")))?;
            return Ok((t.into(), format!("rv-loop-{id}.{k}")));
        }
        if let Some(ty) = self.scope.get(key) {
            return Ok((ty.clone(), format!("rv-loop-{key}")));
        }
        if let Some((id, field)) = key.split_once('.')
            && let Some(tag) = self.refs.get(id)
        {
            let (ty, prop) = if let Some(m) = self.locals.get(tag) {
                let ty = m
                    .state
                    .modes
                    .get(field)
                    .filter(|mode| matches!(mode.as_str(), "output" | "model"))
                    .and_then(|_| m.ty(field));
                (ty, format!("rv-{field}"))
            } else {
                let field = field.replace('_', "-");
                if !field
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                {
                    return Err(Error::new(at, "Invalid property name"));
                }
                (
                    self.registry.get(tag).and_then(|e| e.readable_type(&field)),
                    field,
                )
            };
            let ty = ty.ok_or_else(|| {
                Error::new(
                    at,
                    format!("{key} must be a public output or in-out scalar property"),
                )
            })?;
            return Ok((ty.into(), format!("rv-child-{id}.{prop}")));
        }
        let (name, ty) = if let Some(name) = key.strip_prefix("props.") {
            (name, self.module.inputs.get(name).map(String::as_str))
        } else {
            (key, self.module.ty(key))
        };
        let ty = ty.ok_or_else(|| Error::new(at, format!("Undeclared reference {key}")))?;
        Ok((ty.into(), format!("root.rv-{name}")))
    }
    pub(super) fn dynamic_styles(
        &self,
        node: Node,
        tag: &str,
        entry: Option<&registry::Entry>,
        props: &mut Props,
        origins: &mut Offsets,
    ) -> Result<()> {
        // Inline bindings win regardless of XML attribute order.
        for name in [":class", ":style"] {
            let Some(attr) = node
                .attributes()
                .find(|a| &self.xml[a.range_qname()] == name)
            else {
                continue;
            };
            let at = self.base + attr.range().start;
            let bad = || {
                Error::new(
                    at,
                    "Expected a typed style object or conditional classes with a static fallback",
                )
            };
            let expr = attr.value().trim();
            let object = expr.strip_prefix('{').and_then(|v| v.strip_suffix('}'));
            if name == ":style" {
                let mut seen = std::collections::BTreeSet::new();
                for part in crate::rows::parts(object.ok_or_else(bad)?, ',') {
                    let (key, v) = part.split_once(':').ok_or_else(bad)?;
                    let key = key.trim().trim_matches(['\'', '"']);
                    if !seen.insert(key) || !visual(key) {
                        return Err(bad());
                    }
                    let c = entry.ok_or_else(bad)?;
                    let value = self.native_binding(c, key, v.trim(), at)?;
                    props.insert(key.into(), value);
                    origins.insert(key.into(), at);
                }
                continue;
            }
            let resolve = |classes: &str| {
                style::apply(&mut Offsets::new(), &self.rules, classes, tag, entry, at)
            };
            let mut merge = |cond: &str, a: Props, b: Props| -> Result<()> {
                let test = self.condition(cond, at)?;
                let keys = a
                    .keys()
                    .chain(b.keys())
                    .collect::<std::collections::BTreeSet<_>>();
                if keys.is_empty() {
                    return Err(bad());
                }
                for key in keys {
                    if !visual(key) {
                        return Err(bad());
                    }
                    let base = props.get(key);
                    let yes = a.get(key).or(base).ok_or_else(bad)?;
                    let no = b.get(key).or(base).ok_or_else(bad)?;
                    props.insert(key.clone(), format!("({test} ? {yes} : {no})"));
                    origins.insert(key.clone(), at);
                }
                Ok(())
            };
            if let Some(obj) = object {
                for part in crate::rows::parts(obj, ',') {
                    let (class, cond) = part.split_once(':').ok_or_else(bad)?;
                    merge(
                        cond,
                        resolve(class.trim().trim_matches(['\'', '"']))?,
                        Props::new(),
                    )?;
                }
            } else {
                let (cond, choices) = expr.split_once('?').ok_or_else(bad)?;
                let (a, b) = choices.split_once(':').ok_or_else(bad)?;
                merge(
                    cond,
                    resolve(quoted(a).ok_or_else(bad)?)?,
                    resolve(quoted(b).ok_or_else(bad)?)?,
                )?;
            }
        }
        Ok(())
    }
    pub(super) fn native_binding(
        &self,
        c: &registry::Entry,
        key: &str,
        expr: &str,
        at: usize,
    ) -> Result<String> {
        let lower = |s: &str| -> Result<String> {
            let s = s.trim();
            if let Some(v) = quoted(s) {
                if (v.starts_with("var(") || key == "font-weight")
                    && let Some((k, val)) = style::property(key, v)
                    && let Some((target, value)) = c.adapt_style(&k, &val)
                    && target == key
                {
                    return Ok(value);
                }
                return c.attr(key, v, at, self.source_dir);
            }
            if matches!(s, "true" | "false")
                || s.starts_with(|x: char| x.is_ascii_digit() || x == '-')
            {
                return c.attr(key, s, at, self.source_dir);
            }
            if let Some((name, suffix)) = s.split_once('+')
                && c.logical_length(key)
                && let Some(unit @ ("px" | "rem")) = quoted(suffix)
            {
                c.attr(key, &format!("1{unit}"), at, self.source_dir)?;
                let (ty, v) = self.read_binding(name, at)?;
                if matches!(ty.as_str(), "float" | "int") {
                    return Ok(format!("({v} * 1{unit})"));
                }
                return Err(Error::new(at, "A length needs a numeric binding"));
            }
            self.template_binding(s, c.binding_type(key), at)
        };
        if quoted(expr).is_none()
            && let Some((cond, choices)) = expr.split_once('?')
        {
            let (yes, no) = crate::rows::parts(choices, ':')
                .next()
                .and_then(|a| Some((a, choices.get(a.len() + 1..)?)))
                .ok_or_else(|| Error::new(at, "Missing false branch"))?;
            return Ok(format!(
                "({} ? {} : {})",
                self.condition(cond, at)?,
                lower(yes)?,
                lower(no)?
            ));
        }
        lower(expr)
    }
}
fn quoted(s: &str) -> Option<&str> {
    let s = s.trim();
    let quote = s.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    s.strip_prefix(quote)?
        .strip_suffix(quote)
        .filter(|v| !v.contains(quote))
}
fn visual(key: &str) -> bool {
    matches!(
        key,
        "width"
            | "height"
            | "visible"
            | "clip"
            | "opacity"
            | "color"
            | "background"
            | "border-color"
            | "border-radius"
            | "border-width"
            | "font-size"
            | "font-weight"
            | "transform-rotation"
            | "transform-scale"
            | "drop-shadow-color"
            | "drop-shadow-blur"
    )
}
