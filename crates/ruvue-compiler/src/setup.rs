use super::*;
mod macros;
mod modules;
pub use modules::{script_api, script_dependencies, validate_symbol};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, SourceType, Span};
/// A source import before component name resolution. Keep duplicates for diagnostics.
#[derive(Clone, Debug)]
pub struct ComponentImport {
    pub alias: Option<String>,
    pub imported: Option<String>,
    pub source: String,
    pub byte: usize,
}
#[derive(Default, Clone)]
pub struct Setup {
    pub(crate) constants: BTreeSet<String>,
    pub(crate) event_controls: BTreeMap<String, String>,
    pub(crate) dynamic_event_helper: bool,
    pub(crate) listener_objects: BTreeMap<String, String>,
    pub(crate) ids: BTreeSet<String>,
    pub template_refs: BTreeMap<String, String>,
    pub timers: BTreeSet<String>,
    pub component_imports: Vec<ComponentImport>,
    pub interface: Contract,
    pub imports: BTreeMap<String, String>,
    pub code: String,
    pub functions: BTreeMap<String, Vec<String>>,
    pub files: Vec<std::path::PathBuf>,
    pub native: crate::native::Imports,
    pub derived: BTreeSet<String>,
    pub(crate) scalar_outputs: BTreeMap<String, ValueType>,
    /// Conservative dependencies for pure scalar expressions over readonly props.
    pub prop_dependencies: BTreeMap<String, BTreeSet<String>>,
    pub props_object: bool,
    pub props_name: Option<String>,
    pub defaults: BTreeMap<String, String>,
    pub models: BTreeMap<String, String>,
    pub exposed: BTreeMap<String, String>,
    pub emitter: Option<String>,
    pub(crate) untyped_events: BTreeSet<String>,
    pub(crate) style_imports: Vec<(String, usize)>,
}
#[test]
fn host_type_imports_do_not_bind_runtime_values() {
    let dir = Path::new(".");
    let resolver = Resolver::standalone(dir);
    let (setup, _) = Setup::parse(
        r#"
        import type {Event as DomEvent} from "ruvue/host"
        import {type EventTarget, document} from "ruvue/host"
        function read(e:DomEvent, target:EventTarget) { return e.target===target }
    "#,
        0,
        dir,
        &resolver,
    )
    .unwrap();
    assert_eq!(setup.timers, BTreeSet::from(["document".to_owned()]));
    assert!(!setup.code.contains("DomEvent"));
    assert!(!setup.code.contains("EventTarget"));
    assert!(
        Setup::parse(
            r#"import {Nonexistent} from "ruvue/host""#,
            0,
            dir,
            &resolver
        )
        .is_err()
    );
}

#[test]
fn event_controls_only_freeze_whole_stable_methods() {
    let dir = Path::new(".");
    let (setup, _) = Setup::parse(
        r#"
        function stable(ev: Event) { if (ev.cancelable) ev.preventDefault(); if (!ev.defaultPrevented) ev.stopPropagation() }
        const immediate = (e: Event) => { e.stopImmediatePropagation() }
        function mixed(e: Event) { doWork(); e.preventDefault() }
        function late(e: Event) { setTimeout(() => e.preventDefault()) }
        function reassigned(e: Event) { e.preventDefault() }
        function change() { reassigned = mixed }
        "#,
        0, dir, &Resolver::standalone(dir),
    ).unwrap();
    assert_eq!(setup.event_controls.len(), 2);
    assert_eq!(setup.event_controls["stable"], "@control/?cp!ds");
    assert_eq!(setup.event_controls["immediate"], "@control/i");
}
#[derive(Default)]
struct SetupScan {
    annotations: Vec<Span>,
    // A reassigned declaration must not be frozen to its initial body.
    targets: BTreeSet<String>,
    depth: usize,
}
impl<'a> Visit<'a> for SetupScan {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if self.depth != 0 {
            self.targets.insert(id.name.to_string());
        }
    }
    fn visit_assignment_target(&mut self, t: &AssignmentTarget<'a>) {
        self.depth += 1;
        oxc_ast_visit::walk::walk_assignment_target(self, t);
        self.depth -= 1;
    }
    fn visit_update_expression(&mut self, t: &UpdateExpression<'a>) {
        self.depth += 1;
        oxc_ast_visit::walk::walk_update_expression(self, t);
        self.depth -= 1;
    }

    fn visit_ts_as_expression(&mut self, t: &TSAsExpression<'a>) {
        // Preserve the expression and all source offsets for nested casts.
        self.visit_expression(&t.expression);
        self.annotations
            .push(Span::new(t.expression.span().end, t.span.end));
    }
    fn visit_ts_type_annotation(&mut self, t: &TSTypeAnnotation<'a>) {
        self.annotations.push(t.span)
    }
    fn visit_ts_type_parameter_instantiation(&mut self, t: &TSTypeParameterInstantiation<'a>) {
        self.annotations.push(t.span)
    }
}
fn blank(buf: &mut [u8], span: Span) {
    for v in &mut buf[span.start as usize..span.end as usize] {
        if !matches!(*v, b'\n' | b'\r') {
            *v = b' '
        }
    }
}
pub(super) fn params(p: &FormalParameters<'_>, src: &str) -> Vec<String> {
    p.items
        .iter()
        .map(|x| {
            x.type_annotation.as_ref().map_or("_".into(), |t| {
                // The detail type is checked by TypeScript. The runtime listener
                // receives the same CustomEvent interface for every detail type.
                if let TSType::TSTypeReference(reference) = &t.type_annotation
                    && reference.type_name.span().source_text(src) == "CustomEvent"
                    && reference
                        .type_arguments
                        .as_ref()
                        .is_some_and(|args| args.params.len() == 1)
                {
                    return "CustomEvent".into();
                }
                let ty = t.type_annotation.span().source_text(src);
                primitive(ty).unwrap_or(ty).into()
            })
        })
        .collect()
}

