//! Compile synchronous setup actions and their emitting helpers as resumable
//! checkpoints. Keep the originals for ordinary calls outside the dispatcher.
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, AssignmentExpression, AssignmentTarget,
    BindingPattern, CallExpression, Class, Expression, ExpressionStatement, FormalParameters,
    FunctionBody, SimpleAssignmentTarget, Statement, StaticMemberExpression, UpdateExpression,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, SourceType, Span};
use std::collections::{BTreeMap, BTreeSet};

struct Call<'a> {
    name: &'a str,
    span: Span,
    callee: Option<Span>,
}
#[derive(Default)]
struct Frame<'a> {
    calls: Vec<Call<'a>>,
    statements: BTreeMap<u32, u32>,
}
impl<'a> Frame<'a> {
    fn write(&mut self, field: &StaticMemberExpression<'a>, span: Span) {
        if field.property.name == "value"
            && let Expression::Identifier(id) = &field.object
        {
            self.calls.push(Call {
                name: id.name.as_str(),
                span,
                callee: None,
            });
        }
    }
}
impl<'a> Visit<'a> for Frame<'a> {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if let AssignmentTarget::StaticMemberExpression(field) = &expr.left {
            self.write(field, expr.span);
        }
        walk::walk_assignment_expression(self, expr);
    }
    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if let SimpleAssignmentTarget::StaticMemberExpression(field) = &expr.argument {
            self.write(field, expr.span);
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
        if let Expression::Identifier(id) = &call.callee
            && !call.optional
        {
            self.calls.push(Call {
                name: id.name.as_str(),
                span: call.span,
                callee: Some(id.span),
            });
        }
        walk::walk_call_expression(self, call);
    }
}

impl Frame<'_> {
    fn rewrite(
        &self,
        source: &str,
        body: Span,
        emitter: &str,
        resumable: &BTreeSet<&str>,
    ) -> String {
        let mut insertions = Vec::new();
        for call in &self.calls {
            let direct = call.callee.is_none() || call.name == emitter;
            if !direct && !resumable.contains(call.name) {
                continue;
            }
            let Span { start, end, .. } = call.span;
            let statement = self.statements.get(&start).copied();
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
            if let Some(callee) = call.callee {
                insertions.push((start, "yield* __rvresolve("));
                insertions.push((callee.end, ")"));
            } else {
                insertions.push((start, "yield* __rvmodelResult("));
                insertions.push((end, ")"));
            }
        }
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
    body: Span,
    expression: bool,
    frame: Frame<'a>,
}

impl<'a> Action<'a> {
    fn block(params: Span, body: &FunctionBody<'a>) -> Self {
        let mut frame = Frame::default();
        walk::walk_function_body(&mut frame, body);
        Self {
            params,
            body: body.span,
            expression: false,
            frame,
        }
    }
    fn arrow(f: &ArrowFunctionExpression<'a>) -> Self {
        if let ArrowFunctionBody::FunctionBody(body) = &f.body {
            return Self::block(f.params.span, body);
        }
        let expr = f.body.as_expression().expect("concise arrow expression");
        let mut frame = Frame::default();
        frame.visit_expression(expr);
        Self {
            params: f.params.span,
            body: expr.span(),
            expression: true,
            frame,
        }
    }

    fn generate(&self, source: &str, emitter: &str, resumable: &BTreeSet<&str>) -> String {
        let mut code = String::from("function*");
        let params = self.params.source_text(source);
        if params.starts_with('(') {
            code.push_str(params);
        } else {
            code.push('(');
            code.push_str(params);
            code.push(')');
        }
        let body = self.frame.rewrite(source, self.body, emitter, resumable);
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

pub(super) fn actions(source: &str, emitter: &str, models: &BTreeMap<String, String>) -> String {
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, source, SourceType::mjs()).parse();
    let mut frames = BTreeMap::new();
    let mut callers = BTreeMap::<_, Vec<_>>::new();
    for stmt in &parsed.program.body {
        match stmt {
            Statement::FunctionDeclaration(f) if !f.r#async && !f.generator => {
                if let (Some(name), Some(body)) = (&f.id, &f.body) {
                    frames.insert(name.name.as_str(), Action::block(f.params.span, body));
                }
            }
            Statement::VariableDeclaration(decl) => {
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
                            Action::block(f.params.span, body)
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
    let mut resumable = BTreeSet::new();
    for (&key, action) in &mut frames {
        action
            .frame
            .calls
            .retain(|call| call.callee.is_some() || models.values().any(|v| v == call.name));
        for call in &action.frame.calls {
            if call.callee.is_some() {
                callers.entry(call.name).or_default().push(key);
            } else if resumable.insert(key) {
                pending.push(key);
            }
        }
    }
    while let Some(target) = pending.pop() {
        for &caller in callers.get(target).into_iter().flatten() {
            if resumable.insert(caller) {
                pending.push(caller);
            }
        }
    }
    let mut out = String::new();
    for name in &resumable {
        let code = frames[name].generate(source, emitter, &resumable);
        out.push_str(&format!(
            "\n;__rvsync.set({name:?},{code});__rvtargets.set({name},__rvsync.get({name:?}));"
        ));
    }
    out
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
