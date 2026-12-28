//! Native choice controls lower to the same role, binding and popup contracts
//! available to component authors. HTML literals are serialized as data.
use super::*;
use ruvue_compiler::{Attribute, Setup};
use serde_json::json;

type ResultAt<T> = Result<T, (usize, String)>;

fn attr(key: &str, value: impl Into<String>, at: usize) -> Attribute {
    let (role, name) = match key.as_bytes()[0] {
        b'@' => (Role::Event, &key[1..]),
        b':' => (Role::Binding, &key[1..]),
        _ if key == "v-model" => (Role::Model, ""),
        _ => (Role::Literal, key),
    };
    Attribute {
        name: name.into(),
        spelling: key.into(),
        value: value.into(),
        byte: at,
        role,
    }
}
fn take(n: &mut UiNode, key: &str) -> Option<Attribute> {
    n.attributes
        .iter()
        .position(|a| a.name == key || a.spelling == key)
        .map(|i| n.attributes.remove(i))
}
fn literal(n: &mut UiNode, key: &str) -> ResultAt<Option<String>> {
    match take(n, key) {
        Some(a) if a.role != Role::Literal => Err((a.byte, format!("Expected literal {key}"))),
        a => Ok(a.map(|v| v.value)),
    }
}
fn class(n: &mut UiNode, value: &str) {
    if let Some(a) = n
        .attributes
        .iter_mut()
        .find(|a| a.name == "class" && a.role == Role::Literal)
    {
        a.value = format!("{value} {}", a.value)
    } else {
        n.attributes.push(attr("class", value, n.byte))
    }
}
fn element(tag: &str, at: usize) -> UiNode {
    UiNode {
        inline_children: vec![],
        tag: tag.into(),
        component_sites: vec![],
        scopes: vec![0],
        imported: false,
        source_tag: tag.into(),
        flow: Flow::Always,
        byte: at,
        root: false,
        attributes: vec![],
        children: vec![],
        raw_text: None,
        origin: None,
        conditional: false,
        content: None,
    }
}
fn role(n: &mut UiNode, role: &str) -> ResultAt<()> {
    let role = if role == "checkbox" && n.attribute("role") == Some("switch") {
        "switch"
    } else {
        role
    };
    if let Some(a) = take(n, "role") {
        if a.role != Role::Literal || a.value != role {
            return Err((a.byte, format!("Expected role={role}")));
        }
        n.attributes.push(selector_input(&a));
    }
    // Keep authored ARIA values distinct from the native defaults created below.
    let authored = n
        .attributes
        .iter()
        .filter(|a| {
            a.role == Role::Literal
                && (a.name == "aria-required"
                    || n.source_tag == "progress"
                        && matches!(a.name.as_str(), "aria-valuemax" | "aria-valuenow"))
        })
        .map(selector_input)
        .collect::<Vec<_>>();
    n.attributes.extend(authored);
    n.tag = "div".into();
    n.attributes.push(attr("role", role, n.byte));
    // Preserve required independently from aria-required. The former
    // participates in validity, both contribute to accessible semantics.
    Ok(())
}
fn register(
    setup: &mut Setup,
    key: &str,
    ty: ValueType,
    initial: serde_json::Value,
    at: usize,
) -> ResultAt<()> {
    if setup.interface.properties.contains_key(key) || setup.functions.contains_key(key) {
        return Err((at, format!("Reserved choice binding {key}")));
    }
    setup.interface.properties.insert(
        key.into(),
        Property {
            ty,
            access: Access::Private,
            required: false,
        },
    );
    writeln!(setup.code, "\n;const {key}=__rv.ref({key:?},{initial});").unwrap();
    Ok(())
}
/// Register uncontrolled inputs before the enclosing form captures reset values.
/// The identifier used by an unbound radio is private; two radio buttons with
/// the same HTML value still have distinct selection identities.
pub(super) fn prepare_models(c: &mut Component) -> ResultAt<()> {
    fn visit(
        n: &mut UiNode,
        setup: &mut Setup,
        radios: &mut BTreeMap<String, String>,
    ) -> ResultAt<()> {
        if !n.imported && n.tag == "form" {
            let mut local = BTreeMap::new();
            for child in &mut n.children {
                visit(child, setup, &mut local)?;
            }
            return Ok(());
        }
        if !n.imported && n.attribute("v-model").is_none() {
            let at = n.byte;
            let field = format!("__rvChoice{at}");
            let mut binding = None;
            match (n.tag.as_str(), n.attribute("type")) {
                ("input", Some("checkbox"))
                    if !n
                        .attributes
                        .iter()
                        .any(|a| a.role == Role::Binding && a.name == "checked") =>
                {
                    register(
                        setup,
                        &field,
                        ValueType::Bool,
                        json!(n.attribute("checked").is_some()),
                        at,
                    )?;
                    binding = Some(field);
                }
                ("input", Some("radio"))
                    if !n
                        .attributes
                        .iter()
                        .any(|a| a.role == Role::Binding && a.name == "checked") =>
                {
                    let key = n
                        .attribute("name")
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&field)
                        .to_owned();
                    if !radios.contains_key(&key) {
                        register(setup, &field, ValueType::String, json!(""), at)?;
                        radios.insert(key.clone(), field);
                    }
                    let field = &radios[&key];
                    let id = format!("option{at}");
                    if n.attribute("checked").is_some() {
                        writeln!(setup.code, ";{field}.value={id:?};").unwrap();
                    }
                    let _ = literal(n, "value")?;
                    n.attributes.push(attr("value", id, at));
                    binding = Some(field.clone());
                }
                ("select", _) if n.attribute(":value").is_none() => {
                    let options = || n.children.iter().filter(|c| c.tag == "option");
                    let selected = options()
                        .rfind(|o| o.attribute("selected").is_some())
                        .or_else(|| options().find(|o| o.attribute("disabled").is_none()));
                    let value = selected
                        .map(|o| {
                            o.attribute("value").map(str::to_owned).unwrap_or_else(|| {
                                o.children
                                    .iter()
                                    .filter_map(|c| c.raw_text.as_deref())
                                    .flat_map(str::split_ascii_whitespace)
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            })
                        })
                        .unwrap_or_default();
                    register(setup, &field, ValueType::String, json!(value), at)?;
                    binding = Some(field);
                }
                _ => {}
            }
            if let Some(model) = binding {
                n.attributes.push(attr("v-model", model, at));
            }
        }
        for child in &mut n.children {
            visit(child, setup, radios)?;
        }
        Ok(())
    }
    visit(&mut c.root, &mut c.setup, &mut BTreeMap::new())
}
fn model(n: &mut UiNode, setup: &Setup, ty: ValueType) -> ResultAt<String> {
    let a = take(n, "v-model").ok_or_else(|| (n.byte, "Missing choice model".to_owned()))?;
    if !name(&a.value)
        || !setup
            .interface
            .properties
            .get(&a.value)
            .is_some_and(|p| p.ty == ty && matches!(p.access, Access::Private | Access::Model))
    {
        return Err((a.byte, format!("Expected writable {ty:?} v-model")));
    }
    if n.imported || n.tag != "select" {
        n.attributes.push(attr(":$choice", &a.value, a.byte));
    }
    Ok(a.value)
}
fn selection_events(n: &UiNode) -> bool {
    n.attributes.iter().any(|a| {
        matches!(a.role, Role::NativeListener | Role::Event)
            && ruvue_view::event_binding::choice_notification(&a.name)
    })
}
fn selection_binding(n: &mut UiNode, selection: [String; 3]) {
    let mut a = attr("$selection", json!(selection).to_string(), n.byte);
    a.role = Role::DefaultAction;
    n.attributes.push(a);
}
fn handler(n: &mut UiNode, setup: &mut Setup, event: &str, body: &str) -> ResultAt<()> {
    let id = format!(
        "__rvChoiceHandler{}_{}",
        n.byte,
        event.replace(['.', '-'], "_")
    );
    if setup.functions.insert(id.clone(), vec![]).is_some()
        || setup.interface.properties.contains_key(&id)
    {
        return Err((n.byte, "Reserved choice handler".into()));
    }
    writeln!(setup.code, "\n;function {id}(){{{body}}}").unwrap();
    let mut action = attr(&format!("@{event}"), id, n.byte);
    if matches!(event, "click" | "close") {
        action.role = Role::DefaultAction;
    }
    n.attributes.push(action);
    Ok(())
}
#[derive(Default)]
struct Groups {
    named: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
}
fn check(n: &mut UiNode, setup: &mut Setup, groups: &mut Groups) -> ResultAt<()> {
    let at = n.byte;
    let kind = literal(n, "type")?.unwrap();
    if matches!(kind.as_str(), "radio" | "checkbox")
        && let Some(mut checked) = take(n, ":checked")
    {
        if n.attributes
            .iter()
            .any(|a| a.role == Role::Model || a.name == "checked")
        {
            return Err((at, "Use a single checkbox state source".into()));
        }
        if !n.children.is_empty() {
            return Err((at, "Choice inputs must be empty".into()));
        }
        role(n, &kind)?;
        class(
            n,
            if kind == "radio" {
                "rvRadioDefault"
            } else {
                "rvCheckboxDefault"
            },
        );
        checked.name = "aria-checked".into();
        checked.spelling = ":aria-checked".into();
        n.attributes.extend([attr("type", kind, at), checked]);
        return Ok(());
    }
    let input_name = literal(n, "name")?;
    let value = literal(n, "value")?.unwrap_or_else(|| "on".into());
    if literal(n, "checked")?.is_some() {
        let mut default = attr("$defaultValue", "checked", at);
        default.role = Role::DefaultAction;
        n.attributes.push(default);
    }
    if !n.children.is_empty() {
        return Err((at, "Choice inputs must be empty".into()));
    }
    role(n, &kind)?;
    let (state, body) = if kind == "checkbox" {
        let m = model(n, setup, ValueType::Bool)?;
        class(n, "rvCheckboxDefault");
        (m.clone(), format!("{m}.value=!{m}.value;"))
    } else {
        if !n.attributes.iter().any(|a| a.role == Role::Model) {
            return Err((at, "A radio group requires a shared string v-model".into()));
        }
        let m = model(n, setup, ValueType::String)?;
        let label = input_name.unwrap_or_else(|| m.clone());
        if groups
            .named
            .insert(label.clone(), m.clone())
            .is_some_and(|k| k != m)
            || groups
                .names
                .insert(m.clone(), label.clone())
                .is_some_and(|k| k != label)
        {
            return Err((at, "Use one string model per radio group name".into()));
        }
        n.attributes.push(attr(":$radio", &m, at));
        class(n, "rvRadioDefault");
        let value = json!(value);
        (format!("{m}==={value}"), format!("{m}.value={value};"))
    };
    n.attributes.push(attr("type", kind, at));
    n.attributes.push(attr(":aria-checked", state, at));
    handler(n, setup, "click", &body)
}
fn range_input(n: &mut UiNode) -> ResultAt<()> {
    role(n, "slider")?;
    class(n, "rvRangeDefault");
    for (name, target) in [
        ("min", "aria-valuemin"),
        ("max", "aria-valuemax"),
        ("value", "aria-valuenow"),
        ("step", "$range-step"),
    ] {
        if let Some(a) = take(n, name) {
            if a.role == Role::Literal {
                n.attributes.push(selector_input(&a));
            }
            let key = if a.role == Role::Binding {
                format!(":{target}")
            } else {
                target.into()
            };
            n.attributes.push(attr(&key, a.value, a.byte));
        }
    }
    Ok(())
}
fn progress(n: &mut UiNode) -> ResultAt<()> {
    let at = n.byte;
    if n.children
        .iter()
        .any(|c| !matches!(&c.content, Some(Content::Literal(_))))
    {
        return Err((at, "Progress fallback accepts plain text".into()));
    }
    n.children.clear();
    role(n, "progressbar")?;
    class(n, "rvProgressDefault");
    for (key, target) in [("value", "aria-valuenow"), ("max", "aria-valuemax")] {
        if let Some(a) = take(n, key) {
            if a.role == Role::Literal {
                n.attributes.push(selector_input(&a));
            }
            let name = if a.role == Role::Binding {
                format!(":{target}")
            } else {
                target.into()
            };
            n.attributes.push(attr(&name, a.value, a.byte))
        } else if key == "max" {
            n.attributes.push(attr(target, "1", at));
        }
    }
    Ok(())
}
type OptionRow = (UiNode, String, String, bool);
fn reset_action(n: &mut UiNode, id: String) {
    let mut binding = attr("$reset", id, n.byte);
    binding.role = Role::DefaultAction;
    n.attributes.push(binding);
}
fn option_rows(n: &mut UiNode) -> ResultAt<(Vec<OptionRow>, Option<usize>)> {
    let at = n.byte;
    let _ = literal(n, "name")?;
    if n.attributes
        .iter()
        .any(|a| matches!(a.name.as_str(), "multiple" | "size"))
    {
        return Err((at, "Only single-choice select is supported".into()));
    }
    let mut options = vec![];
    let mut default = None;

    let mut values = BTreeSet::new();

    for mut option in std::mem::take(&mut n.children) {
        if matches!(&option.content,Some(Content::Literal(s)) if s.trim().is_empty()) {
            continue;
        }
        if option.imported || option.tag != "option" || !matches!(option.flow, Flow::Always) {
            return Err((option.byte, "Use static option children in select".into()));
        }
        let label = match option.children.as_slice() {
            [c] if let Some(Content::Literal(v)) = &c.content => {
                v.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
            }
            [] => String::new(),
            _ => return Err((option.byte, "Expected plain option text".into())),
        };
        let value = literal(&mut option, "value")?.unwrap_or_else(|| label.clone());
        if !values.insert(value.clone()) {
            return Err((option.byte, "Duplicate option value".into()));
        }
        if literal(&mut option, "selected")?.is_some() {
            default = Some(options.len());
        }
        let disabled = option.attribute("disabled").is_some();
        if option
            .attributes
            .iter()
            .any(|a| a.name == "disabled" && a.role != Role::Literal)
        {
            return Err((option.byte, "Expected static option disabled state".into()));
        }

        options.push((option, value, label, disabled));
    }
    if options.is_empty() {
        return Err((at, "Expected at least one option".into()));
    }
    let default = default.or_else(|| options.iter().position(|o| !o.3));
    Ok((options, default))
}
fn select(n: &mut UiNode, setup: &mut Setup, inherited: bool) -> ResultAt<UiNode> {
    let at = n.byte;
    let (options, default) = option_rows(n)?;
    let data = options
        .iter()
        .map(|(_, v, l, d)| json!([v, l, d]))
        .collect::<Vec<_>>();
    let bound = take(n, ":value");
    let controlled = bound.is_some();
    let m = if let Some(a) = bound {
        if n.attributes.iter().any(|a| a.role == Role::Model)
            || !name(&a.value)
            || !setup
                .interface
                .properties
                .get(&a.value)
                .is_some_and(|p| p.ty == ValueType::String)
        {
            return Err((a.byte, "Expected one string ref for select :value".into()));
        }
        a.value
    } else {
        model(n, setup, ValueType::String)?
    };
    let open = format!("__rvOpen{at}");
    let pending = format!("__rvPending{at}");
    let list = format!("__rvOptions{at}");
    let commit = format!("__rvChoose{at}");
    let step = format!("__rvStep{at}");
    let routed = controlled || inherited || selection_events(n);
    register(setup, &open, ValueType::Bool, json!(false), at)?;
    register(setup, &pending, ValueType::String, json!(""), at)?;
    let table = json!(data);
    // Local names in the selection helpers must never shadow user refs.
    let reference = format!("__rvSelectModel{at}");
    writeln!(setup.code, ";const {reference}={m};").unwrap();
    let m = reference;
    let reset = format!("__rvResetChoice{at}");
    let baseline = format!("__rvChoiceBaseline{at}");
    let active = format!("__rvChoiceReset{at}");
    let current = format!("__rvSelectedValue{at}");
    let initial = json!(default.map(|i| &options[i].1));
    register(setup, &active, ValueType::Bool, json!(false), at)?;
    if setup.functions.insert(reset.clone(), vec![]).is_some() {
        return Err((at, "Reserved select reset handler".into()));
    }
    reset_action(n, reset.clone());
    let proposal = format!("__rvProposed{at}");
    let published = format!("__rvPublishedChoice{at}");
    let local = format!("__rvLocalValue{at}");
    let mut clear = String::new();
    let stage = if routed {
        register(setup, &proposal, ValueType::String, json!(""), at)?;
        let accept = format!("__rvAccept{at}");
        let discard = format!("__rvDiscard{at}");
        for method in [&accept, &discard] {
            if setup.functions.insert(method.clone(), vec![]).is_some() {
                return Err((at, "Reserved select handler".into()));
            }
        }
        selection_binding(
            n,
            [
                if controlled {
                    published.clone()
                } else {
                    proposal.clone()
                },
                accept.clone(),
                discard.clone(),
            ],
        );
        clear = format!("{proposal}.value='';");
        if controlled {
            writeln!(
                setup.code,
                "function {accept}(){{{active}.value=false;{clear}}} function {discard}(){{
                if({proposal}.value.startsWith('>')){{
                    const bound={m}.value;
                    {proposal}.value=({baseline}===bound?'?':'=')+({list}.some(o=>o[0]===bound)?bound:'');
                }}else {accept}();
            }}"
            )
            .unwrap();
        } else {
            writeln!(setup.code,"function {accept}(){{if({proposal}.value){{{active}.value=false;{m}.value={proposal}.value.slice(1);{clear}}}}} function {discard}(){{{clear}}}").unwrap();
        }
        let stage = if controlled { ">" } else { "+" };
        format!(
            "{baseline}={m}.value;{local}=__rvValue{at};{active}.value=true;{proposal}.value='{stage}'+__rvValue{at};"
        )
    } else {
        format!("{active}.value=false;{m}.value=__rvValue{at};")
    };
    writeln!(
        setup.code,
        r#"
let {baseline}, {local};
function {reset}() {{
    {baseline}={m}.value;
    {local}={initial};{clear}
    {active}.value=true;
    {open}.value=false;
}}
function {current}() {{
    if({active}.value && {baseline}==={m}.value)return {local};
    if({active}.value){baseline}=undefined;
    return {m}.value;
}}"#
    )
    .unwrap();
    writeln!(
        setup.code,
        r#"
;const {list}={table};
function {commit}(__rvValue{at}) {{
    const __rvChanged{at} = {current}() !== __rvValue{at};
    if(!__rvChanged{at}){{{open}.value=false;return;}}
    {stage}
    {open}.value = false;
}}
function {step}(delta,edge) {{
    const value = {open}.value ? {pending}.value : {current}();
    let i = edge ? (delta>0 ? {list}.length : -1) : {list}.findIndex(o=>o[0]===value);
    const stride = edge ? -delta : Math.sign(delta);
    let remaining = Math.abs(delta), pick = -1;
    for(i+=stride; i>=0 && i<{list}.length; i+=stride) {{
        --remaining;
        if({list}[i][2])continue;
        pick=i;
        if(remaining<=0)break;
    }}
    if(pick>=0) {{
        if({open}.value) {pending}.value={list}[pick][0]; else {commit}({list}[pick][0]);
    }}
}}"#
    )
    .unwrap();
    role(n, "combobox")?;
    class(n, "rvSelectDefault");
    let toggle = format!(
        "if({open}.value){{{commit}({pending}.value)}}else{{{pending}.value={current}()??'';{open}.value=true;}}"
    );
    handler(n, setup, "click", &toggle)?;
    for (key, code) in [
        ("down", "1,false"),
        ("right", "1,false"),
        ("up", "-1,false"),
        ("left", "-1,false"),
        ("page-up", "-3,false"),
        ("page-down", "3,false"),
        ("home", "-1,true"),
        ("end", "1,true"),
    ] {
        handler(
            n,
            setup,
            &format!("keydown.{key}.prevent"),
            &format!("{step}({code});"),
        )?;
    }
    // While the list is open Chrome commits the highlighted option on
    // Escape. Leave closed controls out of the ancestor's Escape routing.
    handler(
        n,
        setup,
        "keydown.tab",
        &format!("if({open}.value){commit}({pending}.value);"),
    )?;
    n.attributes.push(attr(":aria-expanded", &open, at));
    let shown = format!("__rvSelection{at}");
    if setup
        .interface
        .properties
        .insert(
            shown.clone(),
            Property {
                access: Access::Computed,
                required: false,
                ty: ValueType::String,
            },
        )
        .is_some()
    {
        return Err((at, "Reserved selection field".into()));
    }
    setup.derived.insert(shown.clone());
    writeln!(
        setup.code,
        ";const {shown}=__rv.computed({shown:?},()=>{list}.find(o=>o[0]==={current}())?.[1]??'');"
    )
    .unwrap();
    let validity = format!("__rvValidity{at}");
    if setup
        .interface
        .properties
        .insert(
            validity.clone(),
            Property {
                access: Access::Computed,
                required: false,
                ty: ValueType::String,
            },
        )
        .is_some()
    {
        return Err((at, "Reserved select validity field".into()));
    }
    setup.derived.insert(validity.clone());
    writeln!(setup.code,";const {validity}=__rv.computed({validity:?},()=>{list}.some(([value],i)=>value==={current}()&&(i!==0||value!==''))?'1':'');").unwrap();
    if controlled {
        if setup
            .interface
            .properties
            .insert(
                published.clone(),
                Property {
                    access: Access::Computed,
                    required: false,
                    ty: ValueType::String,
                },
            )
            .is_some()
        {
            return Err((at, "Reserved select projection".into()));
        }
        setup.derived.insert(published.clone());
        writeln!(setup.code,";const {published}=__rv.computed({published:?},()=>{proposal}.value||'~'+({list}.some(o=>o[0]==={m}.value)?{m}.value:''));").unwrap();
    }
    if let Some(a) = n.attributes.iter_mut().find(|a| a.name == "$entryValue") {
        let entry = format!("__rvEntry{at}");
        if setup
            .interface
            .properties
            .insert(
                entry.clone(),
                Property {
                    access: Access::Computed,
                    required: false,
                    ty: ValueType::String,
                },
            )
            .is_some()
        {
            return Err((at, "Reserved select entry".into()));
        }
        setup.derived.insert(entry.clone());
        writeln!(setup.code,";const {entry}=__rv.computed({entry:?},()=>{list}.some(o=>!o[2]&&o[0]==={current}())?'+'+{current}():'');").unwrap();
        a.value = entry;
    }
    n.attributes.push(attr(":$choice", &validity, at));
    let mut popup = choice_popup(n, &open, &shown, options.len());
    handler(
        &mut popup,
        setup,
        "close",
        &format!("{commit}({pending}.value);"),
    )?;
    for (mut option, value, label, _) in options {
        let pos = option.byte;
        prepare_option(&mut option, label)?;
        let value = json!(value);
        option
            .attributes
            .push(attr(":aria-selected", format!("{pending}==={value}"), pos));
        handler(&mut option, setup, "click", &format!("{commit}({value});"))?;
        popup.children.push(option);
    }
    Ok(popup)
}
fn walk(
    n: &mut UiNode,
    setup: &mut Setup,
    groups: &mut Groups,
    used: &mut bool,
    inherited: bool,
) -> ResultAt<()> {
    // A component can expose an input directly as its sole root.
    if !n.imported && n.tag == "input" {
        match n.attribute("type") {
            Some("range") => {
                *used = true;
                return range_input(n);
            }
            Some("checkbox" | "radio") => {
                *used = true;
                return check(n, setup, groups);
            }
            _ => {}
        }
    }
    let inherited = inherited || selection_events(n);
    let mut out = vec![];
    for mut child in std::mem::take(&mut n.children) {
        let tag = if child.imported {
            ""
        } else {
            child.tag.as_str()
        };
        let popup = match tag {
            "form" => {
                walk(&mut child, setup, &mut Groups::default(), used, inherited)?;
                None
            }
            "select" => {
                *used = true;
                Some(select(&mut child, setup, inherited)?)
            }
            "option" => return Err((child.byte, "Place option inside select".into())),
            "progress" => {
                *used = true;
                progress(&mut child)?;
                None
            }
            _ => {
                walk(&mut child, setup, groups, used, inherited)?;
                None
            }
        };
        out.push(child);
        out.extend(popup);
    }
    n.children = out;
    Ok(())
}
pub(super) fn native_styles(c: &mut Component) {
    if c.root.descendants().iter().any(|n| {
        !n.imported && matches!(n.tag.as_str(), "progress" | "select")
            || matches!(n.attribute("type"), Some("checkbox" | "radio" | "range"))
    }) || c.rust.as_ref().is_some_and(|m| !m.modules.is_empty())
    {
        let defaults = ruvue_css::parse(include_str!("choices.css"), 0).unwrap();
        c.styles.splice(
            0..0,
            defaults.into_iter().map(|mut rule| {
                rule.scope = None;
                rule.default_rule = true;
                rule
            }),
        );
    }
}
pub(super) fn normalize(c: &mut Component) -> ResultAt<()> {
    let mut used = false;
    if !c.root.imported && c.root.tag == "select" {
        // Keep the generated overlay in the declaring component's scope until
        // expansion can place it next to its anchor without a wrapper element.
        let popup = select(&mut c.root, &mut c.setup, true)?;
        c.root.children.push(popup);
        used = true;
    } else {
        walk(
            &mut c.root,
            &mut c.setup,
            &mut Groups::default(),
            &mut used,
            false,
        )?;
    }
    if used {
        let defaults =
            ruvue_css::parse(include_str!("choices.css"), 0).map_err(|e| (0, e.message))?;
        c.styles.splice(
            0..0,
            defaults.into_iter().map(|mut r| {
                r.scope = None;
                r.default_rule = true;
                r
            }),
        );
    }
    Ok(())
}