// Only expressions whose value depends entirely on scalar props are reusable.
// Calls, captured state, dynamic member access and side effects stay in JS.
fn prop_dependencies(script: &Setup, arg: &Argument<'_>) -> Option<BTreeSet<String>> {
    fn collect(expr: &Expression<'_>, script: &Setup, out: &mut BTreeSet<String>) -> Option<()> {
        match expr {
            Expression::StringLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::NullLiteral(_) => {}
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(obj) = &m.object else {
                    return None;
                };
                if script.props_name.as_deref() != Some(obj.name.as_str()) {
                    return None;
                }
                let key = m.property.name.as_str();
                let prop = script.interface.properties.get(key)?;
                if prop.access != Access::Input || matches!(prop.ty, ValueType::List(_)) {
                    return None;
                }
                out.insert(key.to_owned());
            }
            Expression::ParenthesizedExpression(e) => collect(&e.expression, script, out)?,
            Expression::LogicalExpression(e) => {
                collect(&e.left, script, out)?;
                collect(&e.right, script, out)?;
            }
            Expression::ConditionalExpression(e) => {
                collect(&e.test, script, out)?;
                collect(&e.consequent, script, out)?;
                collect(&e.alternate, script, out)?;
            }
            Expression::BinaryExpression(e) if matches!(e.operator.as_str(), "===" | "!==") => {
                collect(&e.left, script, out)?;
                collect(&e.right, script, out)?;
            }
            Expression::UnaryExpression(e) if e.operator.as_str() == "!" => {
                collect(&e.argument, script, out)?
            }
            _ => return None,
        }
        Some(())
    }
    let Argument::ArrowFunctionExpression(f) = arg else {
        return None;
    };
    if f.r#async || !f.params.items.is_empty() || f.params.rest.is_some() {
        return None;
    }
    let mut out = BTreeSet::new();
    collect(f.body.as_expression()?, script, &mut out)?;
    Some(out)
}

// Only infer the wire type. Evaluation, coercion and dependency tracking stay in JS.
fn scalar_output(arg: &Argument<'_>) -> Option<ValueType> {
    let Argument::ArrowFunctionExpression(f) = arg else {
        return None;
    };
    if f.r#async {
        return None;
    }
    match f.body.as_expression()? {
        Expression::CallExpression(call)
            if !call.optional
                && matches!(&call.callee, Expression::Identifier(id) if id.name == "String") =>
        {
            Some(ValueType::String)
        }
        Expression::CallExpression(call)
            if !call.optional
                && matches!(&call.callee, Expression::StaticMemberExpression(member)
                if !member.optional && member.property.name=="join" && matches!(member.object,Expression::ArrayExpression(_))) =>
        {
            Some(ValueType::String)
        }
        Expression::NumericLiteral(_) => Some(ValueType::Float),
        Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => Some(ValueType::String),
        Expression::BooleanLiteral(_) => Some(ValueType::Bool),
        Expression::BinaryExpression(e) => match e.operator.as_str() {
            "*" | "/" | "%" | "-" | "**" => Some(ValueType::Float),
            "===" | "!==" | "==" | "!=" | "<" | ">" | "<=" | ">=" => Some(ValueType::Bool),
            "+" if matches!(
                e.left,
                Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
            ) || matches!(
                e.right,
                Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
            ) =>
            {
                Some(ValueType::String)
            }
            _ => None,
        },
        _ => None,
    }
}

