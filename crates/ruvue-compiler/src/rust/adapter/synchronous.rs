//! Compile synchronous setup actions and their emitting helpers as resumable
//! checkpoints. Keep the originals for ordinary calls outside the dispatcher.
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, AssignmentExpression, AssignmentTarget,
    BindingPattern, CallExpression, Class, Expression, ExpressionStatement, FormalParameters,
    FunctionBody, ObjectPropertyKind, SimpleAssignmentTarget, Statement, UpdateExpression,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, SourceType, Span};
use std::collections::{BTreeMap, BTreeSet};

struct Call<'a> {
    // A call result used as receiver has no lexical binding of its own.
    name: Option<&'a str>,
    span: Span,
    callee: Option<Span>,
    receiver: Option<(u32, bool)>,
}
struct Inline<'a> {
    call: Span,
    span: Span,
    arrow: bool,
    action: Action<'a>,
}
#[derive(Default)]
struct Frame<'a> {
    calls: Vec<Call<'a>>,
    callbacks: Vec<Frame<'a>>,
    inline: Vec<Inline<'a>>,
    late: BTreeSet<&'a str>,
    aliases: BTreeMap<&'a str, Vec<&'a str>>,
    members: BTreeMap<&'a str, Vec<&'a str>>,
    statements: BTreeMap<u32, u32>,
}
impl<'a> Frame<'a> {
    fn write(&mut self, object: &Expression<'a>, span: Span) {
        if let Expression::Identifier(id) = object {
            self.calls.push(Call {
                name: Some(id.name.as_str()),
                span,
                callee: None,
                receiver: None,
            });
        }
    }
}
impl<'a> Visit<'a> for Frame<'a> {
    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind != VariableDeclarationKind::Const {
            for d in &decl.declarations {
                if let BindingPattern::BindingIdentifier(id) = &d.id {
                    self.late.insert(id.name.as_str());
                }
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        // Mutable slots may be populated by another action. A factory can
        // return either a callback or an object with callable properties.
        if let BindingPattern::BindingIdentifier(id) = &decl.id
            && (matches!(&decl.init, Some(Expression::CallExpression(call)) if matches!(call.callee, Expression::Identifier(_)))
                || matches!(&decl.init, Some(Expression::ConditionalExpression(_))))
        {
            self.late.insert(id.name.as_str());
        }
        if let (BindingPattern::BindingIdentifier(id), Some(Expression::Identifier(source))) =
            (&decl.id, &decl.init)
        {
            self.aliases
                .entry(id.name.as_str())
                .or_default()
                .push(source.name.as_str());
        }
        if let (BindingPattern::BindingIdentifier(id), Some(Expression::ObjectExpression(obj))) =
            (&decl.id, &decl.init)
        {
            for property in &obj.properties {
                if let ObjectPropertyKind::ObjectProperty(field) = property
                    && let Expression::Identifier(source) = &field.value
                {
                    self.members
                        .entry(id.name.as_str())
                        .or_default()
                        .push(source.name.as_str());
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
    }
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        match &expr.left {
            AssignmentTarget::AssignmentTargetIdentifier(id)
                if let Expression::Identifier(source) = &expr.right =>
            {
                // The alias is a possibility, even in a conditional branch.
                // __rvresolve checks its actual identity at the call site.
                self.aliases
                    .entry(id.name.as_str())
                    .or_default()
                    .push(source.name.as_str());
            }
            AssignmentTarget::StaticMemberExpression(field) if field.property.name == "value" => {
                self.write(&field.object, expr.span)
            }
            AssignmentTarget::ComputedMemberExpression(field) => {
                self.write(&field.object, expr.span)
            }
            _ => {}
        }
        walk::walk_assignment_expression(self, expr);
    }
    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        match &expr.argument {
            SimpleAssignmentTarget::StaticMemberExpression(field)
                if field.property.name == "value" =>
            {
                self.write(&field.object, expr.span)
            }
            SimpleAssignmentTarget::ComputedMemberExpression(field) => {
                self.write(&field.object, expr.span)
            }
            _ => {}
        }
        walk::walk_update_expression(self, expr);
    }
    // Nested callbacks have their own frame. Yield is also illegal in defaults.
    fn visit_formal_parameters(&mut self, _: &FormalParameters<'a>) {}
    fn visit_function_body(&mut self, _: &FunctionBody<'a>) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_expression_statement(&mut self, stmt: &ExpressionStatement<'a>) {
        let span = stmt.expression.span();
        self.statements.insert(span.start, span.end);
        walk::walk_expression_statement(self, stmt);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        // Built-in synchronous iteration can't yield to a Rust parent.
        // Keep callback bodies separate from the resumable outer frame.
        let method = match &call.callee {
            Expression::StaticMemberExpression(m) => Some(m.property.name.as_str()),
            Expression::ComputedMemberExpression(m) => match &m.expression {
                Expression::StringLiteral(s) => s.value.as_str(),
                _ => None,
            },
            _ => None,
        };
        if matches!(
            method,
            Some(
                "map"
                    | "forEach"
                    | "reduce"
                    | "reduceRight"
                    | "filter"
                    | "flatMap"
                    | "some"
                    | "every"
                    | "find"
                    | "findIndex"
                    | "findLast"
                    | "findLastIndex"
                    | "sort"
                    | "toSorted"
            )
        ) && let Some(arg) = call.arguments.first().and_then(|arg| arg.as_expression())
        {
            match arg {
                Expression::ArrowFunctionExpression(f) if !f.r#async => {
                    self.callbacks.push(Action::arrow(f).frame);
                }
                Expression::FunctionExpression(f) if !f.r#async && !f.generator => {
                    if let Some(body) = &f.body {
                        self.callbacks.push(Action::block(&f.params, body).frame);
                    }
                }
                Expression::Identifier(id) => {
                    let mut frame = Frame::default();
                    frame.calls.push(Call {
                        name: Some(id.name.as_str()),
                        span: id.span,
                        callee: Some(id.span),
                        receiver: None,
                    });
                    self.callbacks.push(frame);
                }
                _ => {}
            }
        }
        let receiver = match &call.callee {
            Expression::StaticMemberExpression(m) if !m.optional => Some((&m.object, false)),
            Expression::ComputedMemberExpression(m) if !m.optional => Some((&m.object, true)),
            _ => None,
        };
        if !call.optional {
            let object = receiver.map_or(&call.callee, |(obj, _)| obj);
            let name = match object {
                Expression::Identifier(id) => Some(id.name.as_str()),
                Expression::CallExpression(factory) if receiver.is_some() && !factory.optional => {
                    None
                }
                _ => {
                    walk::walk_call_expression(self, call);
                    return;
                }
            };
            self.calls.push(Call {
                name,
                span: call.span,
                callee: Some(call.callee.span()),
                receiver: receiver.map(|(_, computed)| (object.span().end, computed)),
            });
        }
        if !call.optional && matches!(call.callee, Expression::Identifier(_)) {
            for arg in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
                let (arrow, action) = match arg {
                    Expression::ArrowFunctionExpression(f) if !f.r#async => {
                        (true, Action::arrow(f))
                    }
                    Expression::FunctionExpression(f)
                        if !f.r#async && !f.generator && f.id.is_none() =>
                    {
                        let Some(body) = &f.body else { continue };
                        (false, Action::block(&f.params, body))
                    }
                    _ => continue,
                };
                self.inline.push(Inline {
                    call: call.span,
                    span: arg.span(),
                    arrow,
                    action,
                });
            }
        }
        walk::walk_call_expression(self, call);
    }
}

