use serde_json::{Value as Json, json};
use ui::{Edit, Input};
type Check<T> = Result<T, String>;

#[cfg(not(feature = "script"))]
struct Bridge {
    model: Model,
}

struct Preview {
    scene: Scene,
    live: Live,
    bridge: Bridge,
    scale: f32,
    now: u64,
    due: BTreeMap<usize, u64>,
}

impl Preview {
    fn new(opts: &Json) -> Check<Self> {
        let scale = opts["scale"].as_f64().unwrap_or(1.) as f32;
        let dim =
            |k: &str, d: u32| (opts[k].as_f64().unwrap_or(d as f64) * scale as f64).round() as u32;
        let scene = Scene::new(dim("width", SIZE.0), dim("height", SIZE.1), scale)
            .map_err(|e| format!("Invalid surface: {e:?}"))?;
        #[cfg(feature = "script")]
        let bridge = Bridge::start(SCRIPT, || {}).map_err(|e| e.to_string())?;
        #[cfg(not(feature = "script"))]
        let bridge = Bridge {
            model: Model::default(),
        };
        let mut p = Self {
            scene,
            scale,
            bridge,
            live: Live::new(),
            now: 0,
            due: BTreeMap::new(),
        };
        p.flush()?;
        if let Some(theme) = opts["theme"].as_str().filter(|s| *s != "system") {
            p.scene.set_appearance(if theme == "dark" {
                ui::Appearance::Dark
            } else {
                ui::Appearance::Light
            });
            p.flush()?;
            let Some(h) = p.live.listeners.iter().find_map(|(h, k)| {
                p.live.specs[k.0]
                    .switch
                    .filter(|(_, label)| *label == "dark")
                    .map(|_| *h)
            }) else {
                return Ok(p);
            };
            if matches!(p.scene.semantics(h), Some((_, Role::Switch(true)))) != (theme == "dark") {
                p.activate(h)?;
                // Settle the theme transition without firing application timers.
                p.scene
                    .tick(std::time::Instant::now() + std::time::Duration::from_secs(1));
                p.flush()?;
            }
        }
        Ok(p)
    }
    fn flush(&mut self) -> Check<()> {
        #[cfg(feature = "script")]
        {
            self.bridge
                .edits(&self.live, &self.scene)
                .map_err(|e| e.to_string())?;
            self.bridge.settle().map_err(|e| e.to_string())?;
            self.due.retain(|i, _| self.bridge.timers.contains_key(i));
            for (&i, &(ms, _)) in &self.bridge.timers {
                self.due.entry(i).or_insert(self.now + ms);
            }
        }
        self.live.sync(&mut self.scene, &self.bridge.model)?;
        self.scene
            .render()
            .map_err(|e| format!("Render failed: {e:?}"))?;
        Ok(())
    }
    fn activate(&mut self, h: Handle) -> Check<()> {
        {
            #[cfg(feature = "script")]
            self.bridge
                .input(&self.live, h)
                .map_err(|e| e.to_string())?;
            #[cfg(not(feature = "script"))]
            self.live.dispatch(&mut self.bridge.model, h, |_, _, _| {});
        }
        self.flush()
    }
    fn advance(&mut self, ms: u64) -> Check<()> {
        let end = self.now + ms;
        #[cfg(feature = "script")]
        {
            let mut ticks = 0;
            while let Some((&i, &time)) = self.due.iter().min_by_key(|(i, t)| (**t, **i)) {
                if time > end {
                    break;
                }
                ticks += 1;
                if ticks > 10000 {
                    return Err("Too many timer events in one step".into());
                }
                self.now = time;
                let (period, repeat) = self.bridge.timers[&i];
                if repeat {
                    self.due.insert(i, time + period);
                } else {
                    self.due.remove(&i);
                }
                self.bridge.tick(i).map_err(|e| e.to_string())?;
                self.flush()?;
            }
        }
        self.now = end;
        self.scene
            .tick(std::time::Instant::now() + std::time::Duration::from_millis(ms));
        self.flush()
    }
    fn text(&self, h: Handle) -> Option<&str> {
        match self.scene.properties(h).ok()?.0 {
            Visual::Text(s, ..) => Some(s),
            _ => None,
        }
    }
    fn elements(&self) -> Vec<Json> {
        let snapshot = self.scene.snapshot().expect("rendered scene");
        snapshot.views.into_iter().map(|v|{
            let h=v.draw.node;
            let key=self.live.mounted.iter().find(|(_,m)|m.handle==h);
            let [x,y,r,b]=v.draw.bounds.edges();
            let logical=|n:i32|n as f32/self.scale;
            let (label,role,checked,expanded,selected)=match &v.control{
                Some((label,role))=>{
                    let (name,state)=match role {
                        Role::TextInput=>("TextInput",None),Role::Button=>("Button",None),
                        Role::ScrollArea=>("ScrollArea",None),Role::Group=>("Group",None),Role::Label=>("Label",None),
                        Role::Switch(x)=>("Switch",Some(*x)),Role::Checkbox(x)=>("Checkbox",Some(*x)),
                        Role::Radio(x)=>("Radio",Some(*x)),Role::Select(_)=>("Select",None),Role::Option(_)=>("Option",None),
                    };
                    (Some(label.as_str()),Some(name),state,if let Role::Select(x)=role{Some(*x)}else{None},if let Role::Option(x)=role{Some(*x)}else{None})
                },
                None=>(self.text(h),None,None,None,None)
            };
            json!({"id":key.map(|(_,m)|m.instance),"template":key.map(|(k,_)|k.0),"key":key.map(|(k,_)|&k.1),
                "type":key.map(|(k,_)|{let t=&self.live.specs[k.0];if t.editor.is_some(){"input"}else if t.popup.is_some(){"dialog"}else if t.switch.is_some(){"switch"}else{TAGS[k.0]}}),"lang":key.and_then(|(k,_)|self.live.specs[k.0].language),"label":label,"text":self.text(h),"role":role,"value":v.value,"checked":checked,"expanded":expanded,"selected":selected,
                "focused":snapshot.focus==Some(h),"bounds":{"x":logical(x),"y":logical(y),"width":logical(r-x),"height":logical(b-y)}})
        }).collect()
    }
    fn find(&self, label: &str) -> Option<Handle> {
        let matches = |h| {
            self.scene.semantics(h).is_some_and(|(n, _)| n == label)
                || self.text(h) == Some(label)
                || self.scene.editor(h).is_some_and(|e| e.text() == label)
        };
        self.scene
            .display_list()
            .iter()
            .rev()
            .find(|d| matches(d.node))
            .map(|d| d.node)
    }
    fn step(&mut self, step: &Json) -> Check<Json> {
        let (op, arg) = step
            .as_object()
            .filter(|o| o.len() == 1)
            .and_then(|o| o.iter().next())
            .ok_or("Each step needs exactly one action")?;
        if op == "clickAt" {
            let point = arg
                .as_array()
                .filter(|p| p.len() == 2)
                .ok_or("Expected [x, y]")?;
            let coord = |i: usize| {
                point[i]
                    .as_f64()
                    .map(|n| (n * self.scale as f64).round() as i32)
                    .ok_or("Expected logical coordinate")
            };
            let (x, y) = (coord(0)?, coord(1)?);
            self.scene.dispatch(Input::Down(x, y));
            let action = self
                .scene
                .dispatch(Input::Up(x, y))
                .ok_or("No action at coordinates")?;
            self.activate(action)?;
            self.flush()?;
        } else if op == "assertStyle" {
            let label = arg["label"]
                .as_str()
                .ok_or("Expected a style target label")?;
            let h = self
                .live
                .mounted
                .iter()
                .find_map(|(_, m)| (m.label.as_deref() == Some(label)).then_some(m.handle))
                .ok_or("Style target not mounted")?;
            let bounds = self
                .scene
                .bounds(h)
                .ok()
                .flatten()
                .ok_or("Style target hidden")?;
            if arg.as_object().is_none_or(|o| o.len() != 2) {
                return Err("Specify label and one style assertion".into());
            }
            if let Some(width) = arg["width"].as_f64() {
                let [l, _, r, _] = bounds.edges();
                if ((r - l) as f64 - width * self.scale as f64).abs() > 0.51 {
                    return Err(format!("{label} width mismatch: expected {width}"));
                }
            } else if let Some(rgb) = arg["background"].as_str() {
                let (Visual::Panel(ui::Ink::Rgb(c), _), _) =
                    self.scene.properties(h).map_err(|e| format!("{e:?}"))?
                else {
                    return Err("Expected RGB panel".into());
                };
                if !rgb.eq_ignore_ascii_case(&format!("#{c:06x}")) {
                    return Err(format!("{label} background #{c:06x}, expected {rgb}"));
                }
            } else {
                if let Some(rgb) = arg["color"].as_str() {
                    let (Visual::Text(_, _, _, ui::Ink::Rgb(c)), _) =
                        self.scene.properties(h).map_err(|e| format!("{e:?}"))?
                    else {
                        return Err("Expected RGB text".into());
                    };
                    if !rgb.eq_ignore_ascii_case(&format!("#{c:06x}")) {
                        return Err(format!("{label} color #{c:06x}, expected {rgb}"));
                    }
                } else {
                    return Err("Expected width, color or background".into());
                }
            }
        } else if op == "advanceMs" {
            self.advance(
                arg.as_u64()
                    .filter(|n| *n <= 3600000)
                    .ok_or("Expected 0..3600000 ms")?,
            )?;
        } else {
            let s = arg
                .as_str()
                .filter(|v| !v.is_empty())
                .ok_or("Expected nonempty text")?;
            match op.as_str() {
                "screenshot" => {
                    self.scene
                        .save(s)
                        .map_err(|e| format!("Cannot save {s}: {e:?}"))?;
                }
                "assertVisible" => {
                    self.find(s)
                        .ok_or_else(|| format!("No visible element labelled {s}"))?;
                }
                "assertHidden" => {
                    if self.find(s).is_some() {
                        return Err(format!("Still visible: {s}"));
                    }
                }
                "hover" | "press" | "release" | "assertDisabled" => {
                    let h = self
                        .scene
                        .display_list()
                        .iter()
                        .find(|d| {
                            self.scene
                                .semantics(d.node)
                                .is_some_and(|(name, _)| name == s)
                        })
                        .ok_or("Expected visible control label")?
                        .node;
                    let [l, t, r, b] = self
                        .scene
                        .bounds(h)
                        .ok()
                        .flatten()
                        .ok_or("Missing bounds")?
                        .edges();
                    let (x, y) = ((l + r) / 2, (t + b) / 2);
                    match op.as_str() {
                        "hover" => self.scene.pointer_move(x, y),
                        "press" => {
                            self.scene.dispatch(Input::Down(x, y));
                        }
                        "release" => {
                            if let Some(action) = self.scene.dispatch(Input::Up(x, y)) {
                                self.activate(action)?;
                            }
                        }
                        _ => {
                            if !self.scene.control_state(h).is_ok_and(|c| c.disabled) {
                                return Err(format!("{s} is enabled"));
                            }
                        }
                    }
                    self.flush()?;
                }
                "click" => {
                    let mut h = self
                        .find(s)
                        .ok_or_else(|| format!("No visible element labelled {s}"))?;
                    if self.scene.semantics(h).is_none() {
                        let [l, t, r, b] = self
                            .scene
                            .bounds(h)
                            .ok()
                            .flatten()
                            .ok_or("Missing bounds")?
                            .edges();
                        h = self
                            .scene
                            .hit_test((l + r) / 2, (t + b) / 2)
                            .ok_or("Element is not actionable")?;
                    }
                    let action = self
                        .scene
                        .dispatch(Input::Click(h))
                        .ok_or("Element is outside the active scope")?;
                    self.activate(action)?;
                }
                "key" => {
                    let editing = self
                        .scene
                        .focused()
                        .and_then(|h| self.scene.editor(h))
                        .is_some();
                    let h = match s {
                        "Tab" => self.scene.dispatch(Input::Tab(false)),
                        "Escape" => {
                            self.scene.dismiss();
                            None
                        }
                        "Enter" | "Space" if !editing => self.scene.dispatch(Input::Activate),
                        _ if editing => {
                            let edit = match s {
                                "ArrowLeft" => Edit::Left(false),
                                "ArrowRight" => Edit::Right(false),
                                "Backspace" => Edit::Backspace,
                                "Space" => Edit::Commit(" ".into()),
                                v if v.chars().count() == 1 => Edit::Commit(v.into()),
                                _ => return Err(format!("Unsupported editor key {s}")),
                            };
                            self.scene.edit(edit);
                            #[cfg(feature = "script")]
                            self.bridge
                                .edits(&self.live, &self.scene)
                                .map_err(|e| e.to_string())?;
                            None
                        }
                        _ => return Err(format!("Unsupported key {s}")),
                    };
                    if let Some(h) = h {
                        self.activate(h)?
                    } else {
                        self.flush()?
                    }
                }
                _ => return Err(format!("Unknown action {op}")),
            }
        }
        Ok(json!({"action":op,"ok":true}))
    }
}
fn execute() -> Check<Json> {
    let opts: Json = serde_json::from_str(&std::env::args().nth(1).ok_or("Expected options")?)
        .map_err(|e| e.to_string())?;
    let mut app = Preview::new(&opts)?;
    let (w, h) = (app.scene.logical_size()[0], app.scene.logical_size()[1]);
    match opts["command"].as_str() {
        Some("tree") => {
            Ok(json!({"width":w,"height":h,"scale":app.scale,"elements":app.elements()}))
        }
        Some("render") => {
            let path = opts["output"].as_str().ok_or("Expected output")?;
            app.scene
                .save(path)
                .map_err(|e| format!("Cannot save {path}: {e:?}"))?;
            let [width, height] = app.scene.snapshot().unwrap().size;
            Ok(json!({"path":path,"width":width,"height":height}))
        }
        Some("test") => {
            let src = std::fs::read(opts["scenario"].as_str().ok_or("Expected scenario")?)
                .map_err(|e| e.to_string())?;
            let steps: Vec<Json> = serde_json::from_slice(&src).map_err(|e| e.to_string())?;
            if steps.is_empty() {
                return Err("Expected a nonempty scenario array".into());
            }
            let mut results = vec![];
            for (i, step) in steps.iter().enumerate() {
                results.push(
                    app.step(step)
                        .map_err(|e| format!("Step {} {step}: {e}", i + 1))?,
                );
            }
            Ok(json!({"steps":results}))
        }
        _ => Err("Unknown preview operation".into()),
    }
}
fn main() {
    match execute() {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
