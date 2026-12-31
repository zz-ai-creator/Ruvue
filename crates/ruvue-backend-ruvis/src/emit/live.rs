//! Compile host data links separately from static UI and styling.
use super::*;

// Keep validated host literals available to CSS without sending them back
// through the static property contract or serializing a second host link.
fn selector_input(a: &ruvue_compiler::Attribute) -> ruvue_compiler::Attribute {
    let mut input = a.clone();
    input.role = Role::Selector;
    input
}

// A dynamic aria-hidden can expose a second semantic image on a later frame.
// Even a permanently hidden subtree can still receive ordinary pointer input.
fn invalid_image_content(node: &UiNode, hidden: bool) -> bool {
    let hidden = hidden
        || node
            .attributes
            .iter()
            .any(|a| a.role == Role::Literal && a.name == "aria-hidden" && a.value == "true");
    matches!(
        node.tag.as_str(),
        "button" | "input" | "textarea" | "select" | "a" | "label" | "switch"
    ) || node.attributes.iter().any(|a| {
        (a.name == "role"
            && !(hidden && node.tag == "div" && a.role == Role::Literal && a.value == "img"))
            || a.name == "tabindex"
            || a.role == Role::Reference
            || (matches!(a.role, Role::Event | Role::NativeListener)
                && !(node.tag == "img"
                    && matches!(a.name.split('.').next(), Some("load" | "error" | "abort"))))
    }) || node
        .children
        .iter()
        .any(|child| invalid_image_content(child, hidden))
}

#[path = "choices.rs"]
mod choices;
#[path = "components.rs"]
mod components;
#[path = "form.rs"]
mod form;
#[path = "images.rs"]
mod images;
#[path = "inline.rs"]
pub(super) mod inline;
use ruvue_compiler::Flow;
use ruvue_compiler::Resolver;

#[derive(Default, Serialize, PartialEq)]
struct Link {
    run_ids: Vec<(u32, u32, bool, String, u32, String)>,
    runs: Vec<(u8, String)>,
    href: Option<String>,
    href_field: Option<(String, Option<String>)>,
    vector: Option<String>,
    vector_fields: Option<[(bool, String); 2]>,
    image: Option<images::Source>,
    background_image: Option<images::Source>,
    surface: Option<[String; 3]>,
    graphics: Option<(bool, String)>,
    model_owner: Option<(usize, String)>,
    generation: Option<String>,
    label_field: Option<String>,
    data_attrs: Vec<(String, bool, String)>,
    inline: Vec<(String, String)>,
    disabled: Option<String>,
    byte: usize,
    fragments: Vec<(usize, bool, String)>,
    list: Option<String>,
    key: Option<String>,
    condition: Option<String>,
    text: Option<String>,
    click: Option<String>,
    close: Option<String>,
    draggable: Option<(bool, String)>,
    standard: Vec<(String, String, Option<String>)>,
    scrollbars: bool,
    windowed: bool,
    lazy_editor: bool,
    value_property: bool,
    hint: bool,
    manual_overlay: bool,
    overlay_pixel_snap: bool,
    popup_gap_field: Option<(bool, String)>,
    overlay_tab_anchor: bool,
    overlay_trap_focus: bool,
    popup_cross_offset: Option<(bool, String)>,
    slot_label: Option<(bool, String)>,
    slot_description: Option<(bool, String)>,
    editor_input: Option<String>,
    role: Option<String>,
    authored_role: Option<String>,
    role_field: Option<String>,
    element_id: Option<(bool, String)>,
    label_for: Option<(bool, String)>,
    aria_sort: Option<(bool, String)>,
    aria_current: Option<(bool, String)>,
    inert: Option<(bool, String)>,
    aria_multiselectable: Option<(bool, String)>,
    aria_busy: Option<(bool, String)>,
    aria_pressed: Option<(bool, String)>,
    aria_modal: Option<(bool, String)>,
    dismiss_clear: bool,
    dismiss_within: bool,
    skip_restore: bool,
    tab_origin_end: bool,
    viewport_modal: bool,
    expanded: Option<(bool, String)>,
    active_descendant: Option<(bool, String)>,
    role_description: Option<(bool, String)>,
    owns: Option<(bool, String)>,
    controls: Option<(bool, String)>,
    aria_disabled: Option<(bool, String)>,
    aria_autocomplete: Option<String>,
    has_popup: bool,
    popup_gap: Option<u32>,
    popup_auto_width: bool,
    popup_autofocus: bool,
    popup_placement: Option<(bool, String)>,
    popup_x: Option<(bool, String)>,
    popup_y: Option<(bool, String)>,
    popup_height: Option<(bool, String)>,
    selected: Option<(bool, String)>,
    checked: Option<(bool, String)>,
    radio_group: Option<String>,
    choice_model: Option<String>,
    value_text: Option<(bool, String)>,
    tab_index: Option<(bool, String)>,
    orientation: Option<(bool, String)>,
    range_step: Option<(bool, String)>,
    value_min: Option<(bool, String)>,
    value_max: Option<(bool, String)>,
    value_now: Option<(bool, String)>,
    readonly: Option<(bool, String)>,
    placeholder: Option<(bool, String)>,
    invalid: Option<(bool, String)>,
    required: Option<(bool, String)>,
    aria_hidden: Option<(bool, String)>,
    aria_description: Option<(bool, String)>,
    indeterminate: Option<(bool, String)>,
    autofocus: bool,
    aria_required: Option<(bool, String)>,
    labelled_by: Option<(bool, String)>,
    described_by: Option<(bool, String)>,
    label: Option<String>,
    editor: Option<String>,
    multiline: bool,
    password: bool,
    default_value: Option<String>,
    reset_action: Option<String>,
    selection: Option<[String; 3]>,
    render_root: bool,
    choice_name: Option<String>,
    choice_value: Option<String>,
    entry_name: Option<String>,
    entry_value: Option<String>,
    form_id: Option<String>,
    no_validate: bool,
    button_action: Option<String>,
    popover: Option<[String; 3]>,
    popup: Option<(String, u32, u32, bool)>,
}

