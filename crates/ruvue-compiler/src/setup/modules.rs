//! Compile a finite graph of helper modules into per-setup lexical scopes.
use super::*;
use oxc_ast::ast::Declaration;
use std::{fmt::Write, path::PathBuf};
type ModuleResult<T> = std::result::Result<T, String>;

#[derive(Default)]
pub(super) struct Modules {
    stack: Vec<PathBuf>,
    loaded: BTreeMap<PathBuf, (String, BTreeSet<String>)>,
    pub native: crate::native::Imports,
    pub prelude: String,
    pub effects: String,
}
impl Modules {
    pub fn files(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.loaded.keys().cloned()
    }

    pub fn bind(
        &mut self,
        import: &ImportDeclaration<'_>,
        src: &str,
        dir: &Path,
        resolver: &Resolver,
        setup: bool,
    ) -> ModuleResult<String> {
        if import.import_kind.is_type() {
            return Ok(String::new());
        }
        let name = import
            .source
            .value
            .as_str()
            .ok_or("Invalid script import")?;
        if name == "ruvue/bridge" {
            let mut code = String::new();
            for spec in import
                .specifiers
                .as_ref()
                .ok_or("Use import { on } from 'ruvue/bridge'")?
            {
                let ImportDeclarationSpecifier::ImportSpecifier(s) = spec else {
                    return Err("Expected named bridge import".into());
                };
                if s.imported.span().source_text(src) != "on" {
                    return Err("ruvue/bridge exports on".into());
                }
                writeln!(code,"const {}=(name,fn)=>globalThis.__rvListen(name,fn,typeof onUnmounted==='function'?onUnmounted:null,typeof __rvNativeScope==='undefined'?null:__rvNativeScope);",s.local.name).unwrap();
            }
            return Ok(code);
        }
        let local = name.ends_with(".rs") || name.ends_with(".ts") || name.ends_with(".js");
        let file = if local {
            Some(resolver.resolve(
                dir,
                if name.ends_with(".rs") {
                    ResourceKind::Native
                } else {
                    ResourceKind::Script
                },
                name,
            )?)
        } else {
            None
        };
        if import.specifiers.is_none() {
            let f = file.ok_or("Use named imports from packages")?;
            if ResourceKind::Native.accepts(&f) {
                return Err("Use named imports for Rust functions".into());
            }
            self.ensure(f, resolver, setup)?;
            return Ok(String::new());
        }
        let mut code = String::new();
        for spec in import.specifiers.iter().flatten() {
            let (key, local) = match spec {
                ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type() => {
                    continue;
                }
                ImportDeclarationSpecifier::ImportSpecifier(s) => {
                    (s.imported.span().source_text(src), s.local.name.as_str())
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                    ("default", s.local.name.as_str())
                }
                _ => return Err("Use named or default script imports".into()),
            };
            let (path, item) = if let Some(f) = &file {
                (f.clone(), key.to_owned())
            } else {
                resolver
                    .symbol(dir, name, key)?
                    .ok_or_else(|| format!("Expected public function {key} from {name}"))?
            };
            code.push_str(&self.named(path, &item, local, resolver)?);
        }
        Ok(code)
    }

