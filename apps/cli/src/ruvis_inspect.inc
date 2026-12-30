fn preview_current(value: Option<ui::AriaCurrent>) -> Option<&'static str> {
    use ui::AriaCurrent::*;
    Some(match value? {
        Page => "page", Step => "step", Location => "location",
        Date => "date", Time => "time", True => "true", False => "false",
    })
}
fn preview_role(role: &Role, source_tag:Option<&str>) -> (&'static str, Option<bool>) {
    match role {
        Role::Heading(_) => ("Heading",None),
        Role::Link => ("Link",None),
        Role::Form => ("Form",None),
        Role::Menu => ("Menu", None),
        Role::MenuItem => ("MenuItem", None),
        Role::MenuItemCheckbox(x) => ("MenuItemCheckbox", Some(*x)),
        Role::MenuItemRadio(x) => ("MenuItemRadio", Some(*x)),
        Role::Alert => ("Alert", None),
        Role::Tooltip => ("Tooltip", None),
        // @inspect_alert_dialog
        // @inspect_note
        // @inspect_list_box
        // @inspect_toolbar
        Role::Dialog => ("Dialog", None),
        Role::Separator => ("Separator", None),
        Role::Tab(_)|Role::TabUnspecified=>("Tab",None),
        Role::TabList=>("TabList",None),
        Role::RadioGroup=>("RadioGroup",None),
        Role::CheckboxMixed=>("Checkbox",None),
        // @slider_role
        Role::ProgressBar=>("ProgressBar",None),
        Role::SpinButton => ("SpinButton", None),
        // @inspect_tree_role
        // @inspect_grid_button
        // @inspect_editable_combo
        // @inspect_search_box
        Role::TextInput => ("TextInput", None),
        Role::Button => ("Button", None),
        Role::ScrollArea => ("ScrollArea", None),
        Role::Table(_) => ("Table", None),
        Role::Grid(_) => ("Grid", None),
        Role::Row(_) => ("Row", None),
        Role::Cell(_) => ("Cell", None),
        Role::RowHeader(_) => ("RowHeader", None),
        Role::ColumnHeader(_) => ("ColumnHeader", None),
        Role::Navigation => ("Navigation", None),
        Role::List => ("List", None),
        Role::ListItem => ("ListItem", None),
        Role::Group => ("Group", None),
        Role::Label => ("Label", None),
        Role::Switch(x) => ("Switch", Some(*x)),
        Role::Checkbox(x) => ("Checkbox", Some(*x)),
        Role::Radio(x) => ("Radio", Some(*x)),
        Role::Select(_) if source_tag==Some("button") => ("ComboBox", None),
        Role::Select(_) => ("Select", None),
        Role::Option(_) => ("Option", None),
        Role::Image => ("Image", None),
    }
}

impl Preview {
    // DOM identity includes mounted but hidden nodes. AX uses the scene relation below.
    fn active_descendant_instance(&self,id:Option<&str>)->Option<u64>{
        let id=id?;
        self.live.mounted.values().find(|m|m.semantics.element_id.as_deref()==Some(id)).map(|m|m.instance)
    }
    fn active_descendant_id(&self,h:Handle)->Option<&str>{
        let target=(/* @read_active_descendant */ None::<Handle>)?;
        self.live.mounted.values().find(|m|m.handle==target)?.semantics.element_id.as_deref()
    }
    fn controlled_id(&self, h: Handle) -> Option<&str> {
        self.scene.controls(h)?;
        self.live.mounted.values().find(|m|m.handle==h)?.semantics.controls.as_deref()
    }

    fn inspect_target(&self, label: &str, role: Option<&str>) -> Check<Handle> {
        // Hidden decorations remain inspectable when no exposed target matches.
        for hidden in [false, true] {
            if let Some(h) = self.inspect_in(label, role, hidden)? { return Ok(h); }
        }
        Err(format!("No visible element labelled {label}"))
    }

    fn inspect_in(&self, label: &str, role: Option<&str>, hidden: bool) -> Check<Option<Handle>> {
        self.inspect_candidates(label,role,hidden,false)
    }