impl Frame<'_> {
    fn rewrite(&self, source: &str, body: Span) -> String {
        let mut insertions = Vec::new();
        // Outer and nested calls can start together. Only the outermost
        // rewritten call owns the statement prefix and ASI guard.
        let mut statements = self.statements.clone();
        let mut separators = Vec::new();
        for call in &self.calls {
            let Span { start, end, .. } = call.span;
            let statement = statements.remove(&start);
            let standalone = statement == Some(end);
            // Do not join a previous line to a new leading parenthesis under
            // automatic semicolon insertion. Discard only the whole statement,
            // so a helper's return value still drives &&, || and other operators.
            if let Some(stop) = statement
                && !standalone
            {
                insertions.push((start, "void ("));
                insertions.push((stop, ")"));
            }
            if !standalone {
                insertions.push((start, "("));
                insertions.push((end, ")"));
            }
            if let (Some(callee), Some((end, computed))) = (call.callee, call.receiver) {
                // Read the property once before arguments. Preserve the original
                // receiver even if a getter or an argument reassigns its name.
                insertions.push((start, "yield* __rvmember("));
                if computed {
                    // Keep [expr] in the caller's scope (arguments, this and yield).
                    separators.push((end, ","));
                    insertions.push((callee.end, ")"));
                } else {
                    separators.push((end, ",function(){return this"));
                    insertions.push((callee.end, "})"));
                }
            } else if let Some(callee) = call.callee {
                insertions.push((start, "yield* __rvresolve("));
                insertions.push((callee.end, ")"));
            } else {
                insertions.push((start, "yield* __rvmodelResult("));
                insertions.push((end, ")"));
            }
        }
        // Keep the original callable for ordinary uses. Its resumable twin
        // closes over the same lexical environment at this exact call site.
        let mut closures = Vec::new();
        for inline in &self.inline {
            let code = inline.action.generate(source);
            let receiver = if inline.arrow { ".bind(this)" } else { "" };
            closures.push((inline.span, format!(",{code}{receiver})")));
        }
        for (span, suffix) in &closures {
            insertions.push((span.start, "__rvcallback("));
            insertions.push((span.end, suffix.as_str()));
        }
        // Close a resumable factory invocation before passing the member key.
        insertions.extend(separators);
        insertions.sort_by_key(|(pos, _)| *pos);
        let mut out = String::new();
        let mut cursor = body.start as usize;
        for (pos, text) in insertions {
            out.push_str(&source[cursor..pos as usize]);
            out.push_str(text);
            cursor = pos as usize;
        }
        out.push_str(&source[cursor..body.end as usize]);
        out
    }
}

