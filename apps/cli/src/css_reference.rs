//! Optional CSS diagnostics. The standalone executable owns all Stylo dependencies.
use super::{Command, Path, PathBuf, Result, Value, env, fs, json};
use serde::Deserialize;
use std::{collections::BTreeSet, io::Write, process::Stdio};

#[derive(Deserialize)]
struct Issue {
    line: usize,
    column: usize,
    message: String,
}
#[derive(Deserialize)]
struct Reply {
    diagnostics: Vec<Issue>,
    rules: usize,
}

fn reference(input: Vec<u8>) -> Result<Vec<Reply>> {
    let tool = match env::var_os("RUVUE_CSS_REFERENCE") {
        Some(p) => PathBuf::from(p),
        None => {
            env::current_exe()?.with_file_name(format!("css-reference{}", env::consts::EXE_SUFFIX))
        }
    };
    let mut child = Command::new(&tool)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| {
            format!(
                "Cannot start {} ({err}). Build tools/css-reference and set RUVUE_CSS_REFERENCE to the executable.",
                tool.display()
            )
        })?;
    let mut stdin = child.stdin.take().ok_or("Missing CSS reference input")?;
    // Drain output concurrently. A sheet with many diagnostics can fill stdout
    // before the last input has been written.
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let out = child.wait_with_output()?;
    let sent = writer.join().map_err(|_| "CSS reference input failed")?;
    if !out.status.success() {
        return Err(format!(
            "CSS reference exited with {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    sent?;
    String::from_utf8(out.stdout)?
        .lines()
        .map(|line| {
            let data: Value = serde_json::from_str(line)?;
            if let Some(error) = data["error"].as_str() {
                return Err(format!("CSS reference: {error}").into());
            }
            Ok(serde_json::from_value(data)?)
        })
        .collect()
}

// cssparser counts UTF-16 code units and treats CRLF as one newline.
// Ruvue diagnostics address UTF-8 bytes, with one-based character columns.
fn location(css: &str, line: usize, column: usize) -> Result<usize> {
    let mut at = (1, 1);
    let mut chars = css.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if at == (line, column) {
            return Ok(i);
        }
        if matches!(c, '\r' | '\n' | '\x0c') {
            if c == '\r' && chars.peek().is_some_and(|(_, ch)| *ch == '\n') {
                chars.next();
            }
            at = (at.0 + 1, 1);
        } else {
            at.1 += c.len_utf16();
        }
    }
    if at == (line, column) {
        Ok(css.len())
    } else {
        Err("Invalid CSS reference location".into())
    }
}

pub(super) fn attach(result: &mut Value, entry: &Path, sources: &[PathBuf]) -> Result<()> {
    // Keep the compiler's original diagnostics if the optional process fails.
    if let Err(err) = inspect(result, entry, sources) {
        result["ok"] = false.into();
        result["cssReference"] = json!({"engine":"stylo","failed":true});
        result["diagnostics"]
            .as_array_mut()
            .ok_or("Missing check diagnostics")?
            .push(json!({
                "code":"RV9105", "source":"stylo", "severity":"error", "message":err.to_string()
            }));
    }
    Ok(())
}

fn inspect(result: &mut Value, entry: &Path, sources: &[PathBuf]) -> Result<()> {
    let mut seen = BTreeSet::new();
    let mut sheets = vec![];
    let mut input = vec![];
    let mut skipped = vec![];
    for path in std::iter::once(entry).chain(sources.iter().map(PathBuf::as_path)) {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if path != entry && !matches!(ext, "rv" | "vue" | "ruvue" | "css") {
            continue;
        }
        if !path.is_file() || !seen.insert(path.canonicalize()?) {
            continue;
        }
        let text = fs::read_to_string(path)?;
        let mut push = |css: &str, offset: usize| -> Result<()> {
            serde_json::to_writer(&mut input, &json!({"css":css}))?;
            input.push(b'\n');
            let prefix = &text[..offset];
            sheets.push((
                path,
                offset,
                prefix.matches('\n').count(),
                prefix
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .count(),
                css.to_owned(),
            ));
            Ok(())
        };
        if ext == "css" {
            push(&text, 0)?;
        } else if let Ok(component) = ruvue_parser::parse(&text) {
            for block in component.styles {
                if block.body.trim().is_empty() {
                    continue;
                }
                if !matches!(block.attributes.trim(), "" | "scoped") {
                    skipped.push(path);
                    continue;
                }
                let offset = block.body.as_ptr() as usize - text.as_ptr() as usize;
                push(block.body, offset)?;
            }
        } else {
            skipped.push(path);
        }
    }
    let replies = if sheets.is_empty() {
        vec![]
    } else {
        reference(input)?
    };
    if replies.len() != sheets.len() {
        return Err("Incomplete CSS reference response".into());
    }
    let mut diagnostics = vec![];
    let rules: usize = replies.iter().map(|r| r.rules).sum();
    let count = sheets.len();
    for ((file, offset, lines, columns, css), reply) in sheets.into_iter().zip(replies) {
        for issue in reply.diagnostics {
            let i = location(&css, issue.line, issue.column)?;
            let prefix = &css[..i];
            let n = prefix.matches('\n').count();
            let column = 1
                + prefix
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .count()
                + if n == 0 { columns } else { 0 };
            diagnostics.push(
                json!({"code":"RV9103","source":"stylo","severity":"error","file":file,
                "byte":offset+i,"line":lines+n+1,"column":column,"message":issue.message}),
            );
        }
    }
    if !diagnostics.is_empty() || !skipped.is_empty() {
        result["ok"] = false.into();
    }
    result["cssReference"] = json!({"engine":"stylo","sheets":count,"rules":rules,
        "issues":diagnostics.len(),"skipped":skipped});
    for file in skipped {
        diagnostics.push(json!({"code":"RV9104","source":"stylo","severity":"error","file":file,"message":"Unable to check this component or style block as plain CSS"}));
    }
    result["diagnostics"]
        .as_array_mut()
        .ok_or("Missing check diagnostics")?
        .extend(diagnostics);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn css_offsets_include_surrogate_pairs_and_crlf() {
        let css = "中🙂abc\r\nx";
        assert_eq!(location(css, 1, 4).unwrap(), "中🙂".len());
        assert_eq!(location(css, 2, 1).unwrap(), css.len() - 1);
        assert!(location(css, 1, 3).is_err());
        assert!(location(css, 0, 0).is_err());
    }
}