    fn inspect_candidates(&self,label:&str,role:Option<&str>,hidden:bool,offscreen:bool)->Check<Option<Handle>>{
        let available=|h| self.scene.bounds(h).ok().flatten().is_some()
            || offscreen && self.scene./* @inspect_layout */layout_bounds(h).ok().flatten().is_some();
        // A labelled container often contains text with the same spelling.
        // Prefer explicit labels over a match on displayed content.
        let mut candidates = self.live.mounted.iter().filter_map(|(key,m)| {
            let h = m.handle;
            let labelled = m.label.as_deref() == Some(label)
                || self
                    .scene
                    .semantics(h)
                    .is_some_and(|(name, _)| name == label);
            if !labelled || offscreen && m.hidden || self.scene.accessibility_hidden(h) != hidden { return None; }
            if let Some(expected) = role {
                let (_, actual) = self.scene.semantics(h)?;
                return (preview_role(&actual,Some(self.live.specs[key.0].source_tag)).0 == expected && available(h)).then_some(h);
            }
            // A caption nested in its own named control is not a second target.
            if m.semantics.label_for.is_none()
                && matches!(self.scene.semantics(h), Some((_, Role::Label))) {
                let mut parent = m.parent.as_ref();
                while let Some(ancestor) = parent.and_then(|key| self.live.mounted.get(key)) {
                    if self.scene.semantics(ancestor.handle).is_some_and(|(name,role)|
                        name == label && !matches!(role, Role::Label | Role::Image | Role::Alert))
                        && self.scene.accessibility_hidden(ancestor.handle) == hidden
                        && available(ancestor.handle) {
                        return None;
                    }
                    parent = ancestor.parent.as_ref();
                }
            }
            // A label and its own control share one name. Prefer the linked
            // control, while keeping unrelated names ambiguous.
            if let Some(id) = &m.semantics.label_for
                && self.live.mounted.values().any(|target| {
                    target.semantics.element_id.as_ref() == Some(id)
                        && self.scene.semantics(target.handle).is_some_and(|(name, _)| name == label)
                        && self.scene.accessibility_hidden(target.handle) == hidden
                        && available(target.handle)
                }) {
                return None;
            }
            available(h).then_some(h)
        });
        let target = candidates
            .next()
            .or_else(|| if role.is_none() { self.find_in(label, hidden) } else { None });
        if candidates.next().is_some() {
            return Err(format!("Ambiguous visible label {label}"));
        }
        Ok(target)
    }

    fn inspect_color(&self,ink:&ui::Ink)->String {
        match ink {
            ui::Ink::Accent => format!("#{:06x}", self.scene.accent()),
            ui::Ink::Rgb(rgb) => format!("#{rgb:06x}"),
            ui::Ink::Rgba(rgba) => format!("#{rgba:08x}"),
        }
    }
    fn visual_style(&self, visual:&Visual)->Json {
        let color = |ink:&ui::Ink| self.inspect_color(ink);
        let mut style = json!({});
        match visual {
            Visual::Panel(fill, radius) => {
                style["background"] = json!(color(fill));
                style["borderRadius"] = json!(radius);
            }
            Visual::Text(_, size, weight, ink) => {
                style["color"] = json!(color(ink));
                style["fontSize"] = json!(size);
                style["fontWeight"] = json!(weight);
            }
            _ => {}
        }
        style
    }