struct Action<'a> {
    params: Span,
    arguments: BTreeSet<&'a str>,
    body: Span,
    expression: bool,
    frame: Frame<'a>,
}

impl<'a> Action<'a> {
    fn arguments(params: &FormalParameters<'a>) -> BTreeSet<&'a str> {
        params
            .items
            .iter()
            .filter_map(|param| match &param.pattern {
                BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
                _ => None,
            })
            .collect()
    }
    fn block(params: &FormalParameters<'a>, body: &FunctionBody<'a>) -> Self {
        let mut frame = Frame::default();
        walk::walk_function_body(&mut frame, body);
        Self {
            params: params.span,
            arguments: Self::arguments(params),
            body: body.span,
            expression: false,
            frame,
        }
    }
    fn arrow(f: &ArrowFunctionExpression<'a>) -> Self {
        if let ArrowFunctionBody::FunctionBody(body) = &f.body {
            return Self::block(&f.params, body);
        }
        let expr = f.body.as_expression().expect("concise arrow expression");
        let mut frame = Frame::default();
        frame.visit_expression(expr);
        Self {
            params: f.params.span,
            arguments: Self::arguments(&f.params),
            body: expr.span(),
            expression: true,
            frame,
        }
    }

    fn prepare_inline(
        &mut self,
        outer: &Frame<'a>,
        emitters: &BTreeSet<&'a str>,
        models: &BTreeSet<&'a str>,
    ) {
        if self.frame.inline.is_empty() {
            return;
        }
        let mut functions = emitters.clone();
        functions.extend(&self.arguments);
        let mut cells = models.clone();
        for &name in self.frame.aliases.keys().chain(outer.aliases.keys()) {
            let names = targets(name, &self.frame, outer);
            if !names.is_disjoint(emitters) || !names.is_disjoint(&self.arguments) {
                functions.insert(name);
            }
            if !names.is_disjoint(models) {
                cells.insert(name);
            }
        }
        let frame = &mut self.frame;
        let mut inlines = std::mem::take(&mut frame.inline);
        inlines.retain_mut(|inline| {
            if !frame.calls.iter().any(|call| call.span == inline.call) {
                return false;
            }
            let child = &mut inline.action;
            let mut calls = std::mem::take(&mut child.frame.calls);
            calls.retain(|call| {
                let candidates = call.candidates(&child.frame, outer);
                if call.callee.is_some() {
                    call.late_bound(&child.frame, outer, &child.arguments)
                        || call.late_bound(frame, outer, &self.arguments)
                        || !functions.is_disjoint(&candidates)
                        || !child.arguments.is_disjoint(&candidates)
                } else {
                    !cells.is_disjoint(&candidates)
                }
            });
            child.frame.calls = calls;
            if child.frame.calls.is_empty() {
                return false;
            }
            child.prepare_inline(outer, &functions, &cells);
            true
        });
        frame.inline = inlines;
    }

    fn generate(&self, source: &str) -> String {
        let mut code = String::from("function*");
        let params = self.params.source_text(source);
        if params.starts_with('(') {
            code.push_str(params);
        } else {
            code.push('(');
            code.push_str(params);
            code.push(')');
        }
        let body = self.frame.rewrite(source, self.body);
        if self.expression {
            code.push_str("{return (");
            code.push_str(&body);
            code.push_str(");}");
        } else {
            code.push_str(&body);
        }
        code
    }
}

// Alias analysis identifies candidate sites only. At runtime __rvresolve
// checks the original function identity and a model write pauses only when
// its setter actually queued an event. Never evaluate a computed key twice.
fn targets<'a>(name: &'a str, local: &Frame<'a>, outer: &Frame<'a>) -> BTreeSet<&'a str> {
    let mut pending = vec![name];
    let mut seen = BTreeSet::new();
    while let Some(current) = pending.pop() {
        if seen.insert(current) {
            for frame in [local, outer] {
                if let Some(targets) = frame.aliases.get(current) {
                    pending.extend(targets.iter().copied());
                }
            }
        }
    }
    seen
}