fn choice_popup(n: &mut UiNode, open: &str, shown: &str, count: usize) -> UiNode {
    let at = n.byte;
    n.attributes.push(attr(":aria-valuetext", shown, at));
    let mut text = element("text", at);
    text.source_tag = "$select-value".into();
    text.attributes.push(attr(":text", shown, at));
    n.children.push(text);
    let mut popup = element("dialog", at);
    popup.attributes = vec![
        attr("v-model", open, at),
        attr("popover", "auto", at),
        attr("width", "100%", at),
        attr("height", format!("{}px", count * 28), at),
        attr("class", "rvOptionListDefault", at),
    ];
    popup
}
fn prepare_option(option: &mut UiNode, label: String) -> ResultAt<()> {
    let pos = option.byte;
    role(option, "option")?;
    class(option, "rvOptionDefault");
    if !option
        .attributes
        .iter()
        .any(|a| matches!(a.name.as_str(), "aria-label" | "accessible-label"))
    {
        option.attributes.push(attr("accessible-label", label, pos));
    }
    Ok(())
}
pub(super) fn native_controls(c: &mut Component) -> ResultAt<()> {
    fn visit(
        n: &mut UiNode,
        setup: &mut Setup,
        m: &mut ruvue_compiler::rust::Module,
        inherited: bool,
    ) -> ResultAt<()> {
        let inherited = inherited || selection_events(n);
        let mut out = Vec::new();
        for mut child in std::mem::take(&mut n.children) {
            let at = child.byte;
            match if child.imported {
                ""
            } else {
                child.tag.as_str()
            } {
                "input" if child.attribute("type") == Some("range") => range_input(&mut child)?,
                "progress" => progress(&mut child)?,
                "option" => return Err((at, "Place option inside select".into())),
                "select" => {
                    let (rows, default) = option_rows(&mut child)?;
                    let bound = take(&mut child, ":value");
                    let controlled = bound.is_some();
                    let field = if let Some(a) = bound {
                        if child.attributes.iter().any(|a| a.role == Role::Model) {
                            return Err((at, "Use one select value source".into()));
                        }
                        a.value
                    } else {
                        model(&mut child, setup, ValueType::String)?
                    };
                    let routed = inherited || selection_events(&child);
                    let data = rows
                        .iter()
                        .map(|(_, v, l, d)| (v.clone(), l.clone(), *d))
                        .collect();
                    let b = m
                        .select_bindings(
                            setup,
                            &field,
                            data,
                            default,
                            (
                                routed || controlled,
                                child.attribute("$entryName").is_some(),
                                controlled,
                            ),
                            at,
                        )
                        .map_err(|e| (e.offset, e.message))?;
                    child.attributes.push(attr(":$choice", &b.validity, at));
                    if let Some(entry) = b.entry
                        && let Some(a) = child
                            .attributes
                            .iter_mut()
                            .find(|a| a.name == "$entryValue")
                    {
                        a.value = entry;
                    }
                    reset_action(&mut child, b.reset);
                    if let Some(s) = b.selection {
                        selection_binding(&mut child, s);
                    }
                    role(&mut child, "combobox")?;
                    class(&mut child, "rvSelectDefault");
                    for (key, id) in b.events {
                        if child
                            .attributes
                            .iter()
                            .any(|a| a.name == key && a.role != Role::NativeListener)
                        {
                            return Err((at, format!("Reserved select event {key}")));
                        }
                        child.attributes.push(attr(&format!("@{key}"), id, at));
                    }
                    child.attributes.push(attr(":aria-expanded", &b.open, at));
                    let mut popup = choice_popup(&mut child, &b.open, &b.shown, rows.len());
                    let mut dismiss = attr("@close", b.close, at);
                    dismiss.role = Role::DefaultAction;
                    popup.attributes.push(dismiss);
                    for ((mut option, _, label, _), (selected, click)) in
                        rows.into_iter().zip(b.options)
                    {
                        prepare_option(&mut option, label)?;
                        option
                            .attributes
                            .push(attr(":aria-selected", selected, option.byte));
                        option.attributes.push(attr("@click", click, option.byte));
                        popup.children.push(option);
                    }
                    out.push(child);
                    out.push(popup);
                    continue;
                }
                _ => visit(&mut child, setup, m, inherited)?,
            }
            out.push(child)
        }
        n.children = out;
        Ok(())
    }
    if let Some(m) = &mut c.rust {
        visit(&mut c.root, &mut c.setup, m, false)?;
    }
    Ok(())
}
/// Keep the authored tree and selectors intact. The first summary is an
/// activatable disclosure, while the remaining children keep their state.
pub(super) fn disclosures(c: &mut Component) -> ResultAt<()> {
    fn visit(
        n: &mut UiNode,
        setup: &mut Setup,
        module: &mut Option<ruvue_compiler::rust::Module>,
        in_list: bool,
    ) -> ResultAt<()> {
        let in_list = in_list
            || matches!(n.flow, ruvue_compiler::Flow::For { .. })
            || n.attributes.iter().any(|a| a.spelling == "v-for");
        if !n.imported && n.source_tag == "details" {
            let at = n.byte;
            if in_list {
                return Err((at, "Repeated details need keyed disclosure state".into()));
            }
            if n.attributes.iter().any(|a| a.name == "name") {
                return Err((at, "Grouped details are not supported".into()));
            }
            if n.children.iter().any(|child| {
                child
                    .raw_text
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
            }) {
                return Err((
                    at,
                    "Place details body text inside a content element".into(),
                ));
            }
            let initial = literal(n, "open")?.is_some();
            let mut elements = n
                .children
                .iter_mut()
                .filter(|child| !child.source_tag.is_empty());
            let summary = elements
                .next()
                .filter(|child| !child.imported && child.source_tag == "summary")
                .ok_or((at, "details requires a leading summary".into()))?;
            if summary.attributes.iter().any(|a| {
                a.name == "aria-expanded" || (a.name == "click" && a.role != Role::NativeListener)
            }) {
                return Err((
                    summary.byte,
                    "summary owns activation and expanded state".into(),
                ));
            }
            let open = if let Some(m) = module {
                let (open, toggle) = m.disclosure_bindings(setup, initial);
                summary.attributes.push(attr("@click", toggle, at));
                open
            } else {
                let open = format!("__rvDisclosure{at}");
                register(setup, &open, ValueType::Bool, json!(initial), at)?;
                handler(
                    summary,
                    setup,
                    "click",
                    &format!("{open}.value=!{open}.value;"),
                )?;
                open
            };
            summary.attributes.push(attr(":aria-expanded", &open, at));
            n.attributes.push(attr(":rv-disclosure", &open, at));
            for child in elements {
                if !child.imported && child.source_tag == "summary" {
                    return Err((child.byte, "Use a single summary inside details".into()));
                }
                // Keep disclosure suppression independent of author visibility.
                let mut gate = attr(":rv-content-open", &open, at);
                gate.spelling = "@[details-content]".into();
                child.attributes.push(gate);
            }
        }
        for child in &mut n.children {
            if !child.imported && child.source_tag == "summary" && n.source_tag != "details" {
                return Err((child.byte, "Place summary inside details".into()));
            }
            visit(child, setup, module, in_list)?;
        }
        Ok(())
    }
    visit(&mut c.root, &mut c.setup, &mut c.rust, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepared(body: &str) -> Component {
        let src =
            format!(r#"<template><window width="320px" height="180px">{body}</window></template>"#);
        let mut c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
        prepare_models(&mut c).unwrap();
        c
    }

    #[test]
    fn component_root_inputs_use_the_same_choice_lowering_as_children() {
        for (kind, role) in [
            ("checkbox", "switch"),
            ("radio", "radio"),
            ("range", "slider"),
        ] {
            let mut c = prepared(&format!(
                r#"<input type="{kind}" role="{role}" aria-label="Root" value="1"/>"#
            ));
            c.root = c.root.children.remove(0);
            normalize(&mut c).unwrap();
            assert_eq!(c.root.source_tag, "input");
            assert_eq!(c.root.tag, "div");
            assert_eq!(c.root.attribute("role"), Some(role));
        }
    }

    #[test]
    fn radio_names_are_local_to_forms_and_values_are_not_identities() {
        let mut c = prepared(
            r#"<form><input type="radio" name="g" checked/><input type="radio" name="g"/></form><form><input type="radio" name="g"/></form>"#,
        );
        let controls = &c.root.children[0].children;
        let field = controls[0].attribute("v-model").unwrap();
        assert_eq!(controls[1].attribute("v-model"), Some(field));
        assert_ne!(
            controls[0].attribute("value"),
            controls[1].attribute("value")
        );
        assert_ne!(
            c.root.children[1].children[0].attribute("v-model"),
            Some(field)
        );
        normalize(&mut c).unwrap();
    }

    #[test]
    fn select_reset_uses_last_selected_or_first_enabled_option() {
        for (options, expected) in [
            ("<option disabled>A</option><option>B</option>", Some(1)),
            (
                "<option selected>A</option><option selected disabled>B</option>",
                Some(1),
            ),
            ("<option disabled>A</option>", None),
            (
                "<option value=''>Choose</option><option>B</option>",
                Some(0),
            ),
        ] {
            let mut c = prepared(&format!("<select>{options}</select>"));
            let (_, default) = option_rows(&mut c.root.children[0]).unwrap();
            assert_eq!(default, expected, "{options}");
        }
    }

    #[test]
    fn root_select_keeps_its_options_until_component_expansion() {
        let mut c = prepared("<select><option>First</option><option>Last</option></select>");
        c.root = c.root.children.remove(0);
        normalize(&mut c).unwrap();
        assert_eq!(c.root.source_tag, "select");
        let popup = c.root.children.last().unwrap();
        assert_eq!(popup.tag, "dialog");
        assert_eq!(popup.children.len(), 2);
        assert!(popup.children.iter().all(|n| n.source_tag == "option"));
    }

    #[test]
    fn single_select_resolves_default_option_and_preserves_source_tags() {
        let mut c = prepared(
            r#"<select><option disabled>Locked</option><option>First</option><option selected>Last</option></select><progress/>"#,
        );
        assert!(c.setup.code.contains(r#","Last");"#));
        normalize(&mut c).unwrap();
        let nodes = &c.root.children;
        assert_eq!(nodes[0].source_tag, "select");
        assert_eq!(nodes[1].tag, "dialog");
        assert_eq!(nodes[1].children[1].source_tag, "option");
        assert_eq!(nodes[2].attribute("aria-valuemax"), Some("1"));
        assert_eq!(nodes[2].attribute("aria-valuenow"), None);
    }

    #[test]
    fn reject_unsupported_or_ambiguous_options() {
        for (body, message) in [
            ("<option>One</option>", "Place option"),
            (
                "<select multiple><option>One</option></select>",
                "single-choice",
            ),
            (
                "<select><option>A</option><option>A</option></select>",
                "Duplicate option",
            ),
        ] {
            let mut c = prepared(body);
            let (_, error) = normalize(&mut c).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }

    #[test]
    fn absent_ancestor_class_does_not_project_disclosure_content() {
        for (class, expected) in [("other", false), ("group", true)] {
            let src = format!(
                r#"<template><window><div class="{class}"><details>
                <summary>Toggle</summary><button>Child</button>
                </details></div></window></template>
                <style>.group details[open]::details-content {{ padding:10px }}</style>"#
            );
            let mut c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
            disclosures(&mut c).unwrap();
            crate::emit::generated::expand(&mut c);
            let details = &c.root.children[0].children[0];
            assert_eq!(
                details
                    .children
                    .iter()
                    .any(|n| n.source_tag == "$details-content"),
                expected
            );
        }
    }
}
