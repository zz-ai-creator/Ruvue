//! Lower native template expressions into worker-side bindings before component expansion.
use super::*;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, SourceType};
use std::fmt::Write;

// A host control is a complete, side-effect-free predicate and a single
// operation. Never move a decision across a worker call or a state mutation.
fn control_step(stmt: &Statement<'_>, receiver: &str) -> Option<String> {
    let mut step = String::new();
    let mut action = stmt;
    if let Statement::IfStatement(branch) = stmt {
        if branch.alternate.is_some() {
            return None;
        }
        let mut test = &branch.test;
        let mut prefix = '?';
        if let Expression::UnaryExpression(u) = test {
            if u.operator.as_str() != "!" {
                return None;
            }
            prefix = '!';
            test = &u.argument;
        }
        let Expression::StaticMemberExpression(prop) = test else {
            return None;
        };
        if prop.optional || !matches!(&prop.object,Expression::Identifier(id) if id.name==receiver)
        {
            return None;
        }
        step.push(prefix);
        step.push(match prop.property.name.as_str() {
            "bubbles" => 'b',
            "cancelable" => 'c',
            "defaultPrevented" => 'd',
            "composed" => 'o',
            "isTrusted" => 't',
            "shiftKey" => 's',
            "altKey" => 'a',
            "metaKey" => 'm',
            "ctrlKey" => 'k',
            "repeat" => 'r',
            _ => return None,
        });
        action = &branch.consequent;
        if let Statement::BlockStatement(block) = action {
            let [one] = block.body.as_slice() else {
                return None;
            };
            action = one;
        }
    }
    let Statement::ExpressionStatement(stmt) = action else {
        return None;
    };
    let Expression::CallExpression(call) = &stmt.expression else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    if call.optional
        || member.optional
        || !call.arguments.is_empty()
        || !matches!(&member.object,Expression::Identifier(id) if id.name==receiver)
    {
        return None;
    }
    step.push(match member.property.name.as_str() {
        "preventDefault" => 'p',
        "stopPropagation" => 's',
        "stopImmediatePropagation" => 'i',
        _ => return None,
    });
    Some(step)
}

fn control_program(stmts: &[Statement<'_>], receiver: &str) -> Option<String> {
    let mut steps = String::new();
    for stmt in stmts {
        if !matches!(stmt, Statement::EmptyStatement(_)) {
            steps.push_str(&control_step(stmt, receiver)?);
        }
    }
    (!steps.is_empty()).then(|| format!("@control/{steps}"))
}
pub(super) fn method_controls(
    params: &FormalParameters<'_>,
    body: &FunctionBody<'_>,
) -> Option<String> {
    let [param] = params.items.as_slice() else {
        return None;
    };
    if params.rest.is_some() || param.initializer.is_some() {
        return None;
    }
    let BindingPattern::BindingIdentifier(id) = &param.pattern else {
        return None;
    };
    control_program(&body.statements, id.name.as_str())
}
// Keep a complete currentTarget.click() expression on the dispatch thread.
// No component state is borrowed when the nested click calls a Rust handler.
fn current_click(src: &str) -> Option<&'static str> {
    if !src.contains("currentTarget") || !src.contains("click") {
        return None;
    }
    let arena = Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, src, SourceType::mjs()).parse();
    if !parsed.diagnostics.is_empty() || !parsed.program.directives.is_empty() {
        return None;
    }
    let [Statement::ExpressionStatement(statement)] = parsed.program.body.as_slice() else {
        return None;
    };
    let mut expr = &statement.expression;
    let guarded = if let Expression::LogicalExpression(and) = expr {
        if and.operator.as_str() != "&&" {
            return None;
        }
        let Expression::UnaryExpression(not) = &and.left else {
            return None;
        };
        let Expression::StaticMemberExpression(test) = &not.argument else {
            return None;
        };
        if not.operator.as_str() != "!"
            || test.optional
            || test.property.name != "defaultPrevented"
            || !matches!(&test.object,Expression::Identifier(id) if id.name=="$event")
        {
            return None;
        }
        expr = &and.right;
        true
    } else {
        false
    };
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    let Expression::StaticMemberExpression(method) = &call.callee else {
        return None;
    };
    let Expression::StaticMemberExpression(target) = &method.object else {
        return None;
    };
    if call.optional
        || !call.arguments.is_empty()
        || call.type_arguments.is_some()
        || method.optional
        || target.optional
        || method.property.name != "click"
        || target.property.name != "currentTarget"
        || !matches!(&target.object,Expression::Identifier(id) if id.name=="$event")
    {
        return None;
    }
    Some(if guarded {
        "@clickUnlessCanceled"
    } else {
        "@clickCurrent"
    })
}
fn control_action(src: &str, at: usize) -> Result<Option<String>> {
    if let Some(action) = current_click(src) {
        return Ok(Some(action.into()));
    }
    if !src.contains("$event")
        || ![
            "preventDefault",
            "stopPropagation",
            "stopImmediatePropagation",
        ]
        .iter()
        .any(|s| src.contains(s))
    {
        return Ok(None);
    }
    let arena = Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, src, SourceType::mjs()).parse();
    // Names in string literals or unrelated calls are not event controls.
    #[derive(Default)]
    struct UsesControl(bool);
    impl<'a> Visit<'a> for UsesControl {
        fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
            self.0 |= matches!(&m.object,Expression::Identifier(id) if id.name=="$event")
                && matches!(
                    m.property.name.as_str(),
                    "preventDefault" | "stopPropagation" | "stopImmediatePropagation"
                );
            oxc_ast_visit::walk::walk_static_member_expression(self, m);
        }
    }
    let mut found = UsesControl::default();
    found.visit_program(&parsed.program);
    if !found.0 && parsed.diagnostics.is_empty() {
        return Ok(None);
    }
    if parsed.diagnostics.is_empty()
        && parsed.program.directives.is_empty()
        && let Some(action) = control_program(&parsed.program.body, "$event")
    {
        return Ok(Some(action));
    }
    Err(Error::new(
        at,
        "Use standalone, zero-argument $event control calls, optionally guarded by an event boolean",
    ))
}

fn drag_action(src: &str, at: usize) -> Result<Option<String>> {
    let arena = Allocator::default();
    let expr = parse(&arena, src.trim().trim_end_matches(';'), at)?;
    let bad = || {
        Error::new(
            at,
            "Use literal strings for synchronous DataTransfer writes",
        )
    };
    let literal = |arg: &Argument<'_>| match arg.as_expression() {
        Some(Expression::StringLiteral(s)) => Ok(s.value.as_str().ok_or_else(bad)?.to_owned()),
        _ => Err(bad()),
    };
    let is_store = |obj: &Expression<'_>| matches!(obj,Expression::StaticMemberExpression(m) if !m.optional && m.property.name=="dataTransfer" && matches!(&m.object,Expression::Identifier(id) if id.name=="$event"));
    match expr {
        Expression::AssignmentExpression(a) if a.operator.as_str() == "=" => {
            let AssignmentTarget::StaticMemberExpression(left) = &a.left else {
                return Ok(None);
            };
            if !is_store(&left.object) {
                return Ok(None);
            }
            let Expression::StringLiteral(s) = &a.right else {
                return Err(bad());
            };
            match left.property.name.as_str() {
                "effectAllowed" | "dropEffect" => Ok(Some(format!(
                    "@drag/{}:{}",
                    left.property.name,
                    s.value.as_str().ok_or_else(bad)?
                ))),
                _ => Err(bad()),
            }
        }
        Expression::CallExpression(c) if !c.optional => {
            let Expression::StaticMemberExpression(m) = &c.callee else {
                return Ok(None);
            };
            if !is_store(&m.object) || m.optional {
                return Ok(None);
            }
            match (m.property.name.as_str(), c.arguments.as_slice()) {
                ("setData", [ty, value]) => {
                    let ty = literal(ty)?;
                    if ty.contains('\0') {
                        return Err(bad());
                    }
                    Ok(Some(format!("@drag/set:{ty}\0{}", literal(value)?)))
                }
                ("clearData", []) => Ok(Some("@drag/clear".into())),
                ("clearData", [ty]) => Ok(Some(format!("@drag/clear:{}", literal(ty)?))),
                _ => Err(bad()),
            }
        }
        _ => Ok(None),
    }
}

pub(super) fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && s.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
}

/// A homogeneous boolean chain with static slot tests and at most one live field.
pub fn slot_condition(src: &str) -> Option<(Option<&str>, &'static str, Vec<&str>)> {
    if !src.contains("$slots.") {
        return None;
    }
    let op = if src.contains("||") {
        "||"
    } else if src.contains("&&") {
        "&&"
    } else {
        return None;
    };
    let mut field = None;
    let mut slots = Vec::new();
    for term in src.split(op).map(str::trim) {
        let bare = term
            .strip_prefix("!!")
            .or_else(|| term.strip_prefix('!'))
            .unwrap_or(term)
            .trim_start();
        if bare.strip_prefix("$slots.").is_some_and(ident) {
            slots.push(term);
        } else if ident(bare)
            && !matches!(bare, "true" | "false" | "null" | "undefined")
            && field.is_none()
        {
            field = Some(term);
        } else {
            return None;
        }
    }
    (!slots.is_empty()).then_some((field, op, slots))
}

pub(super) fn parse<'a>(arena: &'a Allocator, src: &'a str, at: usize) -> Result<Expression<'a>> {
    oxc_parser::Parser::new(arena, src, SourceType::mjs())
        .parse_expression()
        .map_err(|_| Error::new(at, "Expected one JavaScript expression"))
}

pub(super) fn surface_binding(a: &Attribute, setup: &Setup) -> Result<String> {
    // Never evaluate a native factory on every layout update.
    let arena = Allocator::default();
    let expr = parse(&arena, a.value.trim(), a.byte)?;
    surface_value(&expr, setup, a.byte)
}

fn surface_value(expr: &Expression<'_>, setup: &Setup, at: usize) -> Result<String> {
    match expr {
        Expression::Identifier(id)
            if setup.constants.contains(id.name.as_str())
                && !setup.interface.properties.contains_key(id.name.as_str()) =>
        {
            Ok(id.name.to_string())
        }
        Expression::NullLiteral(_) => Ok("null".into()),
        Expression::ConditionalExpression(c) => {
            if let Expression::Identifier(flag) = &c.test
                && setup
                    .interface
                    .properties
                    .get(flag.name.as_str())
                    .is_some_and(|p| p.ty == ValueType::Bool && p.access != Access::Input)
            {
                let yes = surface_value(&c.consequent, setup, at)?;
                let no = surface_value(&c.alternate, setup, at)?;
                Ok(format!("({}.value ? {yes} : {no})", flag.name))
            } else {
                Err(Error::new(at, "Select surfaces with a boolean ref"))
            }
        }
        _ => Err(Error::new(
            at,
            "Bind a named SurfaceSource created once in setup",
        )),
    }
}

struct RowScope {
    // Row-dependent expressions share one projection for this keyed loop.
    columns: std::cell::RefCell<Vec<String>>,
    item: String,
    source: String,
    key: String,
}