impl<'a> Call<'a> {
    fn late_bound(&self, local: &Frame<'a>, outer: &Frame<'a>, params: &BTreeSet<&'a str>) -> bool {
        let Some(name) = self.name else { return true };
        targets(name, local, outer).iter().any(|name| {
            local.late.contains(name) || outer.late.contains(name) || params.contains(name)
        })
    }

    fn candidates(&self, local: &Frame<'a>, outer: &Frame<'a>) -> BTreeSet<&'a str> {
        let Some(name) = self.name else {
            return BTreeSet::new();
        };
        let mut names = targets(name, local, outer);
        if self.receiver.is_some() {
            for receiver in std::mem::take(&mut names) {
                for frame in [local, outer] {
                    for member in frame.members.get(receiver).into_iter().flatten() {
                        names.extend(targets(member, local, outer));
                    }
                }
            }
        }
        names
    }
}

#[cfg(test)]
fn actions(source: &str, emitter: &str, models: &BTreeMap<String, String>) -> String {
    checked_actions(source, emitter, models).unwrap()
}

pub(super) fn checked_actions(
    source: &str,
    emitter: &str,
    models: &BTreeMap<String, String>,
) -> Result<String, &'static str> {
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, source, SourceType::mjs()).parse();
    let mut frames = BTreeMap::new();
    let mut outer = Frame::default();
    let mut callers = BTreeMap::<_, Vec<_>>::new();
    for stmt in &parsed.program.body {
        match stmt {
            Statement::ExpressionStatement(stmt) => outer.visit_expression_statement(stmt),
            Statement::FunctionDeclaration(f) if !f.r#async && !f.generator => {
                if let (Some(name), Some(body)) = (&f.id, &f.body) {
                    frames.insert(name.name.as_str(), Action::block(&f.params, body));
                }
            }
            Statement::VariableDeclaration(decl) => {
                outer.visit_variable_declaration(decl);
                for d in &decl.declarations {
                    let BindingPattern::BindingIdentifier(id) = &d.id else {
                        continue;
                    };
                    let action = match &d.init {
                        Some(Expression::ArrowFunctionExpression(f)) if !f.r#async => {
                            Action::arrow(f)
                        }
                        Some(Expression::FunctionExpression(f))
                            if f.id.is_none() && !f.r#async && !f.generator =>
                        {
                            let Some(body) = &f.body else { continue };
                            Action::block(&f.params, body)
                        }
                        _ => continue,
                    };
                    frames.insert(id.name.as_str(), action);
                }
            }
            _ => {}
        }
    }
    let mut pending = vec![emitter];
    let mut checkpoints = BTreeMap::<_, BTreeSet<(u32, u32)>>::new();
    for (&key, action) in &frames {
        for call in &action.frame.calls {
            let candidates = call.candidates(&action.frame, &outer);
            // A synchronous helper can receive a callback from any caller.
            // Resolve the actual function at invocation, including local aliases.
            // Ordinary callbacks return without yielding to the native owner.
            if call.callee.is_some() && call.late_bound(&action.frame, &outer, &action.arguments) {
                let sites = checkpoints.entry(key).or_default();
                if sites.is_empty() {
                    pending.push(key);
                }
                sites.insert((call.span.start, call.span.end));
            }
            if call.callee.is_some() {
                for target in candidates {
                    callers
                        .entry(target)
                        .or_default()
                        .push((key, (call.span.start, call.span.end)));
                }
            } else if models.values().any(|v| candidates.contains(v.as_str())) {
                let sites = checkpoints.entry(key).or_default();
                if sites.is_empty() {
                    pending.push(key);
                }
                sites.insert((call.span.start, call.span.end));
            }
        }
    }
    while let Some(target) = pending.pop() {
        for &(caller, pos) in callers.get(target).into_iter().flatten() {
            let sites = checkpoints.entry(caller).or_default();
            if sites.is_empty() {
                pending.push(caller);
            }
            sites.insert(pos);
        }
    }
    // An iteration inside a helper callback has the same suspension limit
    // as one in its enclosing action.
    let mut scopes = frames.values().collect::<Vec<_>>();
    while let Some(action) = scopes.pop() {
        scopes.extend(action.frame.inline.iter().map(|inline| &inline.action));
        let mut nested = action.frame.callbacks.iter().collect::<Vec<_>>();
        while let Some(callback) = nested.pop() {
            nested.extend(&callback.callbacks);
            for call in &callback.calls {
                if call.receiver.is_some() {
                    continue;
                }
                let Some(name) = call.name else { continue };
                for local in targets(name, callback, &action.frame) {
                    for name in targets(local, &action.frame, &outer) {
                        let emitting = if call.callee.is_some() {
                            name == emitter || checkpoints.contains_key(name)
                        } else {
                            models.values().any(|model| model == name)
                        };
                        if emitting {
                            return Err(
                                "Mixed synchronous iteration callback cannot suspend for a parent event. Move the emit or model write into a for...of loop",
                            );
                        }
                    }
                }
            }
        }
    }
    let mut out = String::new();
    let functions = checkpoints.keys().copied().chain([emitter]).collect();
    let cells = models.values().map(String::as_str).collect();
    for (name, sites) in checkpoints {
        let mut action = frames.remove(name).unwrap();
        action
            .frame
            .calls
            .retain(|call| sites.contains(&(call.span.start, call.span.end)));
        action.prepare_inline(&outer, &functions, &cells);
        let code = action.generate(source);
        out.push_str(&format!(
            "\n;__rvsync.set({name:?},{code});__rvtargets.set({name},__rvsync.get({name:?}));"
        ));
    }
    Ok(out)
}

