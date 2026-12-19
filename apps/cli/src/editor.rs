//! A virtual module uses exactly the user's Rust text, even during incomplete edits.
use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::process::Stdio;

pub(super) fn position(prefix: &str) -> Value {
    json!({"line":prefix.bytes().filter(|&c| c==b'\n').count(),
        "character":prefix.rsplit('\n').next().unwrap_or_default().encode_utf16().count()})
}

fn formatted(source: &str, inline: bool, crlf: bool) -> Result<String> {
    let mut child = Command::new("rustfmt")
        .args([
            "--edition",
            "2024",
            "--emit",
            "stdout",
            "--config",
            "skip_children=true",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("Missing rustfmt input")?;
    let result = std::thread::scope(|scope| -> Result<_> {
        let input = scope.spawn(move || stdin.write_all(source.as_bytes()));
        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
        }
        input.join().map_err(|_| "Rust formatter input failed")??;
        Ok(String::from_utf8(output.stdout)?)
    })?;
    let mut body = result.replace("\r\n", "\n");
    if inline && !body.starts_with('\n') {
        body.insert(0, '\n');
    }
    if crlf {
        body = body.replace('\n', "\r\n");
    }
    Ok(body)
}

pub(super) fn module(o: &Options) -> Result<Value> {
    let component = if o.stdin {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        text
    } else {
        fs::read_to_string(&o.entry)?
    };
    let block = ruvue_parser::parse(&component)
        .map_err(|e| format!("{}: {}", e.offset, e.message))?
        .script
        .ok_or("Missing Rust script")?;
    let offset = block.body.as_ptr() as usize - component.as_ptr() as usize;
    let dir = o.entry.parent().ok_or("Missing component directory")?;
    let resolver = o
        .project
        .as_ref()
        .map(|p| p.resolver())
        .unwrap_or_else(|| ruvue_compiler::Resolver::standalone(dir));
    let (external, source) =
        ruvue_compiler::rust::script_source(block.attributes, block.body, offset, dir, &resolver)
            .map_err(|e| e.message)?;
    let inline = external.is_none();
    let file = external.as_ref().unwrap_or(&o.entry);
    let start = if inline { offset } else { 0 };
    let input = if inline { &component } else { &source };
    let end = start + source.len();
    let range = json!({"start":position(&input[..start]),"end":position(&input[..end])});
    let mut data = json!({"languageId":"rust","edition":"2024","inline":inline,"file":file,
        "sourceHash":format!("{:x}",Sha256::digest(input.as_bytes())),
        "text":source,"byte":start,"endByte":end,"range":range});
    if o.format {
        let new = formatted(&source, inline, input.contains("\r\n"))?;
        data["edit"] = json!({"range":range,"newText":new});
    }
    Ok(data)
}
