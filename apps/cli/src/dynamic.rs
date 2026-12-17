use super::*;
use ruvue_compiler::Generated;
use std::io::Write;

pub struct Logic {
    pub path: PathBuf,
    pub source: String,
}
pub fn split(src: &mut String, o: &Options) -> Result<Option<Logic>> {
    let Ok(file) = ruvue_parser::parse(src) else {
        return Ok(None);
    };
    let Some(block) = file.script else {
        return Ok(None);
    };
    let base = block.body.as_ptr() as usize - src.as_ptr() as usize;
    let mut found = None;
    for line in block.body.lines() {
        let Some(spec) = line.trim().strip_prefix("import ") else {
            continue;
        };
        let spec = spec.trim().trim_end_matches(';').trim();
        let Some(q) = spec.chars().next().filter(|c| matches!(c, '\'' | '"')) else {
            continue;
        };
        let path = spec[1..].strip_suffix(q).ok_or("Expected quoted JS path")?;
        if !path.ends_with(".js") || !path.starts_with("./") || found.is_some() {
            return Err("Use one root import './logic.js' on its own line".into());
        }
        if o.engine == "native" {
            return Err(
                "Dynamic JS requires --engine quickjs, --engine v8 or runtime.engine in ruvue.json"
                    .into(),
            );
        }
        let at = base + (line.as_ptr() as usize - block.body.as_ptr() as usize);
        let path = o.entry.parent().unwrap().join(path);
        let source = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        found = Some((at, line.len(), Logic { path, source }));
    }
    Ok(found.map(|(at, n, l)| {
        src.replace_range(at..at + n, &" ".repeat(n));
        l
    }))
}
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_owned()
}
impl Logic {
    pub fn wrap(&self, g: &Generated) -> Result<String> {
        let mut init = String::new();

        for (i, (k, ty)) in g.models.iter().enumerate() {
            if !matches!(ty.as_str(), "int" | "float" | "string" | "bool") {
                return Err(format!("Unsupported dynamic model {k}: {ty}").into());
            }
            init += &format!("const {k}=globalThis.__rvRef({i});");
        }
        let mut exports = String::new();
        for k in g.events.keys() {
            exports += &format!(
                "if(typeof {k} !== 'function') throw Error('Missing handler {k}');globalThis.__rvEvent_{k}=(...a)=>{{{k}(...a)}};"
            );
        }

        Ok(format!(
            r#"(()=>{{"use strict";{init}
{}
;{exports}
}})();"#,
            self.source
        ))
    }
    pub fn check(&self, code: &str, engine: &str) -> Result<()> {
        let mut cmd = Command::new("cargo");
        if engine == "v8" {
            cmd.env("CARGO_TARGET_DIR", v8_cache()?);
        }
        let mut child = cmd
            .args(["run", "--quiet", "--locked", "--manifest-path"])
            .arg(root().join(format!("crates/ruvue-{engine}/Cargo.toml")))
            .args([
                "--bin",
                if engine == "v8" {
                    "ruvue-v8-check"
                } else {
                    "ruvue-js-check"
                },
            ])
            .stdin(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;
        child.stdin.take().unwrap().write_all(code.as_bytes())?;
        let out = child.wait_with_output()?;
        if !out.status.success() {
            return Err(format!(
                "{}: {}",
                self.path.display(),
                String::from_utf8_lossy(&out.stderr)
            )
            .into());
        }
        Ok(())
    }
}
fn encoded(expr: &str, ty: &str) -> String {
    if ty == "string" {
        format!("{expr}.to_string().encode()")
    } else {
        format!("{expr}.encode()")
    }
}
pub fn v8_cache() -> Result<PathBuf> {
    if let Some(path) = env::var_os("RUVUE_V8_TARGET_DIR") {
        return Ok(path.into());
    }
    // rusty_v8 on Windows needs its build directory on the registry drive.
    if cfg!(windows)
        && env::var_os("CARGO_HOME").is_none()
        && let Some(local) = env::var_os("LOCALAPPDATA")
    {
        return Ok(PathBuf::from(local).join("Ruvue/v8-cargo"));
    }
    if let Some(home) = env::var_os("CARGO_HOME") {
        return Ok(PathBuf::from(home).join("ruvue-v8-target"));
    }
    Ok(root().join("target/ruvue/v8-cargo"))
}
pub fn bridge(
    g: &Generated,
    engine: &str,
    preview: bool,
    policies: &std::collections::BTreeMap<String, String>,
) -> String {
    let hook = if preview {
        "fn wake(){} fn schedule(_: &App,_:&Rc<Mount>){}"
    } else {
        include_str!("../host/frame.rs.in")
    };
    let template = include_str!("../host/async.rs.in");
    let factory = if engine == "v8" {
        "ruvue_v8::V8"
    } else {
        "ruvue_quickjs::QuickJs"
    };
    let mut types = vec![];
    let mut read = String::new();
    let mut apply = String::new();
    for (i, (key, ty)) in g.models.iter().enumerate() {
        let get = format!("app.get_rv_{key}()");
        let (kind, rust) = match ty.as_str() {
            "int" => ("Int", "i32"),
            "float" => ("Float", "f32"),
            "bool" => ("Bool", "bool"),
            "string" => ("String", "String"),
            _ => unreachable!(),
        };
        types.push(format!("Kind::{kind}"));
        read += &format!("{i}=>Ok({}),", encoded(&get, ty));
        let (cmp, set) = if ty == "string" {
            ("v.as_str()", "v.into()")
        } else {
            ("v", "v")
        };
        apply += &format!(
            "{i}=>{{let v={rust}::decode(value)?;if {get}!={cmp}{{app.set_rv_{key}({set});}}}},"
        );
    }
    let mut install = String::new();
    for (key, types) in &g.events {
        let names = (0..types.len())
            .map(|i| format!("a{i}"))
            .collect::<Vec<_>>();
        let args = names
            .iter()
            .zip(types)
            .map(|(n, t)| encoded(n, t))
            .collect::<Vec<_>>()
            .join(",");
        let names = names.join(",");
        let policy = match policies.get(key).map(String::as_str) {
            Some("latest") => "Latest",
            Some("accumulate") => "Accumulate",
            _ => "Ordered",
        };
        install += &format!(
            r#"{{
 let weak=Rc::downgrade(mount);
 app.on_rv_event_{key}(move |{names}|{{
 if let Some(m)=weak.upgrade() && let Err(e)=m.event("__rvEvent_{key}",vec![{args}],Policy::{policy}){{m.fail(e)}}
 }});
 }}"#
        );
    }
    let types = types.join(",");
    format!(
        r#"
mod dynamic_host {{
{template}
const PREVIEW:bool={preview};
const TYPES:&[Kind]=&[{types}];
fn factory()->Result<Box<dyn ruvue_runtime::ScriptEngine>>{{Ok(Box::new({factory}::new()?))}}
fn read(app:&App,i:usize)->Result<Value>{{match i{{{read}_=>Err(Error::Closed)}}}}
fn write(app:&App,i:usize,value:Value)->Result<()>{{
 match i{{{apply}_=>return Err(Error::Closed)}}
 Ok(())
}}
{hook}
fn connect(app:&App,mount:&Rc<Mount>){{schedule(app,mount);{install}}}
}}
"#
    )
}