fn name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with(|c: char| c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn read(path: &Path) -> Result<(String, Component), Diagnostic> {
    read_with(
        path,
        &Resolver::standalone(path.parent().unwrap_or(Path::new("."))),
    )
}
fn read_with(path: &Path, resolver: &Resolver) -> Result<(String, Component), Diagnostic> {
    read_source(path, resolver, SourceKind::Entry)
}
enum SourceKind {
    Child(bool),
    Entry,
    Watch,
}
fn read_source(
    path: &Path,
    resolver: &Resolver,
    entry: SourceKind,
) -> Result<(String, Component), Diagnostic> {
    let src = fs::read_to_string(path).map_err(|e| Diagnostic::new(path, "", 0, e.to_string()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let diagnostic = |e: ruvue_compiler::Error| match e.file {
        Some(f) => Diagnostic::new(
            &f,
            &fs::read_to_string(&f).unwrap_or_default(),
            e.offset,
            e.message,
        ),
        None => Diagnostic::new(path, &src, e.offset, e.message),
    };
    let mut c = ruvue_compiler::compile_with_resolver(&src, dir, resolver).map_err(diagnostic)?;
    fn mark(node: &mut UiNode, path: &Path) {
        if !node.imported && node.tag == "img" {
            node.origin = Some(path.to_owned());
        }
        for child in &mut node.children {
            mark(child, path);
        }
    }
    mark(&mut c.root, path);
    match entry {
        SourceKind::Child(_) => (),
        SourceKind::Entry => {
            ruvue_compiler::rust::adapt_parent(&mut c, dir, resolver).map_err(diagnostic)?
        }
        SourceKind::Watch => {
            ruvue_compiler::rust::adapt_watch_root(&mut c, dir, resolver).map_err(diagnostic)?
        }
    }
    for node in c.root.descendants() {
        if matches!(node.tag.as_str(), "Window" | "Text")
            && !c
                .setup
                .component_imports
                .iter()
                .any(|site| site.alias.as_deref() == Some(node.tag.as_str()))
        {
            return Err(Diagnostic::new(
                path,
                &src,
                node.byte,
                format!(
                    "Import the component <{}> or use the built-in <{}>",
                    node.tag,
                    node.tag.to_ascii_lowercase()
                ),
            ));
        }
    }
    {
        for site in &mut c.setup.component_imports {
            let resolved = resolver
                .component(dir, site)
                .map_err(|msg| Diagnostic::new(path, &src, site.byte, msg))?;
            site.source = resolved
                .to_str()
                .ok_or_else(|| {
                    Diagnostic::new(
                        path,
                        &src,
                        site.byte,
                        "Expected a UTF-8 component path".into(),
                    )
                })?
                .to_owned();
            if let Some(alias) = &site.alias {
                c.setup.imports.insert(alias.clone(), site.source.clone());
            }
        }
    }
    if c.rust.is_some() {
        ruvue_compiler::rust::load_children(&mut c, path, resolver).map_err(diagnostic)?;
        form::entries(&mut c.root);
        choices::native_styles(&mut c);
    } else {
        form::entries(&mut c.root);
        choices::prepare_models(&mut c)
            .map_err(|(at, msg)| Diagnostic::new(path, &src, at, msg))?;
        form::normalize(&mut c).map_err(|(at, msg)| Diagnostic::new(path, &src, at, msg))?;
        choices::normalize(&mut c).map_err(|(at, msg)| Diagnostic::new(path, &src, at, msg))?;
    }
    let imports = c.setup.imports.clone();
    let mut contracts = BTreeMap::new();
    let resolve = |tag: &str| {
        let source = imports.get(tag)?;
        if !contracts.contains_key(tag) {
            let file = path.parent()?.join(source);
            let contents = fs::read_to_string(&file).ok()?;
            let api = ruvue_compiler::compile_with_resolver(&contents, file.parent()?, resolver)
                .ok()?
                .public_api();
            contracts.insert(tag.to_string(), std::rc::Rc::new(api));
        }
        contracts.get(tag).cloned()
    };
    if matches!(entry, SourceKind::Child(true)) {
        ruvue_compiler::lower_delegated_bindings(&mut c, resolve)
    } else {
        ruvue_compiler::lower_component_bindings(&mut c, resolve)
    }
    .map_err(diagnostic)?;
    choices::native_controls(&mut c).map_err(|(at, msg)| Diagnostic::new(path, &src, at, msg))?;
    choices::disclosures(&mut c).map_err(|(at, msg)| Diagnostic::new(path, &src, at, msg))?;
    // Classify all projected children before inspecting mixed inline content.
    fn classify(n: &mut UiNode) {
        let layout = ruvue_compiler::elements::layout_tag(&n.tag);
        if !n.imported && layout != n.tag {
            n.tag = layout.to_owned();
        }
        for child in &mut n.children {
            classify(child);
        }
    }
    classify(&mut c.root);
    // A single text run becomes an anonymous text leaf. Preserve the
    // original interpolation and source location through component expansion.
    fn text_runs(n: &mut UiNode) {
        if !n.imported
            && matches!(n.tag.as_str(), "div" | "label" | "button")
            && !n
                .children
                .iter()
                .any(|c| matches!(c.tag.as_str(), "br" | "span"))
        {
            n.children.retain(
                |c| !matches!(&c.content, Some(Content::Literal(v)) if v.trim().is_empty()),
            );
            // Mixed children need the container's computed display first.
            if n.children.len() == 1 && n.children[0].content.is_some() {
                let mut child = n.children.pop().unwrap();
                if let Some(Content::Literal(v)) = &mut child.content {
                    *v = v.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
                }
                n.children.push(UiNode {
                    imported: false,
                    component_sites: vec![],
                    scopes: vec![0],
                    source_tag: String::new(),
                    inline_children: Vec::new(),
                    tag: "text".into(),
                    byte: child.byte,
                    flow: Flow::Always,
                    attributes: vec![],
                    conditional: child.conditional,
                    root: false,
                    raw_text: None,
                    origin: None,
                    content: None,
                    children: vec![child],
                });
            }
        }
        for child in &mut n.children {
            text_runs(child);
        }
    }
    text_runs(&mut c.root);
    fn normalize(n: &mut UiNode) -> Result<(), (usize, &'static str)> {
        let invalid = (
            n.byte,
            "Use <switch v-model> for boolean state. Reserve ref for component instances.",
        );
        if !n.imported && n.tag == "switch" {
            let model = n
                .attributes
                .iter()
                .position(|a| a.role == Role::Model)
                .ok_or(invalid)?;
            let a = &mut n.attributes[model];
            a.role = Role::Reference;
            a.name = "ref".into();
            a.spelling = "ref".into();
            n.tag = "div".into();
        } else if !n.imported
            && n.tag == "div"
            && n.attributes.iter().any(|a| a.role == Role::Reference)
        {
            return Err(invalid);
        }
        for child in &mut n.children {
            normalize(child)?;
        }
        Ok(())
    }
    normalize(&mut c.root).map_err(|(at, msg)| Diagnostic::new(path, &src, at, msg.into()))?;
    Ok((src, c))
}

struct Pass<'a> {
    native: bool,
    path: &'a Path,
    src: &'a str,

    display_rules: Vec<ruvue_css::StyleRule>,
    inline_rules: BTreeMap<(usize, String), Vec<String>>,
    links: Vec<Link>,
    resolver: Resolver,
    inputs: BTreeSet<PathBuf>,
}

fn vector(
    n: &UiNode,
    link: &mut Link,
    binding: &impl Fn(&str, usize) -> Result<String, Diagnostic>,
    error: &impl Fn(usize, String) -> Diagnostic,
) -> Result<(), Diagnostic> {
    let [path] = n.children.as_slice() else {
        return Err(error(n.byte, "Expected a single SVG path".into()));
    };
    if path.tag != "path"
        || !path.children.is_empty()
        || !matches!(path.flow, Flow::Always)
        || path.attributes.iter().any(|a| {
            !matches!(
                (a.name.as_str(), a.role),
                ("d", Role::Literal | Role::Binding) | ("fill", Role::Literal)
            )
        })
        || path.attribute("fill") != Some("currentColor")
    {
        return Err(error(
            path.byte,
            "Expected a single path with currentColor fill".into(),
        ));
    }
    let field = |node: &UiNode, name: &str| {
        let mut attrs = node.attributes.iter().filter(|a| a.name == name);
        let a = attrs
            .next()
            .filter(|_| attrs.next().is_none())
            .ok_or_else(|| error(node.byte, format!("Expected one SVG {name}")))?;
        match a.role {
            Role::Literal => Ok((false, a.value.clone())),
            Role::Binding => Ok((true, binding(&a.value, a.byte)?)),
            _ => Err(error(a.byte, format!("Invalid SVG {name}"))),
        }
    };
    let b = field(n, "viewBox")?;
    let d = field(path, "d")?;
    if b.0 || d.0 {
        if !b.0 {
            ruvue_view::svg::view_box(&b.1).map_err(|s| error(n.byte, s.into()))?;
        }
        if !d.0 {
            ruvue_view::svg::validate_path(&d.1).map_err(|s| error(path.byte, s.into()))?;
        }
        link.vector_fields = Some([b, d]);
    } else {
        link.vector =
            Some(ruvue_view::svg::template(&b.1, &d.1).map_err(|s| error(n.byte, s.into()))?);
    }
    Ok(())
}

impl Pass<'_> {
    fn visit(
        &mut self,
        n: &mut UiNode,
        outer: Option<&str>,
        props: &BTreeMap<String, String>,
        mut link: Link,
    ) -> Result<(), Diagnostic> {
        let error = |at, msg: String| Diagnostic::new(self.path, self.src, at, msg);
        link.byte = n.byte;
        let row_name;
        let mut item = outer;
        match &n.flow {
            Flow::Always => {}
            Flow::If(v) => link.condition = Some(v.trim().into()),
            Flow::For {
                item: alias,
                index,
                source,
            } => {
                if (outer.is_some() && !self.native)
                    || index.is_some()
                    || !name(alias)
                    || !name(source)
                {
                    return Err(error(
                        n.byte,
                        "Expected one keyed list: item in items".into(),
                    ));
                }
                row_name = alias.clone();
                item = Some(row_name.as_str());
                link.list = Some(source.clone());
            }
        }
        let binding = |v: &str, at| -> Result<String, Diagnostic> {
            let v = v.trim();
            if let Some(value) = props.get(v) {
                return Ok(value.clone());
            }
            if let Some((a, b)) = v.split_once('.')
                && Some(a) == item
                && name(b)
            {
                return Ok(format!(".{b}"));
            }
            if name(v) && props.is_empty() {
                return Ok(v.to_owned());
            }
            Err(error(at, format!("Invalid host binding {v}")))
        };
        if n.tag == "svg" {
            vector(n, &mut link, &binding, &error)?;
            n.tag = "div".into();
            n.attributes.retain(|a| a.name != "viewBox");
            n.children.clear();
        }
        inline::prepare(n, &mut link, &self.display_rules, &binding, &error)?;
        if matches!(n.flow, Flow::If(_))
            && let Some(v) = link.condition.take()
        {
            link.condition = Some(binding(&v, n.byte)?)
        }
        if n.tag == "Timer" {
            return Err(error(
                n.byte,
                "Import setInterval or setTimeout from ruvue/timers in script setup".into(),
            ));
        }
        if let Some(i) = n
            .attributes
            .iter()
            .position(|a| a.spelling.is_empty() && a.role == Role::Event)
        {
            let a = n.attributes.remove(i);
            link.model_owner = Some((a.value.parse().expect("generated site id"), a.name));
        }
        if n.tag == "form" {
            link.role = Some("form".into());
            n.tag = "div".into();
        }
        let button = n.tag == "button";
        let editable_combo = n.tag == "input"
            && matches!(n.attribute("type"), None | Some("text"))
            && n.attribute("role") == Some("combobox");
        let search = n.tag == "input" && n.attribute("type") == Some("search");
        link.password = n.tag == "input" && n.attribute("type") == Some("password");
        let field = matches!(n.tag.as_str(), "input" | "textarea");
        if field
            && n.attributes
                .iter()
                .any(|a| a.role == Role::Event && a.name == "input")
            && (!n
                .attributes
                .iter()
                .any(|a| a.role == Role::Binding && a.name == "value")
                || n.attributes.iter().any(|a| a.role == Role::Model))
        {
            return Err(error(
                n.byte,
                "Use @input with :value alone on an editor".into(),
            ));
        }
        let has_bound_value = n
            .attributes
            .iter()
            .any(|a| a.role == Role::Binding && a.name == "value");
        link.multiline = n.tag == "textarea";
        if button {
            let action = n.attribute("type").unwrap_or("submit");
            if !matches!(action, "button" | "submit" | "reset") {
                return Err(error(
                    n.byte,
                    "Unsupported button type. Expected button, submit or reset".into(),
                ));
            }
            link.button_action = Some(action.into());
        }
        if button || n.tag == "input" {
            let expected = if button {
                "button"
            } else if link.password {
                "password"
            } else {
                "text"
            };
            for a in n.attributes.iter().filter(|a| a.name == "type") {
                if a.role != Role::Literal
                    || !button
                        && a.value != expected
                        && !matches!(a.value.as_str(), "search" | "email" | "url" | "tel")
                {
                    return Err(error(
                        a.byte,
                        format!("Unsupported {} type. Expected type=\"{expected}\"", n.tag),
                    ));
                }
            }
        }
        if button {
            if n.children.iter().flat_map(UiNode::descendants).any(|c| {
                matches!(
                    c.tag.as_str(),
                    "button" | "input" | "textarea" | "select" | "a"
                ) || c
                    .attributes
                    .iter()
                    .any(|a| a.name == "click" || a.role == Role::Reference)
            }) {
                return Err(error(
                    n.byte,
                    "A button cannot contain interactive descendants".into(),
                ));
            }
            n.tag = "div".into();
        }
        let label_element = n.tag == "label";
        if label_element {
            n.tag = "div".into();
        }
        if n.tag == "dialog" {
            let invalid = || {
                error(
                    n.byte,
                    "dialog requires v-model, width and height in px or both set to 100%. Anchored popovers also accept auto dimensions, 100% width and bound height".into(),
                )
            };
            let get = |key: &str| {
                n.attributes
                    .iter()
                    .find(|a| a.spelling == key)
                    .map(|a| a.value.as_str())
                    .ok_or_else(invalid)
            };
            let px = |key: &str| {
                get(key)?
                    .strip_suffix("px")
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|x| *x > 0)
                    .ok_or_else(invalid)
            };
            let id = get("v-model")?;
            if !name(id) || item.is_some() || link.condition.is_some() {
                return Err(invalid());
            }
            let anchored = match n.attributes.iter().find(|a| a.name == "popover") {
                Some(a)
                    if a.role == Role::Literal && matches!(a.value.as_str(), "auto" | "manual") =>
                {
                    link.manual_overlay = a.value == "manual";
                    true
                }
                Some(a) if a.role == Role::Literal && a.value == "hint" => {
                    if n.children.iter().flat_map(UiNode::descendants).any(|node| {
                        matches!(
                            node.tag.as_str(),
                            "dialog" | "input" | "button" | "a" | "switch" | "textarea" | "select"
                        ) || node.attributes.iter().any(|a| {
                            matches!(a.name.as_str(), "click" | "tabindex" | "autofocus")
                                || a.role == Role::Reference
                        })
                    }) {
                        return Err(error(n.byte, "Hint content must be noninteractive".into()));
                    }
                    link.hint = true;
                    true
                }
                Some(a) => {
                    return Err(error(
                        a.byte,
                        "Expected popover=\"auto\", \"manual\" or \"hint\"".into(),
                    ));
                }
                None => false,
            };
            for a in n.attributes.iter().filter(|a| {
                matches!(
                    a.name.as_str(),
                    "placement"
                        | "autofocus"
                        | "trap-focus"
                        | "tab-order"
                        | "cross-offset"
                        | "pixel-snap"
                )
            }) {
                if !anchored {
                    return Err(error(
                        a.byte,
                        "placement, pixel-snap and autofocus require an anchored popover".into(),
                    ));
                }
                if a.name == "trap-focus" {
                    if !link.manual_overlay
                        || link.overlay_trap_focus
                        || a.role != Role::Literal
                        || !matches!(a.value.as_str(), "" | "trap-focus" | "true" | "false")
                    {
                        return Err(error(
                            a.byte,
                            "Expected literal trap-focus on a manual popover".into(),
                        ));
                    }
                    link.overlay_trap_focus = a.value != "false";
                } else if a.name == "tab-order" {
                    if !link.manual_overlay
                        || link.overlay_tab_anchor
                        || a.role != Role::Literal
                        || a.value != "anchor"
                    {
                        return Err(error(
                            a.byte,
                            "Expected tab-order=anchor on a manual popover".into(),
                        ));
                    }
                    link.overlay_tab_anchor = true;
                } else if a.name == "cross-offset" {
                    let dynamic = a.role == Role::Binding;
                    if link.popup_cross_offset.is_some()
                        || !(dynamic && name(&a.value)
                            || a.role == Role::Literal
                                && a.value
                                    .trim()
                                    .strip_suffix("px")
                                    .and_then(|x| x.parse::<f32>().ok())
                                    .is_some_and(f32::is_finite))
                    {
                        return Err(error(
                            a.byte,
                            "Expected one signed cross-offset in px".into(),
                        ));
                    }
                    link.popup_cross_offset = Some((dynamic, a.value.clone()));
                } else if a.name == "pixel-snap" {
                    if a.role != Role::Literal
                        || !matches!(a.value.as_str(), "" | "pixel-snap")
                        || link.overlay_pixel_snap
                    {
                        return Err(error(a.byte, "Use a single literal pixel-snap".into()));
                    }
                    link.overlay_pixel_snap = true;
                } else if a.name == "autofocus" {
                    if link.hint {
                        return Err(error(a.byte, "A hint cannot take focus".into()));
                    }
                    if a.role != Role::Literal
                        || !matches!(a.value.as_str(), "" | "autofocus")
                        || link.popup_autofocus
                    {
                        return Err(error(a.byte, "Use a single literal autofocus".into()));
                    }
                    link.popup_autofocus = true;
                } else {
                    let dynamic = a.role == Role::Binding;
                    let ordered = a.value.contains(',')
                        && a.value.split(',').all(|item| {
                            OVERLAY_CANDIDATES
                                .iter()
                                .any(|(name, _, _)| *name == item.trim())
                        });
                    if link.popup_placement.is_some()
                        || !(dynamic && name(&a.value)
                            || a.role == Role::Literal && ordered
                            || a.role == Role::Literal
                                && matches!(
                                    a.value.as_str(),
                                    "above-start"
                                        | "above-center"
                                        | "below-start"
                                        | "below-left"
                                        | "below-right"
                                        | "left-start"
                                        | "right-start"
                                ))
                    {
                        return Err(error(a.byte, "Expected a popover placement or a comma-separated list of physical placements".into()));
                    }
                    link.popup_placement = Some((dynamic, a.value.clone()));
                }
            }
            for a in n
                .attributes
                .iter()
                .filter(|a| matches!(a.name.as_str(), "anchor-x" | "anchor-y"))
            {
                let slot = if a.name == "anchor-x" {
                    &mut link.popup_x
                } else {
                    &mut link.popup_y
                };
                if !anchored || a.role != Role::Binding || !name(&a.value) || slot.is_some() {
                    return Err(error(
                        a.byte,
                        "Use :anchor-x and :anchor-y on an anchored popover".into(),
                    ));
                }
                *slot = Some((true, a.value.clone()));
            }
            if link.popup_x.is_some() != link.popup_y.is_some() {
                return Err(error(n.byte, "Bind both :anchor-x and :anchor-y".into()));
            }
            link.viewport_modal = !anchored && get("width")? == "100%" && get("height")? == "100%";
            let mut restore = n.attributes.iter().filter(|a| a.name == "restore-focus");
            if let Some(a) = restore.next() {
                if !link.viewport_modal
                    || a.role != Role::Literal
                    || restore.next().is_some()
                    || !matches!(a.value.as_str(), "false" | "true")
                {
                    return Err(error(
                        a.byte,
                        "Use one literal restore-focus=true or false on a viewport modal dialog"
                            .into(),
                    ));
                }
                link.skip_restore = a.value == "false";
            }
            let mut origins = n.attributes.iter().filter(|a| a.name == "tab-origin");
            if let Some(a) = origins.next() {
                if a.role != Role::Literal
                    || a.value != "end"
                    || origins.next().is_some()
                    || !(link.viewport_modal || (link.manual_overlay && link.overlay_trap_focus))
                {
                    return Err(error(a.byte, "Use one literal tab-origin=end on a viewport modal or a manual popover with trap-focus".into()));
                }
                link.tab_origin_end = true;
            }
            link.popup_autofocus |= link.viewport_modal;
            link.popup_auto_width = anchored && get("width")? == "auto";
            let width = if link.viewport_modal
                || link.popup_auto_width
                || anchored && get("width")? == "100%"
            {
                0
            } else {
                px("width")?
            };
            if let Some(gap) = n.attributes.iter().find(|a| a.name == "gap") {
                if anchored && gap.role == Role::Binding && name(&gap.value) {
                    link.popup_gap_field = Some((true, gap.value.clone()));
                } else {
                    if !anchored || gap.role != Role::Literal {
                        return Err(error(
                            gap.byte,
                            "A literal gap requires an anchored popover".into(),
                        ));
                    }
                    link.popup_gap = Some(
                        gap.value
                            .strip_suffix("px")
                            .and_then(|v| v.parse::<u32>().ok())
                            .ok_or_else(|| {
                                error(gap.byte, "Expected a nonnegative popover gap in px".into())
                            })?,
                    );
                }
            }
            let height = if let Some(a) = n
                .attributes
                .iter()
                .find(|a| a.name == "height" && a.role == Role::Binding)
            {
                if !anchored || !name(&a.value) || get("height").is_ok() {
                    return Err(invalid());
                }
                link.popup_height = Some((true, a.value.clone()));
                0
            } else if link.viewport_modal || anchored && get("height")? == "auto" {
                0
            } else {
                px("height")?
            };
            let authored_popover = n
                .attributes
                .iter()
                .find(|a| a.name == "popover")
                .map(selector_input);
            link.popup = Some((id.into(), width, height, anchored));
            n.attributes.retain(|a| {
                !matches!(
                    a.spelling.as_str(),
                    "v-model"
                        | "width"
                        | "height"
                        | ":height"
                        | "popover"
                        | "gap"
                        | ":gap"
                        | "autofocus"
                        | "restore-focus"
                        | "tab-origin"
                        | "pixel-snap"
                        | "trap-focus"
                        | "tab-order"
                        | "cross-offset"
                        | "placement"
                        | ":cross-offset"
                        | ":placement"
                        | ":anchor-x"
                        | ":anchor-y"
                )
            });
            n.attributes.extend(authored_popover);
            let state = if anchored { "$popover" } else { "$modal" };
            n.attributes.push(ruvue_compiler::Attribute {
                name: state.into(),
                role: Role::SelectorBool,
                value: link.popup.as_ref().unwrap().0.clone(),
                byte: n.byte,
                spelling: format!("@[{state}]"),
            });
            n.tag = "div".into();
        }
        if field {
            if item.is_some() && !(self.native && has_bound_value) || !n.children.is_empty() {
                return Err(error(
                    n.byte,
                    "input requires a scalar root binding and no children".into(),
                ));
            }
            n.tag = "div".into();
        }

        if n.attributes
            .iter()
            .filter(|a| a.name == "accessible-label")
            .count()
            > 1
        {
            return Err(error(
                n.byte,
                "Conflicting accessible names on the same native element".into(),
            ));
        }
        if matches!(n.tag.as_str(), "canvas" | "drawing")
            && n.attribute("id").is_some()
            && !n.attributes.iter().any(|a| a.name == "source")
        {
            if !n.children.is_empty() || n.content.is_some() {
                return Err(error(n.byte, "Script graphics must be empty".into()));
            }
            n.tag = "div".into();
        } else if matches!(n.tag.as_str(), "canvas" | "drawing") {
            let mut sources = n.attributes.iter().filter(|a| a.name == "source");
            let Some(source) = sources
                .next()
                .filter(|a| a.role == Role::Binding && self.native)
            else {
                return Err(error(n.byte, "Expected a native :source binding".into()));
            };
            if sources.next().is_some() || !n.children.is_empty() || n.content.is_some() {
                return Err(error(
                    n.byte,
                    "Graphics nodes require one source and no children".into(),
                ));
            }
            link.graphics = Some((n.tag == "drawing", binding(&source.value, source.byte)?));
            n.attributes.retain(|a| a.name != "source");
            n.tag = "div".into();
        }
        if n.tag == "surface" {
            if !n.children.is_empty() || n.content.is_some() {
                return Err(error(n.byte, "surface must be empty".into()));
            }
            let mut fields = [String::new(), String::new(), String::new()];
            for (i, key) in ["source", "width", "height"].into_iter().enumerate() {
                let mut attrs = n.attributes.iter().filter(|a| a.name == key);
                if let Some(a) = attrs.next() {
                    if attrs.next().is_some() {
                        return Err(error(a.byte, format!("Duplicate surface {key}")));
                    }
                    fields[i] = match a.role {
                        Role::Binding => binding(&a.value, a.byte)?,
                        Role::Literal
                            if i != 0
                                && a.value
                                    .parse::<f32>()
                                    .is_ok_and(|v| v.is_finite() && v > 0.) =>
                        {
                            format!("={}", a.value)
                        }
                        _ => {
                            return Err(error(
                                a.byte,
                                format!(
                                    "Invalid surface {key}. Bind :source and supply positive intrinsic dimensions"
                                ),
                            ));
                        }
                    };
                }
            }
            if fields[0].is_empty() || fields[1].is_empty() != fields[2].is_empty() {
                return Err(error(
                    n.byte,
                    "surface requires :source and either both intrinsic dimensions or neither"
                        .into(),
                ));
            }
            n.attributes
                .retain(|a| !matches!(a.name.as_str(), "source" | "width" | "height"));
            link.surface = Some(fields);
        }
        let image = n.tag == "img";
        if image {
            if !n.children.is_empty() || n.content.is_some() {
                return Err(error(n.byte, "img must be empty".into()));
            }
            for attr in ["src", "alt"] {
                let count = n.attributes.iter().filter(|a| a.name == attr).count();
                if count > 1 || (attr == "src" && count == 0) {
                    return Err(error(n.byte, format!("Expected a single img {attr}")));
                }
            }
        }
        if n.source_tag == "fieldset" && n.attributes.iter().any(|a| a.name == "disabled") {
            return Err(error(
                n.byte,
                "Disabled fieldsets require descendant propagation. Set disabled on each control."
                    .into(),
            ));
        }
        // Native choice lowering retains authored literals separately.
        // Its synthesized accessibility attributes are not CSS attributes.
        let choice = matches!(n.source_tag.as_str(), "progress" | "select" | "option")
            || n.source_tag == "input"
                && matches!(n.attribute("type"), Some("checkbox" | "radio" | "range"));
        // Keep the literal HTML type independent of the role used for accessibility.
        // Absent type defaults to text only when the script reads input.type.
        if n.source_tag == "input"
            && let Some(kind) = n.attribute("type")
        {
            link.data_attrs
                .push(("type".into(), false, kind.to_owned()));
        }
        let tree_item = n.source_tag == "div" && n.attribute("role") == Some("treeitem");
        let mut heading_level = None;
        let range_input = n.source_tag == "input" && n.attribute("type") == Some("range");
        let composite_owner = n.attributes.iter().any(|a| {
            matches!(
                a.name.as_str(),
                "aria-activedescendant" | "aria-multiselectable"
            )
        });
        let composite_option = n
            .attributes
            .iter()
            .any(|a| matches!(a.name.as_str(), "aria-selected" | "aria-checked"));
        let choice_checkbox = n.source_tag == "input" && n.attribute("role") == Some("checkbox");
        if n.attributes.iter().any(|a| a.name == "hidden")
            && n.attributes.iter().any(|a| a.name == "v-show")
        {
            return Err(error(
                n.byte,
                "Choose hidden or v-show on one element".into(),
            ));
        }
        let mut attrs = vec![];
        let has_tabindex = n.attributes.iter().any(|a| a.name == "tabindex");
        let header_scope = if n.source_tag == "th" {
            n.attribute("scope").map(str::to_ascii_lowercase)
        } else {
            None
        };
        let mut popover_names = BTreeSet::new();
        for a in std::mem::take(&mut n.attributes) {
            if a.role == Role::Literal
                && matches!(
                    a.name.as_str(),
                    "popover" | "popovertarget" | "popovertargetaction"
                )
            {
                if !popover_names.insert(a.name.clone()) {
                    return Err(error(a.byte, format!("Duplicate {}", a.name)));
                }
                let info = link
                    .popover
                    .get_or_insert_with(|| [String::new(), String::new(), "toggle".into()]);
                match a.name.as_str() {
                    "popover" => {
                        if n.root
                            || !ruvue_compiler::elements::popover_box(&n.tag)
                            || choice
                            || field
                            || link.popup.is_some()
                        {
                            return Err(error(
                                a.byte,
                                "Expected an independent HTML popover box".into(),
                            ));
                        }
                        info[0] = match a.value.to_ascii_lowercase().as_str() {
                            "" | "auto" => "auto",
                            "manual" => "manual",
                            "hint" => "hint",
                            _ => {
                                return Err(error(
                                    a.byte,
                                    "Expected auto, hint or manual popover".into(),
                                ));
                            }
                        }
                        .into();
                        attrs.push(ruvue_compiler::Attribute {
                            name: "$popover".into(),
                            role: Role::SelectorBool,
                            value: "$popover-open".into(),
                            byte: a.byte,
                            spelling: "@[$popover]".into(),
                        });
                    }
                    _ if !button => {
                        return Err(error(a.byte, "A popover invoker must be a button".into()));
                    }
                    "popovertarget" => {
                        if a.value.is_empty() || a.value.chars().any(char::is_whitespace) {
                            return Err(error(
                                a.byte,
                                "Expected a single popover target ID".into(),
                            ));
                        }
                        info[1] = a.value.clone();
                    }
                    _ => {
                        info[2] = match a.value.to_ascii_lowercase().as_str() {
                            "show" => "show",
                            "hide" => "hide",
                            _ => "toggle",
                        }
                        .into()
                    }
                }
                attrs.push(selector_input(&a));
                continue;
            }
            if n.source_tag == "details" && a.name == "rv-disclosure" && a.role == Role::Binding {
                attrs.push(ruvue_compiler::Attribute {
                    name: "open".into(),
                    role: Role::SelectorBool,
                    value: binding(&a.value, a.byte)?,
                    byte: a.byte,
                    spelling: "@[open]".into(),
                });
                continue;
            }
            // A later literal or conditional inline declaration at a component
            // boundary can mask a live field supplied by the component itself.
            if !link.inline.is_empty() && a.name == "class" {
                let (key, guard) = if a.role == Role::Class {
                    a.value
                        .trim_matches(['{', '}'])
                        .split_once(':')
                        .unwrap_or_default()
                } else {
                    (a.value.as_str(), "")
                };
                if key.starts_with('!') {
                    for scope in &n.scopes {
                        if let Some(props) = self.inline_rules.get(&(*scope, key.into())) {
                            for prop in props {
                                let prop = if prop == "background-color" {
                                    "background"
                                } else {
                                    prop
                                };
                                if link.inline.iter().any(|(k, _)| k == prop || k == "$css") {
                                    let field = if guard.is_empty() {
                                        String::new()
                                    } else {
                                        binding(guard, a.byte)?
                                    };
                                    link.inline.push((format!("$reset={prop}"), field));
                                }
                            }
                        }
                    }
                }
            }
            match a.role {
                Role::Literal | Role::Binding
                    if a.name.starts_with("data-")
                        || tree_item
                            && matches!(
                                a.name.as_str(),
                                "aria-level" | "aria-posinset" | "aria-setsize"
                            ) =>
                {
                    if tree_item
                        && a.name.starts_with("aria-")
                        && a.role == Role::Literal
                        && !a
                            .value
                            .parse::<i32>()
                            .is_ok_and(|x| x > 0 || x == -1 && a.name == "aria-setsize")
                    {
                        return Err(error(a.byte, format!("Invalid {}", a.name)));
                    }
                    let dynamic = a.role == Role::Binding;
                    let value = if dynamic {
                        binding(&a.value, a.byte)?
                    } else {
                        a.value.clone()
                    };
                    link.data_attrs.push((a.name.clone(), dynamic, value));
                    if !dynamic && a.name.starts_with("data-") {
                        attrs.push(a);
                    }
                }
                Role::Condition | Role::Repeat => {}
                Role::Literal | Role::Binding if image && a.name == "src" => {
                    let dynamic = a.role == Role::Binding;
                    if dynamic {
                        link.text = Some(binding(&a.value, a.byte)?);
                    }
                    let file = n.origin.as_deref().unwrap_or(self.path);
                    link.image = Some(
                        images::source(
                            file,
                            (!dynamic).then_some(a.value.as_str()),
                            &self.resolver,
                            &mut self.inputs,
                        )
                        .map_err(|msg| {
                            Diagnostic::new(
                                file,
                                &fs::read_to_string(file).unwrap_or_default(),
                                a.byte,
                                msg,
                            )
                        })?,
                    );
                }
                Role::Binding if image && a.name == "alt" => {
                    link.label_field = Some(binding(&a.value, a.byte)?)
                }
                Role::Literal if image && a.name == "alt" => link.label = Some(a.value),
                Role::Literal if a.name == "native-ref" => {
                    return Err(error(
                        a.byte,
                        "Use an id or class and document.querySelector instead of native-ref"
                            .into(),
                    ));
                }
                Role::Event | Role::NativeListener
                    if a.role == Role::NativeListener
                        || a.name != "click"
                            && ruvue_view::event_binding::native_fields(&a.name).is_some() =>
                {
                    if !name(&a.value) && !ruvue_view::event_binding::host_action(&a.value) {
                        return Err(error(a.byte, "Expected a native event handler".into()));
                    }
                    if a.name.split('.').next() == Some("resize") && n.source_tag != "window" {
                        return Err(error(
                            a.byte,
                            "resize targets window only. Observe element size with ResizeObserver"
                                .into(),
                        ));
                    }
                    let listener = if let Some((path, mods)) =
                        a.name.strip_prefix('[').and_then(|s| s.split_once(']'))
                    {
                        format!("[{}:{}]{mods}", binding(path, a.byte)?, a.byte)
                    } else {
                        a.name
                    };
                    link.standard.push((listener, a.value, None));
                }
                Role::Literal if a.name == "windowing" && n.source_tag == "div" => {
                    link.windowed = match a.value.as_str() {
                        "fixed" => true,
                        "none" => false,
                        _ => return Err(error(a.byte, "Expected windowing=fixed or none".into())),
                    };
                }
                Role::Literal if a.name == "scrollbars" && n.source_tag == "div" => {
                    link.scrollbars = match a.value.as_str() {
                        "auto" => true,
                        "none" => false,
                        _ => return Err(error(a.byte, "Expected scrollbars=auto or none".into())),
                    };
                }
                Role::Literal | Role::Binding
                    if matches!(
                        a.name.as_str(),
                        "id" | "aria-controls"
                            | "aria-owns"
                            | "aria-roledescription"
                            | "aria-activedescendant"
                            | "aria-labelledby"
                            | "aria-describedby"
                            | "slot-aria-label"
                            | "slot-aria-describedby"
                    ) || label_element && a.name == "for" =>
                {
                    let dynamic = a.role == Role::Binding;
                    // Host bindings consume the value, but literal attributes
                    // remain CSS selector inputs. Never match a binding expression.
                    if !dynamic && !a.name.starts_with("slot-") {
                        attrs.push(selector_input(&a));
                    }
                    let value = if dynamic {
                        binding(&a.value, a.byte)?
                    } else {
                        a.value
                    };
                    let target = match a.name.as_str() {
                        "id" => &mut link.element_id,
                        "aria-roledescription" => &mut link.role_description,
                        "aria-owns" => &mut link.owns,
                        "aria-controls" => &mut link.controls,
                        "aria-activedescendant" => &mut link.active_descendant,
                        "aria-labelledby" => &mut link.labelled_by,
                        "aria-describedby" => &mut link.described_by,
                        "slot-aria-label" => &mut link.slot_label,
                        "slot-aria-describedby" => &mut link.slot_description,
                        _ => &mut link.label_for,
                    };
                    let multiple =
                        matches!(a.name.as_str(), "aria-labelledby" | "aria-describedby");
                    if value.trim().is_empty()
                        || !multiple && value.chars().any(char::is_whitespace)
                        || target.replace((dynamic, value)).is_some()
                    {
                        return Err(error(
                            a.byte,
                            format!("Expected a unique nonempty {}", a.name),
                        ));
                    }
                }
                Role::Class => {
                    let mut a = a;
                    let bad = || error(a.byte, "Expected a class object".into());
                    let body = a
                        .value
                        .trim()
                        .strip_prefix('{')
                        .and_then(|v| v.strip_suffix('}'))
                        .ok_or_else(bad)?;
                    let pairs = body
                        .split(',')
                        .map(|pair| {
                            let (k, v) = pair.split_once(':').ok_or_else(bad)?;
                            Ok(format!("{}:{}", k.trim(), binding(v, a.byte)?))
                        })
                        .collect::<Result<Vec<_>, Diagnostic>>()?;
                    a.value = format!("{{{}}}", pairs.join(","));
                    attrs.push(a);
                }
                Role::Style => {
                    let bad = || {
                        error(
                            a.byte,
                            "Expected supported :style keys and scalar bindings".into(),
                        )
                    };
                    let body = a
                        .value
                        .trim()
                        .strip_prefix('{')
                        .and_then(|s| s.strip_suffix('}'))
                        .ok_or_else(bad)?;
                    for pair in body.split(',') {
                        let (key, value) = pair.split_once(':').ok_or_else(bad)?;
                        let key = key.trim().trim_matches(char::from(39));
                        if crate::style::measures::custom_name(key) {
                            attrs.push(ruvue_compiler::Attribute {
                                name: "$custom".into(),
                                role: Role::Selector,
                                value: key.into(),
                                byte: a.byte,
                                spelling: link.inline.len().to_string(),
                            });
                        } else if key != "$css" && !INLINE_STYLE_KEYS.contains(&key)
                            || n.root && (key.contains("width") || key.contains("height"))
                        {
                            return Err(bad());
                        }
                        if key == "border-radius"
                            && !matches!(n.tag.as_str(), "button" | "div" | "text")
                        {
                            return Err(error(
                                a.byte,
                                "Bind border-radius on a panel, button or text box".into(),
                            ));
                        }
                        if key == "background-image" && link.background_image.is_none() {
                            link.background_image = Some(
                                images::source(self.path, None, &self.resolver, &mut self.inputs)
                                    .map_err(|msg| error(a.byte, msg))?,
                            );
                        }
                        link.inline.push((key.into(), binding(value, a.byte)?));
                    }
                }
                Role::Literal if a.name == "aria-level" => {
                    attrs.push(selector_input(&a));
                    let level = a
                        .value
                        .parse::<u8>()
                        .ok()
                        .filter(|x| (1..=6).contains(x))
                        .ok_or_else(|| error(a.byte, "Expected aria-level 1 through 6".into()))?;
                    if heading_level.replace(level).is_some() {
                        return Err(error(a.byte, "Duplicate aria-level".into()));
                    }
                }
                Role::Literal
                    if a.name == "autofocus"
                        && (has_tabindex
                            || field
                            || button
                            || matches!(n.source_tag.as_str(), "select" | "input")) =>
                {
                    if link.autofocus
                        || !matches!(a.value.as_str(), "" | "autofocus")
                        || n.conditional
                    {
                        return Err(error(a.byte,"Use one static autofocus control outside conditional or repeated content".into()));
                    }
                    attrs.push(selector_input(&a));
                    link.autofocus = true;
                }
                Role::Literal | Role::Binding if a.name == "indeterminate" && choice_checkbox => {
                    let value = if a.role == Role::Binding {
                        (true, binding(&a.value, a.byte)?)
                    } else {
                        if !matches!(a.value.as_str(), "" | "true" | "false" | "indeterminate") {
                            return Err(error(a.byte, "Expected boolean indeterminate".into()));
                        }
                        (false, (a.value != "false").to_string())
                    };
                    if link.indeterminate.replace(value).is_some() {
                        return Err(error(a.byte, "Duplicate indeterminate".into()));
                    }
                }
                Role::Literal
                    if a.name == "form"
                        && matches!(
                            n.source_tag.as_str(),
                            "button" | "input" | "textarea" | "select"
                        ) =>
                {
                    attrs.push(selector_input(&a));
                    link.form_id = Some(a.value);
                }
                Role::Literal
                    if a.name == "novalidate" && n.source_tag == "form"
                        || a.name == "formnovalidate" && n.source_tag == "button" =>
                {
                    attrs.push(selector_input(&a));
                    link.no_validate = true;
                }
                Role::Literal | Role::Binding if a.name == "aria-description" => {
                    if a.role == Role::Literal {
                        attrs.push(selector_input(&a));
                    }
                    let value = if a.role == Role::Binding {
                        (true, binding(&a.value, a.byte)?)
                    } else {
                        (false, a.value)
                    };
                    if link.aria_description.replace(value).is_some() {
                        return Err(error(a.byte, "Duplicate aria-description".into()));
                    }
                }
                Role::Binding
                    if a.name == "role" && matches!(n.source_tag.as_str(), "ul" | "li") =>
                {
                    link.role_field = Some(binding(&a.value, a.byte)?);
                }
                Role::Binding if a.name == "role" && n.source_tag == "div" => {
                    link.role_field = Some(binding(&a.value, a.byte)?);
                    link.role = Some(
                        if composite_owner {
                            "listbox"
                        } else if composite_option {
                            "option"
                        } else {
                            "dialog"
                        }
                        .into(),
                    );
                }
                Role::Binding if a.name == "role" && n.source_tag == "button" => {
                    link.role_field = Some(binding(&a.value, a.byte)?);
                    link.role = Some("menuitem".into());
                }
                Role::Literal
                    if a.name == "role"
                        && matches!(
                            a.value.as_str(),
                            "combobox"
                                | "none"
                                | "presentation"
                                | "heading"
                                | "option"
                                | "button"
                                | "checkbox"
                                | "radio"
                                | "switch"
                                | "tab"
                                | "grid"
                                | "row"
                                | "rowgroup"
                                | "columnheader"
                                | "gridcell"
                                | "tablist"
                                | "toolbar"
                                | "region"
                                | "tabpanel"
                                | "radiogroup"
                                | "slider"
                                | "progressbar"
                                | "spinbutton"
                                | "menu"
                                | "menuitem"
                                | "menuitemcheckbox"
                                | "menuitemradio"
                                | "group"
                                | "navigation"
                                | "list"
                                | "listbox"
                                | "tree"
                                | "treeitem"
                                | "listitem"
                                | "img"
                                | "alert"
                                | "note"
                                | "tooltip"
                                | "dialog"
                                | "alertdialog"
                                | "separator"
                        ) =>
                {
                    if !choice {
                        attrs.push(selector_input(&a));
                    }
                    link.authored_role = Some(a.value.clone());
                    link.role = Some(a.value)
                }
                Role::Binding
                    if a.name == "$choice"
                        && matches!(n.source_tag.as_str(), "input" | "select") =>
                {
                    link.choice_model = Some(binding(&a.value, a.byte)?);
                }
                Role::Binding if a.name == "$radio" && n.source_tag == "input" => {
                    link.radio_group = Some(if self.native {
                        a.value
                    } else {
                        binding(&a.value, a.byte)?
                    });
                }
                Role::Literal if a.name == "dismiss-focus" => match a.value.as_str() {
                    "clear" => link.dismiss_clear = true,
                    "clear-within-modal" => link.dismiss_within = true,
                    _ => return Err(error(a.byte, "Expected clear or clear-within-modal".into())),
                },
                Role::Literal if a.name == "aria-autocomplete" => {
                    if !editable_combo
                        || !matches!(a.value.as_str(), "none" | "inline" | "list" | "both")
                    {
                        return Err(error(
                            a.byte,
                            "Expected none, inline, list or both on an editable combobox".into(),
                        ));
                    }
                    link.aria_autocomplete = Some(a.value);
                }
                Role::Literal | Role::Binding if a.name == "aria-haspopup" => {
                    if a.role != Role::Literal || a.value != "menu" {
                        return Err(error(a.byte, "Expected aria-haspopup=\"menu\"".into()));
                    }
                    attrs.push(selector_input(&a));
                    link.has_popup = true;
                }
                Role::Literal | Role::Binding
                    if matches!(
                        a.name.as_str(),
                        "aria-expanded"
                            | "aria-current"
                            | "aria-sort"
                            | "aria-pressed"
                            | "aria-multiselectable"
                            | "aria-busy"
                            | "inert"
                            | "aria-modal"
                            | "aria-disabled"
                            | "aria-selected"
                            | "aria-checked"
                            | "aria-valuetext"
                            | "aria-invalid"
                            | "aria-hidden"
                            | "aria-required"
                            | "tabindex"
                            | "aria-orientation"
                            | "$range-step"
                            | "aria-valuemin"
                            | "aria-valuemax"
                            | "aria-valuenow"
                    ) || field
                        && matches!(a.name.as_str(), "readonly" | "placeholder" | "required")
                        || choice
                            && a.name == "required"
                            && matches!(n.source_tag.as_str(), "input" | "select") =>
                {
                    let dynamic = a.role == Role::Binding;
                    // Host bindings consume the value, but literal attributes
                    // remain CSS selector inputs. Never match a binding expression.
                    let synthesized = range_input
                        && matches!(
                            a.name.as_str(),
                            "$range-step" | "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                        )
                        || choice && a.name == "aria-required"
                        || n.source_tag == "progress"
                            && matches!(a.name.as_str(), "aria-valuemax" | "aria-valuenow");
                    if !dynamic && !synthesized {
                        attrs.push(selector_input(&a));
                    }
                    let value = if dynamic {
                        binding(&a.value, a.byte)?
                    } else {
                        match a.name.as_str() {
                            "$range-step" | "aria-valuetext" | "placeholder" => a.value,
                            "aria-sort"
                                if matches!(
                                    a.value.as_str(),
                                    "none" | "ascending" | "descending" | "other"
                                ) =>
                            {
                                a.value
                            }
                            "aria-sort" => {
                                return Err(error(a.byte, "Invalid aria-sort token".into()));
                            }
                            "aria-current"
                                if matches!(
                                    a.value.as_str(),
                                    "page" | "step" | "location" | "date" | "time" | ""
                                ) =>
                            {
                                a.value
                            }
                            "aria-current" if !matches!(a.value.as_str(), "true" | "false") => {
                                return Err(error(a.byte, "Invalid aria-current token".into()));
                            }
                            "inert" => "true".into(),
                            "aria-checked" if a.value == "mixed" => a.value,
                            "tabindex" => match a.value.as_str() {
                                "-1" | "0" => a.value,
                                _ => return Err(error(a.byte, "Expected tabindex 0 or -1".into())),
                            },
                            "aria-orientation" => match a.value.as_str() {
                                "horizontal" | "vertical" => a.value,
                                _ => {
                                    return Err(error(
                                        a.byte,
                                        "Expected horizontal or vertical orientation".into(),
                                    ));
                                }
                            },
                            "aria-valuemin" | "aria-valuemax" | "aria-valuenow" => {
                                if !a.value.parse::<f64>().is_ok_and(f64::is_finite) {
                                    return Err(error(
                                        a.byte,
                                        format!("Expected a finite number for {}", a.name),
                                    ));
                                }
                                a.value
                            }
                            "required" if matches!(a.value.as_str(), "" | "required") => {
                                "true".into()
                            }
                            "required" => {
                                return Err(error(
                                    a.byte,
                                    "Use bare required or :required for a boolean expression"
                                        .into(),
                                ));
                            }
                            "readonly" if matches!(a.value.as_str(), "" | "readonly") => {
                                "true".into()
                            }
                            "readonly" => {
                                return Err(error(
                                    a.byte,
                                    "Use bare readonly or :readonly for a boolean expression"
                                        .into(),
                                ));
                            }
                            _ if matches!(a.value.as_str(), "true" | "false") => a.value,
                            _ => return Err(error(a.byte, "Expected true or false".into())),
                        }
                    };
                    if dynamic
                        && !synthesized
                        && matches!(
                            a.name.as_str(),
                            "aria-invalid"
                                | "aria-multiselectable"
                                | "aria-busy"
                                | "inert"
                                | "readonly"
                                | "aria-disabled"
                                | "aria-expanded"
                                | "aria-required"
                                | "aria-hidden"
                                | "aria-pressed"
                                | "aria-modal"
                        )
                    {
                        attrs.push(ruvue_compiler::Attribute {
                            name: a.name.clone(),
                            role: Role::SelectorBool,
                            value: value.clone(),
                            byte: a.byte,
                            spelling: format!("@[{}]", a.name),
                        });
                    }
                    let target = match a.name.as_str() {
                        "aria-sort" => &mut link.aria_sort,
                        "aria-current" => &mut link.aria_current,
                        "inert" => &mut link.inert,
                        "aria-multiselectable" => &mut link.aria_multiselectable,
                        "aria-busy" => &mut link.aria_busy,
                        "aria-pressed" => &mut link.aria_pressed,
                        "aria-modal" => &mut link.aria_modal,
                        "aria-expanded" => &mut link.expanded,
                        "aria-disabled" => &mut link.aria_disabled,
                        "aria-selected" => &mut link.selected,
                        "aria-checked" => &mut link.checked,
                        "aria-invalid" => &mut link.invalid,
                        "aria-hidden" => &mut link.aria_hidden,
                        "aria-required" => &mut link.aria_required,
                        "required" => &mut link.required,
                        "tabindex" => &mut link.tab_index,
                        "aria-orientation" => &mut link.orientation,
                        "$range-step" => &mut link.range_step,
                        "aria-valuemin" => &mut link.value_min,
                        "aria-valuemax" => &mut link.value_max,
                        "aria-valuenow" => &mut link.value_now,
                        "placeholder" => &mut link.placeholder,
                        "readonly" => &mut link.readonly,
                        _ => &mut link.value_text,
                    };
                    if target.replace((dynamic, value)).is_some() {
                        return Err(error(a.byte, format!("Duplicate {}", a.name)));
                    }
                }
                Role::Binding if a.name == "hidden" && !n.root && n.tag != "dialog" => link
                    .inline
                    .push(("hidden".into(), binding(&a.value, a.byte)?)),
                Role::Binding
                    if a.name == "v-show"
                        || (a.name == "rv-content-open" && a.spelling == "@[details-content]") =>
                {
                    link.inline
                        .push(("v-show".into(), binding(&a.value, a.byte)?))
                }
                _ if a.spelling == ":disabled" => link.disabled = Some(binding(&a.value, a.byte)?),
                _ if a.spelling == "disabled" => {
                    if !matches!(a.value.as_str(), "" | "disabled") {
                        return Err(error(
                            a.byte,
                            "Use bare disabled or :disabled for a boolean expression".into(),
                        ));
                    }
                    link.disabled = Some("true".into())
                }
                Role::Binding
                    if (choice && n.source_tag == "input" || n.source_tag == "button")
                        && matches!(a.name.as_str(), "name" | "value") =>
                {
                    let dest = if a.name == "name" {
                        &mut link.choice_name
                    } else {
                        &mut link.choice_value
                    };
                    *dest = Some(binding(&a.value, a.byte)?);
                }
                Role::Binding if field && a.name == "value" && (name(&a.value) || self.native) => {
                    link.value_property = a.spelling == ":value.prop";
                    if link.value_property && link.password {
                        return Err(error(
                            a.byte,
                            "Protected fields do not allow value property writes".into(),
                        ));
                    }
                    if link.editor.replace(binding(&a.value, a.byte)?).is_some() {
                        return Err(error(a.byte, "Duplicate editor value".into()));
                    }
                }
                Role::Event if field && a.name == "input" && name(&a.value) => {
                    if link.editor_input.replace(a.value).is_some() {
                        return Err(error(a.byte, "Duplicate input listener".into()));
                    }
                }
                Role::Model if field && a.name.is_empty() && name(&a.value) => {
                    link.lazy_editor = a.spelling == "v-model.lazy";
                    link.editor = Some(a.value)
                }
                Role::Binding if a.name == "accessible-label" => {
                    link.label_field = Some(binding(&a.value, a.byte)?)
                }
                Role::Literal if a.name == "accessible-label" && !a.value.trim().is_empty() => {
                    let mut input = selector_input(&a);
                    input.name = "aria-label".into();
                    attrs.push(input);
                    link.label = Some(a.value)
                }
                Role::Binding if a.name == "key" && link.list.is_some() => {
                    let key = binding(&a.value, a.byte)?;
                    link.key = Some(
                        key.strip_prefix('.')
                            .ok_or_else(|| error(a.byte, "Key must reference a row field".into()))?
                            .to_owned(),
                    );
                }
                Role::Literal | Role::Binding if a.name == "draggable" => {
                    if link.draggable.is_some() {
                        return Err(error(a.byte, "Duplicate draggable".into()));
                    }
                    link.draggable = if a.role == Role::Binding {
                        Some((true, binding(&a.value, a.byte)?))
                    } else {
                        attrs.push(selector_input(&a));
                        match a.value.to_ascii_lowercase().as_str() {
                            "true" => Some((false, "true".into())),
                            "false" => Some((false, "false".into())),
                            _ => None,
                        }
                    };
                }
                Role::DefaultAction
                    if a.name == "close" && link.popup.is_some() && name(&a.value) =>
                {
                    if link.close.replace(a.value).is_some() {
                        return Err(error(a.byte, "Duplicate close listener".into()));
                    }
                }
                Role::DefaultAction
                    if n.source_tag == "select" && a.name == "$reset" && name(&a.value) =>
                {
                    link.reset_action = Some(a.value);
                }
                Role::Literal
                    if a.name == "name"
                        && matches!(
                            n.source_tag.as_str(),
                            "input" | "textarea" | "select" | "button"
                        )
                        || a.name == "value"
                            && (n.source_tag == "button"
                                || n.source_tag == "input" && n.tag == "div") =>
                {
                    attrs.push(selector_input(&a))
                }
                Role::DefaultAction if a.name == "$entryName" => link.entry_name = Some(a.value),
                Role::DefaultAction if a.name == "$entryValue" => link.entry_value = Some(a.value),
                Role::DefaultAction if a.name == "$selection" && n.source_tag == "select" => {
                    let mut s: [String; 3] = serde_json::from_str(&a.value)
                        .map_err(|_| error(a.byte, "Invalid select binding".into()))?;
                    s[0] = binding(&s[0], a.byte)?;
                    link.selection = Some(s);
                }
                Role::DefaultAction
                    if a.name == "$defaultValue" && (field || n.source_tag == "input") =>
                {
                    link.default_value = Some(a.value);
                }
                Role::Event | Role::DefaultAction
                    if a.name == "click" && name(&a.value) && !n.root && !field =>
                {
                    if link.click.replace(a.value).is_some() {
                        return Err(error(a.byte, "Duplicate click listener".into()));
                    }
                }
                Role::Binding if n.tag == "text" && a.name == "text" => {
                    link.text = Some(binding(&a.value, a.byte)?);
                    let mut a = a;
                    a.role = Role::Literal;
                    a.value = String::new();
                    attrs.push(a);
                }
                Role::Reference if link.click.is_some() || item.is_some() => {
                    return Err(error(
                        a.byte,
                        "Use a click listener on repeated nodes".into(),
                    ));
                }
                _ => attrs.push(a),
            }
        }
        if label_element {
            link.label_for.get_or_insert_with(|| (false, String::new()));
        }
        let activation = link.click.is_some()
            || link.standard.iter().any(|(name, _, _)| {
                name.starts_with('[')
                    || matches!(name.split('.').next(), Some("click"))
                        && !name.split('.').any(|m| matches!(m, "right" | "middle"))
            });
        if label_element && (activation || link.role.is_some()) {
            return Err(error(
                n.byte,
                "A label delegates activation to its target".into(),
            ));
        }
        if button {
            if link.role.as_deref().is_some_and(|r| {
                !matches!(
                    r,
                    "button"
                        | "option"
                        | "gridcell"
                        | "combobox"
                        | "tab"
                        | "radio"
                        | "menuitem"
                        | "menuitemcheckbox"
                        | "menuitemradio"
                )
            }) {
                return Err(error(n.byte, "Conflicting role on button".into()));
            }
            link.role.get_or_insert_with(|| "button".into());
            if link.label.is_none()
                && link.label_field.is_none()
                && link.slot_label.is_none()
                && link.labelled_by.is_none()
                && !n
                    .children
                    .iter()
                    .flat_map(UiNode::descendants)
                    .any(|c| c.content.is_some() || c.tag == "text" || c.tag == "img")
            {
                return Err(error(
                    n.byte,
                    "Provide a text label, aria-label or aria-labelledby for a button".into(),
                ));
            }
        }
        if popover_names.contains("popovertargetaction") && !popover_names.contains("popovertarget")
        {
            return Err(error(
                n.byte,
                "popovertargetaction needs popovertarget".into(),
            ));
        }
        let mut document_role = inline::semantics(n, &mut link, header_scope.as_deref())
            .map_err(|m| error(n.byte, m))?;
        if link.role.as_deref() == Some("heading") {
            if n.source_tag != "div" || activation || link.tab_index.is_some() {
                return Err(error(
                    n.byte,
                    "Use role=heading on a noninteractive div".into(),
                ));
            }
            link.role = Some(format!("h{}", heading_level.unwrap_or(2)));
            document_role = true;
        } else if let Some(level) = heading_level {
            if !matches!(
                n.source_tag.as_str(),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
            ) {
                return Err(error(n.byte, "aria-level requires a heading".into()));
            }
            link.role = Some(format!("h{level}"));
        }
        let implicit_label = matches!(n.source_tag.as_str(), "input" | "select" | "progress")
            && link.element_id.is_some();
        let unnamed = link.label.is_none()
            && link.label_field.is_none()
            && link.labelled_by.is_none()
            && !implicit_label;
        // A focusable generic box remains a group, never a synthetic button.
        if n.source_tag == "div" && link.tab_index.is_some() && link.role.is_none() {
            link.role = Some("group".into());
        }
        let role = link.role.as_deref();
        if (link.aria_required.is_some() || link.invalid.is_some())
            && !field
            && !matches!(role, Some("combobox" | "checkbox" | "radio" | "radiogroup"))
            && !(choice && role == Some("switch"))
        {
            return Err(error(
                n.byte,
                format!(
                    "{} requires input, combobox, checkbox, radio or radiogroup",
                    if link.invalid.is_some() {
                        "aria-invalid"
                    } else {
                        "aria-required"
                    }
                ),
            ));
        }
        let passive = matches!(role, Some("tablist" | "radiogroup" | "progressbar"));
        if role == Some("slider") {
            if !range_input {
                return Err(error(n.byte, "Use input type=range for slider".into()));
            }
        } else if role == Some("spinbutton") {
            if !field || link.password || link.multiline {
                return Err(error(
                    n.byte,
                    "Use spinbutton on a single-line text input".into(),
                ));
            }
        } else if matches!(role, Some("alert" | "tooltip")) {
            if n.source_tag != "div" || activation || link.tab_index.is_some() {
                return Err(error(
                    n.byte,
                    "Use role=alert or tooltip on a noninteractive div".into(),
                ));
            }
        } else if role == Some("img") {
            if activation
                || n.tag != "div"
                || field
                || image
                || label_element
                || n.children
                    .iter()
                    .any(|child| invalid_image_content(child, false))
            {
                return Err(error(n.byte, "Use role=img on a noninteractive div".into()));
            }
            if unnamed
                && !link
                    .aria_hidden
                    .as_ref()
                    .is_some_and(|(dynamic, value)| *dynamic || value == "true")
            {
                return Err(error(
                    n.byte,
                    "An image needs aria-label, aria-labelledby or aria-hidden".into(),
                ));
            }
        } else if n.source_tag == "div"
            && matches!(role, Some("listbox" | "option" | "menuitemcheckbox"))
        {
            // Composite widgets keep DOM focus on the owner.
        } else if matches!(n.source_tag.as_str(), "ul" | "li") && document_role {
            // Native list semantics never synthesize button activation.
        } else if matches!(
            role,
            Some("navigation" | "list" | "listbox" | "listitem" | "dialog" | "alertdialog")
        ) {
            if ruvue_compiler::elements::layout_tag(&n.source_tag) != "div"
                || (activation && link.role_field.is_none())
                || (!matches!(role, Some("dialog" | "alertdialog" | "listitem"))
                    && link.tab_index.is_some())
            {
                return Err(error(
                    n.byte,
                    "Use structural roles on a noninteractive div".into(),
                ));
            }
        } else if matches!(role, Some("tree" | "treeitem")) {
            if n.source_tag != "div" {
                return Err(error(n.byte, "Use tree roles on a div".into()));
            }
        } else if role == Some("note") {
            if n.source_tag != "div" {
                return Err(error(n.byte, "Use note on a div".into()));
            }
        } else if matches!(role, Some("toolbar" | "region" | "tabpanel")) {
            if n.source_tag != "div" {
                return Err(error(
                    n.byte,
                    "Use toolbar, region or tabpanel on a div".into(),
                ));
            }
        } else if !document_role && matches!(role, Some("grid" | "row" | "rowgroup")) {
            if n.source_tag != "div" || link.tab_index.is_some() {
                return Err(error(
                    n.byte,
                    "Use a non-focusable div for a grid or row".into(),
                ));
            }
        } else if !document_role
            && matches!(role, Some("gridcell" | "columnheader"))
            && !button
            && n.source_tag != "div"
        {
            return Err(error(
                n.byte,
                "Use a div for a data cell or a button for an actionable gridcell".into(),
            ));
        } else if matches!(role, Some("none" | "presentation")) {
            if n.source_tag != "div" || activation || !unnamed {
                return Err(error(
                    n.byte,
                    "Presentational roles require an unnamed div without activation".into(),
                ));
            }
        } else if role == Some("group") {
            if activation && (n.source_tag != "div" || link.aria_disabled.is_some()) {
                return Err(error(
                    n.byte,
                    "Use a group on a div. Use disabled to suppress clicks".into(),
                ));
            }
        } else if matches!(role, Some("menu" | "form" | "separator")) {
            // A delegated DOM listener does not give a menu container
            // a default activation action or a sequential focus stop.
            if activation
                && role != Some("menu")
                && !(n.source_tag == "div" && role == Some("separator") && link.tab_index.is_some())
            {
                return Err(error(
                    n.byte,
                    "This element does not support click activation".into(),
                ));
            }
        } else if passive {
            if unnamed || activation && !matches!(role, Some("tablist" | "radiogroup")) {
                return Err(error(
                    n.byte,
                    "Group and progress roles require a name. Only tablist and radiogroup accept delegated clicks here".into(),
                ));
            }
        } else if role.is_some()
            && !matches!(role, Some("gridcell" | "columnheader"))
            && !editable_combo
            && !document_role
            && !button
            && ((!activation && !(choice && matches!(role, Some("checkbox" | "radio" | "switch"))))
                || unnamed)
        {
            return Err(error(
                n.byte,
                "Interactive roles require @click and aria-label".into(),
            ));
        }
        if matches!(
            link.role.as_deref(),
            Some("checkbox" | "radio" | "switch" | "menuitemcheckbox" | "menuitemradio")
        ) != link.checked.is_some()
            && !tree_item
            && link.role_field.is_none()
        {
            return Err(error(
                n.byte,
                "aria-checked is required and only valid on checkbox, radio, switch, menuitemcheckbox and menuitemradio"
                    .into(),
            ));
        }
        if !tree_item
            && role != Some("checkbox")
            && matches!(&link.checked, Some((false, value)) if value == "mixed")
        {
            return Err(error(
                n.byte,
                "Only a checkbox accepts aria-checked=mixed".into(),
            ));
        }
        if link.active_descendant.is_some()
            && !matches!(role, Some("listbox" | "menu" | "combobox"))
        {
            return Err(error(
                n.byte,
                "aria-activedescendant requires listbox, menu or combobox".into(),
            ));
        }
        if (link.aria_multiselectable.is_some()
            && !(matches!(role, Some("listbox" | "tree"))
                || n.source_tag == "ul" && link.role_field.is_some()))
            || (role == Some("listbox") && !matches!(n.source_tag.as_str(), "ul" | "div"))
        {
            return Err(error(
                n.byte,
                "Use aria-multiselectable on role=listbox".into(),
            ));
        }
        if link.tab_index.is_some()
            && n.source_tag != "a"
            && !choice_checkbox
            && !range_input
            && !(n.source_tag == "input" && role == Some("radio"))
            && !matches!(n.source_tag.as_str(), "ul" | "li")
            && !matches!(
                role,
                Some(
                    "link"
                        | "listitem"
                        | "tabpanel"
                        | "region"
                        | "separator"
                        | "treeitem"
                        | "tree"
                        | "gridcell"
                        | "columnheader"
                        | "group"
                        | "none"
                        | "presentation"
                        | "note"
                        | "dialog"
                        | "alertdialog"
                        | "listbox"
                        | "menu"
                        | "option"
                        | "menuitemcheckbox"
                )
            )
            && !field
            && !button
            && !activation
            && !attrs.iter().any(|a| a.role == Role::Reference)
        {
            return Err(error(
                n.byte,
                "tabindex requires a focusable control".into(),
            ));
        }
        if link.orientation.is_some()
            && !range_input
            && !matches!(
                role,
                Some("toolbar" | "tablist" | "radiogroup" | "separator")
            )
        {
            return Err(error(
                n.byte,
                "aria-orientation requires toolbar, tablist, radiogroup or separator".into(),
            ));
        }
        if role == Some("progressbar") {
            let numeric = |source: &Option<(bool, String)>, default| match source {
                Some((true, _)) => None,
                Some((false, s)) => s.parse::<f64>().ok(),
                None => default,
            };
            let min = numeric(&link.value_min, Some(0.));
            let max = numeric(&link.value_max, Some(100.));
            let now = numeric(&link.value_now, None);
            // HTML progress normalizes its range before exposing it to ARIA.
            // Keep the authored attributes intact for selectors.
            let (max, now) = if n.source_tag == "progress" {
                let max = max.map(|x| if x <= 0. { 1. } else { x });
                (max, now.map(|x| x.clamp(0., max.unwrap_or(f64::MAX))))
            } else {
                (max, now)
            };
            if min.zip(max).is_some_and(|(a, b)| a >= b)
                || now.zip(min).is_some_and(|(x, a)| x < a)
                || now.zip(max).is_some_and(|(x, b)| x > b)
            {
                return Err(error(n.byte, "Invalid progressbar range or value".into()));
            }
        } else if !matches!(role, Some("spinbutton" | "slider"))
            && (link.value_min.is_some() || link.value_max.is_some() || link.value_now.is_some())
        {
            return Err(error(
                n.byte,
                "aria-valuemin, aria-valuemax and aria-valuenow require progressbar or spinbutton"
                    .into(),
            ));
        }
        // Synthesized tab groups need a selection binding for roving focus.
        // Native buttons retain their own tabindex and may omit selection.
        if role == Some("tab") && !button && link.selected.is_none() {
            return Err(error(n.byte, "A tab requires aria-selected".into()));
        }
        if link.aria_sort.is_some()
            && n.source_tag != "th"
            && !(n.source_tag == "div" && role == Some("columnheader"))
        {
            return Err(error(
                n.byte,
                "aria-sort requires th or div role=columnheader".into(),
            ));
        }
        if link.aria_current.is_some() && role.is_none() && !field && !activation {
            return Err(error(
                n.byte,
                "aria-current requires a semantic target".into(),
            ));
        }
        if link.aria_modal.is_some() && !matches!(role, Some("dialog" | "alertdialog")) {
            return Err(error(
                n.byte,
                "aria-modal requires role=dialog or alertdialog".into(),
            ));
        }
        if (link.dismiss_clear || link.dismiss_within) && (role != Some("group") || !activation) {
            return Err(error(
                n.byte,
                "dismiss-focus requires a pointer-only group".into(),
            ));
        }
        if link.aria_pressed.is_some()
            && role != Some("button")
            && !(button && link.role_field.is_some())
        {
            return Err(error(n.byte, "aria-pressed requires a button".into()));
        }
        if (link.expanded.is_some() || link.has_popup)
            && !(tree_item && !link.has_popup)
            && !editable_combo
            && !button
            && !(activation
                && matches!(
                    role,
                    None | Some(
                        "button" | "combobox" | "menuitem" | "menuitemcheckbox" | "menuitemradio"
                    )
                ))
        {
            return Err(error(
                n.byte,
                "aria-expanded and aria-haspopup require a button, combobox or menu item".into(),
            ));
        }
        if link.aria_disabled.is_some()
            && !matches!(n.source_tag.as_str(), "ul" | "li" | "a")
            && !activation
            && !button
            && !(n.source_tag == "div"
                && matches!(
                    role,
                    None | Some(
                        "tree"
                            | "treeitem"
                            | "toolbar"
                            | "group"
                            | "listbox"
                            | "menu"
                            | "option"
                            | "menuitemcheckbox"
                    )
                ))
        {
            return Err(error(
                n.byte,
                "aria-disabled requires a clickable control or supported container".into(),
            ));
        }
        if link.controls.is_some() && !activation && !field && !button {
            return Err(error(
                n.byte,
                "aria-controls requires an interactive control".into(),
            ));
        }
        if link.value_text.is_some()
            && !matches!(
                role,
                Some("combobox" | "progressbar" | "spinbutton" | "slider" | "separator")
            )
            || link.selected.is_some()
                && !tree_item
                && !(n.source_tag == "li" && link.role_field.is_some())
                && !(button && link.role_field.is_some())
                && !(matches!(role, Some("option" | "tab"))
                    || button && role == Some("gridcell")
                    || n.source_tag == "div" && matches!(role, Some("row" | "gridcell")))
        {
            return Err(error(
                n.byte,
                "aria-valuetext requires combobox, spinbutton, slider, separator or progressbar, and aria-selected requires option, tab, row or gridcell"
                    .into(),
            ));
        }
        if field
            && link.editor_input.is_none()
            && has_bound_value
            && !link
                .standard
                .iter()
                .any(|(name, _, _)| ruvue_view::event_binding::editor_input_listener(name))
        {
            return Err(error(n.byte, "Editor :value requires @input".into()));
        }
        if field && (link.editor.is_none() || unnamed && link.element_id.is_none()) {
            return Err(error(
                n.byte,
                "input requires v-model and accessible-label, aria-labelledby or an associated label".into(),
            ));
        }
        if link.list.is_some() && link.key.is_none() {
            return Err(error(
                n.byte,
                "v-for requires :key bound to a row field".into(),
            ));
        }
        if link.click.is_some() && attrs.iter().any(|a| a.role == Role::Reference) {
            return Err(error(
                n.byte,
                "A host switch cannot also own a click listener".into(),
            ));
        }
        if field {
            attrs.push(ruvue_compiler::Attribute {
                name: "$editor".into(),
                role: Role::Selector,
                value: String::new(),
                byte: n.byte,
                spelling: "@[$editor]".into(),
            });
        }
        // A bound transform replaces only the transform list at runtime.
        if link
            .inline
            .iter()
            .any(|(k, _)| k == "transform" || k == "$css")
        {
            attrs.push(ruvue_compiler::Attribute {
                name: "$bound-transform".into(),
                role: Role::Selector,
                value: String::new(),
                byte: n.byte,
                spelling: "@[$bound-transform]".into(),
            });
        }
        n.attributes = attrs;
        for child in &mut n.children {
            if let Some(Content::Interpolation(v)) = &child.content {
                if link.text.is_some() {
                    return Err(error(child.byte, "Duplicate text binding".into()));
                }
                link.text = Some(binding(v, child.byte)?);
                child.content = Some(Content::Literal("_".into()));
            }
        }
        // Implicit HTML role. Keep the authored role separate for getAttribute.
        if search && link.role.is_none() {
            link.role = Some("searchbox".into());
        }
        if let Some((dynamic, value)) = &link.role_description {
            link.data_attrs
                .push(("aria-roledescription".into(), *dynamic, value.clone()));
        }
        if let Some((dynamic, value)) = &link.owns {
            link.data_attrs
                .push(("aria-owns".into(), *dynamic, value.clone()));
        }
        self.links.push(link);
        let owned = item.map(str::to_owned);
        n.flow = Flow::Always;
        if self.native && n.children.iter().any(|child| child.tag == "template") {
            n.children = self.fragment_children(
                std::mem::take(&mut n.children),
                owned.as_deref(),
                props,
                &[],
            )?;
        } else {
            for child in n.children.iter_mut().filter(|c| c.content.is_none()) {
                self.visit(child, owned.as_deref(), props, Link::default())?;
            }
        }
        Ok(())
    }
}

// Strip structural templates before layout and CSS matching. Each promoted
// child retains the sequence of row and condition scopes it must expand.
impl Pass<'_> {
    fn fragment_children(
        &mut self,
        children: Vec<UiNode>,
        outer: Option<&str>,
        props: &BTreeMap<String, String>,
        scopes: &[(usize, bool, String)],
    ) -> Result<Vec<UiNode>, Diagnostic> {
        let mut flat = Vec::new();
        for mut child in children {
            if child.tag == "template" {
                let fail = || {
                    Diagnostic::new(self.path,self.src,child.byte,"Expected a structural template with v-if or keyed v-for and element children".into())
                };
                if child.attributes.iter().any(|a| {
                    !matches!(a.role, Role::Condition | Role::Repeat) && a.spelling != ":key"
                }) || child
                    .children
                    .iter()
                    .any(|n| n.raw_text.as_ref().is_some_and(|s| !s.trim().is_empty()))
                {
                    return Err(fail());
                }
                let (alias, repeat, source) = match child.flow {
                    Flow::If(ref value) => {
                        let field = if let Some((alias, col)) = value.split_once('.') {
                            if Some(alias) != outer || !name(col) {
                                return Err(fail());
                            }
                            format!(".{col}")
                        } else {
                            value.clone()
                        };
                        (outer, false, field)
                    }
                    Flow::For {
                        ref item, source, ..
                    } if name(item) => (Some(item.as_str()), true, source),
                    _ => return Err(fail()),
                };
                let mut path = scopes.to_vec();
                path.push((self.links.len(), repeat, source));
                flat.extend(self.fragment_children(child.children, alias, props, &path)?);
            } else if child.content.is_none() {
                self.visit(
                    &mut child,
                    outer,
                    props,
                    Link {
                        fragments: scopes.to_vec(),
                        ..Link::default()
                    },
                )?;
                flat.push(child);
            } else if scopes.is_empty() {
                flat.push(child);
            }
        }
        Ok(flat)
    }
}