    fn ensure(&mut self, file: PathBuf, resolver: &Resolver, effect: bool) -> ModuleResult<()> {
        if !self.loaded.contains_key(&file) {
            if self.stack.contains(&file) || self.stack.len() >= 64 {
                return Err(format!(
                    "Script import cycle or excessive depth at {}",
                    file.display()
                ));
            }
            self.stack.push(file.clone());
            let entry = self
                .load(&file, resolver, effect)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            self.stack.pop();
            self.loaded.insert(file, entry);
        }
        Ok(())
    }
    pub fn named(
        &mut self,
        file: PathBuf,
        key: &str,
        local: &str,
        resolver: &Resolver,
    ) -> ModuleResult<String> {
        self.ensure(file.clone(), resolver, false)?;
        let (module, exports) = &self.loaded[&file];
        if !exports.contains(key) {
            return Err(format!("{} does not export '{key}'", file.display()));
        }
        if ResourceKind::Native.accepts(&file) && self.native.insert((file.clone(), key.to_owned()))
        {
            let m = crate::native::Native::parse(&file)?;
            let f = &m.functions[key];
            let handles = f
                .parameters
                .iter()
                .enumerate()
                .filter_map(|(i, (_, ty))| ty.contains("Handle").then_some(i))
                .collect::<Vec<_>>();
            let mode = if f.returns == "()" {
                0
            } else if f.returns == "SurfaceSource" {
                3
            } else if f.returns.contains("Handle") {
                2
            } else {
                1
            };
            writeln!(self.prelude,r#"{module}[{key:?}]=globalThis.__rvNativeCall({}_{key},{key:?},{},{},{handles:?},{mode},typeof __rvNativeScope==="undefined"?null:__rvNativeScope);"#,m.id,f.parameters.len(),f.asynchronous).unwrap();
        }
        Ok(format!("const {local}={module}[{key:?}];\n"))
    }
    fn load(
        &mut self,
        file: &Path,
        resolver: &Resolver,
        side_effect: bool,
    ) -> ModuleResult<(String, BTreeSet<String>)> {
        if ResourceKind::Native.accepts(file) {
            let module = crate::native::Native::parse(file)?;
            let id = format!("__rvModule{}", self.loaded.len());
            writeln!(self.prelude, "const {id}=Object.create(null);").unwrap();
            return Ok((id, module.functions.into_keys().collect()));
        }
        let src = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        let arena = Allocator::default();
        let ty = if file.extension().is_some_and(|ext| ext == "ts") {
            SourceType::ts()
        } else {
            SourceType::mjs()
        };
        let ast = oxc_parser::Parser::new(&arena, &src, ty).parse();
        if let Some(e) = ast.diagnostics.first() {
            return Err(e.to_string());
        }
        let mut bytes = src.as_bytes().to_vec();
        let mut types = SetupScan::default();
        types.visit_program(&ast.program);
        for span in types.annotations {
            blank(&mut bytes, span)
        }
        let mut exports = BTreeMap::<String, String>::new();
        let mut imports = String::new();
        for stmt in &ast.program.body {
            let span = stmt.span();
            match stmt {
                Statement::ImportDeclaration(i) => {
                    imports.push_str(&self.bind(
                        i,
                        &src,
                        file.parent().unwrap(),
                        resolver,
                        false,
                    )?);
                    blank(&mut bytes, span);
                }
                Statement::ExportDeclaration(e) => {
                    blank(
                        &mut bytes,
                        Span::new(span.start, e.declaration.span().start),
                    );
                    match &e.declaration {
                        Declaration::FunctionDeclaration(f) => {
                            let id =
                                f.id.as_ref()
                                    .ok_or("Expected named function")?
                                    .name
                                    .to_string();
                            exports.insert(id.clone(), id);
                        }
                        Declaration::VariableDeclaration(v)
                            if v.kind == VariableDeclarationKind::Const =>
                        {
                            for d in &v.declarations {
                                let BindingPattern::BindingIdentifier(id) = &d.id else {
                                    return Err("Expected simple exported constants".into());
                                };
                                exports.insert(id.name.to_string(), id.name.to_string());
                            }
                        }
                        Declaration::TSInterfaceDeclaration(_)
                        | Declaration::TSTypeAliasDeclaration(_) => blank(&mut bytes, span),
                        _ => return Err("Export functions or constants in script modules".into()),
                    }
                }
                Statement::ExportNamedDeclaration(e) => {
                    for s in &e.specifiers {
                        if !e.export_kind.is_type() && !s.export_kind.is_type() {
                            exports.insert(
                                s.exported.span().source_text(&src).into(),
                                s.local.span().source_text(&src).into(),
                            );
                        }
                    }
                    blank(&mut bytes, span);
                }
                Statement::ExportDefaultDeclaration(e) => {
                    // Replace only the prefix so type-erasure offsets stay valid.
                    let start = span.start as usize;
                    let end = e.declaration.span().start as usize;
                    blank(&mut bytes, Span::new(span.start, end as u32));
                    let prefix = b"const __rvD=";
                    bytes[start..start + prefix.len()].copy_from_slice(prefix);
                    exports.insert("default".into(), "__rvD".into());
                }
                Statement::TSTypeAliasDeclaration(_) | Statement::TSInterfaceDeclaration(_) => {
                    blank(&mut bytes, span)
                }
                Statement::ExportFromDeclaration(export) => {
                    if export.with_clause.is_some() {
                        return Err("Unsupported export attributes".into());
                    }
                    let path = export
                        .source
                        .value
                        .as_str()
                        .ok_or("Invalid re-export source")?;
                    let dir = file.parent().unwrap();
                    for spec in &export.specifiers {
                        if export.export_kind.is_type() || spec.export_kind.is_type() {
                            continue;
                        }
                        let name = spec.exported.span().source_text(&src);
                        let key = spec.local.span().source_text(&src);
                        let (target, item) = if path.ends_with(".ts") || path.ends_with(".js") {
                            (
                                resolver.resolve(dir, ResourceKind::Script, path)?,
                                key.to_string(),
                            )
                        } else {
                            resolver
                                .symbol(dir, path, key)?
                                .ok_or_else(|| format!("Unknown re-export {key} from {path}"))?
                        };
                        let local = format!("__rvExport{}", exports.len());
                        imports.push_str(&self.named(target, &item, &local, resolver)?);
                        if exports.insert(name.to_string(), local).is_some() {
                            return Err(format!("Duplicate export {name}"));
                        }
                    }
                    blank(&mut bytes, span);
                }
                Statement::ExportAllDeclaration(_) => {
                    return Err("Use named script re-exports".into());
                }
                _ => {}
            }
        }
        let body = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        let parsed = oxc_parser::Parser::new(&arena, &body, SourceType::mjs()).parse();
        if let Some(e) = parsed.diagnostics.first() {
            return Err(format!("Expected erasable TypeScript or JavaScript: {e}"));
        }
        let id = format!("__rvModule{}", self.loaded.len());
        if side_effect && exports.is_empty() {
            // Plain setup includes share access to the component's reactive bindings.
            writeln!(self.effects, "\n;{imports}\n{body}\n;").unwrap();
        } else {
            let values = exports
                .iter()
                .map(|(key, local)| format!("[{key:?}]:{local}"))
                .collect::<Vec<_>>()
                .join(",");
            writeln!(
                self.prelude,
                "const {id}=(()=>{{\n{imports}\n{body}\n;return {{{values}}};\n}})();"
            )
            .unwrap();
        }
        Ok((id, exports.into_keys().collect()))
    }
}

/// Validate and track a public script even when no current view uses it.
pub fn script_dependencies(file: &Path, resolver: &Resolver) -> ModuleResult<BTreeSet<PathBuf>> {
    let file = file.canonicalize().map_err(|e| e.to_string())?;
    let mut modules = Modules::default();
    modules.stack.push(file.clone());
    modules
        .load(&file, resolver, false)
        .map_err(|msg| format!("{}: {msg}", file.display()))?;
    Ok(modules.files().chain([file]).collect())
}

pub fn validate_symbol(
    file: &Path,
    key: &str,
    resolver: &Resolver,
) -> ModuleResult<BTreeSet<PathBuf>> {
    let mut modules = Modules::default();
    modules.named(file.into(), key, "unused", resolver)?;
    Ok(modules.files().collect())
}

pub fn script_api(file: &Path, key: &str) -> ModuleResult<String> {
    let src = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let arena = Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &src, SourceType::ts()).parse();
    for stmt in &parsed.program.body {
        if let Statement::ExportDeclaration(e) = stmt
            && let Declaration::FunctionDeclaration(f) = &e.declaration
            && f.id.as_ref().is_some_and(|id| id.name == key)
        {
            let end = f.body.as_ref().map_or(f.span.end, |body| body.span.start);
            return Ok(src[f.params.span.start as usize..end as usize]
                .trim()
                .into());
        }
    }
    Ok("value".into())
}