struct Rewrite<'s> {
    setup: &'s Setup,
    src: &'s str,
    at: usize,
    edits: Vec<(usize, usize, String)>,
    error: Option<Error>,
    event: bool,
    row: Option<&'s RowScope>,
    uses_row: bool,
}
impl<'a> Visit<'a> for Rewrite<'_> {
    fn visit_identifier_reference(&mut self, node: &IdentifierReference<'a>) {
        let key = node.name.as_str();
        if self.row.is_some_and(|row| row.item == key) {
            self.uses_row = true;
            return;
        }
        let start = node.span.start as usize;
        let end = node.span.end as usize;
        let value = if let Some(p) = self.setup.interface.properties.get(key) {
            if p.access == Access::Input
                && let Some(obj) = &self.setup.props_name
            {
                format!("{obj}.{key}")
            } else if self.setup.ids.contains(key) || self.src[end..].starts_with(".value") {
                return;
            } else {
                format!("{key}.value")
            }
        } else if self.setup.template_refs.contains_key(key) {
            format!("{key}.value")
        } else if self.setup.functions.contains_key(key)
            || self.setup.props_name.as_deref() == Some(key)
            || self.setup.emitter.as_deref() == Some(key)
            || matches!(
                key,
                "Math"
                    | "Number"
                    | "String"
                    | "Boolean"
                    | "JSON"
                    | "Array"
                    | "Object"
                    | "undefined"
                    | "NaN"
                    | "Infinity"
            )
            || self.event && key == "$event"
        {
            return;
        } else {
            self.error = Some(Error::new(
                self.at,
                format!("Unknown template identifier {key}"),
            ));
            return;
        };
        self.edits.push((start, end, value));
    }
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {
        self.error = Some(Error::new(self.at, "Declare closures in script setup"))
    }
    fn visit_assignment_expression(&mut self, n: &AssignmentExpression<'a>) {
        if !self.event {
            self.error = Some(Error::new(self.at, "Assignments require an event handler"))
        } else {
            oxc_ast_visit::walk::walk_assignment_expression(self, n)
        }
    }
    fn visit_update_expression(&mut self, n: &UpdateExpression<'a>) {
        if !self.event {
            self.error = Some(Error::new(self.at, "Updates require an event handler"))
        } else {
            oxc_ast_visit::walk::walk_update_expression(self, n)
        }
    }
}
// The native adapter reserves both editor and choice payloads for delegation.
// Strip the inactive slots before forwarding the shared event snapshot.
fn script_listener_unpack(fields: &[(&str, ruvue_view::Type)]) -> String {
    use ruvue_view::event_binding::{CHOICE_FIELDS, EDITOR_INPUT};
    let choice_slots = CHOICE_FIELDS.len() + 1; // trailing target.type
    if fields == EDITOR_INPUT {
        let flag = EDITOR_INPUT.len();
        let start = flag + 1;
        let target_type = start + CHOICE_FIELDS.len();
        let padding = flag - 1; // plain input retains only target.value
        format!(
            "if(args[{target_type}])args.splice(0,{start});else{{args.splice({start},{choice_slots});if(!args.splice({flag},1)[0])args.splice(1,{padding});}}"
        )
    } else if matches!(fields, [("target.value", _)]) {
        format!("if(args[{choice_slots}])args.shift();else args.splice(1,{choice_slots});")
    } else {
        String::new()
    }
}

fn listener_properties(kind: &str, interface: &str, fields: &[(&str, ruvue_view::Type)]) -> String {
    let mut properties = fields
        .iter()
        .enumerate()
        .map(|(i, (field, _))| {
            if interface == "DragEvent" && *field == "dataTransfer" {
                "dataTransfer:true".into()
            } else if interface == "DragEvent" && field.starts_with("dataTransfer.") {
                String::new()
            } else if matches!(*field, "relatedTarget.id" | "source.id") {
                let name = field.trim_end_matches(".id");
                format!("{name}:args[{i}]==null?null:{{id:args[{i}]}}")
            } else {
                format!("{field}:args[{i}]")
            }
        })
        .filter(|property| !property.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    if fields == ruvue_view::event_binding::EDITOR_INPUT {
        properties =
            "target:{value:args[0]},...(args.length>1?{inputType:args[1],isComposing:args[2],data:args[3]}:{})".into();
    } else if matches!(kind, "scroll" | "scrollend") {
        properties="target:{scrollLeft:args[0],scrollTop:args[1],id:args[2]},currentTarget:{scrollLeft:args[3],scrollTop:args[4],id:args[5]}".into();
    } else if interface == "TouchEvent" {
        // The scalar ABI exposes counts. Scripts receive one complete snapshot
        // including the mount identities of other active touch targets.
        properties = format!("__contacts:args[{}]", fields.len());
    } else if kind == "formdata" {
        properties = "formData:JSON.parse(args[0])".into();
    } else if kind == "submit" {
        properties = "submitter:args[0]==null?null:{id:args[0]}".into();
    } else if fields
        .first()
        .is_some_and(|(field, _)| *field == "target.id")
    {
        properties = "target:{id:args[0]}".into();
    }
    if fields.starts_with(&[
        ("clientX", ruvue_view::Type::F64),
        ("clientY", ruvue_view::Type::F64),
    ]) {
        properties.push_str(",x:args[0],y:args[1]");
    }
    properties
}

// Generate once per component. Decode by the actual dispatched type so a
// rebind cannot reinterpret an already queued event using the new name.
/// Programmatic listeners decode the same projected fields as v-on.
pub fn web_event_adapter() -> String {
    let mut setup = Setup::default();
    dynamic_event_helper(&mut setup);
    listener_code(
        &mut setup,
        "__rvCallPlatform",
        "__rvNotifyPlatform",
        "...__rvDynamicFields(type,args)",
        "",
    );
    setup.code
}
fn dynamic_event_helper(setup: &mut Setup) {
    if std::mem::replace(&mut setup.dynamic_event_helper, true) {
        return;
    }
    let mut groups = std::collections::BTreeMap::<String, Vec<&str>>::new();
    setup
        .code
        .push_str("\n;const __rvDynamicInterfaces={__proto__:null,");
    for spec in ruvue_web::events::ALL {
        // Keep the complete key set so environment listeners can distinguish
        // native producers from local, author-defined event names.
        let interface = if spec.name == "input" {
            "Event"
        } else {
            spec.interface
        };
        write!(setup.code, "{:?}:{:?},", spec.name, interface).unwrap();
    }
    setup.code.push_str("};");
    for spec in ruvue_web::events::ALL {
        let Some(fields) = ruvue_view::event_binding::native_fields(spec.name) else {
            continue;
        };
        let mut props = listener_properties(spec.name, spec.interface, fields);
        if spec.name == "click" {
            write!(
                props,
                ",...(typeof args[{}]==='boolean'?{{target:{{checked:args[{}],indeterminate:args[{}],value:args[{}],type:args[{}]}}}}:{{}})",
                fields.len(),
                fields.len(),
                fields.len() + 1,
                fields.len() + 2,
                fields.len() + 3
            )
            .unwrap();
        }
        if !props.is_empty() {
            groups.entry(props).or_default().push(spec.name);
        }
    }
    setup
        .code
        .push_str("\n;function __rvDynamicFields(type,args){switch(type){");
    for (props, names) in groups {
        for name in names {
            write!(setup.code, "case '{name}':").unwrap();
        }
        write!(setup.code, "return {{{props}}};").unwrap();
    }
    setup.code.push_str(
        r#"
        case 'search':case 'input':case 'change':
          if(type==='input' && args.length===4 && typeof args[0]!=='boolean')return {target:{value:args[0]},inputType:args[1],isComposing:args[2],data:args[3]};
          if(typeof args[0]==='boolean')return {target:{checked:args[0],indeterminate:args[1],value:args[2],type:args[3]}};
          if(typeof args[1]==='boolean')return {inputType:args[0],isComposing:args[1],data:args[2]};
          if(typeof args[0]==='string')return {target:{value:args[0]}};
    }return {}}
"#,
    );
}
// Control methods expire before returning to the component scheduler.
fn listener_code(setup: &mut Setup, symbol: &str, method: &str, properties: &str, interface: &str) {
    let count = ruvue_view::event_binding::COMMON.len();
    let interface = if interface.is_empty() {
        "(__rvDynamicInterfaces[type] || 'Event')".to_owned()
    } else {
        format!("{interface:?}")
    };
    writeln!(setup.code,r#"
;function {symbol}(id,...args){{
 if(args.length===1 && typeof args[0]==="object"){{
   __rvEventCore.eventState(args[0]).project?.(typeof __rvScopeDocument==="undefined"?undefined:__rvScopeDocument);
   return {method}.__rvRow ? {method}.__rvRow(id,args[0]) : {method}(args[0]);
 }}
 let [type,targetId,currentId,eventPhase,timeStamp,bubbles,cancelable,defaultPrevented,isTrusted,composed,pathJSON]=args.splice(-{count});
 return __rvInvokeListener({method},id,{{type,eventPhase,timeStamp,bubbles,cancelable,defaultPrevented,isTrusted,composed,{properties}}},targetId,currentId,pathJSON,{interface},typeof __rvScopeDocument==="undefined"?undefined:__rvScopeDocument);
}}"#).unwrap();
    setup.functions.insert(symbol.into(), vec![]);
}
struct SuppliedSlot {
    parameter: Option<String>,
    children: Vec<UiNode>,
    used: bool,
}
struct Pass<'s> {
    rust: Option<&'s mut rust::Module>,
    setup: &'s mut Setup,
    components: &'s mut dyn FnMut(&str) -> Option<std::rc::Rc<ComponentApi>>,
    lookup: &'s mut dyn FnMut(&str, &str) -> Option<ValueType>,
    serial: usize,
    ancestor_input: bool,
    outlets: Vec<BTreeMap<String, SuppliedSlot>>,
    styles: &'s mut Vec<StyleRule>,
}
impl Pass<'_> {
    // Native script adapters own their listener in the module setup closure.
    // Resolve the same syntax before selecting either static or dynamic fields.
    fn script_listener(&self, value: &str, at: usize) -> Option<(String, Vec<String>)> {
        let module = self.rust.as_deref()?.current();
        module.adapter.as_ref()?;
        let arena = Allocator::default();
        let expr = parse(&arena, value, at).ok()?;
        let name = match &expr {
            Expression::Identifier(id) => id.name.as_str(),
            Expression::CallExpression(call)
                if !call.optional
                    && call.type_arguments.is_none()
                    && matches!(call.arguments.as_slice(), [Argument::Identifier(id)] if id.name == "$event") =>
            {
                let Expression::Identifier(id) = &call.callee else {
                    return None;
                };
                id.name.as_str()
            }
            _ => return None,
        };
        let args = module.script_args.get(name)?;
        (args.len() == 1).then(|| (name.to_owned(), args.clone()))
    }

    // A slot exists per call site. Preserve simple presence tests for
    // component expansion instead of emitting a worker-side JS expression.
    fn condition(&mut self, src: &str, at: usize) -> Result<String> {
        let src = src.trim();
        if self.rust.is_some() {
            return self.expression(src, at, Some(ValueType::Bool));
        }
        if let Some((field, op, slots)) = slot_condition(src) {
            let tests = slots.join(&format!(" {op} "));
            return match field {
                Some(field) => {
                    let binding = self.expression(field, at, Some(ValueType::Bool))?;
                    Ok(format!("{binding} {op} {tests}"))
                }
                None => Ok(tests),
            };
        }
        let test = src
            .strip_prefix("!!")
            .or_else(|| src.strip_prefix('!'))
            .unwrap_or(src);
        if test.trim_start().strip_prefix("$slots.").is_some_and(ident) {
            return Ok(src.into());
        }
        self.expression(src, at, Some(ValueType::Bool))
    }
    fn expression(&mut self, src: &str, at: usize, kind: Option<ValueType>) -> Result<String> {
        self.scoped_expression(src, at, kind, None, false)
    }
    fn scoped_expression(
        &mut self,
        src: &str,
        at: usize,
        kind: Option<ValueType>,
        row: Option<&RowScope>,
        editor: bool,
    ) -> Result<String> {
        let src = src.trim();
        if let Some(module) = self.rust.as_deref_mut() {
            let Some(kind) = kind else {
                return module.handler(self.setup, src, &[], at);
            };
            let arena = Allocator::default();
            let expr = parse(&arena, src, at)?;
            let expr = module.expression(&expr, at, 0)?;
            return module.project(self.setup, expr, kind, at);
        }
        if ident(src) && !matches!(src, "true" | "false" | "null" | "undefined") {
            return Ok(src.into());
        }
        if kind.is_some()
            && src.split_once('.').is_some_and(|(a, b)| {
                ident(a)
                    && ident(b)
                    && !self.setup.template_refs.contains_key(a)
                    && !self.setup.interface.properties.contains_key(a)
            })
        {
            return Ok(src.into());
        }
        let arena = Allocator::default();
        let expr = parse(&arena, src, at)?;
        let mut rewrite = Rewrite {
            setup: self.setup,
            src,
            at,
            edits: vec![],
            error: None,
            event: kind.is_none(),
            row,
            uses_row: false,
        };
        rewrite.visit_expression(&expr);
        if let Some(err) = rewrite.error {
            return Err(err);
        }
        let row = row.filter(|_| rewrite.uses_row);
        let mut code = src.to_string();
        for (start, end, value) in rewrite.edits.into_iter().rev() {
            code.replace_range(start..end, &value)
        }
        self.serial += 1;
        let key = if row.is_some() {
            format!("__rvRowExpr{}", self.serial)
        } else {
            format!("__rvExpr{}", self.serial)
        };
        if self.setup.interface.properties.contains_key(&key)
            || self.setup.functions.contains_key(&key)
        {
            return Err(Error::new(at, "Reserved template binding name"));
        }
        if let Some(ty) = kind {
            let body = if ty == ValueType::Bool {
                format!("Boolean(({code}))")
            } else if matches!(ty, ValueType::Int | ValueType::Float) {
                format!("({code})")
            } else {
                format!("String(({code}) ?? '')")
            };
            if let Some(row) = row {
                row.columns.borrow_mut().push(format!("{key}:{body}"));
                return Ok(format!("{}.{key}", row.item));
            }
            self.setup.derived.insert(key.clone());
            self.setup.interface.properties.insert(
                key.clone(),
                Property {
                    ty,
                    access: Access::Computed,
                    required: false,
                },
            );
            writeln!(
                self.setup.code,
                "\n;const {key}=__rv.computed({key:?},()=>{body}{});",
                if editor { ",false,true" } else { "" }
            )
            .unwrap();
        } else {
            if let Some(RowScope {
                item,
                source,
                key: field,
                ..
            }) = row
            {
                // Native events carry a string key. Resolve the current object on
                // the worker so replaced rows retain their original field types.
                // Declared component events pass their payload separately.
                let source = self.row_source(source);
                let body = format!(
                    "(__rvKey,$event)=>{{for(const __rvRow of {source}){{if(String(__rvRow[{field:?}])===__rvKey)return (({item})=>({code}))(__rvRow);}}}}"
                );
                parse(&arena, &body, at)?;
                writeln!(
                    self.setup.code,
                    "\n;function {key}(id){{return {key}.__rvRow(id,id);}}\n{key}.__rvRow={body};"
                )
                .unwrap();
            } else {
                writeln!(
                    self.setup.code,
                    "\n;function {key}($event){{return ({code});}}"
                )
                .unwrap();
            }
            self.setup.functions.insert(key.clone(), vec![]);
        }
        Ok(key)
    }
}

