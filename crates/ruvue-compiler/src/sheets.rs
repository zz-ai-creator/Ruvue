use super::*;
use cssparser::{Parser, Token};
use std::path::PathBuf;

struct Loader<'a> {
    resolve: &'a Resolver,
    stack: Vec<PathBuf>,
    rules: Vec<StyleRule>,
    files: BTreeSet<PathBuf>,
    visits: usize,
    frames: [Vec<Keyframes>; 2],
}
impl Loader<'_> {
    fn import(
        &mut self,
        dir: &Path,
        name: &str,
        at: usize,
        scope: Option<usize>,
        direct: bool,
    ) -> Result<()> {
        // CSS permits an adjacent filename without an explicit "./".
        let adjacent;
        let name = if name.contains('/') {
            name
        } else {
            adjacent = format!("./{name}");
            &adjacent
        };
        let file = self
            .resolve
            .resolve(dir, ResourceKind::Style, name)
            .map_err(|m| Error::new(at, m))?;
        self.visits += 1;
        if self.stack.contains(&file) || self.stack.len() >= 64 || self.visits > 4096 {
            return Err(Error::new(
                at,
                format!(
                    "CSS import cycle or excessive expansion at {}",
                    file.display()
                ),
            ));
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|e| Error::new(at, format!("{}: {e}", file.display())))?;
        self.files.insert(file.clone());
        self.stack.push(file.clone());
        let result = self.sheet(file.parent().unwrap(), &text, 0, scope, direct);
        self.stack.pop();
        result.map_err(|e| {
            Error::new(
                at,
                format!("{}:{}: {}", file.display(), e.offset, e.message),
            )
        })
    }
    fn sheet(
        &mut self,
        dir: &Path,
        text: &str,
        base: usize,
        scope: Option<usize>,
        direct: bool,
    ) -> Result<()> {
        let mut p = Parser::new(text);
        loop {
            let pos = p.position().byte_index();
            let token = p.next();
            let is_import =
                matches!(&token, Ok(Token::AtKeyword(k)) if k.eq_ignore_ascii_case("import"));
            // Named order statements may precede imports. Leave layer blocks to
            // the normal stylesheet parser so later imports remain invalid.
            if matches!(token,Ok(Token::AtKeyword(k)) if k.eq_ignore_ascii_case("layer")) {
                while let Ok(t) = p.next() {
                    if matches!(t, Token::Semicolon | Token::CurlyBracketBlock) {
                        break;
                    }
                }
                let end = p.position().byte_index();
                if text[pos..end].ends_with(';') {
                    self.rules.extend(css::parse(&text[pos..end], base + pos)?);
                    continue;
                }
            }
            if !is_import {
                let file = self.stack.last().filter(|_| direct);
                let mut recovery = css::Recovery::default();
                if file.is_some() && std::env::var_os("RUVUE_CSS_TRACE").is_some() {
                    recovery.trace =
                        Some(|stage, offset| eprintln!("css-recovery {stage} {offset}"));
                }
                let (mut rules, mut frames) =
                    css::sheet(&text[pos..], base + pos, file.map(|_| &mut recovery))?;
                if let (Some(file), Some(first)) = (file, recovery.first) {
                    css_diagnostics::warn(
                        file,
                        first.offset,
                        format!(
                            "CSS recovery skipped {} rules/selector branches and {} declarations. First issue: {}",
                            recovery.rules, recovery.declarations, first.message
                        ),
                    );
                }
                if let Some(file) = file {
                    for set in &mut frames {
                        set.recovery_source = Some(file.clone());
                    }
                }
                self.frames[scope.is_some() as usize].extend(frames);
                let warnings = direct.then(Default::default);
                for rule in &mut rules {
                    rule.css_warnings = warnings.clone();
                    if rule.local_prefix.is_some() && scope.is_none() {
                        return Err(Error::new(
                            rule.byte,
                            ":deep() and :global() require a scoped stylesheet",
                        ));
                    }
                    rule.scope = if rule.local_prefix == Some(0) {
                        None
                    } else {
                        scope
                    };
                    rule.origin = self.stack.last().cloned();
                }
                self.rules.extend(rules);
                return Ok(());
            }
            let bad = || {
                Error::new(
                    base + pos,
                    "Expected @import with a quoted CSS path and a semicolon before rules",
                )
            };
            let path = p.expect_string_cloned().map_err(|_| bad())?;
            let layer = if p.try_parse(|p| p.expect_function_matching("layer")).is_ok() {
                Some(p.parse_nested_block(css::layer_name).map_err(|_| bad())?)
            } else {
                None
            };
            p.expect_semicolon().map_err(|_| bad())?;
            let first = self.rules.len();
            let index = scope.is_some() as usize;
            let start = self.frames[index].len();
            self.import(dir, &path, base + pos, scope, false)?;
            if let Some(name) = layer {
                for set in &mut self.frames[index][start..] {
                    set.layer.splice(0..0, name.clone());
                }
                for rule in &mut self.rules[first..] {
                    rule.layer.splice(0..0, name.clone());
                }
                self.rules.insert(first, css::marker(name, base + pos));
            }
        }
    }
}
/// Check a public stylesheet even if no mounted component imports it yet.
pub fn dependencies(file: &Path, resolve: &Resolver) -> Result<BTreeSet<PathBuf>> {
    let mut loader = Loader {
        resolve,
        stack: vec![],
        rules: vec![],
        files: BTreeSet::new(),
        visits: 0,
        frames: Default::default(),
    };
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::new(0, "Expected UTF-8 stylesheet name"))?;
    loader.import(file.parent().unwrap(), name, 0, None, true)?;
    Ok(loader.files)
}