/// Generate a Rust module consumed by a native data host.
pub fn compile_live(path: &Path, switches: &[&str]) -> Result<String, Diagnostic> {
    Ok(compile_module(path, Some(switches), false, None, false)?.rust)
}

#[derive(Serialize)]
pub struct Program {
    #[serde(skip)]
    pub layout_warnings: Vec<Diagnostic>,
    #[serde(skip)]
    pub rust: String,
    #[serde(skip)]
    pub script: Option<String>,
    #[serde(skip)]
    pub behavior: Option<ruvue_compiler::rust::Module>,
    #[serde(skip)]
    pub script_chain: Vec<PathBuf>,
    #[serde(skip)]
    script_data: serde_json::Value,
    #[serde(skip)]
    deferred: bool,
    pub sources: Vec<PathBuf>,
    #[serde(skip)]
    pub native: ruvue_compiler::native::Imports,
    pub contracts: BTreeMap<PathBuf, ruvue_compiler::ComponentApi>,
    pub ui: StaticUi,
    links: Vec<Link>,
}

pub fn compile_program(path: &Path) -> Result<Program, Diagnostic> {
    compile_module(path, None, false, None, false)
}

/// Add a bounded component emission trace for scenario execution only.
pub fn compile_test_program(path: &Path) -> Result<Program, Diagnostic> {
    compile_module(path, None, true, None, false)
}

