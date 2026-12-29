//! Ordered compilation requests for local tools. Each entry uses the ordinary
//! project discovery and compilation path. No application state crosses entries.
use super::{ExitCode, Options, PathBuf, Result, json, json_error, packages};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: u64,
    entry: PathBuf,
}

pub(super) fn run(options: Options) -> ExitCode {
    match serve(&options, io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Compilation batch failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn serve(options: &Options, input: impl BufRead, mut output: impl Write) -> Result<()> {
    let mut completed = 0;
    let mut sources = Sources::default();
    for line in input.lines() {
        let request: Request = serde_json::from_str(&line?)?;
        if request.id != completed || request.entry.as_os_str().is_empty() {
            return Err(format!("Expected request {completed} with an entry path").into());
        }
        let mut item = options.clone();
        item.entry = request.entry;
        let result = packages::dispatch(item).unwrap_or_else(json_error);
        if options.emit_rust {
            // The import runner drains this entry's trace before sending the next request.
            io::stderr().flush()?;
            sources.write(options, completed, result, &mut output)?;
        } else {
            let diagnostics = result["diagnostics"]
                .as_array()
                .ok_or("Missing diagnostics")?;
            let reply = json!({
                "schemaVersion":1, "id":completed, "ok":result["ok"] != false,
                "diagnostics":diagnostics
            });
            writeln!(output, "{reply}")?;
        }
        output.flush()?;
        completed += 1;
    }
    // Consumers must require this receipt *and* successful process exit. In
    // particular, a dirty pinned renderer invalidates the entire batch.
    let profile = options.batch_renderer.as_ref().ok_or("Missing renderer")?;
    let current = ruvue_build::Renderer::resolve(options.ruvis_path.as_deref())?;
    if current.root != profile.root || current.features != profile.features {
        return Err("Renderer changed during compilation batch".into());
    }
    writeln!(
        output,
        "{}",
        json!({"schemaVersion":1,"completed":completed})
    )?;
    output.flush()?;
    Ok(())
}

// Internal handoff from a full standalone check. Every request still runs
// lowering, native checks, bindings and generation before this point.
pub(super) fn stage(check: &mut super::Value, source: String) {
    check["_unassembled"] = source.into();
}

// Map the complete input of the pure renderer specialization to the digest
// of a body already sent on this stream. Never retain user source or programs.
#[derive(Default)]
struct Sources(HashMap<[u8; 32], sha2::digest::Output<Sha256>>);

impl Sources {
    fn write(
        &mut self,
        options: &Options,
        id: u64,
        mut check: super::Value,
        output: &mut impl Write,
    ) -> Result<()> {
        let ok = check["ok"] != false;
        check["ok"] = ok.into();
        check["schemaVersion"] = 1.into();
        let mut body = String::new();
        let mut hash = None;
        if ok {
            let fields = check.as_object_mut().ok_or("Missing full check result")?;
            if let Some(super::Value::String(raw)) = fields.remove("_unassembled") {
                let key: [u8; 32] = Sha256::digest(raw.as_bytes()).into();
                if let Some(previous) = self.0.get(&key) {
                    hash = Some(*previous);
                } else {
                    let profile = options.batch_renderer.as_ref().ok_or("Missing renderer")?;
                    body = profile.features.assemble(&raw).into_owned();
                    let digest = source_digest(&mut body)?;
                    if self.0.len() < 1024 {
                        self.0.insert(key, digest);
                    }
                    hash = Some(digest);
                }
            } else if let Some(super::Value::String(source)) = fields.remove("rust") {
                // A package resolves its own renderer. Never share its specialization.
                body = source;
                hash = Some(source_digest(&mut body)?);
            } else {
                return Err("Missing generated Rust".into());
            }
        }
        let header = json!({"schemaVersion":1, "id":id, "check":check, "rustBytes":body.len(),
            "rustSha256":hash.map(|bytes| format!("{bytes:x}"))});
        let mut line = serde_json::to_vec(&header)?;
        line.push(b'\n');
        output.write_all(&line)?;
        output.write_all(body.as_bytes())?;
        Ok(())
    }
}

fn source_digest(body: &mut String) -> Result<sha2::digest::Output<Sha256>> {
    if body.is_empty() {
        return Err("Empty generated Rust".into());
    }
    if !body.ends_with('\n') {
        body.push('\n');
    }
    Ok(Sha256::digest(body.as_bytes()))
}