    fn inspect_element(&self, label: &str, role: Option<&str>, offscreen:bool) -> Check<Json> {
        let h = if offscreen {
            match self.inspect_candidates(label,role,false,true)? {
                Some(h)=>h,
                None=>self.inspect_target(label,role)?,
            }
        } else { self.inspect_target(label,role)? };
        let rendered=self.scene.bounds(h).ok().flatten();
        let layout=self.scene.layout_bounds(h).ok().flatten()
            .or_else(||self.scene./* @inspect_layout */layout_bounds(h).ok().flatten());
        let logical = |n: i32| n as f64 / self.scale as f64;
        let (width,height) = if let Some(rect)=rendered {
            let [x,y,right,bottom]=rect.edges();
            (logical(right-x),logical(bottom-y))
        } else {
            let [_,_,w,h]=layout.ok_or("Expected layout bounds")?;
            (w as f64,h as f64)
        };
        let bounds=rendered.map(|rect|{
            let [x,y,_,_]=rect.edges();
            json!({"x":logical(x),"y":logical(y),"width":width,"height":height})
        });
        let (visual, _) = self.scene.properties(h).map_err(|e| format!("{e:?}"))?;
        let color = |ink:&ui::Ink| self.inspect_color(ink);
        let mut style=self.visual_style(visual);
        let mut glyph = h;
        style["width"]=json!(width);
        style["height"]=json!(height);
        // Keep the container's geometry and role, but inspect the actual glyph
        // style only when one visible descendant renders the requested text.
        if matches!(self.scene.semantics(h), Some((_, Role::Label | Role::Button | Role::Separator | Role::Alert | Role::Heading(_) | Role::Tooltip))) {
            let mut leaves = self.live.mounted.values().filter_map(|m| {
                if self.text(m.handle) != Some(label)
                    || self.scene.accessibility_hidden(m.handle)
                    || self.scene.bounds(m.handle).ok().flatten().is_none() {
                    return None;
                }
                let mut parent = m.parent.as_ref();
                while let Some(key) = parent {
                    let ancestor = self.live.mounted.get(key)?;
                    if ancestor.handle == h { return Some(m.handle); }
                    parent = ancestor.parent.as_ref();
                }
                None
            });
            if let Some(leaf) = leaves.next()
                && leaves.next().is_none()
                && let Ok((Visual::Text(_, size, weight, ink), _)) = self.scene.properties(leaf)
            {
                glyph = leaf;
                style["color"] = json!(color(ink));
                style["fontSize"] = json!(size);
                style["fontWeight"] = json!(weight);
            }
        }
        let control = self.scene.control_state(h).map_err(|e| format!("{e:?}"))?;
        let editor = self.scene.editor(h);
        if let Some((k, m)) = self.live.mounted.iter().find(|(_, m)| m.handle == glyph)
            && let Extras::Text(text, ..) = (self.live.specs[k.0].style)(m.variant, self.scene.logical_size()).2
        {
            style["lineHeight"] = json!(text.line_height);
        }
        let mounted = self.live.mounted.iter().find(|(_, m)| m.handle == h);
        if editor.is_some()
            && let Some((k, m)) = mounted
        {
            let (size, weight, text) = (self.live.specs[k.0].editor_style)(m.variant);
            style["fontSize"] = json!(size);
            style["fontWeight"] = json!(weight);
            style["lineHeight"] = json!(text.line_height);
            style["placeholderColor"] =
                json!(color(&self.live.specs[k.0].placeholder_inks[m.variant]));
            style["color"] = json!(color(
                &self.live.specs[k.0].editor_ink(m.variant, &m.inline)
            ));
        }
        let mut semantics = json!({
            "name": null, "role": null, "disabled": /* @accessible_disabled_read */ control.disabled,
            "focused": self.scene.focused() == Some(h), "focusVisible": control.focus_visible,
            "hover": control.hover, "pressed": control.pressed,
            "invalid": self.scene.is_invalid(h),
            "multiline": editor.map(ui::Editor::is_multiline),
            "password": editor.map(ui::Editor::is_password),
            "readOnly": editor.is_some_and(ui::Editor::is_read_only),
            "placeholder": editor.and_then(ui::Editor::placeholder),
            "value": self.scene.accessible_value(h)
        });
        if let Some(href) = mounted.and_then(|(_,m)|m.semantics.href.as_deref()) {
            semantics["href"] = json!(href);
        }
        semantics["accessibilityHidden"] = json!(self.scene.accessibility_hidden(h));
        semantics["required"] = json!(self.scene.required(h));
        semantics["description"] = json!(self.scene.accessible_description(h));
        if let Some((_, m)) = mounted {
            let s = &m.semantics;
            semantics["elementId"] = json!(s.element_id);
            semantics["labelFor"] = json!(s.label_for);
            semantics["labelledBy"] = json!(s.labelled_by);
            semantics["describedBy"] = json!(s.described_by);
        }
        semantics["current"] = json!(preview_current(self.scene.aria_current(h)));
        semantics["ariaModal"] = json!(self.scene.aria_modal(h));
        semantics["ariaSort"] = json!(/* @sort_read */ None::<&str>);
        // @inspect_tree_fields
        semantics["ariaMultiselectable"] = json!(/* @list_multi_read */ None::<bool>);
        semantics["busy"] = json!(/* @aria_busy_read */ None::<bool>);
        semantics["ariaPressed"] = json!(self.scene.aria_pressed(h));
        semantics["expanded"] = json!(self.scene.expanded(h));
        if let Some(vertical) = self.scene.orientation_vertical(h).or_else(||self.live.mounted.values().find(|m|m.handle==h).and_then(|m|m.semantics.slider.map(|_|m.semantics.vertical))) {
            semantics["orientation"] = json!(if vertical { "vertical" } else { "horizontal" });
        }
        semantics["hasPopup"] = json!(self.scene.has_popup(h));
        semantics["ariaAutoComplete"]=json!(/* @completion_read */ None::<&str>);
        let active_id=mounted.and_then(|(_,m)|m.semantics.active_descendant.as_deref());
        semantics["ariaActiveDescendant"]=json!(active_id);
        semantics["ariaActiveDescendantId"]=json!(self.active_descendant_instance(active_id));
        semantics["activeDescendant"]=json!(self.active_descendant_id(h));
        // @carousel_inspect
        semantics["controls"] = json!(self.controlled_id(h));
        if let Some(spin) = self.scene.spin_value(h) {
            semantics["valueMin"]=json!(spin.min);
            semantics["valueMax"]=json!(spin.max);
            let attr=self.live.mounted.values().find(|m|m.handle==h).and_then(|m|m.spin_attr.as_ref());
            semantics["ariaValueNow"]=json!(attr.and_then(|a|a.raw.borrow().clone()));
            semantics["valueNow"]=json!(attr.map_or(spin.now,|a|a.number()));
            semantics["accessibleValueNow"]=json!(spin.now);
            semantics["accessibleValueText"]=json!(self.scene.accessible_value(h));
            semantics["valueText"]=json!(spin.value_text);
        }
        if let Some((min,max,now))=self.live.mounted.values().find(|m|m.handle==h).and_then(|m|m.semantics.range) {
            semantics["valueMin"]=json!(min);
            semantics["valueMax"]=json!(max);
            semantics["valueNow"]=json!(now);
        }
        if let Some((name, role)) = self.scene.semantics(h) {
            let (kind, checked) = preview_role(role,mounted.map(|(key,_)|self.live.specs[key.0].source_tag));
            semantics["name"] = json!(name);
            semantics["role"] = json!(kind);
            if let Role::Heading(level) = role { semantics["level"] = json!(level); }
            if let Some(state) = checked {
                semantics["checked"] = json!(state);
            }
            match role {
                Role::Select(expanded) => semantics["expanded"] = json!(expanded),
                Role::CheckboxMixed=>semantics["checked"]=json!("mixed"),
                // @inspect_grid_selected
                Role::TabUnspecified=>semantics["selected"]=Json::Null,
                Role::Tab(selected)|Role::Option(selected) => semantics["selected"] = json!(selected),
                _ => {}
            }
        }
        let selection = editor.map(|e| {
            json!({
                "text": if e.is_password() { "" } else { e.selected() }, "caret": e.text()[..e.position()].chars().count(),
                "composing": e.composing(), "display": e.display_text()
            })
        });
        let layout = layout
            .map(|[x,y,width,height]| json!({"x":x,"y":y,"width":width,"height":height}));
        Ok(json!({
            "layoutBounds": layout,
            "action": "inspect", "ok": true, "label": label, "text": self.inspect_text(h),
            "type": mounted.map(|(k,_)| self.element_type(k.0)),
            "bounds": bounds,
            "style": style, "semantics": semantics, "selection": selection
        }))
    }