#[test]
fn reject_unresumable_iteration_callbacks() {
    let models = BTreeMap::from([("value".into(), "draft".into())]);
    for body in [
        "[1].map(() => { notify('tick'); return total.value })",
        "rows['forEach'](function () { draft.value++ })",
        "rows.reduce(() => { const send = notify; send('tick') }, 0)",
        "rows.filter(sendTick)",
        "invoke(() => rows.map(() => notify('tick')))",
        "rows.some(() => rows.every(() => sendTick()))",
    ] {
        let src = format!("function sendTick(){{notify('tick')}} function run(){{{body}}}");
        assert!(checked_actions(&src, "notify", &models).is_err(), "{body}");
    }
    let ok = "function run(){ const values = rows.map(row => row.id); for (const id of values) notify('tick', id) }";
    assert!(
        checked_actions(ok, "notify", &models)
            .unwrap()
            .contains("yield*")
    );
}

#[test]
fn methods_retain_the_receiver_and_use_existing_checkpoints() {
    let js = actions(
        r#"
        const port = { publish: emit }
        function send() { port.publish("tick"); return this.id }
        function run(key) {
            const api = { send, id: 4 }
            const alias = api
            return alias[key]()
        }
        function unrelated() { console.log("ok") }
        "#,
        "emit",
        &BTreeMap::new(),
    );
    assert_eq!(js.matches("__rvsync.set(").count(), 2);
    assert_eq!(js.matches("__rvmember(").count(), 2);
    assert!(!js.contains("console"));
    let arena = oxc_allocator::Allocator::default();
    let generated = oxc_parser::Parser::new(&arena, &js, SourceType::mjs()).parse();
    assert!(generated.diagnostics.is_empty(), "{js}");
}

