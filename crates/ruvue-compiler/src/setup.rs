use super::*;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, SourceType, Span};
/// A source import before component name resolution. Keep duplicates for diagnostics.
#[derive(Clone, Debug)]
pub struct ComponentImport {
    pub alias: Option<String>,
    pub source: String,
    pub byte: usize,
}
#[derive(Default, Clone)]
pub struct Setup {
    pub component_imports: Vec<ComponentImport>,
    pub interface: Contract,
    pub imports: BTreeMap<String, String>,
    pub code: String,
    pub functions: BTreeMap<String, Vec<String>>,
    pub files: Vec<std::path::PathBuf>,
    pub derived: BTreeSet<String>,
    pub props_object: bool,
    pub external: bool,
}
#[derive(Default)]
struct Types(Vec<Span>);
impl<'a> Visit<'a> for Types {
    fn visit_ts_type_annotation(&mut self, t: &TSTypeAnnotation<'a>) {
        self.0.push(t.span)
    }
    fn visit_ts_type_parameter_instantiation(&mut self, t: &TSTypeParameterInstantiation<'a>) {
        self.0.push(t.span)
    }
}
fn blank(buf: &mut [u8], span: Span) {
    for v in &mut buf[span.start as usize..span.end as usize] {
        if !matches!(*v, b'\n' | b'\r') {
            *v = b' '
        }
    }
}
fn params(p: &FormalParameters<'_>, src: &str) -> Vec<String> {
    p.items
        .iter()
        .map(|x| {
            x.type_annotation.as_ref().map_or("_".into(), |t| {
                let ty = t.type_annotation.span().source_text(src);
                primitive(ty).unwrap_or(ty).into()
            })
        })
        .collect()
}

impl Setup {
    fn inputs(&mut self, text: &str, at: usize) -> Result<()> {
        for (key, ty) in props(text, at)?.0 {
            if self
                .interface
                .properties
                .insert(
                    key.into(),
                    Property {
                        ty: ty.into(),
                        access: Access::Input,
                        required: true,
                    },
                )
                .is_some()
            {
                return Err(Error::new(
                    at,
                    format!("Duplicate property {key} in script setup"),
                ));
            }
        }
        Ok(())
    }

    pub fn parse(body: &str, base: usize, dir: &Path) -> Result<(Self, String)> {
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
        let mut js = body.as_bytes().to_vec();
        let mut types = Types::default();
        types.visit_program(&parsed.program);
        for span in types.0 {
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
                    if import.specifiers.is_none() {
                        let file = import
                            .source
                            .value
                            .as_str()
                            .ok_or_else(|| Error::new(at, "Invalid JS import"))?;
                        if !file.starts_with("./") || !file.ends_with(".js") || script.external {
                            return Err(Error::new(
                                at,
                                "Expected one relative side-effect .js import",
                            ));
                        }
                        let path = dir.join(file);
                        script.external = true;
                        script.files.push(path.clone());
                        script.code = std::fs::read_to_string(&path)
                            .map_err(|e| Error::new(at, format!("{}: {e}", path.display())))?;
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
                        if let Some(name) = &alias {
                            script.imports.insert(name.clone(), source.clone());
                        }
                        script.component_imports.push(ComponentImport {
                            alias,
                            source,
                            byte: at,
                        });
                        keep(&mut contract)
                    }
                }
                Statement::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        script
                            .functions
                            .insert(id.name.to_string(), params(&f.params, body));
                    }
                }
                Statement::ExpressionStatement(_) if text.starts_with("defineProps") => {
                    script.inputs(text, at)?;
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
                        match expr {
                            Expression::ArrowFunctionExpression(f) => {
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
                        if !matches!(
                            mode,
                            "defineProps"
                                | "event"
                                | "input"
                                | "output"
                                | "model"
                                | "ref"
                                | "computed"
                        ) {
                            continue;
                        }
                        if decl.declarations.len() != 1 || !text.starts_with("const ") {
                            return Err(Error::new(
                                at,
                                "Declare each UI binding with a separate const",
                            ));
                        }
                        let annotation = call
                            .type_arguments
                            .as_ref()
                            .map(|t| t.span.source_text(body).trim_matches(['<', '>']).trim());
                        if mode == "event" {
                            let args = annotation
                                .unwrap_or("")
                                .trim_matches(['[', ']'])
                                .split(',')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(ValueType::from)
                                .collect();
                            script.interface.events.insert(key.into(), args);
                        } else if mode != "defineProps" {
                            let access = match mode {
                                "input" => Access::Input,
                                "output" => Access::Output,
                                "model" => Access::Model,
                                "computed" => Access::Computed,
                                _ => Access::Private,
                            };
                            let ty = annotation.map(ValueType::from).unwrap_or_else(|| match call
                                .arguments
                                .first()
                            {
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
                        if mode == "defineProps" || mode == "event" {
                            if mode == "defineProps" {
                                script.inputs(text, at)?;
                                script.props_object = true;
                            }
                            keep(&mut contract);
                            blank(&mut js, span);
                            continue;
                        }
                        if call.arguments.len() != 1 {
                            return Err(Error::new(at, "Expected one initializer"));
                        }
                        if mode == "computed" {
                            script.derived.insert(key.into());
                        }
                        if let Some(t) = &call.type_arguments
                            && !(mode != "computed"
                                && matches!(
                                    call.arguments[0],
                                    Argument::NumericLiteral(_)
                                        | Argument::BooleanLiteral(_)
                                        | Argument::StringLiteral(_)
                                        | Argument::UnaryExpression(_)
                                ))
                        {
                            let ty = t.span.source_text(body).trim_matches(['<', '>']).trim();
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
                        replacements.push((
                            call.span,
                            format!(
                                "__rv.{}(\"{key}\",{})",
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
        let mut code = String::from_utf8(js).unwrap();
        for (span, replacement) in replacements.into_iter().rev() {
            code.replace_range(span.start as usize..span.end as usize, &replacement);
        }
        if script.external {
            code.push_str("\n;\n");
            code.push_str(&std::mem::take(&mut script.code));
        }
        if !code.trim().is_empty() {
            script.code.push('\n');
            script.code.push_str(&code);
        }
        Ok((script, String::from_utf8(contract).unwrap()))
    }
}