pub fn load(
    src: &str,
    dir: &Path,
    blocks: &[ruvue_parser::Block<'_>],
    imports: &[(String, usize)],
    resolve: &Resolver,
    files: &mut Vec<PathBuf>,
) -> Result<Vec<StyleRule>> {
    let mut loader = Loader {
        resolve,
        stack: vec![],
        rules: vec![],
        files: BTreeSet::new(),
        visits: 0,
        frames: Default::default(),
    };
    for (name, at) in imports {
        loader.import(dir, name, *at, None, false)?;
    }
    for block in blocks {
        let at = block.body.as_ptr() as usize - src.as_ptr() as usize;
        let mut attrs = block.attributes.trim();
        let mut scoped = false;
        let mut file = None;
        while !attrs.is_empty() {
            if let Some(tail) = attrs
                .strip_prefix("scoped")
                .filter(|s| !scoped && (s.is_empty() || s.starts_with(char::is_whitespace)))
            {
                scoped = true;
                attrs = tail.trim_start();
                continue;
            }
            let bad = || Error::new(at, "Expected optional scoped and quoted src on style");
            let tail = attrs
                .strip_prefix("src")
                .filter(|_| file.is_none())
                .ok_or_else(bad)?
                .trim_start()
                .strip_prefix('=')
                .ok_or_else(bad)?
                .trim_start();
            let quote = tail
                .chars()
                .next()
                .filter(|c| matches!(c, '"' | '\''))
                .ok_or_else(bad)?;
            let (name, rest) = tail[1..].split_once(quote).ok_or_else(bad)?;
            file = Some(name);
            attrs = rest.trim_start();
        }
        if let Some(file) = file {
            if !block.body.trim().is_empty() {
                return Err(Error::new(at, "style src cannot have a body"));
            }
            loader.import(dir, file, at, scoped.then_some(0), true)?
        } else {
            loader.sheet(dir, block.body, at, scoped.then_some(0), false)?
        }
    }
    for rule in &mut loader.rules {
        let index = rule.scope.is_some() as usize;
        let mut warnings = Vec::new();
        let mut collect = |e: css::Error| warnings.push(e);
        let warn = rule
            .css_warnings
            .is_some()
            .then_some(&mut collect as &mut dyn FnMut(css::Error));
        css::bind_frames(std::slice::from_mut(rule), &loader.frames[index], warn).map_err(
            |error| Error {
                file: rule.origin.clone(),
                offset: error.offset,
                message: error.message,
            },
        )?;
        for e in warnings {
            css_diagnostics::warn(
                rule.origin.as_deref().unwrap_or(Path::new("<style>")),
                e.offset,
                e.message,
            );
        }
    }
    files.extend(loader.files);
    Ok(loader.rules)
}

pub fn inline(n: &mut UiNode, rules: &mut Vec<StyleRule>) -> Result<()> {
    for a in &mut n.attributes {
        if a.role == Role::Literal && a.name == "style" {
            let key = format!("rvInline{}", a.byte);
            let mut parsed = css::parse(&format!(".{key}{{{}}}", a.value), a.byte)?;
            if parsed.len() != 1 {
                return Err(Error::new(a.byte, "Expected inline declarations"));
            }
            parsed[0].class = format!("!{key}");
            rules.extend(parsed);
            a.name = "class".into();
            a.value = format!("!{key}");
            a.spelling = format!("$inline{}", a.byte);
        }
    }
    for child in &mut n.children {
        inline(child, rules)?
    }
    Ok(())
}