fn css_key(name: &str) -> String {
    if name.starts_with("--") {
        return name.into();
    }
    let mut result = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            result.push('-')
        }
        result.push(c.to_ascii_lowercase());
    }
    if result == "background-color" {
        return "background".into();
    }
    result
}

fn literal_options(expr: &Expression<'_>, src: &str, guard: &str) -> Option<Vec<(String, String)>> {
    match expr {
        Expression::ParenthesizedExpression(e) => literal_options(&e.expression, src, guard),
        Expression::NullLiteral(_) => Some(vec![]),
        Expression::StringLiteral(s) => Some(vec![(s.value.as_str()?.into(), guard.into())]),
        Expression::NumericLiteral(n) => Some(vec![(n.value.to_string(), guard.into())]),
        Expression::ConditionalExpression(c) => {
            let test = c.test.span().source_text(src);
            let mut result =
                literal_options(&c.consequent, src, &format!("({guard}) && ({test})"))?;
            result.extend(literal_options(
                &c.alternate,
                src,
                &format!("({guard}) && !({test})"),
            )?);
            Some(result)
        }
        _ => None,
    }
}
// CSS lowering leaves terminal state and combinator markers on the compound.
// Neither belongs to the final class or attribute equality operand.
fn selector_subject(compound: &str) -> &str {
    let subject = compound.trim_end_matches('>');
    subject.split_once(':').map_or(subject, |(name, _)| name)
}
fn class_atoms<'a>(styles: &'a [StyleRule], scopes: Option<&[usize]>) -> BTreeSet<&'a str> {
    styles
        .iter()
        .filter(|r| {
            !r.default_rule
                && scopes.is_none_or(|scope| r.scope.is_none_or(|id| scope.contains(&id)))
        })
        .flat_map(|r| r.class.split_whitespace())
        .flat_map(|v| selector_subject(v).split('.'))
        .filter(|s| !s.starts_with(['!', '@']))
        .collect::<BTreeSet<_>>()
}
fn pairs(
    expr: &Expression<'_>,
    src: &str,
    at: usize,
    class: bool,
    styles: &[StyleRule],
    items: &mut BTreeMap<String, String>,
) -> Result<()> {
    let bad = || {
        Error::new(
            at,
            "Use class or style objects with static keys, or arrays of those objects",
        )
    };
    match expr {
        Expression::ConditionalExpression(choice) => {
            let test = choice.test.span().source_text(src);
            for (cond, expr) in [(true, &choice.consequent), (false, &choice.alternate)] {
                let mut branch = BTreeMap::new();
                pairs(expr, src, at, class, styles, &mut branch)?;
                for (key, code) in branch {
                    let guard = if cond {
                        format!("({test})")
                    } else {
                        format!("!({test})")
                    };
                    if !class {
                        let previous = items.remove(&key).unwrap_or_else(|| "null".into());
                        items.insert(key, format!("{guard} ? ({code}) : ({previous})"));
                        continue;
                    }
                    let previous = items.remove(&key).unwrap_or_else(|| "false".into());
                    items.insert(key, format!("({previous}) || ({guard} && ({code}))"));
                }
            }
        }
        Expression::ArrayExpression(array) => {
            for e in &array.elements {
                pairs(
                    e.as_expression().ok_or_else(bad)?,
                    src,
                    at,
                    class,
                    styles,
                    items,
                )?
            }
        }
        Expression::NullLiteral(_) => {}
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
            let path = expr.span().source_text(src);
            if class {
                for atom in class_atoms(styles, None) {
                    let previous = items.remove(atom).unwrap_or_else(|| "false".into());
                    items.insert(atom.into(),format!("({previous}) || String(({path}) ?? '').split(/\\s+/).includes({atom:?})"));
                }
            } else {
                items.insert("$css".into(), path.into());
            }
        }
        Expression::StringLiteral(s) if !class => {
            let styles = css::parse(
                &format!(".inline{{{}}}", s.value.as_str().ok_or_else(bad)?),
                at,
            )?;
            if styles.len() != 1 {
                return Err(bad());
            }
            for d in &styles[0].values {
                let priority = if d.important { " !important" } else { "" };
                items.insert(
                    css_key(&d.name),
                    format!("{:?}", format!("{}{priority}", d.source)),
                );
            }
        }
        Expression::StringLiteral(s) if class => {
            for key in s.value.as_str().ok_or_else(bad)?.split_whitespace() {
                items.insert(key.into(), "true".into());
            }
        }
        Expression::ObjectExpression(obj) => {
            let mut keys = BTreeSet::new();
            for p in &obj.properties {
                let ObjectPropertyKind::ObjectProperty(p) = p else {
                    return Err(bad());
                };
                let key = match &p.key {
                    PropertyKey::StaticIdentifier(id) => id.name.as_str(),
                    PropertyKey::StaticStringLiteral(s) => s.value.as_str().ok_or_else(bad)?,
                    _ => return Err(bad()),
                };
                if key.is_empty()
                    || !key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err(bad());
                }
                let key = if class { key.into() } else { css_key(key) };
                if !keys.insert(key.clone()) {
                    return Err(Error::new(at, format!("Duplicate binding key {key}")));
                }
                if !class
                    && matches!(
                        p.value,
                        Expression::BooleanLiteral(_)
                            | Expression::ArrayExpression(_)
                            | Expression::ObjectExpression(_)
                    )
                {
                    return Err(bad());
                }
                let code = p.value.span().source_text(src).to_owned();
                if class && let Some(prev) = items.get(&key) {
                    items.insert(key, format!("({prev}) || ({code})"));
                } else {
                    items.insert(key, code);
                }
            }
        }
        _ => return Err(bad()),
    }
    Ok(())
}

// Keep Rust class membership in the typed view plan, including when a
// string field occurs inside a class array or conditional branch.
struct NativeClasses<'a> {
    module: &'a rust::Module,
    styles: &'a [StyleRule],
    scopes: &'a [usize],
    attr: &'a Attribute,
    entries: BTreeMap<String, (ruvue_view::Expr, bool)>,
}

impl NativeClasses<'_> {
    // Slot availability is constant at a Rust component site. Resolve only
    // boolean constants, without evaluating dynamic fields or getters.
    fn static_test(test: &ruvue_view::Expr) -> Option<bool> {
        use ruvue_view::{Expr, Op, Scalar};
        match test {
            Expr::Const(Scalar::Bool(b)) => Some(*b),
            Expr::Not(x) => Some(!Self::static_test(x)?),
            Expr::Binary(Op::And, l, r) => Some(Self::static_test(l)? && Self::static_test(r)?),
            Expr::Binary(Op::Or, l, r) => Some(Self::static_test(l)? || Self::static_test(r)?),
            _ => None,
        }
    }

    fn collect(
        &mut self,
        expr: &Expression<'_>,
        guard: Option<ruvue_view::Expr>,
        depth: u8,
    ) -> Result<()> {
        use ruvue_view::{Expr, Op, Type};
        let at = self.attr.byte;
        if depth > 36 {
            return Err(Error::new(at, "Class expression nested too deeply"));
        }
        let guarded = |test: Expr| match &guard {
            Some(g) => Expr::Binary(Op::And, Box::new(g.clone()), Box::new(test)),
            None => test,
        };
        let mut add = |name: String, value: Expr, inferred: bool| {
            let value = guarded(value);
            let next = match self.entries.remove(&name) {
                Some((prev, implicit)) => (
                    Expr::Binary(Op::Or, Box::new(prev), Box::new(value)),
                    implicit && inferred,
                ),
                None => (value, inferred),
            };
            self.entries.insert(name, next);
        };
        match expr {
            Expression::ParenthesizedExpression(p) => {
                self.collect(&p.expression, guard, depth + 1)?
            }
            Expression::ArrayExpression(a) => {
                for item in &a.elements {
                    let child = item
                        .as_expression()
                        .ok_or_else(|| Error::new(at, "Expected a class array element"))?;
                    self.collect(child, guard.clone(), depth + 1)?;
                }
            }
            Expression::ConditionalExpression(c) => {
                let test = self.module.expression(&c.test, at, depth)?;
                self.module.check(&test, Type::Bool, at)?;
                self.collect(&c.consequent, Some(guarded(test.clone())), depth + 1)?;
                self.collect(
                    &c.alternate,
                    Some(guarded(Expr::Not(Box::new(test)))),
                    depth + 1,
                )?;
            }
            Expression::NullLiteral(_) => {}
            Expression::StringLiteral(_) | Expression::ObjectExpression(_) => {
                let mut pairs_map = BTreeMap::new();
                pairs(
                    expr,
                    &self.attr.value,
                    at,
                    true,
                    self.styles,
                    &mut pairs_map,
                )?;
                for (name, code) in pairs_map {
                    let test = self.module.parse_expr(&code, at)?;
                    self.module.check(&test, Type::Bool, at)?;
                    add(name, test, false);
                }
            }
            _ => {
                let value = self.module.expression(expr, at, depth)?;
                self.module.check(&value, Type::String, at)?;
                for atom in class_atoms(self.styles, Some(self.scopes)) {
                    add(
                        atom.into(),
                        Expr::HasClass(Box::new(value.clone()), atom.into()),
                        true,
                    );
                }
            }
        }
        Ok(())
    }
}

