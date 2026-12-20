//! Capture initial model values in the component instance that owns the form.
use super::*;
use ruvue_compiler::{Attribute, Setup};

pub(super) fn normalize(c: &mut Component) -> Result<(), (usize, String)> {
    fn editors(n: &mut UiNode, setup: &mut Setup) -> Result<(), (usize, String)> {
        let multi = n.tag == "textarea";
        if multi
            || n.tag == "input" && matches!(n.attribute("type"), None | Some("text" | "password"))
        {
            let at = n.byte;
            let mut initial = None;
            if !multi && let Some(value) = n.attribute("value") {
                initial = Some(value.to_owned());
                n.attributes.retain(|a| a.spelling != "value");
            }
            if multi && !n.children.is_empty() {
                if let [child] = n.children.as_slice()
                    && let Some(Content::Literal(v)) = &child.content
                {
                    initial = Some(v.strip_prefix('\n').unwrap_or(v).to_owned());
                    n.children.clear();
                } else {
                    return Err((
                        at,
                        "Use plain initial text or a writable model for textarea".into(),
                    ));
                }
            }
            if !n.attributes.iter().any(|a| a.role == Role::Model)
                && !n
                    .attributes
                    .iter()
                    .any(|a| a.role == Role::Binding && a.name == "value")
            {
                let key = format!("__rvEditor{at}");
                if setup.functions.contains_key(&key)
                    || setup.interface.properties.contains_key(&key)
                {
                    return Err((at, "Reserved editor name".into()));
                }
                setup.interface.properties.insert(
                    key.clone(),
                    Property {
                        ty: ValueType::String,
                        access: Access::Private,
                        required: false,
                    },
                );
                let value = serde_json::json!(initial.unwrap_or_default());
                writeln!(setup.code, "\n;const {key}=__rv.ref({key:?},{value});").unwrap();
                n.attributes.push(Attribute {
                    name: String::new(),
                    role: Role::Model,
                    spelling: "v-model".into(),
                    value: key,
                    byte: at,
                });
            } else if initial.is_some() {
                return Err((
                    at,
                    "Initialize the model instead of setting a second initial value".into(),
                ));
            }
            // Local forms do not serialize field names for network submission.
            n.attributes.retain(|a| a.spelling != "name");
        }
        for child in &mut n.children {
            editors(child, setup)?;
        }
        Ok(())
    }
    editors(&mut c.root, &mut c.setup)?;
    fn walk(n: &mut UiNode, setup: &mut Setup) -> Result<(), (usize, String)> {
        if n.tag != "form" {
            for child in &mut n.children {
                walk(child, setup)?;
            }
            return Ok(());
        }
        let mut models = BTreeSet::new();
        let mut has_reset = false;
        for node in n.descendants().into_iter().skip(1) {
            if node.tag == "form" {
                return Err((node.byte, "Forms cannot be nested".into()));
            }
            if node.tag == "button" && node.attribute("type") == Some("reset") {
                has_reset = true;
            }
            if !matches!(
                node.tag.as_str(),
                "input" | "textarea" | "select" | "switch"
            ) {
                continue;
            }
            if let Some(v) = node
                .attributes
                .iter()
                .find(|a| a.role == Role::Model)
                .map(|a| &a.value)
            {
                let v = v.trim();
                if !name(v) || !setup.interface.properties.contains_key(v) {
                    return Err((
                        node.byte,
                        "Use a local scalar model for a form field".into(),
                    ));
                }
                models.insert(v.to_owned());
            }
        }
        if has_reset && !models.is_empty() && n.attribute("@reset.prevent").is_none() {
            let reset = format!("__rvRestoreForm{}", n.byte);
            if setup.functions.contains_key(&reset)
                || setup.interface.properties.contains_key(&reset)
            {
                return Err((n.byte, "Reserved form handler name".into()));
            }
            let mut capture = vec![];
            let mut restore = String::new();
            for (i, key) in models.iter().enumerate() {
                capture.push(format!("{key}.value"));
                write!(restore, "{key}.value={reset}Initial[{i}];").unwrap();
            }
            writeln!(
                setup.code,
                "\n;const {reset}Initial=[{}];function {reset}(){{{restore}}}",
                capture.join(",")
            )
            .unwrap();
            setup.functions.insert(reset.clone(), vec![]);
            n.attributes.push(Attribute {
                byte: n.byte,
                role: Role::Event,
                spelling: "@restore".into(),
                name: "restore".into(),
                value: reset,
            });
        }
        Ok(())
    }
    walk(&mut c.root, &mut c.setup)
}