pub fn compile_project(
    path: &Path,
    trace: bool,
    resolver: Resolver,
) -> Result<Program, Diagnostic> {
    compile_module(path, None, trace, Some(resolver), false)
}
/// Lower a development document without generating specialized Rust factories.
/// Call Program::native_source for a standalone fallback.
pub fn compile_development(
    path: &Path,
    trace: bool,
    resolver: Option<Resolver>,
) -> Result<Program, Diagnostic> {
    compile_module(path, None, trace, resolver, true)
}
pub fn compile_watch(path: &Path, resolver: Option<Resolver>) -> Result<Program, Diagnostic> {
    compile_for_renderer(
        path,
        false,
        resolver,
        true,
        true,
        RendererFeatures::default(),
    )
}
fn compile_module(
    path: &Path,
    explicit: Option<&[&str]>,
    trace: bool,
    resolver: Option<Resolver>,
    deferred: bool,
) -> Result<Program, Diagnostic> {
    compile_inner(
        path,
        explicit,
        trace,
        resolver,
        deferred,
        false,
        RendererFeatures::default(),
        None,
    )
}

/// Compile using the renderer selected by the host, including watch reloads.
pub fn compile_for_renderer(
    path: &Path,
    trace: bool,
    resolver: Option<Resolver>,
    deferred: bool,
    watch: bool,
    features: RendererFeatures,
) -> Result<Program, Diagnostic> {
    compile_inner(path, None, trace, resolver, deferred, watch, features, None)
}
impl WatchRevision {
    /// Return a candidate. Only the caller receiving a successful host ACK
    /// may promote its style tables for the next revision.
    pub fn compile(
        &self,
        path: &Path,
        resolver: Option<Resolver>,
        features: RendererFeatures,
    ) -> Result<(Program, Self), Diagnostic> {
        let mut pass = revision::Pass::new(self);
        let program = compile_inner(
            path,
            None,
            false,
            resolver,
            true,
            true,
            features,
            Some(&mut pass),
        )?;
        Ok((program, pass.next))
    }
}