// Object keys are known at compile time, so the normal prop, event and
// class/style checks also apply to the object forms of v-bind and v-on.
fn native_attributes(n: &mut UiNode, rust: bool, setup: &mut Setup) -> Result<()> {
    if !n
        .attributes
        .iter()
        .any(|a| a.spelling == "v-on" || rust && matches!(a.spelling.as_str(), "v-bind" | "v-text"))
    {
        return Ok(());
    }
    for a in std::mem::take(&mut n.attributes) {
        if !rust && a.spelling != "v-on" {
            n.attributes.push(a);
            continue;
        }
        if a.spelling == "v-text" {
            if !matches!(
                n.tag.as_str(),
                "text"
                    | "button"
                    | "label"
                    | "span"
                    | "div"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
            ) || n.children.iter().any(|child| {
                child
                    .raw_text
                    .as_ref()
                    .is_none_or(|text| !text.trim().is_empty())
            }) {
                return Err(Error::new(
                    a.byte,
                    "v-text requires an empty text-bearing element",
                ));
            }
            let mut text = n.clone();
            text.tag.clear();
            text.source_tag.clear();
            text.attributes.clear();
            text.children.clear();
            text.root = false;
            text.flow = Flow::Always;
            text.byte = a.byte;
            text.raw_text = Some(format!("{{{{ {} }}}}", a.value));
            text.content = Some(Content::Interpolation(a.value));
            n.children = vec![text];
            continue;
        }
        if !matches!(a.spelling.as_str(), "v-bind" | "v-on") {
            n.attributes.push(a);
            continue;
        }
        let bad = || {
            Error::new(
                a.byte,
                "Expected an object literal with static property names",
            )
        };
        let arena = Allocator::default();
        let events = a.spelling == "v-on";
        let source = a.value.trim();
        let named = events && !rust && ident(source);
        let expression = if named {
            let body = setup.listener_objects.get(source).ok_or_else(|| {
                Error::new(
                    a.byte,
                    "v-on requires a const listener map with static keys",
                )
            })?;
            oxc_parser::Parser::new(&arena, body, SourceType::ts())
                .parse_expression()
                .map_err(|_| bad())?
        } else {
            parse(&arena, &a.value, a.byte)?
        };
        let Expression::ObjectExpression(obj) = expression else {
            return Err(bad());
        };
        let mut keys = std::collections::BTreeMap::new();
        for property in &obj.properties {
            let ObjectPropertyKind::ObjectProperty(p) = property else {
                return Err(bad());
            };
            let name = match &p.key {
                PropertyKey::StaticIdentifier(id) => id.name.as_str(),
                PropertyKey::StaticStringLiteral(s) => s.value.as_str().ok_or_else(bad)?,
                _ => return Err(bad()),
            };
            if name.is_empty()
                || !name.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') || events && b == b':'
                })
            {
                return Err(bad());
            }
            let role = if events {
                Role::Event
            } else {
                match name {
                    "class" => Role::Class,
                    "style" => Role::Style,
                    _ => Role::Binding,
                }
            };
            let attr = Attribute {
                name: name.into(),
                role,
                spelling: format!("{}{name}", if events { '@' } else { ':' }),
                value: if named {
                    let body = &setup.listener_objects[source];
                    let signature = match &p.value {
                        Expression::Identifier(id) => setup
                            .functions
                            .get(id.name.as_str())
                            .cloned()
                            .ok_or_else(|| Error::new(a.byte, "Unknown listener map method"))?,
                        Expression::ArrowFunctionExpression(f) => setup::params(&f.params, body),
                        Expression::FunctionExpression(f) => setup::params(&f.params, body),
                        _ => {
                            return Err(Error::new(
                                a.byte,
                                "Expected a callable listener map member",
                            ));
                        }
                    };
                    // The binding is constant, but its members can change between events.
                    let symbol = format!("__rvObjectListener{}", setup.functions.len());
                    writeln!(
                        setup.code,
                        "\n;function {symbol}(){{return (0,{source}[{name:?}])?.(...arguments)}}"
                    )
                    .unwrap();
                    setup.functions.insert(symbol.clone(), signature);
                    symbol
                } else {
                    match &p.value {
                        Expression::ArrowFunctionExpression(f)
                            if events
                                && f.body.as_expression().is_some()
                                && !f.r#async
                                && f.params.items.is_empty()
                                && f.params.rest.is_none() =>
                        {
                            f.body
                                .as_expression()
                                .unwrap()
                                .span()
                                .source_text(&a.value)
                                .into()
                        }
                        expr if events && !matches!(expr, Expression::Identifier(_)) => {
                            return Err(Error::new(
                                a.byte,
                                "v-on expects method references or zero-argument expression arrows",
                            ));
                        }
                        expr => expr.span().source_text(&a.value).into(),
                    }
                },
                byte: a.byte,
            };
            // Object literals keep insertion order but the last value wins.
            if events && let Some(&index) = keys.get(name) {
                n.attributes[index] = attr;
            } else {
                keys.insert(name, n.attributes.len());
                n.attributes.push(attr);
            }
        }
    }
    Ok(())
}

