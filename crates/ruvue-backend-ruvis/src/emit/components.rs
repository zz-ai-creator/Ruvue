//! Resolve component boundaries before native template lowering.
use super::*;
use ruvue_compiler::Setup;
use ruvue_css::StyleRule;
use serde_json::{Value, json};

type ResultAt<T> = Result<T, Diagnostic>;
type Map<T> = BTreeMap<String, T>;
type Slots = Map<Vec<UiNode>>;
const SITE_MARKER: &str = "#component-site";

pub(super) fn event_type(ty: &ValueType) -> Option<String> {
    if let ValueType::Named(name) = ty
        && ruvue_compiler::events::DOM_EVENT_TYPES.contains(&name.as_str())
    {
        return Some(format!("event:{name}"));
    }
    binding_type(ty)
}
pub(super) fn binding_type(ty: &ValueType) -> Option<String> {
    if let ValueType::List(item) = ty
        && let ValueType::Record(fields) = &**item
    {
        let schema = fields
            .iter()
            .map(|(name, (ty, optional))| Some((name, (binding_type(ty)?, optional))))
            .collect::<Option<BTreeMap<_, _>>>()?;
        return Some(format!("{}[]", json!(schema)));
    }
    match ty {
        ValueType::String => Some("string"),
        ValueType::Bool => Some("bool"),
        ValueType::Int => Some("int"),
        ValueType::Float => Some("float"),
        ValueType::List(item) => match **item {
            ValueType::Bool => Some("bool[]"),
            ValueType::String => Some("string[]"),
            ValueType::Int => Some("int[]"),
            ValueType::Float => Some("float[]"),
            ValueType::Inferred => Some("[]"),
            _ => None,
        },
        _ => None,
    }
    .map(str::to_owned)
}
fn literal(s: &str, t: &ValueType) -> Option<Value> {
    match t {
        ValueType::String => Some(json!(s)),
        ValueType::Bool => s.parse::<bool>().ok().map(Value::from),
        ValueType::Int => s.parse::<i32>().ok().map(Value::from),
        ValueType::Float => s
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(Value::from),
        _ => None,
    }
}
struct Scope<'a> {
    path: &'a Path,
    src: &'a str,
    setup: &'a Setup,
    prefix: String,
    module: usize,
    bindings: Map<String>,
    resource_args: Map<(PathBuf, Option<String>)>,
    id: usize,
    repeated: bool,
    slots: Slots,
    references: BTreeSet<String>,
}
impl Scope<'_> {
    fn err(&self, at: usize, msg: impl Into<String>) -> Diagnostic {
        Diagnostic::new(self.path, self.src, at, msg.into())
    }
    fn local<'b>(&self, s: &'b str) -> &'b str {
        let s = s.trim();
        if let Some((obj, key)) = s.split_once('.')
            && self.setup.props_name.as_deref() == Some(obj)
        {
            key
        } else {
            s
        }
    }
    fn resolve(&self, s: &str, at: usize) -> ResultAt<String> {
        let key = self.local(s);
        if let Some(field) = self.bindings.get(key) {
            return Ok(field.clone());
        }
        if self.id != 0 && !key.contains('.') {
            return Err(self.err(at, format!("Unknown component field {key}")));
        }
        Ok(key.into())
    }
    fn style(&self, a: &mut ruvue_compiler::Attribute) -> ResultAt<()> {
        let bad = || self.err(a.byte, "Expected a binding object");
        let pairs = a
            .value
            .trim()
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .ok_or_else(bad)?
            .split(',')
            .map(|pair| {
                let (k, v) = pair.split_once(':').ok_or_else(bad)?;
                Ok(format!("{}:{}", k.trim(), self.resolve(v, a.byte)?))
            })
            .collect::<ResultAt<Vec<_>>>()?;
        a.value = format!("{{{}}}", pairs.join(","));
        Ok(())
    }
    fn fold_slots(&self, n: &mut UiNode, outlets: &BTreeSet<String>) -> ResultAt<()> {
        let presence = |expr: &str, at| -> ResultAt<Option<bool>> {
            let expr = expr.trim();
            let (key, invert) = if let Some(rest) = expr.strip_prefix("!!") {
                (rest.trim_start(), false)
            } else if let Some(rest) = expr.strip_prefix('!') {
                (rest.trim_start(), true)
            } else {
                (expr, false)
            };
            let Some(key) = key.strip_prefix("$slots.") else {
                return Ok(None);
            };
            if !outlets.contains(key) {
                return Err(self.err(at, format!("Unknown slot {key}")));
            }
            Ok(Some(self.slots.contains_key(key) != invert))
        };
        // Validate every outlet, including those behind a decisive constant.
        let simplify = |expr: &str, at| -> ResultAt<String> {
            let Some((field, op, slots)) = ruvue_compiler::slot_condition(expr) else {
                return Ok(expr.to_owned());
            };
            let mut result = field.unwrap_or(slots[0]);
            for slot in slots {
                if presence(slot, at)? == Some(op == "||") {
                    result = slot;
                }
            }
            Ok(result.to_owned())
        };
        if let Some(i) = n
            .attributes
            .iter()
            .position(|a| a.role == Role::Class && a.value.contains("$slots."))
        {
            let a = &n.attributes[i];
            let bad = || self.err(a.byte, "Expected a class binding object");
            let pairs = a
                .value
                .trim()
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .ok_or_else(bad)?;
            let mut fixed = Vec::new();
            let mut dynamic = Vec::new();
            for pair in pairs.split(',') {
                let (class, expr) = pair.split_once(':').ok_or_else(bad)?;
                let folded = simplify(expr, a.byte)?;
                match presence(&folded, a.byte)? {
                    Some(true) => fixed.push(class.trim()),
                    Some(false) => {}
                    None => dynamic.push(format!("{class}:{folded}")),
                }
            }
            let fixed = fixed.join(" ");
            let byte = a.byte;
            if dynamic.is_empty() {
                n.attributes.remove(i);
            } else {
                n.attributes[i].value = format!("{{{}}}", dynamic.join(","));
            }
            if !fixed.is_empty() {
                if let Some(attr) = n
                    .attributes
                    .iter_mut()
                    .find(|a| a.role == Role::Literal && a.name == "class")
                {
                    attr.value.push(' ');
                    attr.value.push_str(&fixed);
                } else {
                    n.attributes.push(ruvue_compiler::Attribute {
                        spelling: "class".into(),
                        name: "class".into(),
                        value: fixed,
                        role: Role::Literal,
                        byte,
                    });
                }
            }
        }
        for mut child in std::mem::take(&mut n.children) {
            if let Flow::If(expr) = &mut child.flow
                && expr.contains("$slots.")
            {
                *expr = simplify(expr, child.byte)?;
                for a in child
                    .attributes
                    .iter_mut()
                    .filter(|a| a.role == Role::Condition)
                {
                    a.value.clone_from(expr);
                }
            }
            if let Flow::If(expr) = &child.flow
                && let Some(present) = presence(expr, child.byte)?
            {
                if !present {
                    continue;
                }
                child.flow = Flow::Always;
                child.attributes.retain(|a| a.role != Role::Condition);
            }
            self.fold_slots(&mut child, outlets)?;
            n.children.push(child);
        }
        Ok(())
    }
    fn validate_refs(&self) -> ResultAt<()> {
        for name in self.setup.template_refs.values() {
            if !self.references.contains(name) {
                return Err(self.err(
                    self.src.find("useTemplateRef").unwrap_or(0),
                    format!("Unknown component template ref {name}"),
                ));
            }
        }
        Ok(())
    }
    fn imports(&self) -> ResultAt<Map<PathBuf>> {
        let mut imports = Map::new();
        for site in &self.setup.component_imports {
            let bad = || {
                self.err(
                    site.byte,
                    "Expected a unique component name and a relative file or named package import",
                )
            };
            let alias = site.alias.clone().ok_or_else(bad)?;
            if !name(&alias)
                || profile().primitives.contains_key(&alias)
                || matches!(
                    alias.as_str(),
                    "input" | "textarea" | "button" | "label" | "dialog" | "switch" | "Timer"
                )
                || !Path::new(&site.source).is_absolute()
                || imports
                    .insert(alias, self.path.parent().unwrap().join(&site.source))
                    .is_some()
            {
                return Err(bad());
            }
        }
        Ok(imports)
    }
}
#[derive(Default, Clone)]
struct Context {
    delegated_input: bool,
    conditions: Vec<String>,
    // Parent alias, projected list slot, row key.
    list: Option<(String, String, String)>,
}
impl Context {
    fn path(&self, s: &str) -> String {
        if let Some((alias, _, _)) = &self.list
            && let Some((a, b)) = s.split_once('.')
            && a == alias
        {
            format!(".{b}")
        } else {
            s.into()
        }
    }
    fn field(&self, s: &str) -> String {
        self.list
            .as_ref()
            .map_or_else(|| s.to_owned(), |(a, _, _)| format!("{a}.{s}"))
    }
}
#[derive(Default)]
pub(super) struct Graph {
    resolver: Resolver,
    pub contracts: BTreeMap<PathBuf, ruvue_compiler::ComponentApi>,
    pub script_chain: Vec<PathBuf>,
    stack: Vec<PathBuf>,
    pub sources: BTreeSet<PathBuf>,
    pub native: ruvue_compiler::native::Imports,
    styles: Vec<StyleRule>,
    sheets: BTreeMap<PathBuf, usize>,
    // Reuse pristine source modules only inside one graph. Every mount still
    // receives its own setup, slot expansion and namespace.
    modules: BTreeMap<(PathBuf, bool), (String, Component)>,
    // Keep declaration offsets disjoint until the cascade has been lowered.
    pub style_sources: BTreeMap<usize, (PathBuf, String)>,
    next_offset: usize,
    properties: Map<Property>,
    pub(super) handlers: Map<(usize, String)>,
    composed: Map<Vec<(usize, String)>>,
    pub generations: BTreeMap<usize, String>,
    pub sites: Vec<Value>,
    factories: BTreeMap<String, usize>,
    pending: BTreeMap<usize, (Value, String)>,
    pub timers: bool,
    pub lists: Map<String>,
    serial: usize,
}
// Conservative activation only. The inner lexical block keeps application
// declarations and explicit imports free to shadow any global.
pub(super) fn uses_web_globals(source: &str) -> bool {
    source
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .any(|word| word == "globalThis" || ruvue_compiler::web_globals().contains(word))
}