#[allow(clippy::too_many_arguments)]
fn compile_inner(
    path: &Path,
    explicit: Option<&[&str]>,
    trace: bool,
    resolver: Option<Resolver>,
    deferred: bool,
    watch: bool,
    features: RendererFeatures,
    mut revision: Option<&mut revision::Pass<'_>>,
) -> Result<Program, Diagnostic> {
    let start = std::time::Instant::now();
    let resolver =
        resolver.unwrap_or_else(|| Resolver::standalone(path.parent().unwrap_or(Path::new("."))));
    let (src, mut c) = if watch {
        read_source(path, &resolver, SourceKind::Watch)?
    } else {
        read_with(path, &resolver)?
    };
    if explicit.is_some() && c.rust.is_some() {
        return Err(Diagnostic::new(
            path,
            &src,
            c.setup_byte,
            "Rust scripts require a view document and behavior host".into(),
        ));
    }
    let graph = components::Graph::expand(path, &src, &mut c, resolver.clone())?;
    let detected: Vec<String> = c
        .root
        .descendants()
        .into_iter()
        .filter(|n| n.tag != "dialog")
        .flat_map(|n| &n.attributes)
        .filter(|a| a.role == Role::Reference)
        .map(|a| a.value.clone())
        .collect();
    let names: Vec<_> = detected.iter().map(String::as_str).collect();
    let switches = explicit.unwrap_or(&names);
    let mut pass = Pass {
        native: c.rust.is_some(),
        path,
        src: &src,
        display_rules: c
            .styles
            .iter()
            .filter(|r| {
                r.media.is_none()
                    && r.media_upper.is_none()
                    && r.prefers_dark.is_none()
                    && r.landscape.is_none()
                    && r.viewport_ranges.empty()
                    && r.reduced_motion.is_none()
                    && !r.starting
                    && r.values.iter().any(|d| d.name == "display")
            })
            .map(|r| {
                let mut rule = r.clone();
                rule.values.retain(|d| d.name == "display");
                rule
            })
            .collect(),
        inline_rules: c
            .styles
            .iter()
            .filter(|r| r.class.starts_with('!'))
            .map(|r| {
                (
                    (r.scope.unwrap_or_default(), r.class.clone()),
                    r.values.iter().map(|d| d.name.clone()).collect(),
                )
            })
            .collect(),
        links: vec![],
        resolver,
        inputs: Default::default(),
    };
    // Floating roots paint separately. Keep their source position for sequential focus.
    super::document_boxes(&mut c);
    pass.visit(&mut c.root, None, &BTreeMap::new(), Link::default())?;
    for link in &mut pass.links {
        for (_, event, version) in &mut link.standard {
            if let Some((site, _)) = graph.handlers.get(event) {
                *version = graph.generations.get(site).cloned();
            }
        }
        if let Some((site, _)) = &link.model_owner {
            link.generation = graph.generations.get(site).cloned();
        }
        if let Some((site, _)) = link
            .click
            .as_ref()
            .or(link.close.as_ref())
            .or(link.editor_input.as_ref())
            .and_then(|e| graph.handlers.get(e))
        {
            link.generation = graph.generations.get(site).cloned();
        }
    }
    let mut popups = BTreeSet::new();
    for link in &pass.links {
        if let Some((id, ..)) = &link.popup
            && !popups.insert(id.as_str())
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("Duplicate popup {id}"),
            ));
        }
    }
    for link in &pass.links {
        for (attr, binding, ty) in [
            ("id", &link.element_id, ValueType::String),
            ("anchor-x", &link.popup_x, ValueType::Float),
            ("anchor-y", &link.popup_y, ValueType::Float),
            ("height", &link.popup_height, ValueType::Float),
            ("cross-offset", &link.popup_cross_offset, ValueType::String),
            ("gap", &link.popup_gap_field, ValueType::String),
            ("placement", &link.popup_placement, ValueType::String),
            ("for", &link.label_for, ValueType::String),
            ("aria-sort", &link.aria_sort, ValueType::String),
            ("aria-current", &link.aria_current, ValueType::String),
            ("inert", &link.inert, ValueType::Bool),
            (
                "aria-multiselectable",
                &link.aria_multiselectable,
                ValueType::Bool,
            ),
            ("aria-busy", &link.aria_busy, ValueType::Bool),
            ("aria-pressed", &link.aria_pressed, ValueType::Bool),
            ("aria-modal", &link.aria_modal, ValueType::Bool),
            ("aria-expanded", &link.expanded, ValueType::Bool),
            (
                "aria-roledescription",
                &link.role_description,
                ValueType::String,
            ),
            ("aria-owns", &link.owns, ValueType::String),
            ("aria-controls", &link.controls, ValueType::String),
            (
                "aria-activedescendant",
                &link.active_descendant,
                ValueType::String,
            ),
            ("aria-disabled", &link.aria_disabled, ValueType::Bool),
            ("aria-selected", &link.selected, ValueType::Bool),
            ("aria-checked", &link.checked, ValueType::Bool),
            ("aria-valuetext", &link.value_text, ValueType::String),
            ("aria-invalid", &link.invalid, ValueType::Bool),
            ("required", &link.required, ValueType::Bool),
            ("aria-hidden", &link.aria_hidden, ValueType::Bool),
            (
                "aria-description",
                &link.aria_description,
                ValueType::String,
            ),
            ("draggable", &link.draggable, ValueType::String),
            ("indeterminate", &link.indeterminate, ValueType::Bool),
            ("aria-required", &link.aria_required, ValueType::Bool),
            ("aria-labelledby", &link.labelled_by, ValueType::String),
            ("aria-describedby", &link.described_by, ValueType::String),
            ("aria-label", &link.slot_label, ValueType::String),
            (
                "aria-describedby",
                &link.slot_description,
                ValueType::String,
            ),
            ("tabindex", &link.tab_index, ValueType::Int),
            ("aria-orientation", &link.orientation, ValueType::String),
            ("step", &link.range_step, ValueType::Float),
            ("aria-valuemin", &link.value_min, ValueType::Float),
            ("aria-valuemax", &link.value_max, ValueType::Float),
            ("aria-valuenow", &link.value_now, ValueType::Float),
            ("placeholder", &link.placeholder, ValueType::String),
            ("readonly", &link.readonly, ValueType::Bool),
        ] {
            if let Some((true, source)) = binding
                && !source.starts_with('.')
                && !c.setup.interface.properties.get(source).is_some_and(|p| {
                    p.ty == ty
                        || matches!(attr, "aria-current" | "draggable") && p.ty == ValueType::Bool
                        || ty == ValueType::Float && p.ty == ValueType::Int
                        || matches!(
                            attr,
                            "step" | "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                        ) && matches!(
                            link.role.as_deref(),
                            Some("spinbutton" | "progressbar" | "slider")
                        ) && p.access == Access::Computed
                            && p.ty == ValueType::String
                        || attr == "tabindex"
                            && (p.ty == ValueType::Float
                                || p.access == Access::Computed && p.ty == ValueType::String)
                        || matches!(
                            link.role.as_deref(),
                            Some(
                                "list"
                                    | "listitem"
                                    | "listbox"
                                    | "option"
                                    | "menuitemcheckbox"
                                    | "menu"
                            )
                        ) && matches!(
                            attr,
                            "aria-disabled" | "aria-selected" | "aria-multiselectable"
                        ) && p.access == Access::Computed
                            && p.ty == ValueType::String
                        || link.role.as_deref() == Some("treeitem")
                            && matches!(
                                attr,
                                "aria-selected"
                                    | "aria-expanded"
                                    | "aria-disabled"
                                    | "aria-checked"
                            )
                            && p.access == Access::Computed
                            && p.ty == ValueType::String
                        || attr == "aria-pressed"
                            && p.access == Access::Computed
                            && p.ty == ValueType::String
                        || attr == "aria-selected"
                            && (matches!(link.role.as_deref(), Some("tab" | "row" | "gridcell"))
                                || link.role_field.is_some())
                            && p.access == Access::Computed
                            && p.ty == ValueType::String
                        || attr == "aria-checked"
                            && (link.role.as_deref() == Some("checkbox")
                                || link.role_field.is_some())
                            && p.ty == ValueType::String
                })
            {
                return Err(Diagnostic::new(
                    path,
                    &src,
                    link.byte,
                    format!("Invalid binding for {attr}"),
                ));
            }
        }
        for (key, field) in &link.inline {
            if key.starts_with("$reset=") {
                continue;
            }
            if !field.starts_with('.')
                && !c
                    .setup
                    .interface
                    .properties
                    .get(field)
                    .is_some_and(|p| match key.as_str() {
                        "v-show" | "hidden" => p.ty == ValueType::Bool,
                        "background" | "color" | "$css" => p.ty == ValueType::String,
                        _ => matches!(p.ty, ValueType::Int | ValueType::Float | ValueType::String),
                    })
            {
                return Err(Diagnostic::new(
                    path,
                    &src,
                    link.byte,
                    format!("Invalid binding type for {key}: {field}"),
                ));
            }
        }
        if let Some(field) = &link.disabled
            && !matches!(field.as_str(), "true" | "false")
            && !field.starts_with('.')
            && !c
                .setup
                .interface
                .properties
                .get(field)
                .is_some_and(|p| p.ty == ValueType::Bool)
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("Expected boolean disabled field {field}"),
            ));
        }
        if let Some((id, ..)) = &link.popup
            && !c.setup.interface.properties.get(id).is_some_and(|p| {
                p.ty == ValueType::Bool && matches!(p.access, Access::Private | Access::Model)
            })
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("dialog requires a writable boolean: {id}"),
            ));
        }
        let handles_input = link.editor_input.is_some()
            || link
                .standard
                .iter()
                .any(|(name, _, _)| ruvue_view::event_binding::editor_input_listener(name));
        if let Some(field) = &link.editor
            && !(c.rust.is_some() && field.starts_with('.') && handles_input)
            && !c.setup.interface.properties.get(field).is_some_and(|p| {
                p.ty == ValueType::String
                    && (matches!(p.access, Access::Private | Access::Model | Access::Output)
                        || handles_input && p.access == Access::Computed)
            })
        {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                format!("input requires a writable string: {field}"),
            ));
        }
    }

    let diagnostic = |at, message| {
        if let Some((&base, (file, source))) = graph.style_sources.range(..=at).next_back() {
            return Diagnostic::new(file, source, at - base, message);
        }
        Diagnostic::new(path, &src, at, message)
    };
    let lowering = std::time::Instant::now();
    let ui = lower_with_features(&c, switches, diagnostic, features, revision.as_deref_mut())?;
    let finish = std::time::Instant::now();
    // Each dialog owns its descendants' autofocus candidates independently.
    let mut autofocus_scopes = BTreeSet::new();
    for (link, node) in pass
        .links
        .iter()
        .zip(&ui.nodes)
        .filter(|(l, _)| l.autofocus)
    {
        let mut scope = node.parent;
        while let Some(parent) = scope {
            if pass.links[parent].popup.is_some() {
                break;
            }
            scope = ui.nodes[parent].parent;
        }
        if !autofocus_scopes.insert(scope) {
            return Err(Diagnostic::new(
                path,
                &src,
                link.byte,
                if scope.is_some() {
                    "Only one autofocus control per dialog"
                } else {
                    "Only one autofocus control per document"
                }
                .into(),
            ));
        }
    }
    if pass.links.iter().any(|l| l.selection.is_some()) {
        for (link, node) in pass.links.iter_mut().zip(&ui.nodes) {
            link.render_root = !node.component_sites.is_empty();
        }
    }
    for link in &pass.links {
        if let Some(fields) = &link.surface {
            for field in fields {
                if !field.is_empty()
                    && !field.starts_with('=')
                    && !c.setup.interface.properties.contains_key(field)
                {
                    return Err(diagnostic(
                        link.byte,
                        format!("Unknown surface field {field}"),
                    ));
                }
            }
        }
    }
    // One selector list or component stylesheet can apply to both flex and
    // block containers. Aggregate by the graph-wide declaration offset, not
    // by the first matching node. Only a variant where this same declaration
    // survives the cascade can establish that it is used.
    let mut flex_uses = BTreeMap::<usize, bool>::new();
    for node in &ui.nodes {
        if node.style_owner != node.id
            && Arc::ptr_eq(&node.live_styles, &ui.nodes[node.style_owner].live_styles)
        {
            continue;
        }
        for style in node.live_styles.iter() {
            for at in style.flex_declarations() {
                let used = match style.layout.get("display").map(String::as_str) {
                    Some("Display::Block") => false,
                    // Internal panels use the engine's flex default.
                    Some("Display::Flex") | None => true,
                    _ => continue,
                };
                *flex_uses.entry(at).or_default() |= used;
            }
        }
    }
    let layout_warnings = flex_uses
        .into_iter()
        .filter(|&(_, used)| !used)
        .map(|(at, _)| {
            diagnostic(
                at,
                "Flex container properties have no effect on a block container".into(),
            )
        })
        .collect();
    let mut script_data = serde_json::Value::Null;
    let deferred = deferred || c.rust.is_some();
    let mut out = if deferred {
        String::new()
    } else {
        generate(&ui, &pass.links)
    };
    let mut sources = vec![path.to_owned()];
    sources.extend(graph.sources.iter().cloned());
    sources.extend(pass.inputs);
    sources.extend(c.setup.files.iter().cloned());
    let mut source = None;
    let count = pass.links.len();
    if let Some(module) = &c.rust {
        if !c.setup.code.trim().is_empty() || !graph.native.is_empty() || !switches.is_empty() {
            return Err(Diagnostic::new(
                path,
                &src,
                c.setup_byte,
                "Native Rust views cannot depend on a script engine or script adapter".into(),
            ));
        }
        let plan = &module.plan;
        let kinds: Vec<_> = plan.slots.iter().map(|s| s.ty).collect();
        let slots: Vec<_> = (0..kinds.len()).map(|i| format!("rvView{i}")).collect();
        let arrays: Vec<_> = plan
            .slots
            .iter()
            .zip(&slots)
            .filter_map(|(s, n)| s.each.as_ref().map(|_| n))
            .collect();
        script_data = serde_json::json!({"slots":slots,"arrays":arrays,"flags":[],"kinds":kinds,"plan":plan,"catalog":module.catalog(),"adapter":development::script_adapter(module)});
    } else if !c.setup.code.trim().is_empty() {
        let (script, js, metadata) = script_module(&c, &pass.links, switches, &graph, trace)
            .map_err(|message| Diagnostic::new(path, &src, c.setup_byte, message))?;
        script_data = metadata;
        source = Some(js);
        out.push_str(&script);
        out.push_str(&development::worker_source(false, false));
        if pass.links.iter().any(|l| l.surface.is_some()) {
            if c.setup.native.is_empty() && graph.native.is_empty() {
                return Err(Diagnostic::new(
                    path,
                    &src,
                    c.setup_byte,
                    "surface requires a native SurfaceSource export".into(),
                ));
            }
            out = out.replace(
                "// @surface_publish",
                "self.model.surface_port=Some(self.native.port());",
            );
        }
    }
    pass.links.truncate(count);
    if explicit.is_none()
        && source.is_none()
        && c.rust.is_none()
        && let Some(link) = pass.links.iter().find(|l| {
            !l.standard.is_empty()
                || !l.inline.is_empty()
                || l.list.is_some()
                || l.text.is_some()
                || l.run_ids.iter().any(|r| r.2)
                || l.runs.iter().any(|(kind, _)| *kind == 1)
                || l.condition.is_some()
                || l.close.is_some()
                || l.click.as_ref().is_some_and(|e| !e.contains('.'))
        })
    {
        return Err(Diagnostic::new(
            path,
            &src,
            link.byte,
            "State bindings and script handlers require a root script".into(),
        ));
    }
    let mut native: ruvue_compiler::native::Imports =
        graph.native.union(&c.setup.native).cloned().collect();
    if let Some(root) = &c.rust {
        for module in root.declarations() {
            native.extend(module.script_native.iter().cloned());
        }
    }
    if let Some(r) = revision {
        r.next.timings.frontend_us = (lowering - start).as_micros();
        r.next.timings.styles_us = (finish - lowering).as_micros();
        r.next.timings.finish_us = finish.elapsed().as_micros();
    }
    Ok(Program {
        layout_warnings,
        rust: out,
        behavior: c.rust,
        script_chain: graph.script_chain,
        ui,
        sources,
        native,
        contracts: graph.contracts,
        links: pass.links,
        script: source,
        script_data,
        deferred,
    })
}

