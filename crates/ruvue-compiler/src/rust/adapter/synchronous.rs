//! Compile direct setup action emits as resumable checkpoints. The original
//! function stays callable as ordinary JS outside the native action dispatcher.
use oxc_ast::ast::{
    ArrowFunctionExpression, CallExpression, Class, Expression, ExpressionStatement,
    FormalParameters, FunctionBody, Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::SourceType;

struct Checkpoints<'a> {
    emitter: &'a str,
    insertions: Vec<(usize, &'static str)>,
}
impl<'a> Visit<'a> for Checkpoints<'_> {
    // Inner callbacks have their own call frame and must never inherit yield.
    fn visit_formal_parameters(&mut self, _: &FormalParameters<'a>) {}
    fn visit_function_body(&mut self, _: &FunctionBody<'a>) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_expression_statement(&mut self, stmt: &ExpressionStatement<'a>) {
        if let Expression::CallExpression(call) = &stmt.expression
            && matches!(&call.callee, Expression::Identifier(id) if id.name == self.emitter)
        {
            self.insertions.push((stmt.span.start as usize, "yield "));
            walk::walk_call_expression(self, call);
        } else {
            let first = self.insertions.len();
            walk::walk_expression_statement(self, stmt);
            // A leading '(' could turn an ASI-separated emit into a call on
            // the preceding line. emit always returns undefined.
            if let Some((pos, prefix)) = self.insertions.get_mut(first)
                && *pos == stmt.span.start as usize
            {
                *prefix = "void (yield ";
            }
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if matches!(&call.callee, Expression::Identifier(id) if id.name == self.emitter) {
            // A listener runs before evaluation of the surrounding expression resumes.
            // next() supplies undefined, the normal return value of emit().
            self.insertions.push((call.span.start as usize, "(yield "));
            self.insertions.push((call.span.end as usize, ")"));
        }
        walk::walk_call_expression(self, call);
    }
}

pub(super) fn actions(source: &str, emitter: &str) -> String {
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, source, SourceType::mjs()).parse();
    let mut out = String::new();
    for stmt in &parsed.program.body {
        let Statement::FunctionDeclaration(f) = stmt else {
            continue;
        };
        let (Some(name), Some(body)) = (&f.id, &f.body) else {
            continue;
        };
        if f.r#async || f.generator {
            continue;
        }
        let mut points = Checkpoints {
            emitter,
            insertions: Vec::new(),
        };
        walk::walk_function_body(&mut points, body);
        if points.insertions.is_empty() {
            continue;
        }
        let start = f.span.start as usize;
        let mut code = source[start..f.span.end as usize].to_owned();
        points.insertions.sort_by_key(|(pos, _)| *pos);
        for (pos, text) in points.insertions.into_iter().rev() {
            code.insert_str(pos - start, text);
        }
        code.insert("function".len(), '*');
        out.push_str(&format!(
            "\n;__rvsync.set({:?},{code});",
            name.name.as_str()
        ));
    }
    out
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
    );
    assert_eq!(js.matches("yield notify").count(), 5);
    assert!(js.contains(r#"void (yield notify("start")) || observe(previous)"#));
    assert!(!js.contains("async"));
    let arena = oxc_allocator::Allocator::default();
    let generated = oxc_parser::Parser::new(&arena, &js, SourceType::mjs()).parse();
    assert!(
        generated.diagnostics.is_empty(),
        "{:?}",
        generated.diagnostics
    );
}