pub(super) fn global_names() -> String {
    ruvue_compiler::web_globals()
        .iter()
        .copied()
        .collect::<Vec<_>>()
        .join(",")
}

impl Graph {
    pub fn expand(path: &Path, src: &str, c: &mut Component, resolver: Resolver) -> ResultAt<Self> {
        let mut g = Self {
            contracts: std::mem::take(&mut c.imported_apis),
            resolver,
            next_offset: src.len() + 1,
            ..Self::default()
        };
        let mut root = Scope {
            path,
            src,
            setup: &c.setup,
            prefix: String::new(),
            module: 0,
            bindings: Map::new(),
            resource_args: Map::new(),
            id: 0,
            repeated: false,
            slots: Map::new(),
            references: BTreeSet::new(),
        };
        g.stack
            .push(path.canonicalize().unwrap_or_else(|_| path.into()));
        let imports = root.imports()?;
        g.sources.extend(imports.values().cloned());
        if !imports.is_empty() {
            g.walk(&mut root, &imports, &mut c.root, &Context::default())?;
            g.outputs(&mut c.root, &root);
            g.place(&mut c.root, &Context::default(), None);
        }
        g.modules.clear();
        root.validate_refs()?;
        g.styles.append(&mut c.styles);
        c.styles = std::mem::take(&mut g.styles);
        crate::style::prepare(&mut c.styles);
        let mut offsets = BTreeMap::new();
        let mut file_base = |file: &Path| {
            *offsets.entry(file.to_owned()).or_insert_with(|| {
                let base = g.next_offset;
                let src = std::fs::read_to_string(file).unwrap_or_default();
                g.next_offset += src.len() + 1;
                g.style_sources.insert(base, (file.to_owned(), src));
                base
            })
        };
        for rule in &mut c.styles {
            if let Some(file) = rule.origin.as_ref().or(rule.component_source.as_deref()) {
                rule.declaration_base = file_base(file);
            }
            for decl in &mut rule.values {
                decl.byte += rule.declaration_base;
                for set in decl.keyframes.iter_mut().flatten() {
                    if let Some(file) = set.origin.as_ref().or(rule.component_source.as_deref()) {
                        set.declaration_base = file_base(file);
                    }
                    set.byte += set.declaration_base;
                    for frame in &mut set.frames {
                        frame.byte += set.declaration_base;
                    }
                }
            }
        }
        for k in g.lists.keys() {
            g.properties.insert(
                k.clone(),
                Property {
                    ty: ValueType::String,
                    access: Access::Computed,
                    required: false,
                },
            );
        }
        // Inspect the final tree, including standalone views that skip component expansion.
        // Event paths expose WebElement references without an explicit host import.
        fn needs_event_nodes(node: &UiNode) -> bool {
            node.attributes
                .iter()
                .any(|a| a.role == Role::NativeListener)
                || node.children.iter().any(needs_event_nodes)
        }
        g.timers |= !c.setup.timers.is_empty()
            || uses_web_globals(&c.setup.code)
            || needs_event_nodes(&c.root);
        if g.timers {
            g.properties.insert(
                "__rvSchedule".into(),
                Property {
                    ty: ValueType::String,
                    access: Access::Private,
                    required: false,
                },
            );
        }
        for (k, p) in &g.properties {
            if c.setup
                .interface
                .properties
                .insert(k.clone(), p.clone())
                .is_some()
            {
                return Err(Diagnostic::new(
                    path,
                    src,
                    0,
                    format!("Reserved component binding {k}"),
                ));
            }
        }
        if !g.sites.is_empty() {
            let functions = c
                .setup
                .functions
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .join(",");
            let mut js = format!(
                "\n;const __dispatchComponent=__components(__rootContext,__refs,k=>__rv.ref(k),{{{functions}}},__componentSites(__clock),{},__rv.project);\n",
                json!(g.lists)
            );
            for (id, (site, key)) in &g.handlers {
                let listeners = json!(g.composed.get(id));
                writeln!(
                    js,
                    "const {id}=(key,version,...args)=>__dispatchComponent({site},{key:?},key,version,{listeners},...args);"
                )
                .unwrap();
                c.setup.functions.insert(id.clone(), vec![]);
            }
            c.setup.code.push_str(&js);
        }
        Ok(g)
    }
    // Slots keep their lexical owner for bindings, refs and events. Resolve
    // rendered ancestors only after projection, including forwarded slots.
    fn place(&mut self, n: &mut UiNode, ctx: &Context, mut provider: Option<(usize, bool)>) {
        let mut next = ctx.clone();
        match &n.flow {
            Flow::If(expr) => next.conditions.push(next.path(expr)),
            Flow::For { item, source, .. } => {
                next.list = Some((item.clone(), source.clone(), String::new()))
            }
            _ => {}
        }
        // Component roots can share a node. The last expansion is outermost.
        while let Some(index) = n
            .attributes
            .iter()
            .rposition(|a| a.spelling.is_empty() && a.name == SITE_MARKER)
        {
            let id: usize = n
                .attributes
                .remove(index)
                .value
                .parse()
                .expect("internal site ID");
            let (mut spec, setup) = self.pending.remove(&id).expect("projected component");
            spec["provider"] = json!(provider);
            spec["conditions"] = json!(next.conditions);
            // Share code, never the cells or context created by a setup call.
            let next_factory = self.factories.len();
            spec["factory"] = json!(*self.factories.entry(setup).or_insert(next_factory));
            n.component_sites.push(id);
            self.sites.push(spec);
            provider = Some((id, next.list.is_some()));
        }
        for child in &mut n.children {
            self.place(child, &next, provider);
        }
    }
    pub fn bootstrap(&self) -> String {
        let mut factories = vec![""; self.factories.len()];
        for (source, index) in &self.factories {
            factories[*index] = source;
        }
        let code = factories
            .iter()
            .map(|s| format!("({{{s}}}).setup"))
            .collect::<Vec<_>>()
            .join(",\n");
        let data = serde_json::to_string(&self.sites).expect("component metadata");
        let data = json!(data);
        format!(
            "function __componentSites(__clock){{const factories=[{code}];const sites=JSON.parse({data});for(const site of sites)site.setup=factories[site.factory];return sites;}}\n"
        )
    }
    fn outputs(&self, n: &mut UiNode, scope: &Scope) {
        if let Some(Content::Interpolation(v)) = &mut n.content
            && let Some(alias) = scope.bindings.get(v)
        {
            *v = alias.clone()
        }
        for a in &mut n.attributes {
            if a.role == Role::Binding
                && let Some(alias) = scope.bindings.get(&a.value)
            {
                a.value = alias.clone()
            }
        }
        for child in &mut n.children {
            self.outputs(child, scope)
        }
    }
    fn walk(
        &mut self,
        scope: &mut Scope,
        imports: &Map<PathBuf>,
        n: &mut UiNode,
        ctx: &Context,
    ) -> ResultAt<()> {
        n.scopes = vec![scope.module];
        let mut next = ctx.clone();
        match &mut n.flow {
            Flow::If(v) => {
                *v = scope.resolve(v, n.byte)?;
            }
            Flow::For {
                item,
                source,
                index,
            } => {
                if ctx.list.is_some() || index.is_some() {
                    return Err(scope.err(n.byte, "Expected a single keyed loop"));
                }
                let key = n
                    .attributes
                    .iter()
                    .find(|a| a.spelling == ":key")
                    .and_then(|a| a.value.split_once('.'))
                    .filter(|(a, b)| *a == item && name(b))
                    .map(|(_, b)| b.to_owned())
                    .ok_or_else(|| scope.err(n.byte, "v-for requires :key bound to a row field"))?;
                *source = scope.resolve(source, n.byte)?;
                self.serial += 1;
                next.list = Some((item.clone(), format!("__rvRows{}", self.serial), key));
                if !name(source) {
                    return Err(scope.err(n.byte, "Expected a list binding"));
                }
            }
            _ => {}
        }
        let imported = imports.get(&n.tag);
        // Native listeners have already been distinguished from declared emits.
        // A child editor must install its model write before inherited listeners.
        next.delegated_input |= n.attributes.iter().any(|a| {
            a.role == Role::NativeListener
                && (a.name.starts_with('[')
                    || ruvue_view::event_binding::editor_input_listener(&a.name))
        });
        if imported.is_none() && n.tag.starts_with(char::is_uppercase) && n.tag != "Timer" {
            return Err(scope.err(
                n.byte,
                format!("Unavailable Ruvis primitive or component {}", n.tag),
            ));
        }
        if let Some(Content::Interpolation(v)) = &mut n.content {
            *v = scope.resolve(v, n.byte)?
        }
        if !scope.prefix.is_empty() && imported.is_none() {
            // Lowering a component model to a click handler must keep its native role.
            if n.tag == "div"
                && let Some(model) = n.attributes.iter().find(|a| a.role == Role::Reference)
            {
                let byte = model.byte;
                let value = model.value.clone();
                if n.attributes
                    .iter()
                    .any(|a| matches!(a.name.as_str(), "role" | "aria-checked"))
                {
                    return Err(scope.err(
                        byte,
                        "A switch derives its role and checked state from v-model",
                    ));
                }
                if !n.attributes.iter().any(|a| a.name == "accessible-label") {
                    n.attributes.push(ruvue_compiler::Attribute {
                        name: "accessible-label".into(),
                        spelling: "aria-label".into(),
                        value: value.clone(),
                        byte,
                        role: Role::Literal,
                    });
                }
                n.attributes.push(ruvue_compiler::Attribute {
                    name: "role".into(),
                    spelling: "role".into(),
                    value: "switch".into(),
                    byte,
                    role: Role::Literal,
                });
                n.attributes.push(ruvue_compiler::Attribute {
                    name: "aria-checked".into(),
                    spelling: ":aria-checked".into(),
                    value,
                    byte,
                    role: Role::Binding,
                });
            }
            if matches!(n.tag.as_str(), "input" | "textarea" | "dialog")
                && let Some(attr) = n.attributes.iter().find(|a| a.role == Role::Model)
                && scope
                    .setup
                    .models
                    .values()
                    .any(|local| local == &attr.value)
            {
                n.attributes.push(ruvue_compiler::Attribute {
                    name: attr.value.clone(),
                    value: scope.id.to_string(),
                    byte: attr.byte,
                    spelling: String::new(),
                    role: Role::Event,
                });
            }
            for a in &mut n.attributes {
                match a.role {
                    Role::Class | Role::Style => scope.style(a)?,
                    Role::Binding | Role::Model => {
                        if n.tag == "img"
                            && a.name == "src"
                            && let Some((origin, literal)) = scope.resource_args.get(&a.value)
                        {
                            n.origin = Some(origin.clone());
                            if let Some(value) = literal {
                                a.role = Role::Literal;
                                a.value = value.clone();
                                continue;
                            }
                        }
                        if !(a.name == "disabled" && matches!(a.value.as_str(), "true" | "false")) {
                            a.value = scope.resolve(&a.value, a.byte)?;
                        }
                    }
                    Role::Reference if n.tag == "div" => {
                        let key = a.value.clone();
                        if !scope.setup.interface.properties.get(&key).is_some_and(|p| {
                            p.ty == ValueType::Bool
                                && matches!(p.access, Access::Private | Access::Model)
                        }) {
                            return Err(
                                scope.err(a.byte, "A component switch requires a writable boolean")
                            );
                        }
                        let handler = format!("{}toggle_{key}", scope.prefix);
                        self.handlers
                            .insert(handler.clone(), (scope.id, format!(":{key}")));
                        a.role = Role::Event;
                        a.name = "click".into();
                        a.spelling = "@click".into();
                        a.value = handler;
                    }
                    // Form serialization stores literals here, including
                    // the empty name of an unnamed checkbox, not callbacks.
                    Role::DefaultAction
                        if matches!(
                            a.name.as_str(),
                            "$entryName" | "$entryValue" | "$defaultValue"
                        ) => {}
                    Role::DefaultAction if a.name == "$selection" => {
                        let mut selection: [String; 3] = serde_json::from_str(&a.value)
                            .map_err(|_| scope.err(a.byte, "Invalid select binding"))?;
                        selection[0] = scope.resolve(&selection[0], a.byte)?;
                        for handler in &mut selection[1..] {
                            if !scope
                                .setup
                                .functions
                                .get(handler)
                                .is_some_and(Vec::is_empty)
                            {
                                return Err(scope.err(a.byte, "Invalid select callback"));
                            }
                            let id = format!("{}{}", scope.prefix, handler);
                            self.handlers
                                .insert(id.clone(), (scope.id, std::mem::replace(handler, id)));
                        }
                        a.value = serde_json::to_string(&selection).expect("select binding");
                    }
                    Role::NativeListener if a.value.starts_with('@') => {}
                    Role::Event if a.spelling.is_empty() => {}
                    Role::Event | Role::NativeListener | Role::DefaultAction => {
                        if a.role == Role::NativeListener
                            && let Some((field, modifiers)) =
                                a.name.strip_prefix('[').and_then(|s| s.split_once(']'))
                        {
                            a.name = format!("[{}]{modifiers}", scope.resolve(field, a.byte)?);
                        }
                        if (a.name.starts_with("keydown.") || a.name.starts_with("keyup."))
                            && !scope
                                .setup
                                .functions
                                .get(&a.value)
                                .is_some_and(Vec::is_empty)
                        {
                            return Err(scope.err(
                                a.byte,
                                format!("Expected a zero-argument keyboard handler: {}", a.value),
                            ));
                        }
                        if !scope.setup.functions.contains_key(&a.value)
                            && !scope.setup.interface.events.contains_key(&a.value)
                        {
                            return Err(
                                scope.err(a.byte, format!("Unknown component handler {}", a.value))
                            );
                        }
                        let id = format!("{}{}", scope.prefix, a.value);
                        self.handlers
                            .insert(id.clone(), (scope.id, a.value.clone()));
                        a.value = id;
                    }
                    _ => {}
                }
            }
        }
        let mut children = Vec::new();
        for mut child in std::mem::take(&mut n.children) {
            if child.tag == "slot" && scope.id != 0 {
                let key = child.attribute("name").unwrap_or("default");
                let content = if let Some(mut content) = scope.slots.remove(key) {
                    let mut named = false;
                    for root in &mut content {
                        root.attributes.retain(|a| {
                            let mark = a.name == "$explicitName";
                            named |= mark;
                            !mark
                        });
                    }
                    for mut attr in child.attributes.drain(..) {
                        match (attr.role, attr.name.as_str()) {
                            (Role::Event, "pointerenter" | "pointerleave" | "focus" | "blur") => {
                                if !scope.setup.functions.contains_key(&attr.value) {
                                    return Err(scope.err(attr.byte, "Unknown slot listener"));
                                }
                                let id = format!("{}{}", scope.prefix, attr.value);
                                self.handlers.insert(id.clone(), (scope.id, attr.value));
                                attr.value = id;
                            }
                            (
                                Role::Binding | Role::Literal,
                                "aria-label" | "accessible-label" | "aria-describedby",
                            ) => {
                                if named && attr.name != "aria-describedby" {
                                    continue;
                                }
                                if attr.role == Role::Binding {
                                    attr.value = scope.resolve(&attr.value, attr.byte)?;
                                }
                                attr.name = if attr.name == "aria-describedby" {
                                    "slot-aria-describedby"
                                } else {
                                    "slot-aria-label"
                                }
                                .into();
                            }
                            _ => continue,
                        }
                        let [root] = content.as_mut_slice() else {
                            return Err(scope.err(
                                attr.byte,
                                "Slot listeners and accessible attributes require one root",
                            ));
                        };
                        self.inherit(root, attr);
                    }
                    content
                } else {
                    for fallback in &mut child.children {
                        self.walk(scope, imports, fallback, &next)?;
                    }
                    child.children
                };
                for item in content {
                    // Materialize text only at its final layout outlet. Forwarding
                    // components and native text outlets preserve the original node.
                    if matches!(n.tag.as_str(), "div" | "label" | "button")
                        && item.content.is_some()
                    {
                        if matches!(&item.content, Some(Content::Literal(s)) if s.trim().is_empty())
                        {
                            continue;
                        }
                        children.push(UiNode {
                            imported: false,
                            component_sites: vec![],
                            scopes: vec![0],
                            source_tag: "text".into(),
                            inline_children: Vec::new(),
                            flow: Flow::Always,
                            tag: "text".into(),
                            byte: item.byte,
                            attributes: Vec::new(),
                            conditional: item.conditional,
                            root: false,
                            raw_text: None,
                            origin: None,
                            content: None,
                            children: vec![item],
                        });
                    } else {
                        children.push(item);
                    }
                }
            } else {
                let explicit_name = imported.is_some()
                    && child.attributes.iter().any(|a| {
                        matches!(
                            a.name.as_str(),
                            "accessible-label" | "ariaLabel" | "aria-label"
                        )
                    });
                self.walk(scope, imports, &mut child, &next)?;
                if explicit_name {
                    child.attributes.push(ruvue_compiler::Attribute {
                        role: Role::Literal,
                        name: "$explicitName".into(),
                        spelling: String::new(),
                        value: String::new(),
                        byte: child.byte,
                    });
                }
                let popup = if child.source_tag == "select"
                    && child.children.last().is_some_and(|n| n.tag == "dialog")
                {
                    child.children.pop()
                } else {
                    None
                };
                children.push(child);
                children.extend(popup);
            }
        }
        n.children = children;
        if let Some(path) = imported {
            self.call(scope, n, &next, path)?;
        }
        if let Flow::For { source, .. } = &mut n.flow
            && let Some((_, target, _)) = &next.list
            && self.lists.contains_key(target)
        {
            self.lists.insert(target.clone(), source.clone());
            *source = target.clone();
        }
        Ok(())
    }
    // Compose native listeners only at component boundaries. Declared emits
    // have already been consumed and must not fire a second time here.
    fn inherit(&mut self, root: &mut UiNode, attr: ruvue_compiler::Attribute) {
        if attr.role == Role::Event {
            let key = ruvue_view::event_binding::keyboard_filter(&attr.name);
            if let Some(inner) = root.attributes.iter_mut().find(|a| {
                a.role == Role::Event
                    && !a.spelling.is_empty()
                    && (a.name == attr.name
                        || key.is_some_and(|(key, pressed, _)| {
                            ruvue_view::event_binding::keyboard_filter(&a.name)
                                .is_some_and(|(other, down, _)| other == key && down == pressed)
                        }))
            }) {
                // A projected root can carry an application listener with no
                // component generation. Use the outlet's lifetime for the pair.
                if !self.handlers.contains_key(&inner.value)
                    && matches!(
                        attr.name.as_str(),
                        "pointerenter" | "pointerleave" | "focus" | "blur"
                    )
                    && let Some(primary) = self.handlers.get(&attr.value).cloned()
                {
                    let name = format!("__rvJoined{}", self.composed.len());
                    self.composed
                        .insert(name.clone(), vec![(0, inner.value.clone())]);
                    self.handlers.insert(name.clone(), primary);
                    inner.value = name;
                    return;
                }
                let Some(primary) = self.handlers.get(&inner.value).cloned() else {
                    root.attributes.push(attr);
                    return;
                };
                if key.is_some() && attr.name.ends_with(".prevent") {
                    inner.name = attr.name;
                }
                let extra = self
                    .handlers
                    .get(&attr.value)
                    .cloned()
                    .unwrap_or((0, attr.value));
                let mut chain = self.composed.get(&inner.value).cloned().unwrap_or_default();
                chain.push(extra);
                let name = format!("__rvJoined{}", self.composed.len());
                self.composed.insert(name.clone(), chain);
                self.handlers.insert(name.clone(), primary);
                inner.value = name;
                return;
            }
        } else if matches!(attr.role, Role::Literal | Role::Binding)
            && !matches!(attr.name.as_str(), "class" | "key" | "v-show")
        {
            root.attributes.retain(|a| {
                !matches!(a.role, Role::Literal | Role::Binding) || a.name != attr.name
            });
        }
        root.attributes.push(attr);
    }
    fn call(
        &mut self,
        parent: &mut Scope,
        n: &mut UiNode,
        ctx: &Context,
        path: &Path,
    ) -> ResultAt<()> {
        let at = n.byte;
        let file = path
            .canonicalize()
            .map_err(|e| parent.err(at, format!("Cannot open {}: {e}", n.tag)))?;
        if self.stack.contains(&file) || self.stack.len() >= 64 {
            return Err(parent.err(
                at,
                format!("Component import cycle or excessive depth at {}", n.tag),
            ));
        }
        self.stack.push(file.clone());
        self.sources.insert(path.into());
        let cache_key = (file.clone(), ctx.delegated_input);
        let (src, mut child) = if let Some(module) = self.modules.get(&cache_key) {
            module.clone()
        } else {
            let module = read_source(path, &self.resolver, SourceKind::Child(ctx.delegated_input))?;
            self.modules.insert(cache_key, module.clone());
            module
        };
        if child.rust.is_some() {
            let chain = self
                .stack
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(" -> ");
            return Err(parent.err(
                at,
                format!("Rust child components require a mixed behavior host: {chain}"),
            ));
        }
        if self.stack.len() > self.script_chain.len() && !child.setup.code.trim().is_empty() {
            self.script_chain.clone_from(&self.stack);
        }
        self.sources.extend(child.setup.files.iter().cloned());
        self.native.extend(child.setup.native.iter().cloned());
        self.contracts
            .entry(path.into())
            .or_insert_with(|| child.public_api());
        for node in child.root.descendants() {
            if let Flow::For { source, .. } = &node.flow
                && let Some(p) = child.setup.interface.properties.get_mut(source)
                && p.access == Access::Computed
                && p.ty == ValueType::Inferred
            {
                p.ty = ValueType::List(Box::new(ValueType::Inferred));
            }
        }
        let contract = &child.setup.interface;
        self.serial += 1;
        let id = self.serial;
        let prefix = format!("__rvC{id}_");
        // Scope identity belongs to a source module, independent of mount count.
        let module = *self.sheets.entry(file).or_insert(id);
        fn namespace_inline(node: &mut UiNode, module: usize) {
            for a in &mut node.attributes {
                if (a.role == Role::Class || a.name == "class") && a.value.contains("!rv") {
                    a.value = a.value.replace("!rv", &format!("!m{module}_rv"));
                }
            }
            for child in &mut node.children {
                namespace_inline(child, module)
            }
        }
        namespace_inline(&mut child.root, module);
        let mut scope = Scope {
            module,
            path,
            src: &src,
            setup: &child.setup,
            prefix: prefix.clone(),
            bindings: Map::new(),
            resource_args: Map::new(),
            id,
            repeated: ctx.list.is_some(),
            slots: Map::new(),
            references: BTreeSet::new(),
        };
        let mut props = Map::new();
        let mut events = Map::new();
        let mut attrs = vec![];
        let mut reference = None;
        for a in std::mem::take(&mut n.attributes) {
            let err = |msg: String| parent.err(a.byte, msg);
            match a.role {
                Role::Reference => {
                    if !name(&a.value)
                        || (ctx.list.is_some()
                            && !parent.repeated
                            && !parent.setup.template_refs.values().any(|k| k == &a.value))
                        || !parent.references.insert(a.value.clone())
                    {
                        return Err(parent.err(a.byte, "Expected a unique scalar component ref"));
                    }
                    reference = Some(a.value);
                }
                Role::Condition | Role::Repeat => attrs.push(a),
                Role::Class | Role::Style => {
                    let mut a = a;
                    parent.style(&mut a)?;
                    attrs.push(a);
                }
                Role::Binding if a.name == "key" => attrs.push(a),
                Role::NativeListener => {
                    let mut a = a;
                    if parent.id > 0 && !a.value.starts_with('@') {
                        let target = format!("{}{}", parent.prefix, a.value);
                        self.handlers.insert(target.clone(), (parent.id, a.value));
                        a.value = target;
                    }
                    attrs.push(a);
                }
                Role::Event => {
                    let declared = a.emit_name();
                    let update = declared
                        .strip_prefix("update:")
                        .and_then(|k| child.setup.models.get(k))
                        .map(|local| vec![contract.properties[local].ty.clone()]);
                    if let Some(types) = update.as_ref().or_else(|| contract.events.get(declared)) {
                        a.emit_modifiers(false)
                            .map_err(|reason| err(reason.to_owned()))?;
                        let params = parent
                            .setup
                            .functions
                            .get(&a.value)
                            .ok_or_else(|| err(format!("Unknown listener {}", a.value)))?;
                        if !child.setup.untyped_event(declared)
                            && !params.is_empty()
                            && (params.len() != types.len()
                                || params
                                    .iter()
                                    .zip(types)
                                    .any(|(p, t)| p != "_" && ValueType::from(p.as_str()) != *t))
                        {
                            return Err(err(format!(
                                "Event argument type mismatch for {}",
                                a.name
                            )));
                        }
                        if events.insert(a.name.clone(), a.value).is_some() {
                            return Err(err(format!("Duplicate listener {}", a.name)));
                        }
                    } else if matches!(
                        a.name.as_str(),
                        "click" | "focus" | "blur" | "pointerenter" | "pointerleave"
                    ) || a.name.starts_with("keydown.")
                        || a.name.starts_with("keyup.")
                    {
                        if !parent.setup.functions.get(&a.value).is_some_and(|args| {
                            a.name == "click"
                                || args.is_empty()
                                || matches!(a.name.as_str(), "pointerenter" | "focus")
                                    && args.len() == 1
                        }) {
                            return Err(err(format!("Invalid native listener: {}", a.value)));
                        }
                        let mut a = a;
                        if parent.id > 0 {
                            let target = format!("{}{}", parent.prefix, a.value);
                            self.handlers.insert(target.clone(), (parent.id, a.value));
                            a.value = target;
                        }
                        attrs.push(a)
                    } else {
                        return Err(err(format!("Unknown event {}", a.name)));
                    }
                }
                Role::Literal | Role::Binding
                    if ruvue_compiler::elements::root_attribute(&a.name)
                        && contract
                            .properties
                            .get(&a.name)
                            .is_none_or(|p| p.access != Access::Input)
                        && !child.setup.models.contains_key(&a.name) =>
                {
                    let mut a = a;
                    if a.role == Role::Binding {
                        if n.tag == "img"
                            && a.name == "src"
                            && let Some((origin, literal)) = scope.resource_args.get(&a.value)
                        {
                            n.origin = Some(origin.clone());
                            if let Some(value) = literal {
                                a.role = Role::Literal;
                                a.value = value.clone();
                                continue;
                            }
                        }
                        if !(a.name == "disabled" && matches!(a.value.as_str(), "true" | "false")) {
                            a.value = parent.resolve(&a.value, a.byte)?;
                        }
                    }
                    attrs.push(a)
                }
                Role::Binding | Role::Literal | Role::Model => {
                    let forwarded = (a.role == Role::Binding)
                        .then(|| parent.resource_args.get(&a.value))
                        .flatten()
                        .cloned();
                    scope.resource_args.insert(
                        a.name.clone(),
                        forwarded.unwrap_or_else(|| {
                            (
                                parent.path.to_owned(),
                                (a.role == Role::Literal).then(|| a.value.clone()),
                            )
                        }),
                    );
                    let supplied_model =
                        a.role != Role::Model && child.setup.models.contains_key(&a.name);
                    let key = if a.role == Role::Model || supplied_model {
                        let model = if a.name.is_empty() {
                            "modelValue"
                        } else {
                            &a.name
                        };
                        child
                            .setup
                            .models
                            .get(model)
                            .ok_or_else(|| err(format!("Unknown model {model}")))?
                            .clone()
                    } else {
                        a.name.clone()
                    };
                    let p = contract
                        .properties
                        .get(&key)
                        .ok_or_else(|| err(format!("Unknown property {key} on {}", n.tag)))?;
                    if p.access
                        != if a.role == Role::Model || supplied_model {
                            Access::Model
                        } else {
                            Access::Input
                        }
                    {
                        return Err(err(format!("Invalid access to {key} ({:?})", p.access)));
                    }
                    let mut arg = if p.ty == ValueType::Bool && a.role == Role::Literal {
                        if !a.value.is_empty() && a.value != a.name {
                            return Err(err(format!("Use :{} for a boolean expression", a.name)));
                        }
                        json!({"literal":true})
                    } else if p.ty == ValueType::Bool
                        && a.role == Role::Binding
                        && matches!(a.value.as_str(), "true" | "false")
                    {
                        json!({"literal":a.value=="true"})
                    } else if a.role == Role::Literal {
                        json!({"literal":literal(&a.value,&p.ty).ok_or_else(||err(format!("Invalid literal for {key}")))?})
                    } else {
                        if a.role == Role::Model
                            && a.value.contains('.')
                            && parent.local(&a.value) == a.value
                        {
                            return Err(err("Exposed values are read-only".into()));
                        }
                        let source = parent.resolve(&a.value, a.byte)?;
                        let path = ctx.path(&source);
                        let origin = parent
                            .setup
                            .interface
                            .properties
                            .get(parent.local(&a.value))
                            .or_else(|| self.properties.get(&source));
                        if let Some(origin) = origin {
                            if origin.ty != p.ty
                                && !matches!((&origin.ty,&p.ty), (ValueType::List(item),ValueType::List(_)) if **item==ValueType::Inferred)
                                && !(p.ty == ValueType::Float
                                    && origin.ty == ValueType::Int
                                    && matches!(p.access, Access::Input | Access::Model))
                            {
                                return Err(err(format!("Type mismatch for {key}")));
                            }
                            if a.role == Role::Model
                                && !matches!(origin.access, Access::Private | Access::Model)
                            {
                                return Err(err(format!("Model {key} needs a writable field")));
                            }
                        } else if !path.starts_with('.') || a.role == Role::Model {
                            return Err(err(format!("Unknown or read-only binding {source}")));
                        }
                        // Record inputs need the component getter to validate each row.
                        if !supplied_model
                            && !matches!(&p.ty, ValueType::List(item) if matches!(**item, ValueType::Record(_)))
                        {
                            scope.bindings.insert(key.clone(), source);
                        }
                        let mut arg = json!({"path":path});
                        if a.role == Role::Model {
                            arg["integer"] = json!(origin.is_some_and(|p| p.ty == ValueType::Int));
                            arg["parentModel"] =
                                json!(parent.setup.models.values().find(|k| *k == &a.value));
                        }
                        arg
                    };
                    if supplied_model {
                        // Separate projection prevents native editors from mutating the parent's prop.
                        arg["supplied"] = json!(true);
                    }
                    if props.insert(key.clone(), arg).is_some() {
                        return Err(err(format!("Duplicate property {key}")));
                    }
                }
                _ => {
                    return Err(err(format!(
                        "Unsupported component attribute {}",
                        a.spelling
                    )));
                }
            }
        }
        // Capture the caller's slots before projection consumes them. Fallback
        // children do not make a slot present, even when they render content.
        let mut outlets = BTreeSet::new();
        for outlet in child
            .root
            .descendants()
            .into_iter()
            .filter(|n| n.tag == "slot")
        {
            let key = outlet.attribute("name").unwrap_or("default");
            if !outlets.insert(key.to_owned()) {
                return Err(scope.err(outlet.byte, format!("Duplicate slot outlet {key}")));
            }
        }
        for mut child_node in std::mem::take(&mut n.children) {
            if matches!(&child_node.content,Some(Content::Literal(s)) if s.trim().is_empty()) {
                continue;
            }
            if child_node.tag == "template" {
                let [attr] = child_node.attributes.as_slice() else {
                    return Err(parent.err(child_node.byte, "Expected one named slot directive"));
                };
                let slot = attr
                    .spelling
                    .strip_prefix('#')
                    .or_else(|| attr.spelling.strip_prefix("v-slot:"))
                    .filter(|s| name(s) && attr.value.is_empty())
                    .ok_or_else(|| {
                        parent.err(
                            attr.byte,
                            "Expected #name or v-slot:name without slot parameters",
                        )
                    })?;
                if !outlets.contains(slot) {
                    return Err(parent.err(attr.byte, format!("Unknown slot {slot}")));
                }
                if scope
                    .slots
                    .insert(slot.into(), child_node.children)
                    .is_some()
                {
                    return Err(parent.err(attr.byte, format!("Duplicate slot {slot}")));
                }
                continue;
            }
            let (slot, byte) = child_node
                .attributes
                .iter()
                .position(|a| a.spelling == "slot")
                .map(|i| {
                    let attr = child_node.attributes.remove(i);
                    (attr.value, attr.byte)
                })
                .unwrap_or_else(|| ("default".into(), child_node.byte));
            if !outlets.contains(&slot) {
                return Err(parent.err(byte, format!("Unknown slot {slot}")));
            }
            scope.slots.entry(slot).or_default().push(child_node);
        }
        scope.fold_slots(&mut child.root, &outlets)?;
        let mut types = Map::new();
        let mut fields = Map::new();
        let mut before = String::new();
        let scoped = !child.setup.timers.is_empty() || uses_web_globals(&child.setup.code);
        if scoped {
            self.timers = true;
            writeln!(
                before,
                "const __rvWeb=__clock.scope(onUnmounted);const {{globalThis,{}}}=__rvWeb.globals;return (()=>{{const {{document:__rvScopeDocument,{}}}=__rvWeb;",
                global_names(),
                child
                    .setup
                    .timers
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(",")
            )
            .unwrap();
        }
        let mut getters = vec![];
        let mut callbacks = Vec::<String>::new();
        for (key, p) in &contract.properties {
            if !name(key) {
                return Err(scope.err(child.setup_byte, "Invalid property identifier"));
            }
            if p.required && !props.contains_key(key) {
                return Err(parent.err(at, format!("Missing required property {key}")));
            }
            let ty = binding_type(&p.ty).ok_or_else(|| {
                scope.err(
                    child.setup_byte,
                    format!("Expected a scalar or scalar array for {key}"),
                )
            })?;
            types.insert(key.clone(), ty);
            if p.access == Access::Input {
                let initial = child.setup.defaults.get(key).map_or(
                    if p.ty == ValueType::Bool {
                        "false"
                    } else {
                        "undefined"
                    },
                    String::as_str,
                );
                if child.setup.props_object {
                    writeln!(before, "const __prop_{key}=__rv.input({key:?},{initial});").unwrap();
                    getters.push(format!("get {key}(){{return __prop_{key}.value}}"));
                } else {
                    writeln!(before, "const {key}=__rv.input({key:?},{initial});").unwrap();
                }
            }
            if !scope.bindings.contains_key(key) {
                let local = format!("{prefix}{key}");
                let host = ctx.field(&local);
                scope.bindings.insert(key.clone(), host.clone());
                fields.insert(key.clone(), ctx.path(&host));
                if ctx.list.is_none() {
                    let mut field = p.clone();
                    field.required = false;
                    if p.access == Access::Output {
                        field.access = Access::Computed;
                    }
                    self.properties.insert(local, field);
                }
            }
        }
        if let Some(instance) = &reference
            && (ctx.list.is_none() || parent.repeated)
        {
            for (external, key) in &child.setup.exposed {
                if parent
                    .bindings
                    .insert(
                        format!("{instance}.{external}"),
                        scope.bindings[key].clone(),
                    )
                    .is_some()
                {
                    return Err(parent.err(at, "Duplicate component ref"));
                }
            }
        }
        if let Some(alias) = &child.setup.props_name {
            writeln!(
                before,
                "const {alias}=Object.freeze({{{}}});",
                getters.join(",")
            )
            .unwrap();
        }
        let mut emitters = vec![];
        for (key, params) in &contract.events {
            let sig = params
                .iter()
                .map(|ty| {
                    event_type(ty).ok_or_else(|| {
                        scope.err(
                            child.setup_byte,
                            "Expected an event, scalar or scalar array payload",
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let signature = if child.setup.untyped_event(key) {
                "null".to_owned()
            } else {
                format!("{sig:?}")
            };
            emitters.push(format!("{key:?}:__rv.event({key:?},{signature})"));
        }
        if let Some(emitter) = &child.setup.emitter {
            writeln!(before,"const {emitter}=(event,...args)=>{{const fn=({{__proto__:null,{}}})[event];if(!fn)throw TypeError('Unknown component event '+event);fn(...args)}};",emitters.join(",")).unwrap();
        }
        callbacks.extend(child.setup.functions.keys().cloned());
        let imports = scope.imports()?;
        self.sources.extend(imports.values().cloned());
        let tracked = reference.filter(|k| parent.setup.template_refs.values().any(|v| v == k));
        let engine = tracked.is_some()
            || !fields.is_empty()
            || !child.setup.code.trim().is_empty()
            || !contract.events.is_empty()
            || !imports.is_empty();
        if engine {
            let (list, key) = if let Some((_, target, key)) = &ctx.list {
                self.lists.entry(target.clone()).or_default();
                (target.as_str(), key.as_str())
            } else {
                ("", "")
            };
            let version = format!("{prefix}version");
            let generation = ctx.path(&ctx.field(&version));
            if list.is_empty() {
                self.properties.insert(
                    version,
                    Property {
                        ty: ValueType::Int,
                        access: Access::Computed,
                        required: false,
                    },
                );
            }
            self.generations.insert(id, generation.clone());
            let models: Map<_> = child
                .setup
                .models
                .iter()
                .map(|(external, local)| (local.clone(), format!("update:{external}")))
                .collect();
            let mut spec = json!({"ownsRefs":!child.setup.template_refs.is_empty(),"derived":child.setup.derived,"reference":tracked,"expose":child.setup.exposed,"models":models,"generation":generation,"id":id,"parent":parent.id,"parentList":parent.repeated,"args":props,"types":types,"fields":fields,"events":events,"list":list,"key":key});
            if !list.is_empty()
                && contract.properties.iter().all(|(key, prop)| {
                    !matches!(prop.ty, ValueType::List(_))
                        && (prop.access == Access::Input
                            || child.setup.prop_dependencies.contains_key(key))
                })
            {
                spec["propDependencies"] = json!(child.setup.prop_dependencies);
            }
            self.pending.insert(id, (spec, format!("setup(__rv,onUnmounted,__refs,__ctx,__rvNativeScope){{\n\"use strict\";\nconst {{provide,inject}}=__ctx;\n{before}\n{}\n;return {{{}}};{}}}",child.setup.code,callbacks.join(","),if scoped { "})();" } else { "" })));
        }
        if !child.styles.is_empty() {
            self.style_sources
                .insert(self.next_offset, (path.into(), src.clone()));
            for rule in &mut child.styles {
                if rule.origin.is_none() {
                    rule.declaration_base = self.next_offset;
                }
                for set in rule
                    .values
                    .iter_mut()
                    .flat_map(|d| d.keyframes.iter_mut().flatten())
                {
                    if set.origin.is_none() {
                        set.declaration_base = self.next_offset;
                    }
                }
            }
            self.next_offset += src.len() + 1;
        }
        child.root.root = false;
        self.walk(&mut scope, &imports, &mut child.root, ctx)?;
        child.root.scopes.push(parent.module);
        if module == id {
            for mut rule in child.styles {
                if rule.scope.is_some() {
                    rule.scope = Some(module)
                }
                if rule.class.starts_with("!rv") {
                    rule.class = rule.class.replacen("!rv", &format!("!m{module}_rv"), 1);
                }
                self.styles.push(rule);
            }
        }
        scope.validate_refs()?;
        child.root.flow = std::mem::replace(&mut n.flow, Flow::Always);
        for a in attrs {
            self.inherit(&mut child.root, a);
        }
        if engine {
            // Preserve the site through slot projection. This internal marker is
            // consumed by place() before any native attributes are lowered.
            child.root.attributes.push(ruvue_compiler::Attribute {
                name: SITE_MARKER.into(),
                spelling: String::new(),
                value: id.to_string(),
                byte: at,
                role: Role::Event,
            });
        }
        *n = child.root;
        self.stack.pop();
        Ok(())
    }
}