pub(super) fn standalone(ui: &StaticUi) -> String {
    let links: Vec<_> = ui.nodes.iter().map(|_| Link::default()).collect();
    let mut code = generate(ui, &links);
    code.push_str(include_str!("native.inc"));
    code.push_str(r#"fn main(){native_desktop(SIZE,std::env::args_os().any(|a|a=="--smoke"));}"#);
    code
}
fn generate(ui: &StaticUi, links: &[Link]) -> String {
    let mut out = runtime(ui, links, false, false);
    append_templates(&mut out, ui, links);
    out
}

// The map is tuple-sorted. Put the result in the low bits so searching
// the upper bits preserves that order without a second result array.
fn packed_rows(out: &mut String, lookup: &Lookup) -> bool {
    let mut maxima = [0usize; 4];
    for (&(g, p, f), &id) in lookup {
        for (max, v) in maxima.iter_mut().zip([g, p, f, id]) {
            *max = (*max).max(v);
        }
    }
    let [gb, pb, fb, ib] = maxima.map(|v| (usize::BITS - v.leading_zeros()).max(1));
    let ty = match gb + pb + fb + ib {
        0..=32 => "u32",
        33..=64 => "u64",
        _ => return false,
    };
    let [gmax, pmax, fmax, _] = maxima;
    writeln!(out, "static ROWS:&[{ty}]=&[").unwrap();
    for (&(g, p, f), &id) in lookup {
        let row = ((((((g as u64) << pb) | p as u64) << fb) | f as u64) << ib) | id as u64;
        writeln!(out, "{row},").unwrap();
    }
    writeln!(out,"];let (g,p,f)=k;assert!(g<={gmax} && p<={pmax} && f<={fmax});let key=((((g as {ty})<<{pb})|p as {ty})<<{fb})|f as {ty};let i=ROWS.binary_search_by_key(&key,|r|*r>>{ib}).unwrap();(ROWS[i]&{}) as usize",(1u64<<ib)-1).unwrap();
    true
}

fn dispatch(out: &mut String, functions: &mut BTreeMap<String, usize>, start: usize, field: &str) {
    let body = out.split_off(start);
    let next = functions.len();
    let id = functions.entry(body).or_insert(next);
    write!(out, "{field}:dispatch_{id},").unwrap();
}

// Build one typed constructor per common ordered layout prefix. The suffix
// remains local to the variant. No string parsing, no runtime CSS cascade.
fn layout_bases(ui: &StaticUi) -> (Vec<String>, Vec<String>) {
    let mut distinct = BTreeMap::new();
    let mut variants = Vec::new();
    for node in &ui.nodes {
        for style in node.live_styles.iter() {
            let base = node.layout_base(style);
            let key = (base, &style.layout);
            let next = distinct.len();
            variants.push(*distinct.entry(key).or_insert(next));
        }
    }
    let mut declarations = vec![Vec::new(); distinct.len()];
    for ((base, fields), id) in distinct {
        if !base.is_empty() {
            declarations[id].push(base);
        }
        declarations[id].extend(
            fields
                .iter()
                .map(|(k, v)| format!("s.{k} = {};", crate::style::grid::rust(v))),
        );
    }
    let lengths = ruvue_view::pool::bases(&declarations);
    let mut bases = BTreeMap::new();
    let mut defs = Vec::new();
    let mut layouts = Vec::new();
    for (row, n) in declarations.iter().zip(lengths) {
        let initial = if n == 0 {
            "Style::default()".to_owned()
        } else {
            let i=bases.entry(&row[..n]).or_insert_with(||{
                let i=defs.len();
                let prefix=row[..n].concat();
                defs.push(format!("#[inline(never)] fn layout_base_{i}(_vp:[f32;2])->Style{{let mut s=Style::default();{prefix}s}}"));
                i
            });
            format!("layout_base_{i}(_vp)")
        };
        layouts.push(if n == row.len() {
            initial
        } else {
            let delta = row[n..].concat();
            format!("{{ let mut s = {initial}; {delta}s }}")
        });
    }
    (
        defs,
        variants.into_iter().map(|i| layouts[i].clone()).collect(),
    )
}

fn append_templates(out: &mut String, ui: &StaticUi, links: &[Link]) {
    let root = &ui.nodes[0];
    writeln!(
        out,
        "const TAB_BOUNDARY:ui::TabBoundary=ui::TabBoundary::{};",
        ui.tab_boundary()
    )
    .unwrap();
    let title = root.resource("title").map_or("Ruvue", |i| &ui.resources[i]);
    writeln!(
        out,
        "const TITLE:&str={title:?};\nconst SIZE:(u32,u32)=({},{});\nconst STRINGS:&[&str]=&{:?};",
        root.px("width", 480.) as u32,
        root.px("height", 240.) as u32,
        ui.resources
    )
    .unwrap();
    writeln!(out, "const SWITCH_COUNT:usize={};", ui.switches.len()).unwrap();
    writeln!(
        out,
        "const ORIENTATION_MEDIA:bool={};",
        ui.orientation_media
    )
    .unwrap();
    writeln!(out, "const MOTION_MEDIA:bool={};", ui.motion_media).unwrap();
    writeln!(
        out,
        "const EXTRA_AXES:[&[f32];3]=[&{:?},&{:?},&{:?}];",
        ui.extra_axes[0], ui.extra_axes[1], ui.extra_axes[2]
    )
    .unwrap();
    writeln!(out, "const BREAKPOINTS:&[f32]=&{:?};", ui.breakpoints).unwrap();
    out.push_str("fn templates()->&'static [Template]{static DATA:&[Template]=&[\n");
    // Inherited selectors and tokens can differ even when the generated
    // drawing operations are identical. Keep all variant IDs for descendants.
    let mut factories = BTreeMap::<String, usize>::new();
    let mut effect_factories = BTreeMap::<String, usize>::new();
    // Intern by the complete emitted value, including bindings. Keep identity,
    // common actions and variant tables in the row, outside the shared record.
    let mut functions = BTreeMap::new();
    let mut rows = Vec::new();
    let mut bodies = Vec::new();
    let (layout_defs, layouts) = layout_bases(ui);
    let mut layouts = layouts.iter();
    let mut options = BTreeMap::<String, usize>::new();
    for (node, link) in ui.nodes.iter().zip(links) {
        let switch = ui
            .controls
            .iter()
            .find_map(|(&index, &id)| (node.id == id).then(|| (index, &ui.switches[index])));
        let row_start = out.len();
        writeln!(
            out,
            "Template{{source_tag:{:?},contents:{},fixed:{},",
            node.source_tag,
            node.primitive == "contents",
            node.live_styles.iter().any(|s| s
                .layout
                .get("position")
                .is_some_and(|p| p == "Position::Fixed"))
        )
        .unwrap();
        let mut attrs = String::new();
        writeln!(
            attrs,
            "role_field:{:?},role:{:?},authored_role:{:?},state:{:?},checked_field:{:?},active_descendant:{:?},value_text:{:?},",
            link.role_field,
            link.role,
            link.authored_role,
            link.expanded
                .as_ref()
                .filter(|_| link.role.as_deref() == Some("combobox"))
                .or(link.selected.as_ref())
                .or(link.checked.as_ref().filter(|_|link.role.as_deref()!=Some("treeitem"))),
            link.checked,link.active_descendant,
            link.value_text
        )
        .unwrap();
        writeln!(
            attrs,
            "choice_model:{:?},radio_group:{:?},native_choice:{},aria_sort:{:?},aria_current:{:?},inert:{:?},aria_multiselectable:{:?},aria_busy:{:?},aria_pressed:{:?},aria_modal:{:?},dismiss_clear:{},dismiss_within:{},skip_restore:{},tab_origin_end:{},viewport_modal:{},expanded:{:?},controls:{:?},aria_disabled:{:?},has_popup:{:?},aria_autocomplete:{:?},popup_gap:{:?},popup_x:{:?},popup_y:{:?},popup_height:{:?},popup_auto_width:{},popup_autofocus:{},popup_placement:{:?},",
            link.choice_model,link.radio_group,matches!(node.primitive.as_str(),"input"|"progress"|"select") && link.editor.is_none(),
            link.aria_sort,link.aria_current, link.inert, link.aria_multiselectable, link.aria_busy, link.aria_pressed, link.aria_modal,link.dismiss_clear,link.dismiss_within,link.skip_restore,link.tab_origin_end,link.viewport_modal, link.expanded, link.controls, link.aria_disabled, link.has_popup,link.aria_autocomplete, link.popup_gap, link.popup_x,link.popup_y,link.popup_height,link.popup_auto_width,link.popup_autofocus,link.popup_placement
        )
        .unwrap();
        writeln!(
            attrs,
            "tab_index:{:?},orientation:{:?},range_step:{:?},value_min:{:?},value_max:{:?},value_now:{:?},",
            link.tab_index, link.orientation, link.range_step, link.value_min, link.value_max, link.value_now
        )
        .unwrap();
        writeln!(
            out,
            "background_image:{},image:{},parent:{:?},fragments:&{:?},list:{:?},key:{:?},condition:{:?},text:{:?},event:{:?},standard:&{:?},switch:{switch:?},",
            images::spec(link.background_image.as_ref(),node),images::spec(link.image.as_ref(),node),node.parent, link.fragments, link.list, link.key, link.condition, link.text, link.click, link.standard
        )
        .unwrap();
        writeln!(
            attrs,
            "graphics:{:?},draggable:{:?},scrollbars:{:?},windowed:{:?},hint:{:?},manual_overlay:{:?},overlay_pixel_snap:{:?},overlay_tab_anchor:{:?},overlay_trap_focus:{:?},popup_cross_offset:{:?},popup_gap_field:{:?},slot_label:{:?},slot_description:{:?},model_owner:{:?},editor:{:?},label:{:?},popup:{:?},close:{:?},editor_input:{:?},lazy_editor:{},value_property:{},",
            link.graphics,
            link.draggable,
            link.scrollbars,
            link.windowed,
            link.hint,link.manual_overlay,link.overlay_pixel_snap,link.overlay_tab_anchor,link.overlay_trap_focus,link.popup_cross_offset,link.popup_gap_field,link.slot_label,link.slot_description,link.model_owner, link.editor, link.label, link.popup, link.close,   link.editor_input,link.lazy_editor,link.value_property
        )
        .unwrap();
        writeln!(
            attrs,
            "data_attrs:&{:?},inline:&{:?},disabled:{:?},readonly:{:?},placeholder:{:?},invalid:{:?},",
            link.data_attrs,link.inline, link.disabled, link.readonly, link.placeholder, link.invalid
        )
        .unwrap();
        write!(
            out,
            "run_ids:&{:?},runs:&{:?},href:{:?},href_field:{:?},",
            link.run_ids, link.runs, link.href, link.href_field
        )
        .unwrap();
        writeln!(
            attrs,
            "vector:{:?},vector_fields:{:?},",
            link.vector, link.vector_fields
        )
        .unwrap();
        writeln!(
            attrs,
            "aria_hidden:{:?},aria_description:{:?},indeterminate:{:?},autofocus:{},",
            link.aria_hidden, link.aria_description, link.indeterminate, link.autofocus
        )
        .unwrap();
        writeln!(
            out,
            "query_classes:&{:?},class_fields:&{:?},relations:&{:?},text_case:&{:?},",
            node.query_classes,
            node.class_fields,
            node.relations,
            node.live_styles
                .iter()
                .map(|s| s.text_case | (u8::from(s.preserve_spaces) << 2))
                .collect::<Vec<_>>()
        )
        .unwrap();
        writeln!(
            attrs,
            "required:{:?},aria_required:{:?},labelled_by:{:?},described_by:{:?},",
            link.required, link.aria_required, link.labelled_by, link.described_by
        )
        .unwrap();
        writeln!(
            attrs,
            "element_id:{:?},label_for:{:?},generation:{:?},label_field:{:?},",
            link.element_id, link.label_for, link.generation, link.label_field
        )
        .unwrap();
        writeln!(out, "literal_text:{:?},", node.resource("text")).unwrap();
        rows.push(out.split_off(row_start));
        inline::emit_runs(out, node, link);
        writeln!(
            out,
            "html_rtl:&{:?},language:{:?},",
            node.live_styles
                .iter()
                .map(|s| s.html_rtl)
                .collect::<Vec<_>>(),
            node.styles[0].language
        )
        .unwrap();
        write!(
            attrs,
            "multiline:{},password:{},",
            link.multiline, link.password
        )
        .unwrap();
        write!(
            attrs,
            "popover:{:?},default_value:{:?},reset_action:{:?},selection:{:?},render_root:{},choice_name:{:?},choice_value:{:?},entry_name:{:?},entry_value:{:?},form_id:{:?},no_validate:{},button_action:{:?},",
            link.popover,link.default_value, link.reset_action, link.selection,link.render_root,link.choice_name,link.choice_value, link.entry_name,link.entry_value,link.form_id, link.no_validate, link.button_action
        )
        .unwrap();
        let next = options.len();
        let id = options.entry(attrs).or_insert(next);
        writeln!(out, "options:&OPTIONS_{id},").unwrap();
        let resize: Vec<_> = node.live_styles.iter().map(|s| s.resize).collect();
        write!(out, "resize:&{resize:?},").unwrap();
        if link.editor.is_some()
            || link.image.is_some()
            || node
                .live_styles
                .iter()
                .any(|s| s.inline_direction.is_some())
        {
            out.push_str("editor_style:|id|match id{");
            for (id, s) in node.live_styles.iter().enumerate() {
                writeln!(out, "{id}=>{},", s.editor_style()).unwrap();
            }
            out.push_str("_=>unreachable!()},");
        } else {
            out.push_str("editor_style:|_|unreachable!(),");
        }
        let editor_inks = if link.editor.is_some() || link.image.is_some() {
            node.live_styles
                .iter()
                .map(|s| s.text_ink())
                .collect::<Vec<_>>()
                .join(",")
        } else {
            String::new()
        };
        writeln!(out, "editor_inks:&[{editor_inks}],").unwrap();
        let placeholder_inks = if link.editor.is_some() {
            node.live_styles
                .iter()
                .map(|s| s.placeholder_ink())
                .collect::<Vec<_>>()
                .join(",")
        } else {
            String::new()
        };
        writeln!(out, "placeholder_inks:&[{placeholder_inks}],").unwrap();
        let outlines = node
            .live_styles
            .iter()
            .map(|s| !s.hide_outline)
            .collect::<Vec<_>>();
        writeln!(out, "outlines:&{outlines:?},").unwrap();
        out.push_str("inset_outlines:&[");
        for style in node.live_styles.iter() {
            if let Some((width, color)) = &style.inset_outline {
                write!(out, "Some(({width:?},{color})),").unwrap();
            } else {
                out.push_str("None,");
            }
        }
        out.push_str("],outer_outlines:&[");
        for style in node.live_styles.iter() {
            if let Some((width, color)) = &style.outer_outline {
                write!(out, "Some(({width:?},{color})),").unwrap();
            } else {
                out.push_str("None,");
            }
        }
        out.push_str("],outline_offsets:&[");
        for style in node.live_styles.iter() {
            write!(out, "{:?},", style.outline_offset.unwrap_or_default()).unwrap();
        }
        write!(
            out,
            "],editor_rows:&{:?},ua_inset:&{:?},input_columns:&{:?},box_media:&{:?},interaction:&[",
            node.live_styles
                .iter()
                .map(|s| s.editor_rows)
                .collect::<Vec<_>>(),
            node.live_styles
                .iter()
                .map(|s| s.ua_inset)
                .collect::<Vec<_>>(),
            node.live_styles
                .iter()
                .map(|s| s.input_columns)
                .collect::<Vec<_>>(),
            node.live_styles
                .iter()
                .map(|v| v.box_media)
                .collect::<Vec<_>>()
        )
        .unwrap();
        for style in node.live_styles.iter() {
            write!(
                out,
                "({:?},{:?},{:?},{},{},{},{:?},{:?},{},{:?},{},{:?}),",
                style.cursor,
                style.selectable,
                style.overscroll,
                style.plain_control,
                style.hide_scrollbars,
                style.pointer_excluded,
                style.visibility,
                (
                    style.layout.contains_key("position"),
                    style.compositing_hint
                ),
                style.range_vertical,
                style.relative_background,
                style.scheme.as_deref() == Some("dark"),
                style.underline_style
            )
            .unwrap();
        }
        let rtl = node
            .live_styles
            .iter()
            .map(|s| s.inline_direction)
            .collect::<Vec<_>>();
        let middle = node
            .live_styles
            .iter()
            .map(|s| s.inline_middle)
            .collect::<Vec<_>>();
        let inline_text = node
            .live_styles
            .iter()
            .map(|s| s.inline_text)
            .collect::<Vec<_>>();
        let bidi = node
            .live_styles
            .iter()
            .map(|s| s.inline_bidi)
            .collect::<Vec<_>>();
        write!(
            out,
            "],inline_direction:&{rtl:?},inline_middle:&{middle:?},inline_text:&{inline_text:?},inline_bidi:&{bidi:?},paragraph:&["
        )
        .unwrap();
        for style in node.live_styles.iter() {
            write!(out, "{:?},", style.paragraph).unwrap();
        }
        out.push_str("],typography:&[");
        for style in node.live_styles.iter() {
            let t = &style.typography;
            write!(
                out,
                "({:?},&{:?},&{:?}),",
                t.spacing, t.features, t.variations
            )
            .unwrap();
        }
        out.push_str("],inset_shadows:&[");
        for style in node.live_styles.iter() {
            out.push_str("&[");
            for (width, color) in &style.inset_shadows {
                write!(out, "({width:?},{color}),").unwrap();
            }
            out.push_str("],");
        }
        out.push_str("],");
        out.push_str("measures:&[");
        for style in node.live_styles.iter() {
            out.push_str("&[");
            for (key, steps) in &style.measures {
                write!(
                    out,
                    "({key:?},{{use CssStep::*;use CssScalar::*;&{steps:?}}}),"
                )
                .unwrap();
            }
            out.push_str("],");
        }
        out.push_str("],important:&[");
        for style in node.live_styles.iter() {
            write!(out, "&{:?},", style.important).unwrap();
        }
        out.push_str("],");
        let local_colors = node
            .live_styles
            .iter()
            .map(|s| s.local_color)
            .collect::<Vec<_>>();
        writeln!(out, "local_colors:&{local_colors:?},").unwrap();
        let start = out.len();
        out.push_str("(id:usize)->Effects{static FX:&[fn()->Effects]=&[");
        for s in node.live_styles.iter() {
            let next = effect_factories.len();
            let id = effect_factories
                .entry(s.effects(matches!(node.primitive.as_str(), "text" | "span" | "br")))
                .or_insert(next);
            write!(out, "effect_{id},").unwrap();
        }
        out.push_str("];FX[id]()}");
        dispatch(out, &mut functions, start, "effects");
        let times = node
            .live_styles
            .iter()
            .map(|s| s.transition)
            .collect::<Vec<_>>();
        let motion_sensitive = node.motion_sensitive;
        let viewport_sensitive = node.viewport_sensitive;
        let system = node.lookup.keys().any(|(g, _, _)| g % 2 == 1);
        let mask = node.state_mask;
        let ids = &node.inherited_ids;
        // Keep large tables in read-only storage. A match with thousands of
        // layout temporaries can exhaust the default stack in debug builds.
        writeln!(
            out,
            "transition:&{times:?},mask:{mask},system:{system},motion_sensitive:{motion_sensitive},viewport_sensitive:{viewport_sensitive},"
        )
        .unwrap();
        let start = out.len();
        let index = match ids.iter().max().copied().unwrap_or(0) {
            0..=255 => "u8",
            256..=65535 => "u16",
            _ => "usize",
        };
        writeln!(out,"(group:usize,parent:usize,flags:usize)->usize{{const P:&[{index}]=&{ids:?};let k=(group,P[parent] as usize,flags);").unwrap();
        if node.lookup.len() <= 32 {
            out.push_str("match k{");
            for (key, id) in node.lookup.iter() {
                writeln!(out, "{key:?}=>{id},").unwrap();
            }
            out.push_str("_=>unreachable!()}");
        } else if !packed_rows(out, &node.lookup) {
            out.push_str("static ROWS:&[((usize,usize,usize),usize)]=&[");
            for (key, id) in node.lookup.iter() {
                writeln!(out, "({key:?},{id}),").unwrap();
            }
            out.push_str("];ROWS[ROWS.binary_search_by_key(&k,|r|r.0).unwrap()].1");
        }
        out.push('}');
        dispatch(out, &mut functions, start, "select");
        let start = out.len();
        out.push_str("(variant:usize,vp:[f32;2])->(Style,Visual,Extras){static STYLES:&[fn([f32;2])->(Style,Visual,Extras)]=&[");
        for style in node.live_styles.iter() {
            let layout = layouts.next().unwrap();
            let mut visual = if matches!(node.primitive.as_str(), "text" | "span" | "br") {
                style.text_value("String::new()")
            } else {
                node.visual(style)
            };
            if let Some(svg) = &link.vector {
                let data = style.paint_svg(svg);
                visual = format!(
                    "{{static IMAGE:std::sync::OnceLock<ui::Image>=std::sync::OnceLock::new(); Visual::Picture(IMAGE.get_or_init(||ui::Image::svg_for_web({data:?}.as_bytes()).expect(\"validated vector\")).clone())}}"
                );
            }
            let extra = style.extra(matches!(node.primitive.as_str(), "text" | "span" | "br"));
            let next = factories.len();
            let id = factories
                .entry(format!("({layout},{visual},{extra})"))
                .or_insert(next);
            write!(out, "style_{id},").unwrap();
        }
        out.push_str("];STYLES[variant](vp)}");
        dispatch(out, &mut functions, start, "style");
        bodies.push((node.parent, out.split_off(row_start)));
    }
    let pool = ruvue_view::pool::Pool::build(bodies.into_iter());
    let mut rows = rows.iter();
    for &instance in &pool.instances {
        let template = &pool.templates[instance];
        for (offset, id) in template.iter().enumerate() {
            let row = rows.next().unwrap();
            if template.len() == 1 {
                writeln!(out, "{row}block:&BLOCK_{id}}},").unwrap();
            } else {
                writeln!(out, "{row}block:SUBTREE_{instance}[{offset}]}},").unwrap();
            }
        }
    }
    debug_assert!(rows.next().is_none());
    out.push_str("];\n");
    for (id, sequence) in pool
        .templates
        .iter()
        .enumerate()
        .filter(|(_, seq)| seq.len() > 1)
    {
        write!(out, "const SUBTREE_{id}:&[&TemplateBlock]=&[").unwrap();
        for index in sequence {
            write!(out, "&BLOCK_{index},").unwrap();
        }
        out.push_str("];\n");
    }
    for (id, body) in pool.payloads.iter().enumerate() {
        writeln!(
            out,
            "static BLOCK_{id}:TemplateBlock=TemplateBlock{{{body}}};"
        )
        .unwrap();
    }
    for def in layout_defs {
        writeln!(out, "{def}").unwrap();
    }
    for (body, id) in functions {
        writeln!(out, "fn dispatch_{id}{body}").unwrap();
    }
    for (body, id) in options {
        writeln!(
            out,
            "static OPTIONS_{id}:TemplateOptions=TemplateOptions{{{body}}};"
        )
        .unwrap();
    }
    for (body, id) in factories {
        writeln!(
            out,
            "fn style_{id}(_vp:[f32;2])->(Style,Visual,Extras){{{body}}}"
        )
        .unwrap();
    }
    for (body, id) in effect_factories {
        writeln!(out, "fn effect_{id}()->Effects{{{body}}}").unwrap();
    }
    out.push_str("DATA}\n");
}

fn script_module(
    c: &Component,
    links: &[Link],
    switches: &[&str],
    graph: &components::Graph,
    trace: bool,
) -> Result<(String, String, serde_json::Value), String> {
    let props = &c.setup.interface.properties;
    let lists: BTreeSet<_> = links
        .iter()
        .filter_map(|l| l.list.as_deref())
        .chain(graph.lists.values().map(String::as_str))
        .collect();
    let mut kinds = vec![];
    let mut ids = vec![];
    // Scalar-array models stay in the script engine. Only keyed row lists
    // require the native JSON row protocol.
    let mut slots = vec![];
    let mut vectors = BTreeMap::new();
    for (key, p) in props {
        if !name(key) {
            return Err(format!("Invalid binding name {key}"));
        }
        if let ValueType::List(item) = &p.ty {
            if !lists.contains(key.as_str()) {
                let ty = components::binding_type(&p.ty)
                    .ok_or_else(|| format!("Expected a scalar array for {key}"))?;
                vectors.insert(key, ty);
                continue;
            }
            if !matches!(**item, ValueType::Inferred | ValueType::Record(_)) {
                return Err(format!("A keyed list requires object rows for {key}"));
            }
        }
        ids.push(format!("{key:?}:{}", slots.len()));
        slots.push(key.as_str());
        let kind = match p.ty {
            ValueType::Int => "Int",
            ValueType::Float => "Float",
            ValueType::Bool => "Bool",
            ValueType::String => "String",
            _ if lists.contains(key.as_str()) => "String",
            _ => return Err(format!("Declare a scalar type for {key}")),
        };
        kinds.push(format!("Kind::{kind}"));
    }
    let mut exports = String::new();
    let inputs = links
        .iter()
        .filter_map(|l| l.editor_input.as_ref())
        .collect::<BTreeSet<_>>();
    if !inputs.is_empty() {
        exports.push_str("globalThis.__rvEditorInput=((listeners)=>(name,key,version,text)=>listeners[name]({type:'input',target:{value:text}},key,version))({\n");
        for name in inputs {
            if let Some((site, method)) = graph.handlers.get(name) {
                writeln!(exports, "[{name:?}]:(text,key,version)=>__dispatchComponent({site},{method:?},key,version,undefined,text),").unwrap();
            } else if c.setup.functions.contains_key(name) {
                writeln!(exports, "[{name:?}]:(text)=>{name}(text),").unwrap();
            } else {
                return Err(format!("Missing input handler {name}"));
            }
        }
        exports.push_str("});\n");
    }
    for l in links {
        for (_, field) in l.runs.iter().filter(|(kind, _)| *kind == 1) {
            if !field.starts_with('.') && !props.contains_key(field) {
                return Err(format!("Unknown inline text field {field}"));
            }
        }
        for field in [&l.list, &l.condition, &l.text, &l.label_field]
            .into_iter()
            .flatten()
        {
            if !field.starts_with('.') && !props.contains_key(field) {
                return Err(format!("Unknown script field {field}"));
            }
        }
        for event in l
            .click
            .iter()
            .chain(
                l.standard
                    .iter()
                    .filter(|(_, handler, _)| !ruvue_view::event_binding::host_action(handler))
                    .map(|entry| &entry.1),
            )
            .chain(l.close.iter())
            .chain(l.reset_action.iter())
            .chain(l.selection.iter().flat_map(|s| s[1..].iter()))
            .filter(|e| !e.contains('.'))
        {
            if !c.setup.functions.contains_key(event) {
                return Err(format!("Missing handler {event}"));
            }
            writeln!(
                exports,
                "globalThis.__rvEvent_{event} = (...args)=>{{ {event}(...args); }};"
            )
            .unwrap();
        }
    }
    let vectors = serde_json::to_string(&vectors).unwrap();
    let root_emit = if let Some(name) = &c.setup.emitter {
        let mut events = vec![];
        for (event, params) in &c.setup.interface.events {
            let types = params
                .iter()
                .map(|ty| {
                    components::event_type(ty)
                        .ok_or("Expected an event, scalar or scalar array payload")
                })
                .collect::<Result<Vec<_>, _>>()?;
            events.push(format!("{event:?}:{types:?}"));
        }
        let events = events.join(",");
        format!(
            r#"const {name}=(event,...args)=>{{
            const types=({{__proto__:null,{events}}})[event];
            if(!types)throw TypeError("Unknown component event "+event);
            if(args.length!==types.length)throw TypeError("Invalid event arity: "+event);
            args.forEach((v,i)=>__rvCheckEvent(types[i],v,__checkValue));
            __rvRecordEmission?.(event,args,0,"");
        }};"#
        )
    } else {
        String::new()
    };
    let trace_init = if trace && (!graph.sites.is_empty() || c.setup.emitter.is_some()) {
        if props.contains_key("__rvTrace") {
            return Err("Reserved test field __rvTrace".into());
        }
        ids.push(format!("\"__rvTrace\":{}", slots.len()));
        slots.push("__rvTrace");
        kinds.push("Kind::String".into());
        let redact = links.iter().any(|link| link.password);
        include_str!("trace.js").replace(
            "/* @protected */false",
            if redact { "true" } else { "false" },
        )
    } else {
        String::new()
    };
    let flags = switches
        .iter()
        .map(|s| {
            slots
                .iter()
                .position(|k| *k == *s && props[*s].ty == ValueType::Bool)
                .ok_or_else(|| format!("Expected boolean switch {s}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let arrays: Vec<_> = lists.into_iter().collect();
    let mut bootstrap = graph.bootstrap();
    let mut init = String::from("const __clock=null;");
    if graph.timers {
        bootstrap.push_str(&web_binding());
        let imports = c.setup.timers.iter().cloned().collect::<Vec<_>>().join(",");
        init = format!(
            "const __clock=__newTimers(),__plan=__rv.ref('__rvSchedule','[[],0]');const {{{imports}}}=__clock.rootScope();"
        );
        exports.push_str("\n;__derivations.push(()=>{__plan.value=__clock.snapshot()});");
    }
    let source = format!(
        "{}\n{bootstrap}\n((__rv)=>{{\nconst __refs=__references();\nconst __rootContext=__context(null),{{provide,inject}}=__rootContext;\n{trace_init}\n{root_emit}\n{init}\n{}\n{}\n}})(__scope({{{}}},{arrays:?},[],{vectors}));",
        format_args!(
            "{}\n{}",
            ruvue_compiler::SETUP_RUNTIME,
            include_str!("components.js")
        ),
        c.setup.code,
        exports,
        ids.join(",")
    );
    let mut events = String::new();
    for e in links
        .iter()
        .flat_map(|l| {
            l.click
                .as_deref()
                .into_iter()
                .chain(
                    l.standard
                        .iter()
                        .filter(|(_, handler, _)| !ruvue_view::event_binding::host_action(handler))
                        .map(|entry| entry.1.as_str()),
                )
                .chain(l.close.as_deref())
                .chain(l.reset_action.as_deref())
                .chain(
                    l.selection
                        .iter()
                        .flat_map(|s| s[1..].iter().map(String::as_str)),
                )
        })
        .filter(|e| !e.contains('.'))
        .collect::<BTreeSet<_>>()
    {
        writeln!(events, "{e:?}=>\"__rvEvent_{e}\",").unwrap();
    }
    Ok((
        format!(
            r#"
const SCRIPT:&str={source:?};
const KINDS:&[Kind]=&[{}];
const SLOTS:&[&str]=&{slots:?};
const ARRAYS:&[&str]=&{arrays:?};
const FLAGS:&[usize]=&{flags:?};
fn handler(name:&str)->&'static str{{match name{{{events}_=>unreachable!()}}}}
"#,
            kinds.join(",")
        ),
        source,
        serde_json::json!({"slots":slots,"arrays":arrays,"flags":flags,"kinds":kinds.iter().map(|k|k.trim_start_matches("Kind::")).collect::<Vec<_>>()}),
    ))
}

#[path = "delta.rs"]
pub(super) mod delta;
#[path = "development.rs"]
mod development;
pub use delta::{WatchFrame, WatchState};

fn web_binding() -> String {
    let source = include_str!("web/scheduler.js");
    let local_steps = format!(
        "const localPropagation={},documentOnlyEvent={},defaultPassiveTypes={},exceptionCodes={};",
        serde_json::to_string(&ruvue_compiler::events::local_steps()).unwrap(),
        serde_json::to_string(ruvue_compiler::events::DOCUMENT_ONLY_EVENT).unwrap(),
        serde_json::to_string(&ruvue_compiler::events::DEFAULT_PASSIVE_TYPES).unwrap(),
        serde_json::to_string(ruvue_compiler::events::DomException::CODES).unwrap()
    );
    let platform = ruvue_compiler::web_event_adapter();
    let mut out = String::with_capacity(source.len());
    for part in source.split_inclusive('\n') {
        out.push_str(match part.trim() {
            "/*WEB_LOCAL_PROPAGATION*/" => &local_steps,
            "/*WEB_CONSTANTS*/" => ruvue_view::web::SCRIPT,
            "/*WEB:exception*/" => include_str!("web/exception.js"),
            "/*WEB:signals*/" => include_str!("web/signals.js"),
            "/*WEB:gradient*/" => include_str!("web/gradient.js"),
            "/*WEB:geometry*/" => include_str!("web/geometry.js"),
            "/*WEB:abort*/" => include_str!("web/abort.js"),
            "/*WEB_PLATFORM*/" => &platform,
            "/*WEB:synthetic*/" => include_str!("web/synthetic.js"),
            "/*WEB:events*/" => include_str!("web/events.js"),
            "/*WEB:collections*/" => include_str!("web/collections.js"),
            "/*WEB:observers*/" => include_str!("web/observers.js"),
            "/*WEB:clipboard*/" => include_str!("web/clipboard.js"),
            "/*WEB:environment*/" => include_str!("web/environment.js"),
            "/*WEB:performance*/" => include_str!("web/performance.js"),
            "/*WEB:window*/" => include_str!("web/window.js"),
            "/*WEB:canvas*/" => include_str!("web/canvas.js"),
            "/*WEB:element*/" => include_str!("web/element.js"),
            "/*WEB:document*/" => include_str!("web/document.js"),
            _ => part,
        });
    }
    out
}
const INLINE_STYLE_KEYS: &[&str] = &[
    "transform",
    "border-radius",
    "width",
    "height",
    "min-width",
    "max-width",
    "min-height",
    "max-height",
    "left",
    "top",
    "right",
    "bottom",
    "gap",
    "padding",
    "margin",
    "flex-basis",
    "flex-grow",
    "flex-shrink",
    "animation-duration",
    "background",
    "background-image",
    "color",
];

fn runtime(ui: &StaticUi, links: &[Link], shared: bool, pooled: bool) -> String {
    let inset = ui
        .nodes
        .iter()
        .flat_map(|node| node.live_styles.iter())
        .any(|style| style.inset_outline.is_some() || style.outer_outline.is_some());
    let data = if shared {
        "use ruvue_runtime::view::binary::{motion::*,scalar::*};".to_owned()
    } else {
        ruvue_view::binary::MOTION_SOURCE
            .lines()
            .chain(ruvue_view::binary::SCALAR_SOURCE.lines())
            .filter(|line| !line.trim_start().starts_with("#[serde("))
            .collect::<Vec<_>>()
            .join("\n")
            .replace(", serde::Serialize, serde::Deserialize)]", ")]")
    };
    let candidates = OVERLAY_CANDIDATES
        .iter()
        .map(|(name, side, align)| {
            format!(r#""{name}" => ui::OverlayCandidate {{ side: ui::OverlaySide::{side}, align: ui::OverlayAlign::{align} }},"#)
        })
        .collect::<String>();
    let mut out = include_str!("runtime.inc").replace("\r\n", "\n").replace("// @mount_table",include_str!("mount_table.inc")).replace("// @fixed_bindings",include_str!("fixed.inc")).replace("// @overlay_candidates", &candidates).replace("// @client_bounds",include_str!("client_bounds.inc")).replace("// @transform_values",include_str!("../style/motion/operation.rs")).replace("// @relative_parser",ruvue_css::RELATIVE_GRADIENT_SOURCE).replace("/* @inline_style_keys */", &format!("{INLINE_STYLE_KEYS:?}")).replace("// @native_order_methods",include_str!("native_order.inc")).replace("// @html_popovers",include_str!("popover.inc")).replace("// @css_motion", &format!("{data}\n{}",include_str!("motion.inc"))).replace(
        "// @apply_inset_outline",
        if shared || inset {
            r#"
            if t.inset_outlines[variant].is_some()
                || prev
                    .as_ref()
                    .is_some_and(|m| t.inset_outlines[m.variant].is_some())
            {
                scene
                    .set_inset_outline(h, t.inset_outlines[variant])
                    .map_err(|e| format!("Inset outline: {e:?}"))?;
            }
            if t.outer_outlines[variant].is_some()
                || prev
                    .as_ref()
                    .is_some_and(|m| t.outer_outlines[m.variant].is_some())
            {
                if t.ua_inset[variant] & 32 != 0 {
                    // @automatic_outline
                } else {
                    scene
                        .set_outer_outline(h, t.outer_outlines[variant])
                        .map_err(|e| format!("Outer outline: {e:?}"))?;
                }
                let offset = if t.outer_outlines[variant].is_some() { t.outline_offsets[variant] } else { 0. };
                scene.set_outline_offset(h, offset)
                    .map_err(|e| format!("Outline offset: {e:?}"))?;
            }
"#
        } else {
            ""
        },
    );
    out = out.replace("// @paint_clock", include_str!("paint_clock.inc"));
    let styled = ui
        .nodes
        .iter()
        .any(|n| n.live_styles.iter().any(|s| !s.runs.is_empty()));
    inline::install(&mut out, links, shared, styled);
    if shared || links.iter().any(|l| l.password) {
        out = out.replace(
            "// @password",
            r#"if t.password {
            scene.set_password(h,true).map_err(|e|format!("Password: {e:?}"))?;
        }"#,
        );
    }
    if shared || links.iter().any(|l| l.multiline) {
        out = out.replace(
            "// @resize",
            r#"if t.multiline {
            let mode=match t.resize[variant] {
                1 => ui::ResizeMode::Horizontal, 2 => ui::ResizeMode::Vertical,
                3 => ui::ResizeMode::Both, _ => ui::ResizeMode::None,
            };
            scene.set_resize(h,mode).map_err(|e|format!("Resize: {e:?}"))?;
        }"#,
        );
    }
    if shared || links.iter().any(|l| l.role.as_deref() == Some("form")) {
        out = out.replace("// @form_role", r#"Some("form") => Role::Form,"#);
    }
    if shared || links.iter().any(|l| l.label_for.is_some()) {
        out=out.replace("// @bind_labels",r#"
        for (label,target) in associations {
            scene.set_label_target(self.mounted[&label].handle,target.map(|k|self.mounted[&k].handle)).map_err(|e| format!("Label target: {e:?}"))?;
        }"#);
    }
    if shared
        || links
            .iter()
            .any(|l| l.image.is_some() || l.background_image.is_some())
    {
        out.push_str(include_str!("images.inc"));
        out = out.replace(
            "// @image_sync",
            "if self.fixed.is_none() || !self.images.slots.is_empty() {self.images.sync(scene, &self.mounted, self.specs)?;}",
        );
    } else {
        out.push_str(include_str!("no_images.inc"));
    }
    if links.iter().any(|l| l.surface.is_some()) {
        out.push_str(include_str!("surface_target.inc"));
        let mut effects = String::new();
        for (i, node) in ui.nodes.iter().enumerate() {
            for (variant, style) in node.live_styles.iter().enumerate() {
                if let Some(effect) = style.incompatible_window_effect() {
                    writeln!(effects, "({i},{variant}) => Some({effect:?}),").unwrap();
                }
            }
        }
        out.push_str(
            &r#"
impl Live {
    fn validate_window_surface(&self, key: &Key) -> Result<(), String> {
        let mut current = Some(key);
        while let Some(k) = current {
            let m = &self.mounted[k];
            let effect: Option<&str> = match (k.0, m.variant) {
                // @window_effects
                _ => None,
            };
            if let Some(property) = effect {
                let location = if k == key { "surface" } else { "ancestor" };
                return Err(format!(
                    "Native window surfaces cannot composite {property} on {location} node {}. Use a bitmap source instead.",
                    k.0
                ));
            }
            if self.specs[k.0].popup.is_some() {
                break;
            }
            current = m.parent.as_ref();
        }
        Ok(())
    }
}
"#
            .replace("// @window_effects", &effects),
        );
        let mut arms = String::new();
        for (i, (node, l)) in ui.nodes.iter().zip(links).enumerate() {
            if let Some(fields) = &l.surface {
                let styles = node
                    .live_styles
                    .iter()
                    .map(|s| s.surface_style())
                    .collect::<Vec<_>>()
                    .join(",");
                writeln!(arms, "{i} => ({fields:?}, &[{styles}][..]),").unwrap();
            }
        }
        out = out
            .replace(
                "// @surface_model",
                "surface_port:Option<ruvue_runtime::NativePort>,",
            )
            .replace(
                "// @surface_state",
                "surface_ids: BTreeMap<Key,(u64,usize)>, bitmap_readers:BTreeMap<Key,ruvue_runtime::surface::BitmapReader>,",
            )
            .replace("// @surface_init", "surface_ids:Default::default(),bitmap_readers:Default::default(),")
            .replace("/* @has_bitmaps */ false", "!self.bitmap_readers.is_empty()")
            .replace("// @surface_bitmaps",include_str!("surface_bitmap.inc"))
            .replace(
                "// @surface_sync",
                &include_str!("surface.inc").replace("// @surface_arms", &arms),
            );
    }
    let styles = || ui.nodes.iter().flat_map(|node| node.live_styles.iter());
    if shared || styles().any(|style| style.shadows.len() > 1) {
        out = out.replace(
            "// @apply_box_shadows",
            "if !fresh || !_layers.is_empty() { scene.set_box_shadows(h, _layers).map_err(err)?; }",
        );
    }
    if shared || styles().any(|style| style.has_side_colors()) {
        out = out.replace(
            "// @apply_border_colors",
            "if !fresh || _colors.is_some() { scene.set_border_colors(h, _colors).map_err(err)?; }",
        );
    }
    if shared || styles().any(|style| style.visible_overflow.contains(&true)) {
        out = out.replace(
            "// @apply_overflow_visible",
            "if !fresh || _visible[0] || _visible[1] { scene.set_overflow_visible(h, _visible[0], _visible[1]).map_err(err)?; }",
        );
    }
    if shared {
        // An immutable row keeps its parent locally and can share all
        // remaining fields when both the binding and row metadata agree.
        let (head, rest) = out.split_once("// @template_options").unwrap();
        let (options, tail) = rest.split_once("\n}").unwrap();
        // The archive identifies the entire binding record except for
        // the occurrence's source offset and its dynamic text slot.
        let (head, extra) = if pooled {
            let (prefix, rest) = head.split_once("// @binding_fields").unwrap();
            let (group, suffix) = rest.split_once("block: &'static TemplateBlock,").unwrap();
            let (before, prefix) = prefix.split_once("struct Template {").unwrap();
            let prefix = format!("struct Template {{{prefix}")
                .replace("    parent: Option<usize>,", "")
                .replace("    text: Option<&'static str>,", "")
                .replace("    literal_text: Option<usize>,", "")
                .replace(
                    "    query_classes: ViewTable<(&'static str,usize,usize)>,",
                    "",
                )
                .replace(
                    "struct Template {",
                    r#"struct Template {
    parent: Option<usize>,
    text: Option<&'static str>,
    literal_text: Option<usize>,
    query_classes: QueryClasses,
    attrs: std::rc::Rc<TemplateAttrs>,
}
impl std::ops::Deref for Template {
    type Target = TemplateAttrs;
    fn deref(&self) -> &TemplateAttrs { &self.attrs }
}
struct TemplateAttrs {"#,
                );
            (format!("{before}{prefix}{suffix}"), group)
        } else {
            (head.to_string(), "")
        };
        let fields = if pooled {
            format!(
                r#"options: std::rc::Rc<TemplateOptions>,
}}
impl std::ops::Deref for TemplateAttrs {{
    type Target = TemplateOptions;
    fn deref(&self) -> &Self::Target {{ &self.options }}
}}
struct TemplateOptions {{
    block: std::rc::Rc<TemplateBlock>,
    {extra}{options}"#
            )
        } else {
            format!("block: std::rc::Rc<TemplateBlock>,{options}")
        };
        let head = if pooled {
            head.replace(
                "impl std::ops::Deref for Template {\n    type Target=TemplateBlock;",
                "impl std::ops::Deref for TemplateOptions {\n    type Target=TemplateBlock;",
            )
        } else {
            head
        };
        out = format!(
            "{}}}{tail}",
            head.replace("block: &'static TemplateBlock,", "")
                .replace("// @instance_options", &fields)
        );
    } else {
        out = out.replace(
            "// @template_options",
            r#"
    options: &'static TemplateOptions,
}
impl std::ops::Deref for TemplateBlock {
    type Target = TemplateOptions;
    fn deref(&self) -> &TemplateOptions { self.options }
}
struct TemplateOptions {"#,
        );
    }
    out.push_str(super::PAGE_BACKGROUND);
    out
}

#[test]
fn packed_rows_keep_sparse_keys_and_fall_back_without_truncation() {
    let mut output = String::new();
    let mut rows = Lookup::from([((0, 0, 0), 0), ((1, 2, 8), 3)]);
    assert!(packed_rows(&mut output, &rows));
    assert!(output.starts_with("static ROWS:&[u32]=&[\n0,\n419,"));
    output.clear();
    rows.insert((1, 2, 1 << 28), 3);
    assert!(packed_rows(&mut output, &rows));
    assert!(output.starts_with("static ROWS:&[u64]"));
    output.clear();
    rows.insert((usize::MAX, usize::MAX, usize::MAX), usize::MAX);
    assert!(!packed_rows(&mut output, &rows));
    assert!(output.is_empty());
}

// The validator and generated hosts share one physical placement vocabulary.
const OVERLAY_CANDIDATES: &[(&str, &str, &str)] = &[
    ("left-start", "Left", "Min"),
    ("left-center", "Left", "Center"),
    ("left-end", "Left", "Max"),
    ("right-start", "Right", "Min"),
    ("right-center", "Right", "Center"),
    ("right-end", "Right", "Max"),
    ("above-left", "Top", "Min"),
    ("above-center", "Top", "Center"),
    ("above-right", "Top", "Max"),
    ("below-left", "Bottom", "Min"),
    ("below-center", "Bottom", "Center"),
    ("below-right", "Bottom", "Max"),
];