impl Pass<'_> {
    fn row_source(&self, source: &str) -> String {
        if let Some(obj) = &self.setup.props_name
            && self
                .setup
                .interface
                .properties
                .get(source)
                .is_some_and(|p| p.access == Access::Input)
        {
            return format!("{obj}.{source}");
        }
        format!("{source}.value")
    }

    fn is_text_control(n: &UiNode) -> bool {
        n.tag == "textarea"
            || n.tag == "input"
                && matches!(
                    n.attribute("type"),
                    None | Some("text" | "search" | "tel" | "url" | "email")
                )
    }
    fn visit(&mut self, n: &mut UiNode, outer: Option<&RowScope>) -> Result<()> {
        self.visit_projected(n, outer, None)
    }
    fn visit_projected(
        &mut self,
        n: &mut UiNode,
        outer: Option<&RowScope>,
        spread: Option<(usize, &mut Vec<Attribute>)>,
    ) -> Result<()> {
        if let Some(a) = n.attribute_node("v-model.lazy")
            && !Self::is_text_control(n)
        {
            return Err(Error::new(
                a.byte,
                "v-model.lazy requires a text input or textarea",
            ));
        }
        native_attributes(n, self.rust.is_some(), self.setup)?;
        let Some(m) = self.rust.as_deref_mut() else {
            return self.visit_inner(n, outer);
        };
        if let Some(attr) = n.attributes.iter().find(|a| {
            a.spelling != "v-model.lazy"
                && (a.role == Role::Model && a.spelling.contains('.')
                    || a.spelling.starts_with("v-model."))
        }) {
            return Err(Error::new(
                attr.byte,
                "Rust v-model modifiers are not supported. Use :value and @input on an editor",
            ));
        }
        let before = m.scope.clone();
        m.begin_loop(n, self.setup)?;
        if let Some(name) = m.current().imports.get(&n.tag) {
            let module = *m
                .current()
                .module_ids
                .get(name)
                .ok_or_else(|| Error::new(n.byte, "Recursive component import"))?;
            self.component(n, module, spread)?;
        } else {
            m.choice(n, self.setup)?;
            self.visit_inner(n, outer)?;
        }
        self.rust.as_deref_mut().unwrap().scope = before;
        Ok(())
    }
    fn component(
        &mut self,
        n: &mut UiNode,
        module: usize,
        spread: Option<(usize, &mut Vec<Attribute>)>,
    ) -> Result<()> {
        let m = self.rust.as_deref_mut().unwrap();
        let parent = m.scope.site;
        let mut ancestor = parent;
        while ancestor != 0 {
            if m.plan.sites[ancestor].module == module {
                return Err(Error::new(n.byte, "Recursive component template"));
            }
            ancestor = m.plan.sites[ancestor].parent;
        }
        if let Flow::If(condition) = &mut n.flow {
            let expr = m.parse_expr(condition, n.byte)?;
            let i = m.cursor();
            *condition = m.project(self.setup, expr, ValueType::Bool, n.byte)?;
            m.scope.guard = Some(i);
        }
        let forward = m.modules[module - 1].root_attributes(n);
        let site = m.site(n, self.setup, module, spread)?;
        let mut slots = BTreeMap::<String, Vec<UiNode>>::new();
        let mut parameters = BTreeMap::new();
        let mut locations = Vec::new();
        for node in std::mem::take(&mut n.children) {
            if node
                .raw_text
                .as_deref()
                .is_some_and(|s| s.trim().is_empty())
            {
                continue;
            }
            let named_slot = node
                .attributes
                .iter()
                .any(|attr| attr.spelling.starts_with('#') || attr.spelling.starts_with("v-slot:"));
            if node.tag == "template" && named_slot {
                // Slot presence belongs to the forwarding component, before
                // the child's slot table is constructed. It is static per site.
                if let Flow::If(test) = &node.flow {
                    let test = test.trim();
                    let bare = test
                        .strip_prefix("!!")
                        .or_else(|| test.strip_prefix('!'))
                        .unwrap_or(test);
                    let slot = bare
                        .trim()
                        .strip_prefix("$slots.")
                        .filter(|name| ident(name))
                        .ok_or_else(|| {
                            Error::new(
                                node.byte,
                                "Expected a slot presence condition on a named slot",
                            )
                        })?;
                    let present = m
                        .supplied
                        .get(&parent)
                        .is_some_and(|slots| slots.contains(slot));
                    if present == (test.starts_with('!') && !test.starts_with("!!")) {
                        continue;
                    }
                } else if !matches!(node.flow, Flow::Always) {
                    return Err(Error::new(
                        node.byte,
                        "Expected a static slot name without iteration",
                    ));
                }
                let mut attrs = node
                    .attributes
                    .iter()
                    .filter(|attr| attr.role != Role::Condition);
                let attr = attrs
                    .next()
                    .filter(|a| {
                        (a.value.is_empty()
                            || ident(a.value.trim())
                            || a.value.trim().starts_with('{'))
                            && attrs.next().is_none()
                    })
                    .ok_or_else(|| {
                        Error::new(
                            node.byte,
                            "Expected a static slot name with an optional identifier or { prop: alias }",
                        )
                    })?;
                let name = attr
                    .spelling
                    .strip_prefix('#')
                    .or_else(|| attr.spelling.strip_prefix("v-slot:"))
                    .ok_or_else(|| Error::new(node.byte, "Expected #name on slot template"))?;
                let byte = attr.byte;
                if !attr.value.is_empty() {
                    parameters.insert(name.to_owned(), attr.value.trim().to_owned());
                }
                locations.push((name.to_owned(), byte));
                if slots.insert(name.into(), node.children).is_some() {
                    return Err(Error::new(byte, "Duplicate named slot"));
                }
            } else {
                if !slots.contains_key("default") {
                    locations.push(("default".to_owned(), node.byte));
                }
                slots.entry("default".into()).or_default().push(node);
            }
        }
        m.supplied.insert(site, slots.keys().cloned().collect());
        self.outlets.push(
            slots
                .into_iter()
                .map(|(name, children)| {
                    (
                        name.clone(),
                        SuppliedSlot {
                            parameter: parameters.remove(&name),
                            children,
                            used: false,
                        },
                    )
                })
                .collect(),
        );
        m.scope.site = site;
        m.scope.hosts.push(site);
        let child = &m.modules[module - 1];
        let file = child.path.clone();
        let mut root = child.template.clone().unwrap();
        if root.tag == "window" {
            return Err(Error::new(n.byte, "Expected an element at component root"));
        }
        root.scopes.extend(n.scopes.iter().copied());
        // Fallthrough listeners are lowered in caller scope after visiting the
        // child. Its editors must already route model writes at the target.
        let inherited = self.ancestor_input;
        self.ancestor_input |= forward.iter().any(|a| {
            a.role == Role::Event
                && (a.name.starts_with('[')
                    || ruvue_view::event_binding::editor_input_listener(&a.name))
        });
        // A bare default outlet has a component scope but no host element.
        // Expand in the caller's lexical scope with the provider still on hosts.
        if root.tag == "slot" {
            if !root.attributes.is_empty() || !root.children.is_empty() {
                return Err(Error::new(
                    n.byte,
                    "Expected a bare default slot at component root",
                ));
            }
            let mut fragment = root.clone();
            fragment.children.push(root);
            self.children(&mut fragment, None)?;
            if fragment.children.len() == 1 {
                root = fragment.children.pop().unwrap();
                root.scopes.extend(n.scopes.iter().copied());
            } else {
                if !forward.is_empty() || !matches!(n.flow, Flow::Always) {
                    return Err(Error::new(
                        n.byte,
                        "A multi-root provider cannot inherit attributes, listeners or structural directives",
                    ));
                }
                // This marker is consumed immediately by children(), before lowering.
                fragment.tag = "#provider-fragment".into();
                root = fragment;
            }
        } else {
            self.visit(&mut root, None).map_err(|mut e| {
                if e.file.is_none() {
                    e.file = Some(file)
                }
                e
            })?;
        }
        self.ancestor_input = inherited;
        for (name, byte) in locations {
            if self.outlets[site].get(&name).is_some_and(|slot| !slot.used) {
                return Err(Error::new(byte, format!("Unknown slot {name}")));
            }
        }
        if !matches!(n.flow, Flow::Always) {
            if !matches!(root.flow, Flow::Always) {
                return Err(Error::new(
                    n.byte,
                    "Wrap a conditional or repeated component root in a container",
                ));
            }
            root.flow = n.flow.clone();
        }
        root.attributes.extend(
            n.attributes
                .iter()
                .filter(|a| a.spelling == ":key" && matches!(n.flow, Flow::For { .. }))
                .cloned(),
        );
        if !forward.is_empty() {
            // The root is now a concrete element, even for a chain of wrappers.
            // Lower only the caller's attributes, in its lexical and row scope.
            self.rust.as_deref_mut().unwrap().scope.site = parent;
            n.tag.clone_from(&root.tag);
            n.source_tag.clone_from(&root.source_tag);
            n.imported = false;
            n.flow = Flow::Always;
            n.attributes = forward;
            self.visit_inner(n, None)?;
            for mut a in std::mem::take(&mut n.attributes) {
                if a.spelling.starts_with("$inline") {
                    // The caller's inline declarations follow the child's.
                    let mut rule = self
                        .styles
                        .iter()
                        .find(|r| r.class == a.value)
                        .ok_or_else(|| Error::new(a.byte, "Missing inline style"))?
                        .clone();
                    a.value = format!("!rvBound{}", self.styles.len());
                    rule.class.clone_from(&a.value);
                    self.styles.push(rule);
                } else if matches!(a.role, Role::Event | Role::NativeListener) {
                    // DOM listeners are ordered registrations. The component's
                    // own listener precedes fallthrough in the same phase.
                    let native = |attr: &Attribute| {
                        attr.role == Role::NativeListener
                            || (attr.name != "click"
                                && ruvue_view::event_binding::native_fields(&attr.name).is_some())
                    };
                    if root.attributes.iter().any(|inner| {
                        matches!(inner.role, Role::Event | Role::NativeListener)
                            && !(native(&a) && native(inner))
                            && inner.name == a.name
                    }) {
                        return Err(Error::new(
                            a.byte,
                            format!(
                                "Root already handles @{}. Declare an Emit event on the component",
                                a.name
                            ),
                        ));
                    }
                } else if matches!(a.role, Role::Literal | Role::Binding)
                    && !matches!(a.name.as_str(), "class" | "v-show")
                {
                    root.attributes.retain(|inner| {
                        !matches!(inner.role, Role::Literal | Role::Binding) || inner.name != a.name
                    });
                }
                root.attributes.push(a);
            }
        }
        root.component_sites.insert(0, site);
        *n = root;
        Ok(())
    }
    fn children(&mut self, n: &mut UiNode, row: Option<&RowScope>) -> Result<()> {
        let mut children = vec![];
        for mut child in std::mem::take(&mut n.children) {
            if child.tag == "slot"
                && let Some(m) = self.rust.as_deref_mut()
            {
                let site = m.scope.site;
                if site == 0 {
                    return Err(Error::new(child.byte, "No parent to supply slot"));
                }
                let mut props: Vec<_> = child
                    .attributes
                    .iter()
                    .filter(|a| a.spelling != "name")
                    .cloned()
                    .collect();
                if let Some(a) = props.iter().find(|a| {
                    !matches!(a.role, Role::Event | Role::Binding | Role::Literal)
                        || a.name.starts_with('[')
                        || a.name == "name"
                }) {
                    return Err(Error::new(a.byte, "Expected a static slot property name"));
                }
                let mut data = false;
                let mut spread = false;
                let mut following_events = Vec::new();
                let key = child.attribute("name").unwrap_or("default");
                let mut fallback = Vec::new();
                if let Some(supplied) = self.outlets[site].get_mut(key) {
                    // Each outlet projects a fresh subtree, including mutually exclusive branches.
                    supplied.used = true;
                    m.scope.site = m.plan.sites[site].parent;
                    fallback = std::mem::replace(&mut child.children, supplied.children.clone());
                    if let Some(parameter) = supplied.parameter.as_deref()
                        && parameter.starts_with('{')
                    {
                        let caller = m.scope.site;
                        m.scope.site = site;
                        let values = m.slot_bindings(parameter, &props, child.byte);
                        m.scope.site = caller;
                        m.scope.slot_data.push((caller, values?));
                        data = true;
                    } else if let Some(parameter) = &supplied.parameter {
                        child
                            .children
                            .retain(|n| !n.raw_text.as_ref().is_some_and(|s| s.trim().is_empty()));
                        let [target] = child.children.as_mut_slice() else {
                            return Err(Error::new(
                                child.byte,
                                "Expected one element for a scoped slot binding",
                            ));
                        };
                        if let Some(index) = target
                            .attributes
                            .iter()
                            .position(|a| a.spelling == "v-bind" && a.value.trim() == parameter)
                        {
                            following_events.extend(
                                target.attributes[index + 1..]
                                    .iter()
                                    .filter(|a| a.role == Role::Event)
                                    .map(|a| a.byte),
                            );
                            target.attributes.remove(index);
                            spread = true;
                        } else {
                            return Err(Error::new(
                                child.byte,
                                "Bind the slot parameter explicitly using v-bind on its root",
                            ));
                        }
                    }
                }
                // Forwarded outlets are themselves children of the caller.
                // Expand them in that scope without inserting a layout wrapper.
                let expanded = if spread {
                    self.visit_projected(&mut child.children[0], row, Some((site, &mut props)))
                } else {
                    self.children(&mut child, row)
                };
                let scope = &mut self.rust.as_deref_mut().unwrap().scope;
                scope.site = site;
                if data {
                    scope.slot_data.pop();
                }
                expanded?;
                if spread && !props.is_empty() {
                    let [target] = child.children.as_mut_slice() else {
                        return Err(Error::new(
                            child.byte,
                            "Expected a single projected element",
                        ));
                    };
                    // Resolve outlet expressions in the provider scope. The projected
                    // subtree has already been compiled in its caller's scope.
                    child.attributes = props;
                    child.tag.clone_from(&target.tag);
                    let mut projected = std::mem::take(&mut child.children);
                    self.visit_inner(&mut child, row)?;
                    let root = &mut projected[0];
                    // A component's own handlers precede fallthrough. Among caller
                    // listeners, preserve the lexical position of the spread.
                    let at = following_events
                        .iter()
                        .filter_map(|byte| {
                            root.attributes.iter().rposition(|a| {
                                matches!(a.role, Role::NativeListener | Role::Event)
                                    && a.byte == *byte
                            })
                        })
                        .min()
                        .unwrap_or(root.attributes.len());
                    for a in &child.attributes {
                        if matches!(a.role, Role::Literal | Role::Binding)
                            && root.attributes.iter().any(|i| i.name == a.name)
                        {
                            return Err(Error::new(a.byte, "Conflicting scoped slot binding"));
                        }
                    }
                    root.attributes
                        .splice(at..at, std::mem::take(&mut child.attributes));
                    child.children = projected;
                }
                // A declared forwarding slot exists even if it yields no
                // children. Only then evaluate the outlet fallback in its owner.
                if !fallback.is_empty() && child.children.is_empty() {
                    child.children = fallback;
                    self.children(&mut child, row)?;
                }
                children.extend(child.children);
            } else {
                self.visit(&mut child, row)?;
                if child.tag == "#provider-fragment" {
                    children.extend(child.children);
                } else {
                    children.push(child);
                }
            }
        }
        n.children = children;
        Ok(())
    }
    fn visit_inner(&mut self, n: &mut UiNode, outer: Option<&RowScope>) -> Result<()> {
        let local = match &n.flow {
            Flow::For { item, source, .. } if ident(item) && ident(source) => n
                .attributes
                .iter()
                .find(|a| a.role == Role::Binding && a.name == "key")
                .and_then(|a| a.value.trim().split_once('.'))
                .filter(|(alias, field)| *alias == item && ident(field))
                .map(|(_, field)| RowScope {
                    columns: Default::default(),
                    item: item.clone(),
                    source: source.clone(),
                    key: field.into(),
                }),
            _ => None,
        };
        let row = local.as_ref().or(outer);
        if let Some(module) = self.rust.as_deref_mut() {
            if let Some(text) = n
                .raw_text
                .as_deref()
                .map(str::trim)
                .filter(|s| s.contains("{{"))
            {
                let mut tail = text;
                let mut parts = Vec::new();
                while let Some((prefix, rest)) = tail.split_once("{{") {
                    let at = n.byte + text.len() - rest.len();
                    let (expr, next) = rest
                        .split_once("}}")
                        .ok_or_else(|| Error::new(at, "Unclosed interpolation"))?;
                    if !prefix.is_empty() {
                        parts.push(ruvue_view::Expr::Const(ruvue_view::Scalar::String(
                            prefix.to_owned(),
                        )))
                    }
                    let arena = Allocator::default();
                    let expr = parse(&arena, expr, at)?;
                    parts.push(module.expression(&expr, at, 0)?);
                    tail = next;
                }
                if !tail.is_empty() {
                    parts.push(ruvue_view::Expr::Const(ruvue_view::Scalar::String(
                        tail.to_owned(),
                    )))
                }
                n.content = Some(Content::Interpolation(module.project(
                    self.setup,
                    ruvue_view::Expr::Text(parts),
                    ValueType::String,
                    n.byte,
                )?));
            }
            if n.attributes
                .iter()
                .any(|a| matches!(a.role, Role::Reference | Role::Translation))
            {
                return Err(Error::new(
                    n.byte,
                    "Unsupported Rust ref or translation directive",
                ));
            }
        } else {
            if let Some(text) = n.raw_text.as_deref().map(str::trim)
                && text.contains("{{")
                && (!text.starts_with("{{")
                    || !text.ends_with("}}")
                    || text.matches("{{").count() > 1)
            {
                let mut tail = text;
                let mut parts = vec![];
                while let Some((prefix, rest)) = tail.split_once("{{") {
                    let (expr, after) = rest
                        .split_once("}}")
                        .ok_or_else(|| Error::new(n.byte, "Unclosed interpolation"))?;
                    parts.push(format!("{prefix:?}+String(({}) ?? '')", expr.trim()));
                    tail = after;
                }
                parts.push(format!("{tail:?}"));
                n.content = Some(Content::Interpolation(parts.join("+")));
            }
            if let Some(Content::Interpolation(value)) = &mut n.content {
                *value = self.expression(value, n.byte, Some(ValueType::String))?;
            }
        }
        let outer_guard = self.rust.as_ref().and_then(|m| m.scope.guard);
        if self.rust.is_some() {
            // Lower the condition before all other bindings on this node.
            n.attributes.sort_by_key(|a| a.role != Role::Condition);
        }
        let spin = n.tag == "input"
            && n.attributes
                .iter()
                .any(|a| a.name == "role" && a.value == "spinbutton");
        let numeric_role = spin
            || n.attributes
                .iter()
                .any(|a| a.name == "role" && a.value == "progressbar");
        let controlled_editor = n.attributes.iter().any(|a| {
            a.role == Role::Event && ruvue_view::event_binding::editor_input_listener(&a.name)
        });
        // An optional ARIA state on a list may be absent. Other components
        // retain their normal boolean binding, including toolbar.disabled.
        let button_roles = n.tag == "button"
            && n.attributes
                .iter()
                .any(|a| a.name == "role" && a.role == Role::Binding);
        let tree_item = n.tag == "div"
            && n.attributes
                .iter()
                .any(|a| a.name == "role" && a.role == Role::Literal && a.value == "treeitem");
        let composite_list = n.tag == "div"
            && n.attributes.iter().any(|a| {
                a.name == "role"
                    && matches!(
                        a.value.as_str(),
                        "listbox" | "option" | "menu" | "menuitemcheckbox"
                    )
                    || matches!(
                        a.name.as_str(),
                        "aria-activedescendant" | "aria-selected" | "aria-multiselectable"
                    )
                    || a.name == "aria-checked"
                        && n.attributes
                            .iter()
                            .any(|r| r.name == "role" && r.role == Role::Binding)
            });
        let tab = n
            .attributes
            .iter()
            .any(|a| a.name == "role" && a.value == "tab");
        let checkbox = n
            .attributes
            .iter()
            .any(|a| a.name == "role" && a.value == "checkbox");
        let mut extra = Vec::new();
        let mut attrs = BTreeSet::new();
        // Keep component emits separate from listeners on the concrete root.
        let lazy_editor = n.attribute_node("v-model.lazy").is_some();
        let mut model_listener = None;
        let range_input = n.source_tag == "input" && n.attribute("type") == Some("range");
        let choice_input =
            n.source_tag == "input" && matches!(n.attribute("type"), Some("checkbox" | "radio"));
        let text_control = Self::is_text_control(n);
        let routed_model = text_control
            && n.attribute_node("v-model").is_some()
            && (self.ancestor_input
                || n.attributes.iter().any(|a| {
                    a.role == Role::Event
                        && (a.name.starts_with('[') || a.name.split('.').next() == Some("input"))
                }));
        // Delegation is independent of the current subtree. Component roots,
        // slots and conditional children can introduce controls after parsing.
        let editor_path = !text_control
            && !choice_input
            && !range_input
            && !matches!(n.source_tag.as_str(), "select" | "switch");
        if n.tag == "img"
            && let Some(module) = self.rust.as_deref()
            && let Some(src) = n
                .attributes
                .iter()
                .find(|a| a.role == Role::Binding && a.name == "src")
            && let Some(origin) = module.image_origin(src.value.trim())
        {
            n.origin = Some(origin);
        }
        let select_path = n.source_tag == "select" || range_input;
        let imported = n.imported;
        if !imported
            && n.source_tag == "switch"
            && let Some(listener) = n
                .attributes
                .iter()
                .find(|a| a.role == Role::Event && a.name.split('.').next() == Some("change"))
        {
            return Err(Error::new(
                listener.byte,
                "Use <input type=\"checkbox\" role=\"switch\"> for change events and read event.target.checked",
            ));
        }
        let dom_click = !imported && n.source_tag != "switch";
        let api = if imported
            && self.rust.is_none()
            && n.attributes
                .iter()
                .any(|a| matches!(a.role, Role::Event | Role::Binding))
        {
            (self.components)(&n.tag)
        } else {
            None
        };
        // A literal or omitted string prop is fixed at this component site.
        // Do not propagate unreachable direction variants into descendant styles.
        if !imported
            && let Some(module) = self.rust.as_deref()
            && n.attributes.iter().filter(|a| a.name == "dir").count() == 1
            && let Some(i) = n
                .attributes
                .iter()
                .position(|a| a.role == Role::Binding && a.name == "dir")
            && let Some(value) = module.string_prop_literal(n.attributes[i].value.trim())
        {
            if value.eq_ignore_ascii_case("rtl") || value.eq_ignore_ascii_case("ltr") {
                let attr = &mut n.attributes[i];
                attr.role = Role::Literal;
                attr.spelling = "dir".into();
                attr.value = value.into();
            } else {
                n.attributes.remove(i);
            }
        }
        let mut keyboard = BTreeSet::new();
        for a in &mut n.attributes {
            // The backend can keep the original CSS literal beside its
            // lowered host property. It is not a second template binding.
            if matches!(a.role, Role::Selector | Role::SelectorBool) {
                continue;
            }
            if a.name == "aria-label" && matches!(a.role, Role::Literal | Role::Binding) {
                a.name = "accessible-label".into();
                a.spelling = if a.role == Role::Binding {
                    ":accessible-label"
                } else {
                    "accessible-label"
                }
                .into();
            }
            // Model assignments are synthesized before template validation.
            // They do not occupy an authored listener's attribute slot.
            if a.role == Role::DefaultAction
                || a.role == Role::Event
                    && a.name == "input"
                    && self.rust.as_deref().is_some_and(|m| {
                        m.plan
                            .events
                            .get(&a.value)
                            .is_some_and(|e| e.assign.is_some())
                    })
            {
                continue;
            }
            let id = if a.name == "accessible-label" {
                "accessible-label"
            } else {
                &a.spelling
            };
            if !attrs.insert(id.to_string()) {
                return Err(Error::new(a.byte, format!("Duplicate attribute {id}")));
            }
            match a.role {
                Role::Binding if !imported && a.name == "dir" => {
                    let mut fields = vec![];
                    for value in ["ltr", "rtl"] {
                        let field =
                            self.condition(&format!("({}) === {value:?}", a.value), a.byte)?;
                        fields.push(format!("@[dir={value}]:{field}"));
                    }
                    a.role = Role::Class;
                    a.name = "class".into();
                    a.value = format!("{{{}}}", fields.join(","));
                }
                Role::Binding
                    if a.name.starts_with("data-")
                        && !api.as_ref().is_some_and(|api| {
                            api.props.contains_key(&a.name) || api.models.contains_key(&a.name)
                        }) =>
                {
                    // Project only equality selectors that occur in this component.
                    // Reuse the existing live boolean variants and their inherited tokens.
                    let prefix = format!("@[{}=", a.name);
                    let candidates: BTreeSet<String> = self
                        .styles
                        .iter()
                        .filter(|r| r.scope.is_none_or(|id| n.scopes.contains(&id)))
                        .flat_map(|r| r.class.split_whitespace())
                        .flat_map(|compound| {
                            selector_subject(compound).split(['.', ',', '(', ')', '&'])
                        })
                        .filter(|atom| atom.starts_with(&prefix) && atom.ends_with(']'))
                        .map(str::to_owned)
                        .collect();
                    if candidates.is_empty() {
                        // A data attribute can be consumed solely by delegated listeners.
                        a.value = self.scoped_expression(
                            &a.value,
                            a.byte,
                            Some(ValueType::String),
                            row,
                            false,
                        )?;
                        continue;
                    }
                    let mut fields = vec![];
                    for atom in candidates {
                        let value = &atom[prefix.len()..atom.len() - 1];
                        if self
                            .rust
                            .as_deref()
                            .and_then(|m| m.string_prop_literal(a.value.trim()))
                            .is_some_and(|v| v != value)
                        {
                            continue;
                        }
                        let field =
                            self.condition(&format!("({}) === {value:?}", a.value), a.byte)?;
                        fields.push(format!("{atom}:{field}"));
                    }
                    a.role = Role::Class;
                    a.name = "class".into();
                    a.value = format!("{{{}}}", fields.join(","));
                }
                Role::Class | Role::Style => {
                    let class = a.role == Role::Class;
                    let mut entries = BTreeMap::new();
                    let arena = Allocator::default();
                    let expr = parse(&arena, &a.value, a.byte)?;
                    if class && let Some(m) = self.rust.as_deref_mut() {
                        let mut classes = NativeClasses {
                            module: m,
                            styles: self.styles,
                            scopes: &n.scopes,
                            attr: a,
                            entries: BTreeMap::new(),
                        };
                        classes.collect(&expr, None, 0)?;
                        let mut explicit = Vec::new();
                        let mut inferred = Vec::new();
                        for (atom, (test, implicit)) in classes.entries {
                            if let Some(enabled) = NativeClasses::static_test(&test) {
                                if !enabled {
                                    continue;
                                }
                                let mut literal = a.clone();
                                literal.role = Role::Literal;
                                literal.value = atom;
                                extra.push(literal);
                                continue;
                            }
                            let field = m.project(self.setup, test, ValueType::Bool, a.byte)?;
                            let bindings = if implicit {
                                &mut inferred
                            } else {
                                &mut explicit
                            };
                            bindings.push(format!("{atom}:{field}"));
                        }
                        if !inferred.is_empty() {
                            let mut tokens = a.clone();
                            tokens.spelling = "$classTokens".into();
                            tokens.value = format!("{{{}}}", inferred.join(","));
                            extra.push(tokens);
                        }
                        a.value = format!("{{{}}}", explicit.join(","));
                        continue;
                    }
                    pairs(&expr, &a.value, a.byte, class, self.styles, &mut entries)?;
                    let mut fields = Vec::new();
                    for (key, src) in entries {
                        if class && src == "true" {
                            let mut attr = a.clone();
                            attr.name = "class".into();
                            attr.role = Role::Literal;
                            attr.value = key;
                            extra.push(attr);
                            continue;
                        }
                        if !class && src == "null" {
                            continue;
                        }
                        if !class
                            && key != "$css"
                            && let Some(options) =
                                literal_options(&parse(&arena, &src, a.byte)?, &src, "true")
                        {
                            for (value, test) in options {
                                if value.is_empty() {
                                    continue;
                                }
                                let value = if value.parse::<f32>().is_ok()
                                    && !matches!(
                                        key.as_str(),
                                        "opacity"
                                            | "font-weight"
                                            | "flex-grow"
                                            | "flex-shrink"
                                            | "z-index"
                                    )
                                    && !key.starts_with("--")
                                {
                                    format!("{value}px")
                                } else {
                                    value
                                };
                                let class = format!("!rvBound{}", self.styles.len());
                                let mut rules =
                                    css::parse(&format!(".bound{{{key}:{value}}}"), a.byte)?;
                                if rules.len() != 1 {
                                    return Err(Error::new(a.byte, "Invalid bound declaration"));
                                }
                                rules[0].class = class.clone();
                                self.styles.extend(rules);
                                let mut attr = a.clone();
                                attr.name = "class".into();
                                if test == "true" {
                                    attr.role = Role::Literal;
                                    attr.value = class;
                                } else {
                                    let field = self.condition(&test, a.byte)?;
                                    attr.role = Role::Class;
                                    attr.value = format!("{{{class}:{field}}}");
                                }
                                extra.push(attr);
                            }
                            continue;
                        }

                        let field = if class {
                            self.condition(&src, a.byte)?
                        } else {
                            self.expression(&src, a.byte, Some(ValueType::String))?
                        };
                        fields.push(format!("{key}:{field}"));
                    }
                    a.value = format!("{{{}}}", fields.join(","));
                }
                Role::Model if a.spelling == "v-model.lazy" || routed_model => {
                    let handler = if let Some(m) = self.rust.as_deref_mut() {
                        let h = m.lazy_assignment(self.setup, a)?;
                        a.value = m.model(self.setup, a, ruvue_view::Type::String)?;
                        h
                    } else {
                        if !ident(&a.value)
                            || !self.setup.interface.properties.contains_key(&a.value)
                        {
                            return Err(Error::new(a.byte, "Expected a writable text model"));
                        }
                        let h = format!("__rvTextModel{}", self.setup.functions.len());
                        writeln!(
                            self.setup.code,
                            ";function {h}(_row,text){{{}.value=text;}}",
                            a.value
                        )
                        .unwrap();
                        self.setup.functions.insert(h.clone(), vec![]);
                        h
                    };
                    let trigger = if lazy_editor { "change" } else { "input" };
                    model_listener = Some(Attribute {
                        role: Role::NativeListener,
                        name: trigger.into(),
                        value: handler,
                        spelling: format!("@{trigger}"),
                        byte: a.byte,
                    });
                }
                Role::Model if self.rust.is_some() => {
                    let ty = match n.tag.as_str() {
                        "input" | "textarea" | "select" => ruvue_view::Type::String,
                        "dialog" => ruvue_view::Type::Bool,
                        _ => return Err(Error::new(a.byte, "Unsupported Rust model target")),
                    };
                    a.value = self.rust.as_deref_mut().unwrap().model(self.setup, a, ty)?;
                }
                Role::Event => {
                    if let Some(rest) = a.name.strip_prefix('[') {
                        let (expr, suffix) = rest
                            .split_once(']')
                            .ok_or_else(|| Error::new(a.byte, "Unclosed event argument"))?;
                        if !ident(expr)
                            || !suffix.is_empty() && !suffix.starts_with('.')
                            || api.is_some()
                        {
                            return Err(Error::new(a.byte, "Expected a native event name binding"));
                        }
                        if ruvue_view::event_binding::dynamic_path(&a.name).is_none() {
                            return Err(Error::new(a.byte, "Invalid dynamic event modifiers"));
                        }
                        if self.rust.is_none()
                            && !self
                                .setup
                                .interface
                                .properties
                                .get(expr)
                                .is_some_and(|prop| prop.ty == ValueType::String)
                        {
                            return Err(Error::new(
                                a.byte,
                                "Expected a string field for the event name",
                            ));
                        }
                        let path = self.expression(expr, a.byte, Some(ValueType::String))?;
                        a.name = format!("[{path}]{suffix}");
                        a.role = Role::NativeListener;
                        if let Some(control) = control_action(&a.value, a.byte)? {
                            a.value = control;
                            continue;
                        }
                        let script_method = self.script_listener(&a.value, a.byte);
                        if let Some(m) = self.rust.as_deref_mut()
                            && script_method.is_none()
                        {
                            m.scope.native_fields = Some(&[]);
                            m.scope.common_event = true;
                            let handler = m.handler(self.setup, &a.value, &[], a.byte);
                            m.scope.common_event = false;
                            m.scope.native_fields = None;
                            a.value = handler?;
                        } else {
                            let adapted = script_method.is_some();
                            let (method, signature) = if let Some(pair) = script_method {
                                pair
                            } else {
                                let method =
                                    self.scoped_expression(&a.value, a.byte, None, row, false)?;
                                let signature = self
                                    .setup
                                    .functions
                                    .get(&method)
                                    .ok_or_else(|| Error::new(a.byte, "Unknown dynamic listener"))?
                                    .clone();
                                (method, signature)
                            };
                            if signature.len() > 1
                                || signature
                                    .first()
                                    .is_some_and(|ty| ty != "_" && ty != "Event")
                            {
                                return Err(Error::new(
                                    a.byte,
                                    "Dynamic listeners require a common Event",
                                ));
                            }
                            if let Some(control) = self.setup.event_controls.get(&method) {
                                a.value = control.clone();
                                continue;
                            }
                            let symbol =
                                format!("__rvDynamicListener{}", self.setup.functions.len());
                            let mut wrapper = Setup::default();
                            let dest = if adapted {
                                wrapper.dynamic_event_helper = self
                                    .rust
                                    .as_deref()
                                    .unwrap()
                                    .current()
                                    .adapter_dynamic_fields;
                                &mut wrapper
                            } else {
                                &mut *self.setup
                            };
                            dynamic_event_helper(dest);
                            listener_code(
                                dest,
                                &symbol,
                                &method,
                                "...__rvDynamicFields(type,args)",
                                "",
                            );
                            a.value = if adapted {
                                writeln!(wrapper.code, ";function {symbol}Dispatch(...args){{return {symbol}(null,...args)}}").unwrap();
                                self.rust.as_deref_mut().unwrap().adapter_listener(
                                    self.setup,
                                    wrapper,
                                    format!("{symbol}Dispatch"),
                                    None,
                                    false,
                                )
                            } else {
                                symbol
                            };
                        }
                        continue;
                    }
                    // A declared component emit has its own payload, even when the
                    // spelling is also a DOM event. Native fallthrough comes later.
                    if api
                        .as_ref()
                        .is_some_and(|api| api.emits.contains_key(a.emit_name()))
                    {
                        a.value = self.scoped_expression(&a.value, a.byte, None, row, false)?;
                        continue;
                    }
                    if let Some((key, pressed, _)) =
                        ruvue_view::event_binding::keyboard_filter(&a.name)
                        && !keyboard.insert((key, pressed))
                    {
                        return Err(Error::new(a.byte, "Duplicate normalized keyboard listener"));
                    }
                    if a.name.split('.').next() == Some("viewport") {
                        return Err(Error::new(
                            a.byte,
                            "@viewport is not an HTML event. Use @scroll, ResizeObserver and IntersectionObserver",
                        ));
                    }
                    if a.name.split('.').next() == Some("layout") {
                        return Err(Error::new(
                            a.byte,
                            "@layout is not an HTML event. Use ResizeObserver for sizes and getBoundingClientRect() for position",
                        ));
                    }
                    let ty = a.name.split('.').next().unwrap_or_default();
                    // Only named handlers on DOM nodes can introduce a custom event.
                    // Component listeners still require a declared event.
                    if (self.rust.is_some() || self.setup.functions.contains_key(&a.value))
                        && !imported
                        && ident(&a.value)
                        && ty != "dragcancel"
                        && ty.starts_with(|ch: char| ch.is_ascii_alphabetic())
                        && ty
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':'))
                        && ruvue_web::events::Kind::parse(ty).is_none()
                    {
                        a.name.insert_str(0, "$custom:");
                        a.role = Role::NativeListener;
                    }
                    let authored_click = a.name == "click" && dom_click;
                    let notification =
                        choice_input && ruvue_view::event_binding::choice_notification(&a.name);
                    let input_value = (editor_path
                        || text_control && (lazy_editor || routed_model || controlled_editor))
                        && a.name.split('.').next() == Some("input");
                    let commit = input_value
                        || select_path && ruvue_view::event_binding::choice_notification(&a.name)
                        || (editor_path || text_control)
                            && matches!(a.name.split('.').next(), Some("change" | "search"));
                    if (a.name != "click" || authored_click)
                        && let Some(fields) = ruvue_view::event_binding::native_fields(&a.name)
                            .or_else(|| {
                                input_value.then_some(ruvue_view::event_binding::EDITOR_INPUT)
                            })
                            .or_else(|| notification.then_some(&[][..]))
                            .or_else(|| {
                                commit.then_some(&[("target.value", ruvue_view::Type::String)][..])
                            })
                    {
                        if imported || authored_click || notification || commit {
                            a.role = Role::NativeListener;
                        }
                        use ruvue_view::event_binding::{Handler, lower};
                        let plan = lower(&format!("@{}", a.name), Handler::Any, a.byte)
                            .map_err(|d| Error::new(d.byte, d.reason))?;
                        if let Some(control) = control_action(&a.value, a.byte)? {
                            a.value = control;
                            continue;
                        }
                        if plan.kind.spec().interface == "DragEvent"
                            && let Some(action) = drag_action(&a.value, a.byte)?
                        {
                            a.value = action;
                            continue;
                        }
                        // Pointer capture must happen during dispatch, before the next native edge.
                        if plan.kind.spec().interface == "PointerEvent" {
                            let expr = a.value.trim().trim_end_matches(';').trim();
                            let call = expr.split_once('(').and_then(|(method, args)| {
                                (args.strip_suffix(')')?.trim() == "$event.pointerId")
                                    .then_some(method.trim_end())
                            });
                            match call {
                                Some("$event.currentTarget.setPointerCapture") => {
                                    a.value = "@setPointerCapture".into();
                                    continue;
                                }
                                Some("$event.currentTarget.releasePointerCapture") => {
                                    a.value = "@releasePointerCapture".into();
                                    continue;
                                }
                                _ => {}
                            }
                        }
                        let script_method = self.script_listener(&a.value, a.byte);
                        if let Some(m) = self.rust.as_deref_mut()
                            && script_method.is_none()
                        {
                            m.scope.checkbox_event =
                                notification || choice_input && plan.kind.spec().name == "click";
                            m.scope.common_event = true;
                            m.scope.native_fields = Some(fields);
                            m.scope.event_interface = Some(
                                if notification
                                    || select_path && plan.kind == ruvue_web::events::Kind::Input
                                {
                                    "Event"
                                } else {
                                    plan.kind.spec().interface
                                },
                            );
                            let registered = m.handler(self.setup, &a.value, &[], a.byte);
                            m.scope.event_interface = None;
                            m.scope.checkbox_event = false;
                            m.scope.common_event = false;
                            m.scope.native_fields = None;
                            a.value = registered?;
                        } else {
                            let adapted = script_method.is_some();
                            let (method, signature) = if let Some(pair) = script_method {
                                pair
                            } else {
                                let method =
                                    self.scoped_expression(&a.value, a.byte, None, row, false)?;
                                if !ident(&method) || !self.setup.functions.contains_key(&method) {
                                    return Err(Error::new(a.byte, "Unknown event listener"));
                                }
                                let signature = self.setup.functions[&method].clone();
                                (method, signature)
                            };
                            if signature.len() > 1
                                || signature.first().is_some_and(|ty| {
                                    ty != "_"
                                        && !ruvue_web::events::listener_accepts(
                                            plan.kind.spec().interface,
                                            ty,
                                        )
                                        && !(input_value
                                            && matches!(ty.as_str(), "InputEvent" | "UIEvent"))
                                })
                            {
                                return Err(Error::new(
                                    a.byte,
                                    format!("Expected {} listener", plan.kind.spec().interface),
                                ));
                            }
                            if let Some(control) = self.setup.event_controls.get(&method) {
                                a.value = control.clone();
                                continue;
                            }
                            let symbol =
                                format!("__rvNativeListener{}", self.setup.functions.len());
                            let spec = plan.kind.spec();
                            let mut wrapper = Setup::default();
                            let dest = if adapted {
                                wrapper.dynamic_event_helper = self
                                    .rust
                                    .as_deref()
                                    .unwrap()
                                    .current()
                                    .adapter_dynamic_fields;
                                &mut wrapper
                            } else {
                                &mut *self.setup
                            };
                            let mut properties =
                                listener_properties(spec.name, spec.interface, fields);
                            if editor_path && commit {
                                dynamic_event_helper(dest);
                                properties = "...__rvDynamicFields(type,args)".into();
                            } else if commit && !input_value {
                                properties = "target:{value:args[0]}".into();
                            }
                            if notification || plan.kind.spec().name == "click" {
                                if !properties.is_empty() {
                                    properties.push(',');
                                }
                                write!(
                                    properties,
                                    "...(args[{}]?{{target:{{checked:args[{}],indeterminate:args[{}],value:args[{}],type:args[{}]}}}}:{{}})",
                                    fields.len()+3,
                                    fields.len(),
                                    fields.len() + 1,fields.len()+2,fields.len()+3
                                )
                                .unwrap();
                            }
                            listener_code(
                                dest,
                                &symbol,
                                &method,
                                &properties,
                                if notification || select_path && spec.name == "input" {
                                    "Event"
                                } else {
                                    spec.interface
                                },
                            );
                            a.value = if adapted {
                                let unpack = script_listener_unpack(fields);
                                wrapper.code.push_str(&format!("\n;function {symbol}Dispatch(...args){{{unpack}return {symbol}(null,...args)}}\n"));
                                self.rust.as_deref_mut().unwrap().adapter_listener(
                                    self.setup,
                                    wrapper,
                                    format!("{symbol}Dispatch"),
                                    Some(fields),
                                    notification || spec.name == "click",
                                )
                            } else {
                                symbol
                            };
                        }
                        continue;
                    }
                    if let Some(m) = self.rust.as_deref_mut()
                        && a.name == "input"
                    {
                        if !a.value.contains('(') {
                            return Err(Error::new(
                                a.byte,
                                "Use an explicit call with $event.target.value",
                            ));
                        }
                        m.scope.native_fields = Some(&[("target.value", ruvue_view::Type::String)]);
                        let result = m.handler(self.setup, &a.value, &[], a.byte);
                        m.scope.common_event = false;
                        m.scope.native_fields = None;
                        a.value = result?;
                        continue;
                    }
                    if self.rust.is_some() && a.name == "change" {
                        return Err(Error::new(
                            a.byte,
                            "Rust handlers with event payloads are not supported yet",
                        ));
                    }
                    a.value = self.scoped_expression(&a.value, a.byte, None, row, false)?;
                }
                Role::Condition => {
                    if let Some(m) = self.rust.as_deref_mut() {
                        let index = m.cursor();
                        a.value = self.expression(&a.value, a.byte, Some(ValueType::Bool))?;
                        self.rust.as_deref_mut().unwrap().scope.guard = Some(index);
                    } else {
                        a.value = self.condition(&a.value, a.byte)?;
                    }
                    n.flow = Flow::If(a.value.clone());
                }
                Role::Literal if a.name == "v-show" => {
                    if n.root || n.tag == "dialog" {
                        return Err(Error::new(a.byte, "v-show requires a non-window view"));
                    }
                    a.role = Role::Binding;
                    a.value = self.expression(&a.value, a.byte, Some(ValueType::Bool))?;
                }
                Role::Binding
                    if matches!(
                        a.name.as_str(),
                        "tabindex" | "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                    ) && a.value.trim().parse::<f64>().is_ok_and(f64::is_finite) =>
                {
                    a.role = Role::Literal;
                    a.value = a.value.trim().to_string();
                    a.spelling = a.name.clone();
                }
                Role::Binding
                    if matches!(n.tag.as_str(), "input" | "textarea")
                        && a.name == "value"
                        && controlled_editor =>
                {
                    // Isolate tentative native edits from the caller's read-only source.
                    a.value = self.scoped_expression(
                        &format!("({})", a.value),
                        a.byte,
                        Some(ValueType::String),
                        None,
                        true,
                    )?;
                }
                Role::Binding
                    if matches!(n.tag.as_str(), "drawing" | "canvas") && a.name == "source" =>
                {
                    let module = self.rust.as_deref_mut().ok_or_else(|| {
                        Error::new(a.byte, "Graphics sources require a Rust component")
                    })?;
                    let arena = Allocator::default();
                    let expr = parse(&arena, a.value.trim(), a.byte)?;
                    let value = module.graphics_source(&n.tag, &expr, a.byte)?;
                    a.value = module.project(self.setup, value, ValueType::String, a.byte)?;
                }
                Role::Binding if n.tag == "surface" && a.name == "source" => {
                    let source = surface_binding(a, self.setup)?;
                    self.serial += 1;
                    let key = format!("__rvSurface{}", self.serial);
                    if self.setup.interface.properties.contains_key(&key) {
                        return Err(Error::new(a.byte, "Reserved surface binding name"));
                    }
                    self.setup.interface.properties.insert(
                        key.clone(),
                        Property {
                            ty: ValueType::Int,
                            access: Access::Computed,
                            required: false,
                        },
                    );
                    self.setup.derived.insert(key.clone());
                    writeln!(self.setup.code,"\n;const {key}=__rv.computed({key:?},()=>globalThis.__rvSurfaceId({source}));").unwrap();
                    a.value = key;
                }
                Role::Binding
                    if a.name != "key"
                        && !(a.name == "disabled"
                            && matches!(a.value.as_str(), "true" | "false")) =>
                {
                    // Preserve quoted ARIA tokens. JavaScript truthiness would make both
                    // 'false' and 'mixed' true before the native role can validate them.
                    if matches!(
                        a.name.as_str(),
                        "aria-checked"
                            | "aria-selected"
                            | "aria-orientation"
                            | "aria-current"
                            | "aria-sort"
                            | "aria-pressed"
                            | "aria-multiselectable"
                            | "aria-busy"
                            | "inert"
                            | "aria-modal"
                            | "aria-expanded"
                            | "aria-disabled"
                            | "aria-controls"
                            | "aria-owns"
                            | "aria-roledescription"
                            | "aria-activedescendant"
                            | "aria-hidden"
                            | "aria-required"
                            | "aria-invalid"
                            | "aria-labelledby"
                            | "aria-describedby"
                            | "aria-haspopup"
                    ) && a.value.trim().starts_with(['\'', '"'])
                        && let Expression::StringLiteral(s) =
                            parse(&Allocator::default(), &a.value, a.byte)?
                        && let Some(value) = s.value.as_str()
                    {
                        a.role = Role::Literal;
                        a.value = value.to_string();
                        a.spelling = a.name.clone();
                        continue;
                    }
                    let position = matches!(
                        a.name.as_str(),
                        "aria-level" | "aria-posinset" | "aria-setsize"
                    );
                    if (position
                        || a.name == "aria-pressed"
                        || tree_item
                            && matches!(
                                a.name.as_str(),
                                "aria-expanded"
                                    | "aria-checked"
                                    | "aria-disabled"
                                    | "aria-selected"
                            )
                        || matches!(
                            a.name.as_str(),
                            "aria-activedescendant"
                                | "aria-controls"
                                | "aria-owns"
                                | "aria-roledescription"
                        )
                        || button_roles
                            && matches!(a.name.as_str(), "aria-selected" | "aria-checked")
                        || composite_list
                            && matches!(
                                a.name.as_str(),
                                "aria-checked"
                                    | "aria-selected"
                                    | "aria-multiselectable"
                                    | "aria-disabled"
                            )
                        || matches!(n.tag.as_str(), "ul" | "li")
                            && matches!(
                                a.name.as_str(),
                                "aria-selected"
                                    | "aria-disabled"
                                    | "aria-multiselectable"
                                    | "tabindex"
                            ))
                        && !imported
                        && let Some(module) = self.rust.as_deref_mut()
                        && module.current().optional.contains(a.value.trim())
                    {
                        use ruvue_view::{Expr, Type};
                        let expr =
                            if let Some(read) = module.optional_prop_read(a.value.trim(), a.byte) {
                                Some(read)
                            } else if module.current().getters.contains(a.value.trim()) {
                                Some(module.parse_expr(&a.value, a.byte)?)
                            } else {
                                None
                            };
                        if let Some(expr) = expr {
                            module.check(
                                &expr,
                                if matches!(
                                    a.name.as_str(),
                                    "aria-activedescendant"
                                        | "aria-controls"
                                        | "aria-owns"
                                        | "aria-roledescription"
                                ) {
                                    Type::String
                                } else if position || a.name == "tabindex" {
                                    Type::Int
                                } else {
                                    Type::Bool
                                },
                                a.byte,
                            )?;
                            a.value = module.project(
                                self.setup,
                                Expr::Text(vec![expr]),
                                ValueType::String,
                                a.byte,
                            )?;
                            continue;
                        }
                    }
                    if position {
                        a.value = self.scoped_expression(
                            &a.value,
                            a.byte,
                            Some(ValueType::Int),
                            row,
                            false,
                        )?;
                        continue;
                    }
                    if matches!(a.name.as_str(), "href" | "tabindex" | "aria-checked")
                        && !imported
                        && let Some(module) = self.rust.as_deref_mut()
                        && module.current().optional.contains(a.value.trim())
                        && module.current().getters.contains(a.value.trim())
                    {
                        use ruvue_view::{Expr, Op, Scalar, Type};
                        let expr = module.parse_expr(&a.value, a.byte)?;
                        if a.name != "href" {
                            module.check(
                                &expr,
                                if a.name == "tabindex" {
                                    Type::Int
                                } else {
                                    Type::Bool
                                },
                                a.byte,
                            )?;
                            a.value = module.project(
                                self.setup,
                                Expr::Text(vec![expr]),
                                ValueType::String,
                                a.byte,
                            )?;
                        } else {
                            let mut present = a.clone();
                            present.name = "$href-present".into();
                            present.value = module.project(
                                self.setup,
                                Expr::Binary(
                                    Op::Ne,
                                    Box::new(expr.clone()),
                                    Box::new(Expr::Const(Scalar::Absent(Type::String))),
                                ),
                                ValueType::Bool,
                                a.byte,
                            )?;
                            extra.push(present);
                            a.value =
                                module.project(self.setup, expr, ValueType::String, a.byte)?;
                        }
                        continue;
                    }
                    if numeric_role
                        && matches!(
                            a.name.as_str(),
                            "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                        )
                        && let Some(module) = self.rust.as_deref_mut()
                        && let Some(expr) = module.aria_number(a.value.trim())
                    {
                        a.value = module.project(self.setup, expr, ValueType::String, a.byte)?;
                        continue;
                    }
                    let ty = match a.name.as_str() {
                        "min" | "max" | "step" | "value" if range_input => Some(ValueType::Float),
                        "placement" | "gap" | "cross-offset" if n.tag == "dialog" => {
                            Some(ValueType::String)
                        }
                        "anchor-x" | "anchor-y" if n.tag == "dialog" => Some(ValueType::Float),
                        "value" | "max" if !imported && n.tag == "progress" => {
                            Some(ValueType::Float)
                        }
                        "viewBox" if n.tag == "svg" => Some(ValueType::String),
                        "d" if n.tag == "path" => Some(ValueType::String),
                        "href" | "src" if self.rust.is_some() => Some(ValueType::String),
                        "alt" if n.tag == "img" && self.rust.is_some() => Some(ValueType::String),
                        "text" | "accessible-label" | "aria-valuetext" | "placeholder" => {
                            Some(ValueType::String)
                        }
                        "aria-current"
                        | "aria-sort"
                        | "id"
                        | "for"
                        | "aria-orientation"
                        | "aria-controls"
                        | "aria-owns"
                        | "aria-roledescription"
                        | "aria-activedescendant"
                        | "aria-labelledby"
                        | "aria-describedby"
                        | "aria-description" => Some(ValueType::String),
                        "tabindex" => Some(ValueType::Int),
                        // A missing numeric prop otherwise becomes zero in the native slot.
                        // Project it before transport, retaining an explicit zero.
                        "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                            if numeric_role
                                && self
                                    .rust
                                    .as_deref()
                                    .and_then(|m| m.current().reads.get(a.value.trim()))
                                    .is_some_and(|(ty, _)| *ty == ruvue_view::Type::String) =>
                        {
                            Some(ValueType::String)
                        }
                        "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                            if numeric_role
                                && self
                                    .setup
                                    .interface
                                    .properties
                                    .get(a.value.trim())
                                    .is_some_and(|p| {
                                        p.access == Access::Input
                                            && !p.required
                                            && matches!(p.ty, ValueType::Int | ValueType::Float)
                                    }) =>
                        {
                            a.value = format!("({})", a.value);
                            Some(ValueType::String)
                        }
                        "role" if matches!(n.tag.as_str(), "button" | "div" | "ul" | "li") => {
                            Some(ValueType::String)
                        }
                        "draggable" => Some(ValueType::String),
                        "aria-valuemin" | "aria-valuemax" | "aria-valuenow" => {
                            Some(ValueType::Float)
                        }
                        // A boolean coercion would silently convert "mixed" to true.
                        "aria-selected" if tab => Some(ValueType::String),
                        "aria-checked" if checkbox => Some(ValueType::String),
                        "value" if select_path => Some(ValueType::String),
                        "name" | "value" if choice_input || n.tag == "button" => {
                            Some(ValueType::String)
                        }
                        "checked" if choice_input => Some(ValueType::Bool),
                        "disabled"
                        | "aria-disabled"
                        | "aria-pressed"
                        | "aria-multiselectable"
                        | "aria-busy"
                        | "inert"
                        | "aria-modal"
                        | "aria-expanded"
                        | "aria-selected"
                        | "aria-checked"
                        | "aria-invalid"
                        | "readonly"
                        | "aria-hidden"
                        | "hidden"
                        | "indeterminate"
                        | "aria-required" => Some(ValueType::Bool),
                        "required"
                            if select_path
                                || choice_input
                                || matches!(n.tag.as_str(), "input" | "textarea") =>
                        {
                            Some(ValueType::Bool)
                        }
                        _ if !ident(a.value.trim())
                            && !a
                                .value
                                .split_once('.')
                                .is_some_and(|(x, y)| ident(x) && ident(y)) =>
                        {
                            api.as_ref()
                                .and_then(|api| {
                                    api.props.get(&a.name).or_else(|| api.models.get(&a.name))
                                })
                                .map(|p| p.ty.clone())
                                .or_else(|| (self.lookup)(&n.tag, &a.name))
                        }
                        _ => None,
                    };
                    if let Some(ty) = ty {
                        a.value = self.scoped_expression(&a.value, a.byte, Some(ty), row, false)?;
                    }
                }
                _ => {}
            }
        }
        n.attributes
            .retain(|a| !matches!(a.role, Role::Class | Role::Style) || a.value != "{}");
        n.attributes.extend(extra);
        if let Some(listener) = model_listener {
            n.attributes.insert(0, listener);
        }
        let inherited = self.ancestor_input;
        self.ancestor_input |= n.attributes.iter().any(|a| {
            a.role == Role::NativeListener
                && (a.name.starts_with('[')
                    || ruvue_view::event_binding::editor_input_listener(&a.name))
        });
        self.children(n, row)?;
        self.ancestor_input = inherited;
        if let Some(m) = self.rust.as_deref_mut() {
            m.scope.guard = outer_guard;
        }
        if let Some(scope) = local
            && !scope.columns.borrow().is_empty()
            && let Flow::For { source, .. } = &mut n.flow
        {
            self.serial += 1;
            let key = format!("__rvProjectedRows{}", self.serial);
            if self.setup.interface.properties.contains_key(&key)
                || self.setup.functions.contains_key(&key)
            {
                return Err(Error::new(n.byte, "Reserved row projection name"));
            }
            let rows = self.row_source(source);
            let cols = scope.columns.into_inner().join(",");
            let item = scope.item;
            self.setup.derived.insert(key.clone());
            self.setup.interface.properties.insert(
                key.clone(),
                Property {
                    ty: ValueType::List(Box::new(ValueType::Inferred)),
                    access: Access::Computed,
                    required: false,
                },
            );
            writeln!(self.setup.code,"\n;const {key}=__rv.computed({key:?},()=>{rows}.map({item}=>({{...{item},{cols}}})));").unwrap();
            *source = key;
        }
        Ok(())
    }
}
pub fn lower_bindings(
    c: &mut Component,
    lookup: impl FnMut(&str, &str) -> Option<ValueType>,
) -> Result<()> {
    lower(c, lookup, |_| None, false)
}

/// Resolve an imported component's typed props, models and declared events
/// together, before choosing a native event interface.
pub fn lower_component_bindings(
    c: &mut Component,
    components: impl FnMut(&str) -> Option<std::rc::Rc<ComponentApi>>,
) -> Result<()> {
    lower(c, |_, _| None, components, false)
}

/// Internal host entry for a script subtree below a delegated input listener.
#[doc(hidden)]
pub fn lower_delegated_bindings(
    c: &mut Component,
    components: impl FnMut(&str) -> Option<std::rc::Rc<ComponentApi>>,
) -> Result<()> {
    lower(c, |_, _| None, components, true)
}

fn lower(
    c: &mut Component,
    mut lookup: impl FnMut(&str, &str) -> Option<ValueType>,
    mut components: impl FnMut(&str) -> Option<std::rc::Rc<ComponentApi>>,
    ancestor_input: bool,
) -> Result<()> {
    Pass {
        components: &mut components,
        rust: c.rust.as_mut(),
        setup: &mut c.setup,
        lookup: &mut lookup,
        styles: &mut c.styles,
        serial: 0,
        ancestor_input,
        outlets: vec![BTreeMap::new()],
    }
    .visit(&mut c.root, None)
}