impl Setup {
    /// An array declaration specifies names only, unlike an explicit empty tuple.
    pub fn untyped_event(&self, name: &str) -> bool {
        self.untyped_events.contains(name)
    }

    pub(crate) fn parse(
        body: &str,
        base: usize,
        dir: &Path,
        resolver: &Resolver,
    ) -> Result<(Self, String)> {
        let storage = Allocator::default();
        let parsed = oxc_parser::Parser::new(&storage, body, SourceType::ts()).parse();
        if let Some(e) = parsed.diagnostics.first() {
            let off = e.labels.first().map_or(0, |l| l.offset());
            return Err(Error::new(
                base + off as usize,
                format!("Invalid setup syntax: {e}"),
            ));
        }
        let mut script = Self::default();
        let mut modules = modules::Modules::default();
        let mut js = body.as_bytes().to_vec();
        let mut scan = SetupScan::default();
        scan.visit_program(&parsed.program);
        for span in scan.annotations {
            blank(&mut js, span)
        }
        let mut contract = body.as_bytes().to_vec();
        blank(&mut contract, Span::new(0, body.len() as u32));
        let mut replacements = vec![];
        for stmt in &parsed.program.body {
            let span = stmt.span();
            let pos = span.start as usize;
            let at = base + pos;
            let text = span.source_text(body);
            let keep = |contract: &mut [u8]| {
                contract[pos..span.end as usize].copy_from_slice(text.as_bytes())
            };
            match stmt {
                Statement::ImportDeclaration(import) => {
                    blank(&mut js, span);
                    if matches!(
                        import.source.value.as_str(),
                        Some("ruvue/timers" | "ruvue/host")
                    ) {
                        let host = import.source.value.as_str() == Some("ruvue/host");
                        let invalid = || {
                            Error::new(
                                at,
                                if host {
                                    "Expected named imports from ruvue/host"
                                } else {
                                    "Expected named timer imports from ruvue/timers"
                                },
                            )
                        };
                        for spec in import
                            .specifiers
                            .as_ref()
                            .filter(|s| !s.is_empty())
                            .ok_or_else(invalid)?
                        {
                            let ImportDeclarationSpecifier::ImportSpecifier(spec) = spec else {
                                return Err(invalid());
                            };
                            // TypeScript erases type-only bindings. They never request
                            // a host capability or create a value in the script VM.
                            if import.import_kind.is_type() || spec.import_kind.is_type() {
                                continue;
                            }
                            let key = spec.local.name.as_str();
                            if spec.imported.span().source_text(body) != key
                                || !(if host {
                                    crate::HOST_EXPORTS.contains(&key)
                                } else {
                                    matches!(
                                        key,
                                        "setInterval"
                                            | "clearInterval"
                                            | "setTimeout"
                                            | "clearTimeout"
                                            | "debounce"
                                            | "throttle"
                                            | "watchHost"
                                            | "cancel"
                                    )
                                })
                                || !script.timers.insert(key.to_string())
                            {
                                return Err(invalid());
                            }
                        }
                    } else if import
                        .source
                        .value
                        .as_str()
                        .is_some_and(|s| s.ends_with(".css"))
                    {
                        if import.specifiers.is_some() {
                            return Err(Error::new(at, "CSS imports have no script bindings"));
                        }
                        script
                            .style_imports
                            .push((import.source.value.as_str().unwrap().to_owned(), at));
                    } else if import.source.value.as_str().is_some_and(|s| {
                        s == "ruvue/bridge"
                            || s.ends_with(".js")
                            || s.ends_with(".ts")
                            || s.ends_with(".rs")
                    }) {
                        let binding = modules
                            .bind(import, body, dir, resolver, true)
                            .map_err(|e| Error::new(at, e))?;
                        script.code.push_str(&binding);
                    } else if import.specifiers.is_none() {
                        return Err(Error::new(
                            at,
                            "Expected a .ts, .js or .css side-effect import",
                        ));
                    } else {
                        let alias = match import.specifiers.as_ref().map(|v| v.as_slice()) {
                            Some([ImportDeclarationSpecifier::ImportDefaultSpecifier(spec)])
                                if !import.import_kind.is_type() =>
                            {
                                Some(spec.local.name.to_string())
                            }
                            _ => None,
                        };
                        let source = import
                            .source
                            .value
                            .as_str()
                            .ok_or_else(|| Error::new(at, "Invalid component path"))?
                            .to_owned();
                        if let Some(specs) = &import.specifiers
                            && !specs.is_empty()
                            && !import.import_kind.is_type()
                            && specs.iter().all(|s| {
                                matches!(s, ImportDeclarationSpecifier::ImportSpecifier(_))
                            })
                        {
                            for spec in specs {
                                let ImportDeclarationSpecifier::ImportSpecifier(s) = spec else {
                                    unreachable!()
                                };
                                if s.import_kind.is_type() {
                                    return Err(Error::new(at, "Expected a component, not a type"));
                                }
                                let key = s.imported.span().source_text(body);
                                if let Some((file, symbol)) = resolver
                                    .symbol(dir, &source, key)
                                    .map_err(|e| Error::new(at, e))?
                                {
                                    let code = modules
                                        .named(file, &symbol, s.local.name.as_str(), resolver)
                                        .map_err(|e| Error::new(at, e))?;
                                    script.code.push_str(&code);
                                    continue;
                                }
                                script.component_imports.push(ComponentImport {
                                    alias: Some(s.local.name.to_string()),
                                    imported: Some(s.imported.span().source_text(body).into()),
                                    source: source.clone(),
                                    byte: at,
                                });
                            }
                            keep(&mut contract);
                            continue;
                        }
                        if let Some(name) = &alias {
                            script.imports.insert(name.clone(), source.clone());
                        }
                        script.component_imports.push(ComponentImport {
                            alias,
                            imported: None,
                            source,
                            byte: at,
                        });
                        keep(&mut contract)
                    }
                }
                Statement::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        if !f.generator
                            && !f.r#async
                            && !scan.targets.contains(id.name.as_str())
                            && let Some(body) = &f.body
                            && let Some(control) = crate::template::method_controls(&f.params, body)
                        {
                            script.event_controls.insert(id.name.to_string(), control);
                        }
                        script
                            .functions
                            .insert(id.name.to_string(), params(&f.params, body));
                    }
                }
                Statement::ExpressionStatement(e) if text.starts_with("defineExpose(") => {
                    script.expose(&e.expression, at)?;
                    blank(&mut js, span);
                }
                Statement::ExpressionStatement(e) if text.starts_with("defineProps") => {
                    if let Expression::CallExpression(call) = &e.expression
                        && matches!(&call.callee,Expression::Identifier(i) if i.name=="defineProps")
                    {
                        script.input_call(call, body, at)?;
                    } else {
                        return Err(Error::new(at, "Expected defineProps call"));
                    }
                    keep(&mut contract);
                    blank(&mut js, span);
                }
                Statement::VariableDeclaration(decl) => {
                    for d in &decl.declarations {
                        let BindingPattern::BindingIdentifier(id) = &d.id else {
                            continue;
                        };
                        let key = id.name.as_str();
                        let Some(expr) = &d.init else { continue };
                        if decl.kind == VariableDeclarationKind::Const {
                            script.constants.insert(key.into());
                            if let Expression::ObjectExpression(obj) = expr {
                                script
                                    .listener_objects
                                    .insert(key.into(), obj.span.source_text(body).into());
                            }
                        }
                        match expr {
                            Expression::ArrowFunctionExpression(f) => {
                                if decl.kind == VariableDeclarationKind::Const
                                    && !f.r#async
                                    && let ArrowFunctionBody::FunctionBody(body) = &f.body
                                    && let Some(control) =
                                        crate::template::method_controls(&f.params, body)
                                {
                                    script.event_controls.insert(key.into(), control);
                                }
                                script.functions.insert(key.into(), params(&f.params, body));
                                continue;
                            }
                            Expression::FunctionExpression(f) => {
                                script.functions.insert(key.into(), params(&f.params, body));
                                continue;
                            }
                            _ => {}
                        }
                        let Expression::CallExpression(call) = expr else {
                            continue;
                        };
                        let Expression::Identifier(name) = &call.callee else {
                            continue;
                        };
                        let mode = name.name.as_str();
                        if mode == "useId" {
                            if !call.arguments.is_empty()
                                || call.type_arguments.is_some()
                                || decl.kind != VariableDeclarationKind::Const
                                || !script.ids.insert(key.into())
                            {
                                return Err(Error::new(at, "Expected const id = useId()"));
                            }
                            script.interface.properties.insert(
                                key.into(),
                                Property {
                                    ty: ValueType::String,
                                    access: Access::Computed,
                                    required: false,
                                },
                            );
                            replacements
                                .push((call.span, format!("__rv.ref({key:?},useId()).value")));
                            continue;
                        }
                        if mode == "useTemplateRef" {
                            let [Argument::StringLiteral(arg)] = call.arguments.as_slice() else {
                                return Err(Error::new(
                                    at,
                                    "useTemplateRef expects a component ref name",
                                ));
                            };
                            let id =
                                arg.value
                                    .as_str()
                                    .filter(|s| !s.is_empty())
                                    .ok_or_else(|| {
                                        Error::new(at, "Expected a nonempty template ref name")
                                    })?;
                            if decl.kind != VariableDeclarationKind::Const
                                || script.template_refs.insert(key.into(), id.into()).is_some()
                            {
                                return Err(Error::new(
                                    at,
                                    "Use a unique const for a template ref",
                                ));
                            }
                            replacements.push((call.span, format!("__refs.get({id:?})")));
                            continue;
                        }
                        if matches!(mode, "withDefaults" | "defineModel" | "defineEmits") {
                            if decl.declarations.len() != 1
                                || decl.kind != VariableDeclarationKind::Const
                            {
                                return Err(Error::new(
                                    at,
                                    "Declare each component binding with a separate const",
                                ));
                            }
                            if let Some(code) = script.component_macro(call, key, mode, body, at)? {
                                replacements.push((call.span, code))
                            } else {
                                blank(&mut js, span)
                            }
                            continue;
                        }
                        if matches!(mode, "input" | "output" | "model" | "event") {
                            return Err(Error::new(
                                at,
                                "Use defineProps, defineModel, defineEmits and defineExpose for component contracts. Use ref for local state.",
                            ));
                        }
                        if !matches!(mode, "defineProps" | "ref" | "computed") {
                            continue;
                        }
                        if decl.declarations.len() != 1
                            || decl.kind != VariableDeclarationKind::Const
                        {
                            return Err(Error::new(
                                at,
                                "Declare each UI binding with a separate const",
                            ));
                        }
                        let annotation = call.type_arguments.as_ref().map(|t| {
                            t.span.source_text(body)[1..t.span.size() as usize - 1].trim()
                        });
                        if mode != "defineProps" {
                            let access = match mode {
                                "computed" => Access::Computed,
                                _ => Access::Private,
                            };
                            let ty = annotation.map(ValueType::from).unwrap_or_else(|| match call
                                .arguments
                                .first()
                            {
                                Some(Argument::ArrayExpression(arr)) => macros::array_type(arr)
                                    .unwrap_or_else(|| {
                                        if arr.elements.iter().all(|v| {
                                            matches!(v, ArrayExpressionElement::ObjectExpression(_))
                                        }) {
                                            ValueType::List(Box::new(ValueType::Inferred))
                                        } else {
                                            ValueType::Inferred
                                        }
                                    }),
                                Some(Argument::NumericLiteral(x))
                                    if x.span.source_text(body).contains(['.', 'e', 'E']) =>
                                {
                                    ValueType::Float
                                }
                                Some(Argument::NumericLiteral(_)) => ValueType::Int,
                                Some(Argument::BooleanLiteral(_)) => ValueType::Bool,
                                Some(Argument::StringLiteral(_)) => ValueType::String,
                                _ => ValueType::Inferred,
                            });
                            script.interface.properties.insert(
                                key.into(),
                                Property {
                                    ty,
                                    access,
                                    required: false,
                                },
                            );
                        }
                        if mode == "defineProps" {
                            script.input_call(call, body, at)?;
                            script.props_name = Some(key.into());
                            script.props_object = true;
                            keep(&mut contract);
                            blank(&mut js, span);
                            continue;
                        }
                        if call.arguments.len() != 1 {
                            return Err(Error::new(at, "Expected one initializer"));
                        }
                        if mode == "computed" {
                            if let Some(ty) = scalar_output(&call.arguments[0]) {
                                script.scalar_outputs.insert(key.into(), ty);
                            }
                            script.derived.insert(key.into());
                            if let Some(deps) = prop_dependencies(&script, &call.arguments[0]) {
                                script.prop_dependencies.insert(key.into(), deps);
                            }
                        }
                        if matches!(script.interface.properties[key].ty, ValueType::List(_)) {
                            keep(&mut contract);
                        } else if let Some(t) = &call.type_arguments
                            && !(mode != "computed"
                                && matches!(
                                    call.arguments[0],
                                    Argument::NumericLiteral(_)
                                        | Argument::BooleanLiteral(_)
                                        | Argument::StringLiteral(_)
                                        | Argument::UnaryExpression(_)
                                ))
                        {
                            let ty = t.span.source_text(body)[1..t.span.size() as usize - 1].trim();
                            let zero = match primitive(ty) {
                                Some("bool") => "false",
                                Some("string") => "''",
                                Some(_) => "0",
                                _ => return Err(Error::new(at, "Use a scalar UI type")),
                            };
                            let kind = if mode == "computed" { "ref" } else { mode };
                            let stub = format!("const {key}={kind}<{ty}>({zero})");
                            // Normalize typed declarations independently of multiline JS initializers.
                            if stub.len() > text.len() {
                                return Err(Error::new(at, "Use a complete typed initializer"));
                            }
                            contract[pos..pos + stub.len()].copy_from_slice(stub.as_bytes());
                            if text.ends_with(';') {
                                contract[span.end as usize - 1] = b';';
                            }
                        } else {
                            keep(&mut contract)
                        }
                        let arg = call.arguments[0].span();
                        let history = mode == "computed"
                            && match &call.arguments[0] {
                                Argument::ArrowFunctionExpression(f) => !f.params.items.is_empty(),
                                Argument::FunctionExpression(f) => !f.params.items.is_empty(),
                                _ => false,
                            };
                        let extra = if history { ",true" } else { "" };
                        replacements.push((
                            call.span,
                            format!(
                                "__rv.{}(\"{key}\",{}{extra})",
                                if mode == "computed" {
                                    "computed"
                                } else if mode == "input" {
                                    "input"
                                } else {
                                    "ref"
                                },
                                std::str::from_utf8(&js[arg.start as usize..arg.end as usize])
                                    .unwrap()
                            ),
                        ));
                    }
                }
                _ => {}
            }
        }
        for k in script.exposed.values() {
            if !script.interface.properties.contains_key(k) {
                return Err(Error::new(base, format!("Unknown exposed field {k}")));
            }
        }
        let mut code = String::from_utf8(js).unwrap();
        for (span, replacement) in replacements.into_iter().rev() {
            code.replace_range(span.start as usize..span.end as usize, &replacement);
        }
        script.files.extend(modules.files());
        script.native = modules.native;
        script.code.insert_str(0, &modules.prelude);
        code.push_str(&modules.effects);
        if !code.trim().is_empty() {
            script.code.push('\n');
            script.code.push_str(&code);
        }
        Ok((script, String::from_utf8(contract).unwrap()))
    }
}