#[test]
fn reassigned_local_emitter_and_model_pause_before_the_next_read() {
    let js = actions(
        r#"
        function fire() { let send; send = emit; send("tick") }
        function run() {
            let invoke, local
            invoke = fire
            local = draft
            invoke()
            local.value++
        }
        "#,
        "emit",
        &BTreeMap::from([("modelValue".into(), "draft".into())]),
    );
    assert!(js.contains("yield* __rvresolve(send)"));
    assert!(js.contains("yield* __rvresolve(invoke)"));
    assert!(js.contains("__rvmodelResult(local.value++)"));
}

#[test]
fn aliases_pause_at_the_original_call_and_write_sites() {
    let js = actions(
        r#"
        const publish = emit
        const state = draft
        function send() { const next = publish; next("tick") }
        function run(key) {
            const push = send
            push()
            const local = state
            const old = local[key]++
            state["value"] += old
        }
        function unrelated() { other[key]++ }
        "#,
        "emit",
        &BTreeMap::from([("modelValue".into(), "draft".into())]),
    );
    assert_eq!(js.matches("__rvsync.set(").count(), 2);
    assert!(js.contains("yield* __rvresolve(next)"));
    assert!(js.contains("yield* __rvresolve(push)"));
    assert!(js.contains("__rvmodelResult(local[key]++)"));
    assert!(js.contains("__rvmodelResult(state[\"value\"] += old)"));
}

#[test]
fn checkpoints_only_for_model_writes_in_the_current_frame() {
    let js = actions(
        r#"
        const step = () => draft.value++
        function apply() {
            const old = step()
            ++draft.value
            draft.value += old
            other.value++
            later(() => draft.value++)
        }
        function unrelated() { other.value = draft.value }
        "#,
        "",
        &BTreeMap::from([("modelValue".into(), "draft".into())]),
    );
    assert_eq!(js.matches("__rvsync.set(").count(), 2);
    assert_eq!(js.matches("yield* __rvmodelResult(").count(), 3);
    assert!(js.contains("__rvmodelResult(draft.value++)"));
    assert!(js.contains("__rvmodelResult(++draft.value)"));
    assert!(js.contains("yield* __rvresolve(step)"));
    assert!(js.contains("later(() => draft.value++)"));
}

#[test]
fn inline_callbacks_share_the_action_scope() {
    let js = actions(
        r#"
        function invoke(cb) { return cb() }
        function run() {
            const send = notify;
            invoke(() => invoke(function() {
                const a = send, b = a;
                b("tick"); return total.value
            }));
            invoke(() => 42);
        }
        "#,
        "notify",
        &BTreeMap::new(),
    );
    assert_eq!(js.matches("__rvcallback(").count(), 2, "{js}");
    assert!(js.contains("yield* __rvresolve(b)"));
    let arena = oxc_allocator::Allocator::default();
    let generated = oxc_parser::Parser::new(&arena, &js, SourceType::mjs()).parse();
    assert!(generated.diagnostics.is_empty(), "{js}");
}

