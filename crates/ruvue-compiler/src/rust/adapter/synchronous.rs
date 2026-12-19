//! Compile direct setup action emits as resumable checkpoints. The original
//! function stays callable as ordinary JS outside the native action dispatcher.
use oxc_ast::ast::{
    ArrowFunctionExpression, Class, Expression, ExpressionStatement, FunctionBody, Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::SourceType;

struct Checkpoints<'a> {
    emitter: &'a str,
    positions: Vec<usize>,
}
impl<'a> Visit<'a> for Checkpoints<'_> {
    // Inner callbacks have their own call frame and must never inherit yield.
    fn visit_function_body(&mut self, _: &FunctionBody<'a>) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_expression_statement(&mut self, stmt: &ExpressionStatement<'a>) {
        if let Expression::CallExpression(call) = &stmt.expression
            && matches!(&call.callee, Expression::Identifier(id) if id.name == self.emitter)
        {
            self.positions.push(stmt.span.start as usize);
        }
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
            positions: Vec::new(),
        };
        walk::walk_function_body(&mut points, body);
        if points.positions.is_empty() {
            continue;
        }
        let start = f.span.start as usize;
        let mut code = source[start..f.span.end as usize].to_owned();
        for pos in points.positions.into_iter().rev() {
            code.insert_str(pos - start, "yield ");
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
           function later() { notify("inner") }
           setTimeout(() => { notify("timer") }, 10)
       }
       async function load() { notify("async") }
    "#,
        "notify",
    );
    assert_eq!(js.matches("yield notify").count(), 2);
    assert!(!js.contains("async"));
    let arena = oxc_allocator::Allocator::default();
    let generated = oxc_parser::Parser::new(&arena, &js, SourceType::mjs()).parse();
    assert!(
        generated.diagnostics.is_empty(),
        "{:?}",
        generated.diagnostics
    );
}
