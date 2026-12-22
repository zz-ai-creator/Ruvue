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
fn field_type(ty: &str, at: usize) -> Result<ValueType> {
    let ty = ty.trim();
    if let Some(item) = ty
        .strip_suffix("[]")
        .or_else(|| ty.strip_prefix("Array<").and_then(|s| s.strip_suffix('>')))
    {
        return Ok(ValueType::List(Box::new(scalar(item, at)?)));
    }
    scalar(ty, at)
}
pub(super) fn array_type(array: &ArrayExpression<'_>) -> Option<ValueType> {
    let mut item = ValueType::Inferred;
    for value in &array.elements {
        let ty = match value {
            ArrayExpressionElement::StringLiteral(_) => ValueType::String,
            ArrayExpressionElement::BooleanLiteral(_) => ValueType::Bool,
            ArrayExpressionElement::NumericLiteral(_) => ValueType::Float,
            ArrayExpressionElement::UnaryExpression(v)
                if matches!(v.argument, Expression::NumericLiteral(_))
                    && matches!(v.operator.as_str(), "-" | "+") =>
            {
                ValueType::Float
            }
            _ => return None,
        };
        if item != ValueType::Inferred && item != ty {
            return None;
        }
        item = ty;
    }
    Some(ValueType::List(Box::new(item)))
}
fn default_type(expr: &Expression<'_>, src: &str, at: usize) -> Result<ValueType> {
    match expr {
        Expression::ArrayExpression(arr) => array_type(arr)
            .ok_or_else(|| Error::new(at, "Expected a homogeneous scalar array default")),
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
    actual == expected
        || matches!((expected, actual), (ValueType::List(_), ValueType::List(t)) if **t==ValueType::Inferred)
        || (*expected == ValueType::Float && *actual == ValueType::Int)
}
fn prop_default(
    ty: &ValueType,
    required: bool,
    value: &Expression<'_>,
    body: &str,
    name: &str,
    at: usize,
) -> Result<String> {
    // Explicit undefined disables implicit false for an omitted Boolean.
    if !required
        && *ty == ValueType::Bool
        && matches!(value,Expression::Identifier(id) if id.name=="undefined")
    {
        return Ok("undefined".into());
    }
    if !assignable(ty, &default_type(value, body, at)?) {
        return Err(Error::new(at, format!("Default type mismatch for {name}")));
    }
    Ok(value.span().source_text(body).into())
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
                    match &annotation.type_annotation {
                        TSType::TSArrayType(array)
                            if matches!(array.element_type, TSType::TSTypeLiteral(_)) =>
                        {
                            let TSType::TSTypeLiteral(row) = &array.element_type else {
                                unreachable!()
                            };
                            let mut fields = BTreeMap::new();
                            for member in &row.members {
                                let TSSignature::TSPropertySignature(prop) = member else {
                                    return Err(invalid());
                                };
                                let PropertyKey::StaticIdentifier(field) = &prop.key else {
                                    return Err(invalid());
                                };
                                let ty = &prop
                                    .type_annotation
                                    .as_ref()
                                    .ok_or_else(invalid)?
                                    .type_annotation;
                                if !valid(field.name.as_str())
                                    || fields
                                        .insert(
                                            field.name.to_string(),
                                            (
                                                scalar(ty.span().source_text(body), at)?,
                                                prop.optional,
                                            ),
                                        )
                                        .is_some()
                                {
                                    return Err(invalid());
                                }
                            }
                            if fields.is_empty() {
                                return Err(invalid());
                            }
                            ValueType::List(Box::new(ValueType::Record(fields)))
                        }
                        ty => field_type(ty.span().source_text(body), at)?,
                    },
                    !p.optional,
                )?;
            }
        } else {
            for (k, v) in members(object(&call.arguments, at)?, at)? {
                let Expression::ObjectExpression(options) = v else {
                    // Preserve the existing required shorthand contract.
                    add(&k, scalar(v.span().source_text(body), at)?, true)?;
                    continue;
                };
                let mut options = members(options, at)?;
                let ty = scalar(
                    options
                        .remove("type")
                        .ok_or_else(invalid)?
                        .span()
                        .source_text(body),
                    at,
                )?;
                let required = match options.remove("required") {
                    None => false,
                    Some(Expression::BooleanLiteral(v)) => v.value,
                    _ => return Err(Error::new(at, "Expected Boolean required option")),
                };
                if let Some(value) = options.remove("default") {
                    let init = prop_default(&ty, required, value, body, &k, at)?;
                    self.defaults.insert(k.clone(), init);
                }
                if let Some(name) = options.keys().next() {
                    return Err(Error::new(
                        at,
                        format!("Unsupported property option {name} on {k}"),
                    ));
                }
                add(&k, ty, required)?;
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
            .map(|a| a.span.source_text(body)[1..a.span.size() as usize - 1].trim());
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
                    let init = prop_default(&p.ty, p.required, value, body, &name, at)?;
                    p.required = false;
                    self.defaults.insert(name, init);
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
                let mut ty = annotation.map(|t| field_type(t, at)).transpose()?;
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
                if let Some(types) = &call.type_arguments {
                    if !call.arguments.is_empty() {
                        return Err(bad());
                    }
                    let [TSType::TSTypeLiteral(obj)] = types.params.as_slice() else {
                        return Err(bad());
                    };
                    for entry in &obj.members {
                        let TSSignature::TSPropertySignature(prop) = entry else {
                            return Err(bad());
                        };
                        let name = match &prop.key {
                            PropertyKey::StaticIdentifier(id) => id.name.as_str(),
                            PropertyKey::StringLiteral(s) => s.value.as_str().ok_or_else(bad)?,
                            _ => return Err(bad()),
                        };
                        let annotation = prop.type_annotation.as_ref().ok_or_else(bad)?;
                        let TSType::TSTupleType(tuple) = &annotation.type_annotation else {
                            return Err(bad());
                        };
                        let args = tuple
                            .element_types
                            .iter()
                            .map(|arg| {
                                let value = match arg {
                                    TSTupleElement::TSNamedTupleMember(item) if !item.optional => {
                                        &item.element_type
                                    }
                                    _ => arg,
                                };
                                let ty = value.span().source_text(body).trim();
                                if crate::events::DOM_EVENT_TYPES.contains(&ty) {
                                    Ok(ValueType::Named(ty.into()))
                                } else {
                                    field_type(ty, at)
                                }
                            })
                            .collect::<Result<Vec<_>>>()?;
                        if prop.optional
                            || !valid(name)
                            || self.interface.events.insert(name.into(), args).is_some()
                        {
                            return Err(bad());
                        }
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
                        self.untyped_events.insert(name.into());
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
