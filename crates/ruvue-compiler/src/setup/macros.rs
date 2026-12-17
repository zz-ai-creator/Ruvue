//! Public component macros. Keep the source types separate from backend slots.
use super::*;

fn object<'a>(args: &'a [Argument<'a>], at: usize) -> Result<&'a ObjectExpression<'a>> {
    match args {
        [Argument::ObjectExpression(obj)] => Ok(obj),
        _ => Err(Error::new(at, "Expected one object literal")),
    }
}
fn valid(key: &str) -> bool {
    key.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && key.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
}
fn members<'a>(
    obj: &'a ObjectExpression<'a>,
    at: usize,
) -> Result<BTreeMap<String, &'a Expression<'a>>> {
    let mut result = BTreeMap::new();
    for entry in &obj.properties {
        let bad = || Error::new(at, "Use unique static component keys");
        let ObjectPropertyKind::ObjectProperty(p) = entry else {
            return Err(bad());
        };
        let PropertyKey::StaticIdentifier(ident) = &p.key else {
            return Err(bad());
        };
        let key = ident.name.as_str();
        if !valid(key) || result.insert(key.to_owned(), &p.value).is_some() {
            return Err(bad());
        }
    }
    Ok(result)
}
fn scalar(ty: &str, at: usize) -> Result<ValueType> {
    match ty.trim() {
        "String" | "string" => Ok(ValueType::String),
        "Boolean" | "boolean" | "bool" => Ok(ValueType::Bool),
        "Number" | "number" | "float" => Ok(ValueType::Float),
        "int" => Ok(ValueType::Int),
        _ => Err(Error::new(
            at,
            format!("Expected a scalar component type, found {ty}"),
        )),
    }
}
fn default_type(expr: &Expression<'_>, src: &str, at: usize) -> Result<ValueType> {
    match expr {
        Expression::StringLiteral(_) => Ok(ValueType::String),
        Expression::BooleanLiteral(_) => Ok(ValueType::Bool),
        _ => {
            let s = expr.span().source_text(src);
            if s.parse::<i32>().is_ok() {
                Ok(ValueType::Int)
            } else if s.parse::<f64>().is_ok_and(f64::is_finite) {
                Ok(ValueType::Float)
            } else {
                Err(Error::new(at, "Expected a scalar literal default"))
            }
        }
    }
}
fn assignable(expected: &ValueType, actual: &ValueType) -> bool {
    actual == expected || (*expected == ValueType::Float && *actual == ValueType::Int)
}
impl Setup {
    pub(super) fn input_call(
        &mut self,
        call: &CallExpression<'_>,
        body: &str,
        at: usize,
    ) -> Result<()> {
        let invalid = || Error::new(at, "Expected scalar defineProps fields");
        let mut add = |name: &str, ty: ValueType, required: bool| {
            if !valid(name)
                || self
                    .interface
                    .properties
                    .insert(
                        name.into(),
                        Property {
                            ty,
                            access: Access::Input,
                            required,
                        },
                    )
                    .is_some()
            {
                return Err(Error::new(
                    at,
                    format!("Invalid or duplicate property {name}"),
                ));
            }
            Ok(())
        };
        if let Some(args) = &call.type_arguments {
            let [TSType::TSTypeLiteral(obj)] = args.params.as_slice() else {
                return Err(invalid());
            };
            if !call.arguments.is_empty() {
                return Err(invalid());
            }
            for member in &obj.members {
                let TSSignature::TSPropertySignature(p) = member else {
                    return Err(invalid());
                };
                let PropertyKey::StaticIdentifier(key) = &p.key else {
                    return Err(invalid());
                };
                let annotation = p.type_annotation.as_ref().ok_or_else(invalid)?;
                add(
                    key.name.as_str(),
                    scalar(annotation.type_annotation.span().source_text(body), at)?,
                    !p.optional,
                )?;
            }
        } else {
            for (k, v) in members(object(&call.arguments, at)?, at)? {
                add(&k, scalar(v.span().source_text(body), at)?, true)?;
            }
        }
        Ok(())
    }
    pub(super) fn expose(&mut self, expr: &Expression<'_>, at: usize) -> Result<()> {
        let Expression::CallExpression(call) = expr else {
            return Err(Error::new(at, "Expected defineExpose({ field })"));
        };
        for (key, value) in members(object(&call.arguments, at)?, at)? {
            let Expression::Identifier(id) = value else {
                return Err(Error::new(at, "Expose named refs or computed values"));
            };
            if self.exposed.insert(key, id.name.to_string()).is_some() {
                return Err(Error::new(at, "Duplicate exposed name"));
            }
        }
        Ok(())
    }
    pub(super) fn component_macro(
        &mut self,
        call: &CallExpression<'_>,
        key: &str,
        mode: &str,
        body: &str,
        at: usize,
    ) -> Result<Option<String>> {
        let annotation = call
            .type_arguments
            .as_ref()
            .map(|a| a.span.source_text(body).trim_matches(['<', '>']).trim());
        match mode {
            "withDefaults" => {
                let [Argument::CallExpression(inner), args @ ..] = call.arguments.as_slice() else {
                    return Err(Error::new(
                        at,
                        "Expected withDefaults(defineProps(), defaults)",
                    ));
                };
                if !matches!(&inner.callee,Expression::Identifier(i) if i.name=="defineProps") {
                    return Err(Error::new(
                        at,
                        "Use const props = withDefaults(defineProps(), defaults)",
                    ));
                }
                self.input_call(inner, body, at)?;
                self.props_object = true;
                self.props_name = Some(key.into());
                for (name, value) in members(object(args, at)?, at)? {
                    let p = self
                        .interface
                        .properties
                        .get_mut(&name)
                        .filter(|p| p.access == Access::Input)
                        .ok_or_else(|| {
                            Error::new(at, format!("Unknown default property {name}"))
                        })?;
                    if !assignable(&p.ty, &default_type(value, body, at)?) {
                        return Err(Error::new(at, format!("Default type mismatch for {name}")));
                    }
                    p.required = false;
                    self.defaults
                        .insert(name, value.span().source_text(body).into());
                }
                Ok(None)
            }
            "defineModel" => {
                let (external, args) = match call.arguments.as_slice() {
                    [Argument::StringLiteral(s), args @ ..] => {
                        (s.value.as_str().unwrap_or(""), args)
                    }
                    args => ("modelValue", args),
                };
                if !valid(external) || self.models.insert(external.into(), key.into()).is_some() {
                    return Err(Error::new(at, "Expected a unique model name"));
                }
                let mut ty = annotation.map(|t| scalar(t, at)).transpose()?;
                let mut required = false;
                let mut init = "undefined";
                if !args.is_empty() {
                    for (k, v) in members(object(args, at)?, at)? {
                        if k == "required"
                            && let Expression::BooleanLiteral(b) = v
                        {
                            required = b.value;
                            continue;
                        }
                        if k != "default" {
                            return Err(Error::new(
                                at,
                                "Expected a model default or boolean required option",
                            ));
                        }
                        let t = default_type(v, body, at)?;
                        if ty.as_ref().is_some_and(|x| !assignable(x, &t)) {
                            return Err(Error::new(at, "Model default type mismatch"));
                        }
                        ty.get_or_insert(t);
                        init = v.span().source_text(body);
                    }
                }
                if init != "undefined" {
                    self.defaults.insert(key.into(), init.into());
                }
                let ty =
                    ty.ok_or_else(|| Error::new(at, "Declare a model type or a scalar default"))?;
                self.interface.properties.insert(
                    key.into(),
                    Property {
                        ty,
                        access: Access::Model,
                        required,
                    },
                );
                Ok(Some(format!("__rv.ref({key:?},{init})")))
            }
            "defineEmits" => {
                if self.emitter.replace(key.into()).is_some() {
                    return Err(Error::new(at, "Duplicate defineEmits"));
                }
                let bad = || Error::new(at, "Expected defineEmits<{ changed: [value: string] }>()");
                if let Some(alias) = annotation {
                    if !call.arguments.is_empty() {
                        return Err(bad());
                    }
                    let body = alias
                        .strip_prefix('{')
                        .and_then(|s| s.strip_suffix('}'))
                        .ok_or_else(bad)?;
                    let mut rest = body.trim();
                    while !rest.is_empty() {
                        let (name, params) = rest.split_once(':').ok_or_else(bad)?;
                        let (args, tail) = params
                            .trim()
                            .strip_prefix('[')
                            .and_then(|s| s.split_once(']'))
                            .ok_or_else(bad)?;
                        let args = args
                            .split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| scalar(s.split_once(':').map_or(s, |(_, v)| v), at))
                            .collect::<Result<Vec<_>>>()?;
                        let name = name.trim().trim_matches(['"', char::from(39)]);
                        if !valid(name) || self.interface.events.insert(name.into(), args).is_some()
                        {
                            return Err(bad());
                        }
                        rest = tail.trim_start_matches(|c: char| {
                            c.is_whitespace() || c == ',' || c == ';'
                        });
                    }
                } else {
                    let [Argument::ArrayExpression(names)] = call.arguments.as_slice() else {
                        return Err(bad());
                    };
                    for element in &names.elements {
                        let ArrayExpressionElement::StringLiteral(s) = element else {
                            return Err(bad());
                        };
                        let name = s.value.as_str().ok_or_else(bad)?;
                        if !valid(name)
                            || self.interface.events.insert(name.into(), vec![]).is_some()
                        {
                            return Err(bad());
                        }
                    }
                }
                Ok(None)
            }
            _ => unreachable!(),
        }
    }
}