#[test]
fn passed_callbacks_use_runtime_function_identity() {
    let js = actions(
        r#"
        function invoke(callback) { const call = callback; return call() }
        const forward = fn => invoke(fn)
        const fire = () => notify("tick")
        function run() { forward(fire); forward(() => 42) }
        "#,
        "notify",
        &BTreeMap::new(),
    );
    assert!(js.contains("yield* __rvresolve(call)"), "{js}");
    assert!(js.contains("yield* __rvresolve(invoke)"));
    assert_eq!(js.matches("yield* __rvresolve(forward)").count(), 2);
}

#[test]
fn delegates_only_reachable_synchronous_helpers() {
    let js = actions(
        r#"
        const send = () => via(3);
        function via(n) { return n ? via(n - 1) : helper("one") }
        const helper = function(value) { notify(value); return 7 }
        const unrelated = v => v + 1;
        async function deferred() { via(1) }
    "#,
        "notify",
        &BTreeMap::new(),
    );
    assert_eq!(js.matches("__rvsync.set(").count(), 3);
    assert_eq!(js.matches("yield* __rvresolve(via)").count(), 2);
    assert!(!js.contains("unrelated"));
    assert!(!js.contains("deferred"));
    let arena = oxc_allocator::Allocator::default();
    let generated = oxc_parser::Parser::new(&arena, &js, SourceType::mjs()).parse();
    assert!(
        generated.diagnostics.is_empty(),
        "{:?}",
        generated.diagnostics
    );
}

#[test]
fn late_bound_callbacks_preserve_receiver_and_resolve_at_call_time() {
    let js = actions(
        "let task; function select(fn) { task = fn } function tick() { select(fire); const alias = task; alias(); const box = make(fire); box.fn() }",
        "notify",
        &BTreeMap::new(),
    );
    assert!(js.contains("yield* __rvresolve(alias)"), "{js}");
    assert!(js.contains("yield* __rvmember(box,"), "{js}");
}

#[test]
fn nested_receiver_calls_have_independent_checkpoint_boundaries() {
    let js = actions(
        r#"function make(fn) { notify("start"); return {fn} }
           function invoke(box) { return box.fn() }
           function tick() {
               make(fire).fn()
               return make(fire)["fn"]()
           }"#,
        "notify",
        &BTreeMap::new(),
    );
    assert_eq!(js.matches("yield* __rvmember(").count(), 3, "{js}");
    assert_eq!(js.matches("yield* __rvresolve(make)").count(), 2, "{js}");
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &js, SourceType::mjs()).parse();
    assert!(
        parsed.diagnostics.is_empty(),
        "{:?}: {js}",
        parsed.diagnostics
    );
}

#[test]
fn checkpoints_belong_to_the_dispatch_frame() {
    let js = actions(
        r#"
       function press() {
           if (ready) notify("α")
           for (const item of items) { notify(item); }
           const returned = ready && notify("outer", notify("nested"))
           let previous = read()
           notify("start") || observe(previous)
           function later(x = notify("parameter")) { notify("inner") }
           setTimeout(() => { notify("timer") }, 10)
       }
       async function load() { notify("async") }
    "#,
        "notify",
        &BTreeMap::new(),
    );
    assert_eq!(js.matches("yield* __rvresolve(notify)").count(), 5);
    assert!(js.contains(r#"void ((yield* __rvresolve(notify)("start")) || observe(previous))"#));
    assert!(!js.contains("async"));
    let arena = oxc_allocator::Allocator::default();
    let generated = oxc_parser::Parser::new(&arena, &js, SourceType::mjs()).parse();
    assert!(
        generated.diagnostics.is_empty(),
        "{:?}",
        generated.diagnostics
    );
}
