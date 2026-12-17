use ruvue_compiler::Generated;
fn encoded(expr: &str, ty: &str) -> String {
    if ty == "string" {
        format!("{expr}.to_string().encode()")
    } else {
        format!("{expr}.encode()")
    }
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
        if ty.starts_with('[') {
            let (pack, unpack) = list_code(ty);
            types.push("Kind::String".into());
            read += &format!(
                r#"{i}=>{{
              use slint::Model;
              let rows={get}.iter().map(|v|{pack}).collect::<Vec<_>>();
              Ok(Value::String(serde_json::Value::Array(rows).to_string()))
            }},"#
            );
            apply += &format!(
                r#"{i}=>{{
              let invalid=||Error::Type("Invalid list for {key}".into());
              let items:Vec<serde_json::Value>=serde_json::from_str(&String::decode(value)?).map_err(|_|invalid())?;
              let values=items.iter().map(|v|Ok({unpack})).collect::<Result<Vec<_>>>()?;
              app.set_rv_{key}(Rc::new(slint::VecModel::from(values)).into());
            }},"#
            );
            continue;
        }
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

fn list_code(ty: &str) -> (String, String) {
    if ty == "[string]" {
        return (
            "serde_json::json!(v.as_str())".into(),
            "slint::SharedString::from(v.as_str().ok_or_else(invalid)?)".into(),
        );
    }
    let mut encode = String::new();
    let mut decode = String::new();
    for (i, f) in ty[2..ty.len() - 2].split(',').enumerate() {
        let (name, kind) = f.split_once(':').unwrap();
        let getter = if kind == "string" { ".as_str()" } else { "" };
        encode += &format!(r#""{name}": v.{i}{getter},"#);
        let field = format!(r#"v.get("{name}").ok_or_else(invalid)?"#);
        let read = match kind {
            "string" => format!("slint::SharedString::from({field}.as_str().ok_or_else(invalid)?)"),
            "int" => format!(
                "i32::try_from({field}.as_i64().ok_or_else(invalid)?).map_err(|_|invalid())?"
            ),
            "float" => {
                format!("f32::decode(Value::Number({field}.as_f64().ok_or_else(invalid)?))?")
            }
            "bool" => format!("{field}.as_bool().ok_or_else(invalid)?"),
            _ => unreachable!(),
        };
        decode += &format!("{read},");
    }
    (
        format!("serde_json::json!({{{encode}}})"),
        format!("({decode})"),
    )
}