    fn inspect_step(&self, op: &str, arg: &Json) -> Check<Option<Json>> {
        let pass = || Ok(Some(json!({"action": op, "ok": true})));
        if op == "assertDataAttribute" {
            let id = arg["id"].as_str().filter(|v| !v.is_empty()).ok_or("Expected a nonempty element id")?;
            let name = arg["name"].as_str().ok_or("Expected a data-* attribute")?.to_ascii_lowercase();
            let expected = match arg.get("value") {
                Some(Json::String(value)) => Some(value.as_str()),
                Some(Json::Null) => None,
                _ => return Err("Expected a string or null attribute value".into()),
            };
            if arg.as_object().map(|m| m.len()) != Some(3)
                || !name.starts_with("data-") || name.len() == 5
                || name.chars().any(|c| c.is_ascii_whitespace() || matches!(c, '\0' | '/' | '>' | '='))
            {
                return Err("Expected {id,name,value} with a data-* attribute".into());
            }
            let mut matches = self.live.mounted.values()
                .filter(|m| m.semantics.element_id.as_deref() == Some(id));
            let node = matches.next().ok_or_else(|| format!("Missing element id {id:?}"))?;
            if matches.next().is_some() {
                return Err(format!("Ambiguous element id {id:?}"));
            }
            let actual = node.semantics.data_attrs.as_deref().unwrap_or_default().iter()
                .find(|(key, _)| key == &name).map(|(_, value)| value.as_str());
            if actual != expected {
                return Err(format!("Element {id:?} attribute {name} expected {expected:?}, got {actual:?}"));
            }
            return pass();
        }
        if op == "assertFocused" && arg.is_null() {
            if self.scene.focused().is_some() {
                return Err("Expected no focused element".into());
            }
            return pass();
        }
        let section = match op {
            "inspect" | "assertFocused" | "assertValue" | "assertSemantics" => "semantics",
            "assertBounds" => "bounds",
            "assertStyle" => "style",
            "assertSelection" => "selection",
            _ => return Ok(None),
        };
        let role = if matches!(op, "inspect" | "assertFocused") && arg.is_object() {
            if arg.as_object().unwrap().len() != 2 {
                return Err("Expected a selector with label and role".into());
            }
            Some(arg["role"].as_str().filter(|s| !s.is_empty()).ok_or("Expected a nonempty target role")?)
        } else { None };
        let label = match op {
            "inspect" | "assertFocused" if role.is_none() => arg.as_str(),
            _ => arg["label"].as_str(),
        }
        .filter(|s| !s.is_empty())
        .ok_or("Expected a nonempty target label")?;
        // An aria-labelledby target may have the same name as its dialog.
        let role = role.or_else(|| arg.get("role").and_then(Json::as_str));
        // Computed style remains observable when visibility suppresses drawing.
        // Never make a hidden node eligible for action, focus or bounds queries.
        let info = if op=="assertStyle" && role.is_none()
            && self.inspect_in(label,None,false)?.is_none()
            && self.inspect_in(label,None,true)?.is_none() {
            let mut matches=self.live.mounted.iter().filter(|(k,m)|{
                !m.hidden && !m.ancestor_hidden
                    && self.live.specs[k.0].interaction[m.variant].6==Some(false)
                    && (m.label.as_deref()==Some(label)||self.text(m.handle)==Some(label))
            });
            let (_,m)=matches.next().ok_or_else(||format!("No styled element labelled {label}"))?;
            if matches.next().is_some(){return Err(format!("Ambiguous styled label {label}"))}
            let (visual,_)=self.scene.properties(m.handle).map_err(|e|format!("{e:?}"))?;
            json!({"style":self.visual_style(visual)})
        } else {self.inspect_element(label, role,matches!(op,"inspect"|"assertFocused"))?};
        let actual = &info[section];
        match op {
            "inspect" => return Ok(Some(info)),
            "assertFocused" => {
                if actual["focused"] != true {
                    return Err(format!("{label} does not have focus"));
                }
                return pass();
            }
            "assertValue" if !arg["value"].is_string() || !actual["value"].is_string() => {
                return Err("Expected a control with a string value".into());
            }
            "assertSelection" if actual.is_null() => {
                return Err(format!("{label} is not an editor"));
            }
            _ => {}
        }
        let tolerance = match (op, arg.get("tolerance")) {
            ("assertBounds", Some(n)) => n
                .as_f64()
                .filter(|n| *n >= 0.0)
                .ok_or("Expected a nonnegative logical pixel tolerance")?,
            _ => 0.51 / self.scale as f64,
        };
        let mut tested = false;
        for (field, expected) in arg.as_object().ok_or("Expected an assertion object")? {
            if field == "label" || (field == "role" && role.is_some() && op != "assertSemantics") || (op == "assertBounds" && field == "tolerance") {
                continue;
            }
            if op == "assertValue" && field != "value" {
                return Err(format!("Unexpected assertValue field {field}"));
            }
            let current = actual
                .get(field)
                .ok_or_else(|| format!("Unavailable {section} field {field} on {label}"))?;
            let matched = match (current, expected) {
                (Json::Number(a), Json::Number(b)) => {
                    let error = (a.as_f64().unwrap() - b.as_f64().unwrap()).abs();
                    let limit =
                        if section == "bounds" || matches!(field.as_str(), "width" | "height") {
                            tolerance
                        } else if matches!(field.as_str(), "fontSize" | "borderRadius") {
                            0.0001
                        } else {
                            0.0
                        };
                    error <= limit
                }
                (Json::String(a), Json::String(b))
                    if matches!(field.as_str(), "background" | "color") =>
                {
                    a.eq_ignore_ascii_case(b)
                }
                _ => current == expected,
            };
            if !matched {
                return Err(format!(
                    "{label} {field} mismatch: expected {expected}, got {current}"
                ));
            }
            tested = true;
        }
        if !tested {
            return Err(format!("{op} requires at least one field to check"));
        }
        pass()
    }
}
