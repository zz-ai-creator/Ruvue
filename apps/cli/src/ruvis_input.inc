// Per-run state. The automation host never reads or writes the desktop clipboard.
struct ScenarioInput {
    keys: std::collections::BTreeSet<String>,
    suppressed_contacts: std::collections::BTreeMap<u64,ui::PointerDevice>,
    clipboard: String,
    origin: std::time::Instant,
}
impl Default for ScenarioInput {
    fn default() -> Self {
        Self {
            keys: Default::default(),
            suppressed_contacts: Default::default(),
            clipboard: String::new(),
            origin: std::time::Instant::now(),
        }
    }
}
impl ScenarioInput {
    fn held(&self, name: &str) -> bool {
        self.keys.iter().any(|k| k.split('+').any(|m| m == name))
    }
    fn modifiers(&self) -> [bool;4] {
        ["Shift","Control","Alt","Meta"].map(|name| self.held(name))
    }
}
impl Preview {
    fn dispatch_activation(&mut self, action: Input, flags: [bool;4]) -> Option<Handle> {
        if !ui::CAPABILITIES.iter().any(|&(k,v)|k=="activation-modifiers" && v>=1) {
            return self.scene.dispatch(action);
        }
        let mut m=self.scene.activation_modifiers();
        [m.shift,m.ctrl,m.alt,m.meta]=flags;
        self.scene.dispatch_with_modifiers(action,m)
    }
    fn input_step(&mut self, op: &str, arg: &Json) -> Check<bool> {
        let text = || arg.as_str().ok_or_else(|| format!("{op} expects a string"));
        match op {
            "click" if arg.is_object() => {
                let data=arg.as_object().unwrap();
                if data.keys().any(|k|!matches!(k.as_str(),"label"|"shift"|"ctrl"|"alt"|"meta")) {
                    return Err("Unexpected click field".into())
                }
                if !ui::CAPABILITIES.iter().any(|&(k,v)|k=="activation-modifiers" && v>=1) {
                    return Err("Click modifiers require Ruvis activation-modifiers 1".into())
                }
                let mut flags=self.input.modifiers();
                for (slot,key) in flags.iter_mut().zip(["shift","ctrl","alt","meta"]) {
                    if let Some(value)=data.get(key){*slot=value.as_bool().ok_or("Expected boolean modifier")?}
                }
                let h=self.find(arg["label"].as_str().ok_or("Expected click label")?).ok_or("Missing click target")?;
                let action=self.dispatch_activation(Input::Click(h),flags).ok_or("Not actionable")?;
                self.activate(action)?;
                return Ok(true)
            }
            "keyEdge" => {
                let data=arg.as_object().ok_or("Expected a keyboard edge")?;
                let flag=|name:&str| match data.get(name) {
                    None=>Ok(false),Some(v)=>v.as_bool().ok_or("Expected boolean modifier")
                };
                if data.keys().any(|k|!matches!(k.as_str(),"key"|"code"|"pressed"|"shift"|"ctrl"|"alt"|"meta"|"repeat")){return Err("Unexpected keyboard field".into())}
                let edge=ui::KeyInput {
                    key:arg["key"].as_str().filter(|s|!s.is_empty()).ok_or("Expected key")?.into(),
                    pressed:arg["pressed"].as_bool().ok_or("Expected pressed")?,
                    repeat:flag("repeat")?,shift:flag("shift")?,ctrl:flag("ctrl")?,alt:flag("alt")?,meta:flag("meta")?
                };
                if edge.repeat && !edge.pressed{return Err("Only presses repeat".into())}
                let code=data.get("code").map(|v|v.as_str().ok_or("Expected physical code")).transpose()?;
                self.scene.route_physical_key(&edge,code);
            }
            "key" | "keyDown" | "keyUp" => self.input_key(op, text()?)?,
            "focus" => {
                let label = text()?;
                let h = self
                    .scene
                    .display_list()
                    .iter()
                    .map(|d| d.node)
                    .find(|&h| {
                        self.scene
                            .semantics(h)
                            .is_some_and(|(name, role)| name == label && match role {
                                Role::ListItem => self.live.mounted.values().any(|m| m.handle == h && m.semantics.index.is_some()),
                                Role::Label | Role::Image | Role::Alert | Role::Group | Role::Navigation | Role::List => false,
                                _ => true,
                            })
                    })
                    .ok_or_else(|| format!("No visible control labelled {label}"))?;
                self.scene.dispatch(Input::Focus(h));
                if self.scene.focused() != Some(h) {
                    return Err(format!("Cannot focus {label}"));
                }
            }
            "blur" if arg == true => {
                self.input.keys.clear();
                self.input.suppressed_contacts.clear();
                self.scene.dispatch(Input::Blur);
            }
            "blur" => return Err("Expected true for blur".into()),
            "type" => {
                let value = text()?;
                if value.is_empty() {
                    return Err("Expected nonempty text".into());
                }
                self.editor_command(Edit::Type(value.to_owned()))?;
            }
            "select" => {
                let range = arg
                    .as_array()
                    .filter(|a| a.len() == 2)
                    .ok_or("Expected [start,end]")?;
                let text = self.current_editor()?.text();
                let offset = |i: usize| {
                    let index = range[i]
                        .as_u64()
                        .filter(|n| *n <= 10000)
                        .ok_or("Expected selection index in 0..10000")?;
                    text.char_indices()
                        .map(|(offset, _)| offset)
                        .chain(std::iter::once(text.len()))
                        .nth(index as usize)
                        .ok_or("Selection outside the editor")
                };
                let (start, end) = (offset(0)?, offset(1)?);
                // Collapse the current text to its logical start, then let the
                // native editor enforce grapheme boundaries in either direction.
                self.editor_command(Edit::All)?;
                self.editor_command(Edit::Left(false))?;
                for (target, extend) in [(start, false), (end, true)] {
                    let mut at = self.current_editor()?.position();
                    while at != target {
                        self.editor_command(if at < target {
                            Edit::Right(extend)
                        } else {
                            Edit::Left(extend)
                        })?;
                        let next = self.current_editor()?.position();
                        if at == next || !(at.min(target)..=at.max(target)).contains(&next) {
                            return Err("Selection splits a grapheme cluster".into());
                        }
                        at = next;
                    }
                }
            }
            "clipboard" => self.input.clipboard = text()?.to_owned(),
            "assertClipboard" => {
                if self.input.clipboard != text()? {
                    return Err("Clipboard text mismatch".into());
                }
                return Ok(true);
            }
            "ime" => {
                let command = arg
                    .as_object()
                    .filter(|o| o.len() == 1)
                    .ok_or("Expected one IME command")?;
                let edit = if let Some(s) = command.get("preedit").and_then(Json::as_str) {
                    if s.is_empty()
                        || s.chars()
                            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
                    {
                        return Err("Invalid preedit text".into());
                    }
                    Edit::Preedit(s.into(), None)
                } else if let Some(s) = command
                    .get("commit")
                    .and_then(Json::as_str)
                    .filter(|s| !s.is_empty())
                {
                    Edit::Commit(s.into())
                } else if arg["cancel"] == true {
                    Edit::Cancel
                } else {
                    return Err("Expected IME preedit, commit or cancel".into());
                };
                // Only explicit cancellation may remove the original selection.
                // Escape and native focus changes retain ordinary cancellation.
                if matches!(edit, Edit::Cancel) {
                    let handled = /* @ime_cancel */ self.scene.edit(Edit::Cancel);
                    if !handled {
                        return Err("Expected a focused editor".into());
                    }
                } else {
                    self.editor_command(edit)?;
                }
            }
            "assertComposition" => {
                let editor = self.current_editor()?;
                let display = editor.composing().then(|| editor.display_text());
                if json!(display) != *arg {
                    return Err(format!("Composition mismatch, got {display:?}"));
                }
                return Ok(true);
            }
            "assertScrollBoundary" => {
                let label=arg["label"].as_str().ok_or("Expected scroll container label")?;
                let h=self.inspect_target(label,None)?;
                let expected:[f64;2]=serde_json::from_value(arg["delta"].clone()).map_err(|_|"Expected [x,y] logical deltas")?;
                let sample:Option<[f64;2]>=None /* @scroll_boundary */;
                let actual=sample.ok_or("Scroll feedback requires scroll-chain-axes=1")?;
                if actual!=expected{return Err(format!("{label} boundary: expected {expected:?}, got {actual:?}"))}
                return Ok(true)
            }
            "wheel" => {
                let fields = arg
                    .as_object()
                    .filter(|o| {
                        o.keys()
                            .all(|s| matches!(s.as_str(), "at" | "deltaX" | "deltaY" | "deltaMode" | "shiftKey" | "ctrlKey" | "altKey" | "metaKey"))
                    })
                    .ok_or("Expected at and wheel deltas")?;
                let (x, y) = self.input_point(&arg["at"])?;
                let dy = arg["deltaY"].as_f64().ok_or("Expected numeric deltaY")?;
                let dx = if let Some(n) = fields.get("deltaX") {
                    n.as_f64().ok_or("Expected numeric deltaX")?
                } else {
                    0.
                };
                let lines=match fields.get("deltaMode").map(Json::as_u64) {
                    None | Some(Some(0))=>false,
                    Some(Some(1))=>true,
                    _=>return Err("Expected wheel deltaMode 0 (pixel) or 1 (line)".into()),
                };
                let flag=|name:&str,key:&str| fields.get(name).map_or_else(
                    ||Ok(self.input.held(key)),
                    |v|v.as_bool().ok_or("Expected boolean wheel modifier")
                );
                let keys=[flag("shiftKey","Shift")?,flag("ctrlKey","Control")?,flag("altKey","Alt")?,flag("metaKey","Meta")?];
                let preview:Option<bool>=None /* @wheel_preview */;
                if preview.is_none() && ["shiftKey","ctrlKey","altKey","metaKey"].iter().any(|k|fields.contains_key(*k)){
                    return Err("Wheel modifiers require raw-input revision 1".into())
                }
                let prevented=preview.unwrap_or(false);
                if !prevented {
                    // Match the Ruvis desktop line step. CSS pixel deltas are
                    // already logical here and must not be scaled a second time.
                    let step=if lines {36.}else{1.};
                    self.scene.wheel_xy(x,y,dx*step,dy*step);
                }
            }
            "contact" => {
                let (x,y)=self.input_point(&arg["point"])?;
                let device=match arg["device"].as_str(){
                    Some("touch")=>ui::PointerDevice::Touch,
                    Some("pen")=>ui::PointerDevice::Pen,
                    Some("mouse")=>ui::PointerDevice::Mouse,
                    _=>return Err("Expected touch, pen or mouse".into()),
                };
                let phase=match arg["phase"].as_str(){
                    Some("start")=>ui::PointerPhase::Start,
                    Some("move")=>ui::PointerPhase::Move,
                    Some("end")=>ui::PointerPhase::End,
                    Some("cancel")=>ui::PointerPhase::Cancel,
                    _=>return Err("Unknown contact phase".into()),
                };
                let pressure=if arg["pressure"].is_null(){None}else{Some(arg["pressure"].as_f64().ok_or("Expected numeric pressure")? as f32)};
                let id=arg["id"].as_u64().ok_or("Expected contact id")?;
                if pressure.is_some_and(|p| !(0.0..=1.0).contains(&p)) {
                    return Err("Invalid contact pressure".into());
                }
                let suppressed=self.input.suppressed_contacts.get(&id).copied();
                let active=self.scene.contact(id).map(|c|c.device);
                let start=phase==ui::PointerPhase::Start;
                let terminal=matches!(phase,ui::PointerPhase::End|ui::PointerPhase::Cancel);
                if suppressed.or(active)!=if start {None} else {Some(device)} {
                    return Err("Invalid contact sequence".into());
                }
                let sample=ui::Contact{id,device,phase,position:[x.into(),y.into()],pressure,tilt:None};
                let prevented=false /* @contact_preview */;
                // A canceled start still has a DOM stream, but no native contact to move or end.
                if suppressed.is_some() {
                    if terminal { self.input.suppressed_contacts.remove(&id); }
                } else if prevented {
                    if start {
                        self.input.suppressed_contacts.insert(id,device);
                    } else if terminal {
                        self.scene.dispatch_contact(ui::Contact{phase:ui::PointerPhase::Cancel,..sample})
                            .map_err(|e|format!("Cancel contact: {e:?}"))?;
                    }
                } else if let Some(h)=self.scene.dispatch_contact(sample).map_err(|e|format!("Contact: {e:?}"))?
                    && self.scene.editor(h).is_none()
                {
                    self.activate(h)?;
                }
            }
            "dragOverText" | "dropText" => {
                let (x,y)=self.input_point(&arg["point"])?;
                let text=arg["text"].as_str().ok_or("Expected drop text")?;
                let offer=ui::DragOffer::new(ui::Transfer::Text(text.into()),None).map_err(|e|format!("Offer: {e:?}"))?;
                if !(if op=="dragOverText"{self.scene.drag_over(&offer,[x,y])}else{self.scene.drop_offer(&offer,[x,y])}){return Err("Drop refused".into())}
            }
            "contextMenu" => {
                let (x, y) = self.input_point(arg)?;
                self.aux_click(x,y,2)?;
            }
            "auxClick" => {
                let point = arg.get("point").ok_or("Expected auxClick.point")?;
                let (x, y) = self.input_point(point)?;
                let button = match arg.get("button").and_then(|v| v.as_i64()) {
                    Some(1) => 1i16,
                    Some(2) => 2i16,
                    _ => return Err("Expected middle (1) or secondary (2) button".into()),
                };
                self.aux_click(x,y,button)?;
            }
            "pointerMove" | "pointerDown" | "pointerUp" | "clickAt" | "doubleClick" => {
                let (x, y) = self.input_point(arg)?;
                match op {
                    "pointerMove" => self.move_pointer(x, y),
                    "pointerDown" => self.press_pointer(x, y),
                    "pointerUp" => self.release_pointer(x, y, false)?,
                    _ => {
                        for _ in 0..if op == "doubleClick" { 2 } else { 1 } {
                            self.press_pointer(x, y);
                            self.flush()?;
                            self.release_pointer(x, y, true)?;
                        }
                    }
                }
            }
            "drag" => {
                let path = arg
                    .as_array()
                    .filter(|p| (2..=4096).contains(&p.len()))
                    .ok_or("Expected a drag path of 2..4096 points")?
                    .iter()
                    .map(|p| self.input_point(p))
                    .collect::<Check<Vec<_>>>()?;
                let (x, y) = path[0];
                self.press_pointer(x, y);
                self.flush()?;
                for &(x, y) in &path[1..] {
                    self.move_pointer(x, y);
                    self.flush()?;
                }
                let (x, y) = path[path.len() - 1];
                self.release_pointer(x, y, false)?;
            }
            _ => return Ok(false),
        }
        self.flush()?;
        Ok(true)
    }
    fn input_point(&self, arg: &Json) -> Check<(i32, i32)> {
        let point = arg
            .as_array()
            .filter(|a| a.len() == 2)
            .ok_or("Expected [x,y]")?;
        let coordinate = |i: usize| {
            point[i]
                .as_f64()
                .map(|v| (v * f64::from(self.scale)).round())
                .filter(|v| (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(v))
                .map(|v| v as i32)
                .ok_or("Invalid logical coordinate")
        };
        Ok((coordinate(0)?, coordinate(1)?))
    }
    fn aux_click(&mut self, _x:i32, _y:i32, _button:i16) -> Check<()> {
        Err("auxClick requires raw-input revision 1".into())
    }
    fn move_pointer(&mut self, x: i32, y: i32) {
        // @drag_modifiers
        self.scene.pointer_move(x, y);
        if self.scene.captured().is_some() && self.scene.captured()==self.scene.focused() && self.current_editor().is_ok() {
            self.scene.place_caret_at(x, y, true);
        }
    }
    fn press_pointer(&mut self, x: i32, y: i32) {
        // @drag_modifiers
        self.scene.dispatch_at(
            Input::Down(x, y),
            self.input.origin + std::time::Duration::from_millis(self.now),
        );
    }
    fn release_pointer(&mut self, x: i32, y: i32, require_action: bool) -> Check<()> {
        // @drag_modifiers
        let time = self.input.origin + std::time::Duration::from_millis(self.now);
        if let Some(h) = self.scene.dispatch_at(Input::Up(x, y), time) {
            self.activate(h)?;
        } else if require_action {
            return Err("No action at coordinates".into());
        }
        Ok(())
    }
    fn current_editor(&self) -> Check<&ui::Editor> {
        self.scene
            .focused()
            .and_then(|h| self.scene.editor(h))
            .ok_or_else(|| "Expected a focused editor".into())
    }
    fn editor_command(&mut self, command: Edit) -> Check<()> {
        self.scene
            .edit(command)
            .then_some(())
            .ok_or_else(|| "Expected a focused editor".into())
    }

    // Mirror desktop routing: the focused control can consume either phase.
    // Built-in shortcuts, editing and activation run only on unconsumed presses.
    fn route_key(&mut self, event: &ui::KeyInput) -> Check<bool> {
        if self.current_editor().is_ok_and(ui::Editor::composing) {
            // Preview exactly once. IME ownership survives changes made by the listener.
            let owner = self.scene.focused();
            let allow_cancel = /* @composing_key_decision */ !self.scene.route_key(event);
            if allow_cancel
                && event.pressed
                && event.key == "Escape"
                && self.scene.focused() == owner
                && self.current_editor().is_ok_and(ui::Editor::composing)
            {
                self.editor_command(Edit::Cancel)?;
            }
            return Ok(true);
        }
        if self.scene.route_key(event) {
            return Ok(true);
        }
        if let Some(activate) = self.scene.button_key(event) {
            if activate && let Some(h) = self.dispatch_activation(Input::Activate,[event.shift,event.ctrl,event.alt,event.meta]) {
                self.activate(h)?;
            }
            return Ok(true);
        }
        Ok(false)
    }
    fn input_key(&mut self, op: &str, chord: &str) -> Check<()> {
        let (prefix, key) = if chord == "+" {
            ("", chord)
        } else {
            chord.rsplit_once('+').unwrap_or(("", chord))
        };
        if key.is_empty() || chord.starts_with('+') && chord != "+" {
            return Err("Empty key or modifier".into());
        }
        let pressed = op != "keyUp";
        if !pressed && !self.input.keys.remove(chord) {
            return Err(format!("Key not held: {chord}"));
        }
        if pressed
            && self
                .input
                .keys
                .iter()
                .any(|held| held == chord || held.rsplit('+').next() == Some(key))
        {
            return Err(format!("Key already held: {key}"));
        }
        let is_modifier = |s: &str| matches!(s, "Shift" | "Control" | "Meta" | "Alt");
        let mut modifiers = std::collections::BTreeSet::new();
        if !prefix.is_empty() {
            for token in prefix.split('+') {
                if !is_modifier(token) || !modifiers.insert(token) {
                    return Err(format!("Unsupported or repeated modifier: {token}"));
                }
            }
        }
        if is_modifier(key) && (op == "key" || !prefix.is_empty()) {
            return Err("Use keyDown or keyUp for individual modifiers".into());
        }
        let held = |name: &str| {
            modifiers.contains(name)
                || (pressed && key == name)
                || self.input.held(name)
        };
        let mut event = ui::KeyInput {
            key: if held("Shift") && key.chars().count() == 1 {
                key.to_ascii_uppercase()
            } else {
                key.into()
            },
            pressed,
            repeat: false,
            shift: held("Shift"),
            ctrl: held("Control"),
            meta: held("Meta"),
            alt: held("Alt"),
        };
        let consumed = self.route_key(&event)?;
        if !pressed {
            return Ok(());
        }
        if !consumed && !is_modifier(key) {
            if event.alt || event.ctrl && event.meta {
                return Err(format!("Unbound key combination: {chord}"));
            }
            if event.ctrl || event.meta {
                self.shortcut(key, event.shift)?;
            } else {
                self.press_key(key, event.shift)?;
            }
        }
        if op == "keyDown" {
            self.input.keys.insert(chord.to_owned());
        } else {
            // Commit press defaults and listener focus before routing the release.
            self.flush()?;
            event.pressed = false;
            self.route_key(&event)?;
        }
        Ok(())
    }
    fn shortcut(&mut self, key: &str, shift: bool) -> Check<()> {
        let name = key.to_ascii_lowercase();
        let target = self.scene.focused().unwrap_or(self.scene.root());
        if self
            .scene
            .gesture(target, ui::Gesture::Shortcut(name.clone(), shift))
        {
            return Ok(());
        }
        if !matches!(name.as_str(), "a" | "c" | "v" | "x" | "y" | "z") || (shift && name != "z") {
            return Err(format!("Unsupported shortcut: {key}"));
        }
        let editor = self.current_editor()?;
        if editor.composing() {
            return Ok(());
        }
        // @clipboard_command
        let edit = match name.as_str() {
            "x" | "v" if editor.is_read_only() => return Ok(()),
            "a" => Edit::All,
            "z" if !shift => Edit::Undo,
            "z" | "y" => Edit::Redo,
            "c" | "x" => {
                if editor.is_password() || editor.selected().is_empty() {
                    return Ok(());
                }
                self.input.clipboard = editor.selected().to_owned();
                if name == "c" {
                    return Ok(());
                }
                Edit::Cut
            }
            "v" => Edit::Paste(self.input.clipboard.clone()),
            _ => return Err(format!("Unsupported shortcut: {key}")),
        };
        self.editor_command(edit)
    }
    fn press_key(&mut self, key: &str, shift: bool) -> Check<()> {
        use ui::ScrollKey;
        if key.chars().count() != 1
            && !matches!(
                key,
                "ArrowUp"
                    | "ArrowDown"
                    | "ArrowLeft"
                    | "ArrowRight"
                    | "Home"
                    | "End"
                    | "PageUp"
                    | "PageDown"
                    | "Enter"
                    | "Tab"
                    | "Space"
                    | "Escape"
                    | "Backspace"
                    | "Delete"
            )
        {
            return Err(format!("Unsupported key: {key}"));
        }
        if let Some(h) = self
            .scene
            .focused()
            .filter(|h| self.scene.scroll_range(*h).is_some())
        {
            let scroll = match key {
                "ArrowUp" => Some(ScrollKey::Line(-1)),
                "ArrowDown" => Some(ScrollKey::Line(1)),
                "PageUp" => Some(ScrollKey::Page(-1)),
                "PageDown" => Some(ScrollKey::Page(1)),
                "Home" => Some(ScrollKey::Start),
                "End" => Some(ScrollKey::End),
                _ => None,
            };
            if let Some(cmd) = scroll {
                self.scene.scroll_key(h, cmd);
                return Ok(());
            }
        }
        let editing = self.current_editor().ok();
        if editing.is_some_and(ui::Editor::composing) {
            if key == "Escape" {
                self.editor_command(Edit::Cancel)?;
            }
            return Ok(());
        }
        let event = match key {
            "Tab" => Input::Tab(shift),
            "Escape" => Input::Cancel,
            _ if editing.is_some() => {
                let multi = editing.is_some_and(ui::Editor::is_multiline);
                return self.editor_command(match key {
                    "ArrowLeft" => Edit::Left(shift),
                    "ArrowRight" => Edit::Right(shift),
                    // Scroll requests have already been routed. An unhandled
                    // page key is valid and does not edit a text field.
                    "PageUp" | "PageDown" => return Ok(()),
                    "ArrowUp" if multi => Edit::Up(shift),
                    "ArrowDown" if multi => Edit::Down(shift),
                    "Enter" if multi => Edit::Type("\n".into()),
                    // Single-line readonly fields collapse either vertical arrow
                    // to the start. Shift extends the selection in both modes.
                    "ArrowUp" => Edit::Home(shift),
                    "ArrowDown" if !shift && editing.is_some_and(ui::Editor::is_read_only) => Edit::Home(false),
                    "ArrowDown" => Edit::End(shift),
                    "Enter" => return Ok(()),
                    "Home" => Edit::Home(shift),
                    "End" => Edit::End(shift),
                    "Backspace" => Edit::Backspace,
                    "Delete" => Edit::Delete,
                    "Space" => Edit::Type(" ".into()),
                    s if s.chars().count() == 1 => Edit::Type(if shift {
                        s.to_ascii_uppercase()
                    } else {
                        s.to_owned()
                    }),
                    _ => return Err(format!("Unsupported editor key {key}")),
                });
            }
            "Enter" | "Space" => Input::Activate,
            "ArrowUp" | "ArrowDown" if self.scene.active_popup().is_some() => {
                Input::Tab(key == "ArrowUp")
            }
            // Unbound arrows do not alter closed controls on the desktop.
            "Home" | "End" | "PageUp" | "PageDown" | "Backspace" | "Delete" | "ArrowLeft"
            | "ArrowRight" | "ArrowDown" | "ArrowUp" => return Ok(()),
            // Printable keys have already reached keydown listeners. Only editors insert text.
            s if s.chars().count()==1 => return Ok(()),
            _ => return Err(format!("Unsupported key {key}")),
        };
        if let Some(h) = /* @key_default */ self.scene.dispatch(event) {
            self.activate(h)?;
        }
        Ok(())
    }
}