/// Parse declarative component re-exports without executing package code.
pub fn public_exports(
    source: &str,
) -> std::result::Result<BTreeMap<String, (String, String)>, String> {
    let storage = Allocator::default();
    let parsed = oxc_parser::Parser::new(&storage, source, SourceType::ts()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(error.to_string());
    }
    let mut map = BTreeMap::new();
    for statement in &parsed.program.body {
        let Statement::ExportFromDeclaration(export) = statement else {
            return Err("Only explicit re-exports are allowed".into());
        };
        let path = export
            .source
            .value
            .as_str()
            .ok_or("Expected a component source")?;
        if export.export_kind.is_type()
            || export.with_clause.is_some()
            || export.specifiers.is_empty()
        {
            return Err("Expected a named component re-export".into());
        }
        for spec in &export.specifiers {
            let name = spec.exported.span().source_text(source);
            let local = spec.local.span().source_text(source);
            let component = ResourceKind::Component.accepts(Path::new(&path));
            if (component
                && (local != "default" || !name.starts_with(|c: char| c.is_ascii_uppercase())))
                || spec.export_kind.is_type()
                || ![name, local].iter().all(|n| {
                    n.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                })
                || map
                    .insert(name.into(), (path.into(), local.into()))
                    .is_some()
            {
                return Err(format!("Invalid or duplicate export {name}"));
            }
        }
    }
    if map.is_empty() {
        return Err("Empty component export file".into());
    }
    Ok(map)
}
