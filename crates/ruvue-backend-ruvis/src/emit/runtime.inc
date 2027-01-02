type ViewTable<T> = &'static [T];
// Static tables yield references. An immutable RVUI class range expands
// compact predicates by value. Keep the same class order for both readers.
fn query_class_entry<'a>(entry:impl std::borrow::Borrow<(&'a str,usize,usize)>)->(&'a str,usize,usize) {
    *entry.borrow()
}
use ruvis::ui::{self, Change, Handle, Role, Scene, Visual, taffy::prelude::*};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const _: () = assert!(ui::CONTRACT_VERSION == 1);
// @client_bounds
type Row = BTreeMap<String, String>;
type ListRows = Vec<Row>;
#[derive(Default)]
struct Model {
    revisions: BTreeMap<String,u64>,
    changes: std::cell::RefCell<RowChanges>,
    // @native_drafts
    // @surface_model
    fields: Row,
    lists: BTreeMap<String, ListRows>,
    empty_rows: ListRows,
    nested_lists: BTreeMap<String, BTreeMap<String, ListRows>>,
    switches: usize,
}
impl Model {
    fn set_scalar(&mut self, name: &'static str, value: String) {
        if let Some(current) = self.fields.get_mut(name) {
            if current == &value {return;}
            *current = value;
        } else {
            self.fields.insert(name.to_owned(), value);
        }
        // Template names outlive the model. The fixed planner merges overlapping
        // ranges, including multiple edits of the same field in one transaction.
        self.changes.get_mut().scalars.push(name);
    }
    fn rows(&self, name: &str, parent: Option<&Row>) -> Result<&ListRows, String> {
        if let Some(groups) = self.nested_lists.get(name) {
            let key = parent.and_then(|p| p.get("rvKey")).ok_or("Missing list parent")?;
            Ok(groups.get(key).unwrap_or(&self.empty_rows))
        } else {
            self.lists.get(name).ok_or_else(|| format!("Missing list {name}"))
        }
    }
}
#[derive(PartialEq)]
enum Extras {
    Panel(
        ui::Decoration,
        [bool; 2],
        [bool; 2],
        Option<[ui::Ink; 4]>,
        ViewTable<ui::Shadow>,
        bool,
    ),
    Text(ui::TextStyle, [bool; 2], Option<ui::Ink>, Option<[ui::Ink; 4]>, [f32; 4]),
}
mod transform_values {
// @transform_values
}
fn inline_transform(mut s:&str)->Option<Vec<CssOp>> {
    let mut ops=Vec::new();
    if s.eq_ignore_ascii_case("none"){return Some(ops)}
    while !s.is_empty() {
        let (name,tail)=s.split_once('(')?;
        let (args,rest)=tail.split_once(')')?;
        let length=|v:&str|{
            if let Some(x)=v.strip_suffix("px"){Some([transform_values::finite(x)?,0.])}
            else if let Some(x)=v.strip_suffix('%'){Some([0.,transform_values::finite(x)?/100.])}
            else {(transform_values::finite(v)?==0.).then_some([0.;2])}
        };
        ops.push(transform_values::parse(&name.to_ascii_lowercase(),&args.split(',').map(str::trim).collect::<Vec<_>>(),|v| length(v).map(|[x,y]|[x,y,0.,0.]))?);
        s=rest.trim_start();
    }
    Some(ops)
}
// Both template bindings and validated development overlays commit resolved
// layout values. Keep the renderer in charge of measurement and damage.
fn restore_focus(scene:&mut Scene,focused:Option<Handle>){
    if scene.focused()!=focused {
        if let Some(handle)=focused {let _=scene.focus_preserving_modality(handle);}
        else if let Some(handle)=scene.focused(){let _=scene.blur_if_focused(handle);}
    }
}
fn queue_layout(changes:&mut Vec<Change>,handle:Handle,layout:Style,current:Option<&Style>)->bool {
    if current==Some(&layout){return false;}
    changes.push(Change::Layout(handle,Box::new(layout)));
    true
}

#[allow(dead_code)]
mod inline_properties {
// @inline_properties
}
mod relative_gradient {
// @relative_parser
}
// Resolved units at the host boundary. CssScalar::Percent(50) resolves
// to Fraction(0.5). Keep percentages relative until native layout.
#[derive(Clone, Copy, Debug, PartialEq)]
enum UsedScalar {
    Px(f32),
    Fraction(f32),
    Number(f32),
}
impl UsedScalar {
    fn dimension(n:f32,percent:bool)->Self {
        if percent { Self::Fraction(n) } else { Self::Px(n) }
    }
    fn length(self)->[f32;2] {
        match self {
            Self::Px(n)=>[n,0.],
            Self::Fraction(n)=>[0.,n],
            Self::Number(_)=>unreachable!("unitless ratio used as a length"),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
enum Inline {
    Transform(Vec<CssOp>),
    Durations(Vec<u64>),
    BackgroundImage(Option<String>),
    Measure(&'static str, UsedScalar),
    Variable(usize, CssScalar),
    Hidden,
    AutoSize(&'static str),
    Paint(&'static str, u32, bool),
}
use ruvue_runtime::images::css_url as background_url;
impl Inline {
    fn computed(name:&str, value:CssScalar)->Result<Self,String>{
        let key=CSS_MEASURES.iter().copied().find(|k|*k==name)
            .ok_or_else(||format!("Invalid CSS measure target {name}"))?;
        use inline_properties::ValueKind;
        let property=inline_properties::inline_property(key).ok_or("Missing measure property")?;
        let signed=match property.kind {
            ValueKind::SignedLength=>true,
            ValueKind::Length=>false,
            ValueKind::Ratio=>return Ok(Self::Measure(key,UsedScalar::Number(match value {
                CssScalar::Number(n)=>n.max(0.),
                _ if key=="flex-shrink"=>1.,
                _=>0.,
            }))),
            _=>return Err(format!("Invalid CSS measure target {key}")),
        };
        let clamp=|n:f32| if signed {n} else {n.max(0.)};
        let resolved=match value {
            CssScalar::Percent(n)=>UsedScalar::dimension(clamp(n/100.),true),
            CssScalar::Px(n)=>UsedScalar::dimension(clamp(n),false),
            CssScalar::Number(0.)=>UsedScalar::Px(0.),
            _ if matches!(key,"width"|"height"|"min-width"|"min-height"|"max-width"|"max-height"|"flex-basis"|"left"|"right"|"top"|"bottom")=>return Ok(Self::AutoSize(key)),
            _=>UsedScalar::Px(0.),
        };
        Ok(Self::Measure(key,resolved))
    }

    fn parse(key: &str, value: &str) -> Result<Option<Self>, String> {
        let v = value.trim();
        if matches!(key,"hidden"|"v-show") {
            let flag=v.parse::<bool>().map_err(|_|format!("Expected a boolean {key} value"))?;
            return Ok((flag==(key=="hidden")).then_some(Self::Hidden));
        }
        let property=inline_properties::inline_property(key).ok_or_else(||format!("Unknown inline property {key}"))?;
        let key=property.name;
        if key=="animation-duration" {
            if v.is_empty(){return Ok(None)}
            let durations=v.split(',').map(|token|{
                let token=token.trim().to_ascii_lowercase();
                let (number,scale)=token.strip_suffix("ms").map(|n|(n,1e6))
                    .or_else(||token.strip_suffix('s').map(|n|(n,1e9)))?;
                if number.ends_with('.') {return None}
                let ns=number.parse::<f64>().ok()? * scale;
                if !(0.0..i64::MAX as f64).contains(&ns){return None}
                Some(if ns==0.0{0}else{ns.round().max(1.) as u64})
            }).collect::<Option<Vec<_>>>().ok_or_else(||"Unsupported bound animation-duration".to_string())?;
            return Ok(Some(Self::Durations(durations)))
        }
        if key=="transform" {
            if v.is_empty(){return Ok(None)}
            return inline_transform(v).map(|ops|Some(Self::Transform(ops))).ok_or_else(||"Unsupported bound transform".into())
        }
        if key=="background-image" {
            if v.is_empty(){return Ok(None)}
            if v=="none"{return Ok(Some(Self::BackgroundImage(None)))}
            if background_url(v).is_none() && relative_gradient::parse(v).is_none(){return Err("Unsupported bound background-image".into())}
            return Ok(Some(Self::BackgroundImage(Some(v.into()))))
        }
        if !v.is_empty() && matches!(key, "color" | "background") {
            if v == "transparent" {
                return Ok(Some(Self::Paint(key, 0, true)));
            }
            let hex = v
                .strip_prefix('#')
                .filter(|h| {
                    matches!(h.len(), 3 | 4 | 6 | 8) && h.bytes().all(|b| b.is_ascii_hexdigit())
                })
                .ok_or_else(|| format!("Invalid inline {key}: {v}"))?;
            let expanded = if hex.len() <= 4 {
                hex.chars().flat_map(|c| [c, c]).collect()
            } else {
                hex.to_owned()
            };
            return Ok(Some(Self::Paint(
                key,
                u32::from_str_radix(&expanded, 16).unwrap(),
                expanded.len() == 8,
            )));
        }
        if v.is_empty() {
            return Ok(None);
        }
        if (key=="height" && v=="auto") || (matches!(key,"max-height"|"max-width") && v=="none") {
            return Ok(Some(Self::AutoSize(key)));
        }
        let (n,percent)=property.scalar(v).ok_or_else(||format!("Invalid inline {key}: {value}"))?;
        let resolved=match property.kind {
            inline_properties::ValueKind::Ratio|inline_properties::ValueKind::Opacity=>UsedScalar::Number(n),
            _=>UsedScalar::dimension(n,percent),
        };
        Ok(Some(Self::Measure(key,resolved)))
    }
    fn append(self, items:&mut Vec<Self>){
        if let Self::Measure(name,value)=self {
            let sides=inline_properties::inline_sides(name);
            if !sides.is_empty(){
                items.extend(sides.iter().map(|side|Self::Measure(side,value)));
                return;
            }
        }
        items.push(self);
    }
    fn name(&self)->Option<&'static str>{
        Some(match self {
            Self::Measure(key,..)|Self::Paint(key,..)|Self::AutoSize(key)=>*key,
            Self::Transform(_)=>"transform",
            Self::Durations(_)=>"animation-duration",
            Self::BackgroundImage(_)=>"background-image",
            Self::Hidden=>"display",
            Self::Variable(..)=>return None,
        })
    }
    fn opacity_only(items:&[Self])->bool {
        matches!(items,[]|[Self::Measure("opacity",UsedScalar::Number(_))])
    }
    fn opacity(items:&[Self])->Option<f32>{
        items.iter().rev().find_map(|item|match item {
            Self::Measure("opacity",UsedScalar::Number(n))=>Some(*n),_=>None,
        })
    }
    fn property<'t>(&self,t:&'t Template)->&'t str {
        match self {
            Self::Variable(i,_)=>t.inline[*i].0,
            _=>self.name().unwrap(),
        }
    }
    // Only template declarations are filtered here. Computed variable
    // programs belong to the sheet and are evaluated before this overlay.
    fn covered_by(&self,t:&Template,key:&str)->bool {
        let name=self.property(t);
        key==name || inline_properties::inline_sides(key).contains(&name)
            || key=="inset" && matches!(name,"top"|"left"|"bottom"|"right")
    }
    fn apply(&self, s: &mut Style, visual: &mut Visual) {
        let (k, value) = match *self {
            Self::Variable(..)=>return,
            Self::Transform(_)|Self::BackgroundImage(_)|Self::Durations(_)=>return,
            Self::AutoSize(key) => {
                match key {
                    "max-height"=>s.max_size.height=auto(),
                    "max-width"=>s.max_size.width=auto(),
                    "width"=>s.size.width=auto(),
                    "min-width"=>s.min_size.width=auto(),
                    "min-height"=>s.min_size.height=auto(),
                    "flex-basis"=>s.flex_basis=auto(),
                    "left"=>s.inset.left=auto(),
                    "top"=>s.inset.top=auto(),
                    "right"=>s.inset.right=auto(),
                    "bottom"=>s.inset.bottom=auto(),
                    _=>s.size.height=auto(),
                }
                return;
            }
            Self::Hidden => {
                s.display = Display::None;
                return;
            }
            Self::Paint(key, color, alpha) => {
                let ink = if alpha {
                    ui::Ink::Rgba(color)
                } else {
                    ui::Ink::Rgb(color)
                };
                match (key, &mut *visual) {
                    ("color", Visual::Text(_, _, _, c)) => *c = ink,
                    ("background", Visual::Panel(c, _)) => *c = ink,
                    ("background", Visual::Empty) => *visual = Visual::Panel(ink, 0.),
                    _ => {}
                }
                return;
            }
            Self::Measure(k, value) => (k, value),
        };
        Self::apply_measure(s,k,value)
    }
    fn apply_measure(s:&mut Style,k:&str,value:UsedScalar) {
        if let UsedScalar::Number(n)=value {
            match k {
                "flex-grow"=>s.flex_grow=n,
                "flex-shrink"=>s.flex_shrink=n,
                "opacity"=>{}, // Effects consume the winning value separately.
                _=>unreachable!(),
            }
            return
        }
        macro_rules! set {
            ($slot:expr) => {
                $slot = match value {
                    UsedScalar::Fraction(n)=>percent(n),
                    UsedScalar::Px(n)=>length(n),
                    UsedScalar::Number(_)=>unreachable!(),
                }
            };
        }
        match k {
            "$window-top" => set!(s.margin.top),
            "$window-bottom" => set!(s.margin.bottom),
            "width" => set!(s.size.width),
            "height" => set!(s.size.height),
            "min-width" => set!(s.min_size.width),
            "min-height" => set!(s.min_size.height),
            "max-width" => set!(s.max_size.width),
            "max-height" => set!(s.max_size.height),
            "left" => set!(s.inset.left),
            "right" => set!(s.inset.right),
            "top" => set!(s.inset.top),
            "bottom" => set!(s.inset.bottom),
            "padding-left" => set!(s.padding.left),
            "padding-right" => set!(s.padding.right),
            "padding-top" => set!(s.padding.top),
            "padding-bottom" => set!(s.padding.bottom),
            "margin-left" => set!(s.margin.left),
            "margin-right" => set!(s.margin.right),
            "margin-top" => set!(s.margin.top),
            "margin-bottom" => set!(s.margin.bottom),
            "row-gap" => set!(s.gap.height),
            "column-gap" => set!(s.gap.width),
            "flex-basis" => set!(s.flex_basis),
            _ => unreachable!(),
        }
    }
}
// @css_motion
fn css_layers(background:Vec<ui::LayerFill>,mask:Option<ui::LayerFill>,filters:Vec<ui::Effect>,backdrop_blur:f32,blend:u8)->Option<ui::LayerStyle>{
    use ui::BlendMode::*;
    if background.is_empty() && mask.is_none() && filters.is_empty() && backdrop_blur==0. && blend==0 {return None;}
    let blend=[SourceOver,Multiply,Screen,Overlay,Darken,Lighten,ColorDodge,ColorBurn,HardLight,SoftLight,Difference,Exclusion,Hue,Saturation,Color,Luminosity][blend as usize];
    Some(ui::LayerStyle{backgrounds:background,mask,filters,backdrop_blur,blend})
}
#[derive(Clone)]
struct Effects {
    clip_polygon:Vec<[f32;2]>,
    empty_clip:bool,
    background_clip:Option<bool>,
    clip_inset:Option<[[f32;2];4]>,
    text_fill: Option<ui::Ink>,
    layers: Option<ui::LayerStyle>,
    plan: Option<std::sync::Arc<CssPlan>>,
    overlay: Option<([f32;2],[f32;2],[(f32,u32);3])>,
    mask: Option<[[f32; 2]; 4]>,
    gradient: Option<ui::LinearGradient>,
    z: Option<i32>,
    opacity: f32,
    transform: ui::Affine,
    opacity_ns: u64,
    transform_ns: u64,
    height_ns: u64,
    width_ns: u64,
    ink: ui::Ink,
    color_ns: u64,
    border_ns: u64,
    easing: [ui::Easing; 7],
}
// Text uses the visual ink for glyphs. A software group paints the CSS
// background below the glyphs without changing the logical node or its layout.
#[allow(dead_code)]
const NATIVE_TEXT_FILL:bool = /* @native_text_fill */ false;
fn css_text_background(mut fx:Effects,ink:ui::Ink)->Effects {
    if NATIVE_TEXT_FILL {fx.text_fill=Some(ink);return fx;}
    fx.layers.get_or_insert_with(Default::default).backgrounds.insert(0,
        ui::LayerFill {field:ui::Field::Solid(ink),stops:Vec::new()});
    fx
}
// @paint_clock
enum RoutedCall {
    Choice(String, Key, Handle, Option<String>, bool),
    // @dom_route_variant
    DiscardSelect(String, String, Option<String>),
}
#[derive(Clone, PartialEq, Default)]
struct Semantics {
    table_position: Option<Box<[usize;2]>>,
    data_attrs: Option<Box<[(String,String)]>>,
    button_attrs: Option<Box<[Option<String>;2]>>,
    bound_role: Option<&'static str>,
    vector_fields:Option<Box<[String;2]>>,
    href:Option<String>,
    choice: Option<Box<ChoiceFields>>,
    draggable: Option<bool>,
    proposal:Option<String>,
    popup_point: Option<[f32;2]>,
    popup_height: Option<f32>,
    popup_gap: Option<f32>,
    popup_cross_offset: Option<f32>,
    popup_placement: Option<ui::OverlayPlacement>,
    popup_candidates: Option<Box<[ui::OverlayCandidate]>>,
    element_id: Option<String>,
    label_for: Option<String>,
    aria_hidden: bool,
    required: bool,
    labelled_by: Option<String>,
    described_by: Option<String>,
    description: Option<String>,
    aria_sort: Option<String>,
    aria_current: Option<String>,
    inert: bool,
    tree_checked:Option<Option<bool>>,
    aria_multiselectable: Option<bool>,
    aria_busy: Option<bool>,
    accessible_disabled: Option<bool>,
    aria_pressed: Option<bool>,
    aria_modal: Option<bool>,
    expanded: Option<bool>,
    active_descendant: Option<String>,
    owns: Option<String>,
    controls: Option<String>,
    focusable_disabled: bool,
    mixed: bool,
    tab_unspecified: bool,
    index: Option<i8>,
    vertical: bool,
    range: Option<(f64, f64, Option<f64>)>,
    slider: Option<(ruvue_runtime::range::Range,f64)>,
    spin_binding: Option<String>,
    spin: Option<(Option<f64>, Option<f64>, Option<f64>)>,
}
#[derive(Clone, Copy)]
enum Route {
    Focus(Handle, bool),
    Dismiss(Handle),
    Form(Handle, Option<Handle>),
}
#[derive(Default)]
struct Navigation {
    routes: HashMap<Handle, ([Option<Handle>; 6], bool)>,
    // Physical arrow index, action for the trigger and owning submenu.
    horizontal: HashMap<(Handle, usize), Route>,
    pending: Vec<Route>,
}
impl Navigation {
    fn route(&mut self, h: Handle, e: &ui::KeyInput) -> bool {
        if !e.pressed || e.ctrl || e.alt || e.meta || e.shift {
            return false;
        }
        let Some((targets, radio)) = self.routes.get(&h) else {
            return false;
        };
        let i = match e.key.as_str() {
            "ArrowLeft" => 0,
            "ArrowRight" => 1,
            "ArrowUp" => 2,
            "ArrowDown" => 3,
            "Home" => 4,
            "End" => 5,
            _ => return false,
        };
        if let Some(action) = self.horizontal.get(&(h, i)) {
            self.pending.push(*action);
            return true;
        }
        let Some(next) = targets[i] else { return false };
        if next != h {
            self.pending.push(Route::Focus(next, *radio))
        }
        true
    }
}
type ImageEvent = (Handle, ruvue_runtime::events::Kind);
// @decode_paragraph
type RunPaint<S> = (f32,u16,u32,bool,bool,bool,(ViewTable<S>,Option<u32>,bool,bool),TypographySpec,(Option<S>,Option<(f32,u8,u8,u8)>));
// Literal generated text participates in shaping, but never in DOM text.
const GENERATED_RUN:u8=3;
fn generated_space(run: &(u8, &str))->bool{
    run.0==GENERATED_RUN && !run.1.is_empty() && run.1.bytes().all(|b|b.is_ascii_whitespace())
}
fn section_name(runs:&[(u8,&str)],sections:&[String])->String{
    // A generated whitespace-only node contributes one separator even at
    // the end of an IDREF, where line layout has discarded its advance.
    let mut text=String::new();
    for (run,s) in runs.iter().zip(sections) {
        if s.is_empty() && generated_space(run) {
            text.push(' ');
        }else{
            text.push_str(s);
        }
    }
    text
}
fn flatten_name(text:&str,generated:bool)->String{
    if !generated {return text.split_whitespace().collect::<Vec<_>>().join(" ")}
    let mut name=String::new();
    for ch in text.chars(){
        if ch.is_ascii_whitespace(){
            if !name.ends_with(' '){name.push(' ')}
        }else{name.push(ch)}
    }
    name
}
// Collapse HTML whitespace across run boundaries without splitting Unicode.
// Hard breaks are explicit fragments and do not inherit surrounding spaces.
fn shape_content(
    runs: &[(u8, &str)],
    preserve:bool,
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<Vec<String>, String> {
    let mut pieces = vec![String::new(); runs.len()];
    let mut pending = None::<usize>;
    let mut line_start = true;
    for (index, &(kind, value)) in runs.iter().enumerate() {
        if kind == 2 {
            pieces[index].push('\n');
            pending = None;
            line_start = true;
            continue;
        }
        let dynamic;
        let text = if kind == 1 {
            dynamic = read(value)?;
            &dynamic
        } else {
            value
        };
        if preserve {
            pieces[index]=text.replace("\r\n","\n").replace(['\r','\x0c'],"\n");
            continue
        }
        for ch in text.chars() {
            if matches!(ch, ' ' | '\t' | '\r' | '\n' | '\x0c') {
                if !line_start { pending.get_or_insert(index); }
            } else {
                if let Some(space) = pending.take() { pieces[space].push(' '); }
                pieces[index].push(ch);
                line_start = false;
            }
        }
    }
    Ok(pieces)
}
// Change only presentation, leaving model values and editor text intact.
fn css_case(text:&str,mode:u8,word:&mut bool)->String{
    match mode{
        1=>text.to_uppercase(),
        2=>text.to_lowercase(),
        3=>{
            let mut out=String::new();
            for ch in text.chars(){
                if !*word && ch.is_alphabetic(){out.extend(ch.to_uppercase());}
                else{out.push(ch);}
                if ch.is_alphanumeric(){*word=true;}
                else if ch!='\'' && ch!='’'{*word=false;}
            }
            out
        }
        _=>text.to_owned(),
    }
}
fn names_from_content(role: Option<&str>) -> bool {
    matches!(role, Some("gridcell" | "cell" | "columnheader" | "rowheader" | "alert" | "tooltip" | "button" | "radio" | "tab" | "menuitem" | "menuitemcheckbox" | "menuitemradio" | "link" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"))
}
type TypographySpec = (f32, ViewTable<([u8;4],u16)>, ViewTable<([u8;4],f32)>);
struct Template {
    text_case: ViewTable<u8>,
    relations: ViewTable<[usize; 4]>,
    contents: bool,
    fixed: bool,
    source_tag: &'static str,
    literal_text: Option<usize>,
    query_classes: ViewTable<(&'static str,usize,usize)>,
    class_fields: ViewTable<&'static str>,
    parent: Option<usize>,
    text: Option<&'static str>,
    switch: Option<(usize, &'static str)>,
    // @binding_fields
    run_ids: ViewTable<(u32,u32,bool,&'static str,u32,&'static str)>,
    runs: ViewTable<(u8, &'static str)>,
    href: Option<&'static str>,
    href_field: Option<(&'static str,Option<&'static str>)>,
    image: Option<ImageSpec>,
    background_image: Option<ImageSpec>,
    fonts:ViewTable<FontSpec>,
    font_masks:ViewTable<u16>,
    fragments: ViewTable<(usize, bool, &'static str)>,
    list: Option<&'static str>,
    key: Option<&'static str>,
    condition: Option<&'static str>,
    event: Option<&'static str>,
    standard: ViewTable<(&'static str,&'static str,Option<&'static str>)>,
    block: &'static TemplateBlock,
    // @instance_options
}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
struct ChoiceFields {name:String,value:String,group:Option<String>}
impl Semantics {
    fn radio_group(&self)->Option<&str>{self.choice.as_ref()?.group.as_deref()}
    // The planner still evaluates every binding. Share only its resolved
    // empty value, never the identity, editor state or derived table position.
    fn shared(self, empty: &NodeSemantics) -> NodeSemantics {
        if self == **empty { empty.clone() } else { NodeSemantics(std::rc::Rc::new(self)) }
    }
}
#[derive(Clone, Default, PartialEq)]
struct NodeSemantics(std::rc::Rc<Semantics>);
impl std::ops::Deref for NodeSemantics {
    type Target = Semantics;
    fn deref(&self) -> &Semantics { &self.0 }
}
// References, grid positions, inherited inertness and native slider drafts
// can still change after planning. Detach only the affected occurrence.
impl std::ops::DerefMut for NodeSemantics {
    fn deref_mut(&mut self) -> &mut Semantics { std::rc::Rc::make_mut(&mut self.0) }
}
fn plain_paint_variant(t:&Template,v:usize)->bool {
    t.local_colors[v]==t.local_colors[0] && plain_ink_variant(t,v)
}
fn plain_ink_variant(t:&Template,v:usize)->bool {
            let fx = (t.effects)(v);
            !(fx.plan.is_some() || fx.layers.is_some() || fx.gradient.is_some()
                || fx.mask.is_some() || fx.overlay.is_some() || fx.text_fill.is_some()
                || fx.background_clip.is_some()
                || fx.clip_inset.is_some() || fx.empty_clip || !fx.clip_polygon.is_empty() || fx.z.is_some() || fx.opacity != 1.
                || fx.transform != ui::Affine::default()
                || [fx.opacity_ns, fx.transform_ns, fx.height_ns, fx.width_ns, fx.color_ns,
                    fx.border_ns, t.transition[v]].iter().any(|&ns| ns != 0)
                || t.interaction[v] != t.interaction[0] || t.typography[v] != t.typography[0]
                || t.paragraph[v] != t.paragraph[0] || t.html_rtl[v] != t.html_rtl[0]
                || t.inline_direction[v] != t.inline_direction[0] || t.inline_bidi[v] != t.inline_bidi[0]
                || t.inline_middle[v] != t.inline_middle[0]
                || t.inline_text[v] != t.inline_text[0]
                || t.ua_inset[v] != t.ua_inset[0]
                || t.box_media[v] != t.box_media[0] || t.resize[v] != t.resize[0]
                || t.input_columns[v].is_some() || t.outlines[v] != t.outlines[0]
                || t.inset_outlines[v] != t.inset_outlines[0] || t.outer_outlines[v] != t.outer_outlines[0]
                || t.outline_offsets[v] != t.outline_offsets[0]
                || !t.inset_shadows[v].is_empty() || t.run_styles.get(v).is_some_and(|s| !s.is_empty()))
}

impl Template {
    fn owns_binding(&self)->Option<(bool,&str)> {
        self.data_attrs.iter().find(|entry|entry.0=="aria-owns").map(|&(_,bound,value)|(bound,value))
    }

    fn has_activation(&self)->bool {
        self.event.is_some() || self.standard.iter().any(|(name,_,_)| name.starts_with('[') || name.split('.').next()==Some("click") && !name.split('.').any(|m| matches!(m,"right"|"middle")))
    }
}
impl std::ops::Deref for Template {
    type Target=TemplateBlock;
    fn deref(&self)->&TemplateBlock { &self.block }
}
struct TemplateBlock {
    editor_rows: ViewTable<Option<(u16,bool)>>,
    ua_inset: ViewTable<u8>,
    outline_offsets: ViewTable<f32>,
    box_media: ViewTable<u8>,
    input_columns: ViewTable<Option<u16>>,
    interaction: ViewTable<(Option<&'static str>, Option<bool>, [u8;2], bool, bool, bool, Option<bool>, (bool,bool), bool,Option<&'static str>,bool,Option<(bool,Option<u32>)>)>,
    inline_direction:ViewTable<Option<bool>>,
    inline_middle:ViewTable<bool>,
    inline_text:ViewTable<bool>,
    inline_bidi:ViewTable<u8>,
    paragraph:ViewTable<Option<(f32,u8,u8,u8)>>,
    typography: ViewTable<TypographySpec>,
    run_styles: ViewTable<ViewTable<RunPaint<&'static str>>>,
    placeholder_inks: ViewTable<ui::Ink>,
    effects: fn(usize) -> Effects,
    html_rtl: ViewTable<bool>,
    language: Option<&'static str>,
    mask: usize,
    system: bool,
    motion_sensitive: bool,
    viewport_sensitive: bool,
    select: fn(usize, usize, usize) -> usize,
    transition: ViewTable<u64>,
    editor_style: fn(usize) -> (f32, u16, ui::TextStyle),
    editor_inks: ViewTable<ui::Ink>,
    outlines: ViewTable<bool>,
    inset_outlines: ViewTable<Option<(f32, ui::Ink)>>,
    outer_outlines: ViewTable<Option<(f32, ui::Ink)>>,
    inset_shadows: ViewTable<ViewTable<(f32, ui::Ink)>>,
    important: ViewTable<ViewTable<&'static str>>,
    measures: ViewTable<ViewTable<(&'static str, ViewTable<CssStep>)>>,
    local_colors: ViewTable<bool>,
    resize: ViewTable<u8>,
    style: fn(usize, [f32; 2]) -> (Style, Visual, Extras),
    // @template_options
    data_attrs: ViewTable<(&'static str,bool,&'static str)>,
    inline: ViewTable<(&'static str, &'static str)>,
    graphics: Option<(bool, &'static str)>,
    choice_model: Option<&'static str>,
    radio_group: Option<&'static str>,
    native_choice: bool,
    aria_sort: Option<(bool, &'static str)>,
    aria_current: Option<(bool, &'static str)>,
    inert: Option<(bool, &'static str)>,
    aria_multiselectable: Option<(bool, &'static str)>,
    aria_busy: Option<(bool, &'static str)>,
    aria_pressed: Option<(bool, &'static str)>,
    aria_modal: Option<(bool, &'static str)>,
    skip_restore: bool,
    tab_origin_end: bool,
    viewport_modal: bool,
    dismiss_clear: bool,
    dismiss_within: bool,
    expanded: Option<(bool, &'static str)>,
    active_descendant: Option<(bool, &'static str)>,
    checked_field: Option<(bool, &'static str)>,
    controls: Option<(bool, &'static str)>,
    aria_disabled: Option<(bool, &'static str)>,
    aria_autocomplete: Option<&'static str>,
    has_popup: bool,
    popup_gap: Option<u32>,
    popup_auto_width: bool,
    popup_autofocus: bool,
    popup_placement: Option<(bool,&'static str)>,
    popup_x: Option<(bool,&'static str)>, popup_y: Option<(bool,&'static str)>,
    popup_height: Option<(bool,&'static str)>,
    tab_index: Option<(bool, &'static str)>,
    orientation: Option<(bool, &'static str)>,
    range_step: Option<(bool, &'static str)>,
    value_min: Option<(bool, &'static str)>,
    value_max: Option<(bool, &'static str)>,
    value_now: Option<(bool, &'static str)>,
    element_id: Option<(bool, &'static str)>,
    label_for: Option<(bool, &'static str)>,
    role: Option<&'static str>,
    authored_role: Option<&'static str>,
    role_field: Option<&'static str>,
    state: Option<(bool, &'static str)>,
    value_text: Option<(bool, &'static str)>,
    readonly: Option<(bool, &'static str)>,
    invalid: Option<(bool, &'static str)>,
    required: Option<(bool, &'static str)>,
    aria_hidden: Option<(bool, &'static str)>,
    aria_description: Option<(bool, &'static str)>,
    indeterminate: Option<(bool, &'static str)>,
    autofocus: bool,
    aria_required: Option<(bool, &'static str)>,
    labelled_by: Option<(bool, &'static str)>,
    described_by: Option<(bool, &'static str)>,
    placeholder: Option<(bool, &'static str)>,
    generation: Option<&'static str>,
    label_field: Option<&'static str>,
    vector: Option<&'static str>,
    vector_fields:Option<[(bool,&'static str);2]>,
    disabled: Option<&'static str>,
    label: Option<&'static str>,
    model_owner: Option<(usize, &'static str)>,
    editor: Option<&'static str>,
    multiline: bool,
    password: bool,
    choice_name:Option<&'static str>,choice_value:Option<&'static str>,
    entry_name:Option<&'static str>,
    entry_value:Option<&'static str>,
    form_id: Option<&'static str>,
    no_validate: bool,
    button_action: Option<&'static str>,
    default_value: Option<&'static str>,
    reset_action: Option<&'static str>,
    selection:Option<[&'static str;3]>,
    render_root:bool,
    popover: Option<[&'static str;3]>,
    popup: Option<(&'static str, u32, u32, bool)>,
    close: Option<&'static str>,
    draggable: Option<(bool,&'static str)>,
    scrollbars: bool,
    windowed: bool,
    hint: bool,
    manual_overlay: bool,
    overlay_pixel_snap:bool,
    popup_gap_field: Option<(bool,&'static str)>,
    overlay_tab_anchor: bool,
    overlay_trap_focus: bool,
    popup_cross_offset: Option<(bool,&'static str)>,
    slot_label: Option<(bool,&'static str)>,
    slot_description: Option<(bool,&'static str)>,
    editor_input: Option<&'static str>,
    lazy_editor: bool,
    value_property: bool,
}
// Most nodes are outside a repeat. None is exactly ("", 0), the
// lowest ordered key. Nonempty rows share immutable path and epoch
// across their children, mount metadata and event snapshots.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Key(usize, Option<std::rc::Rc<(String,u64)>>);
impl Key {
    fn new(index:usize,row:String,epoch:u64)->Self {
        Self(index,(!row.is_empty() || epoch!=0).then(||std::rc::Rc::new((row,epoch))))
    }
    fn child(index:usize,parent:Option<&Key>,epoch:u64)->Self {
        match parent {
            Some(p) if p.epoch()==epoch => Self(index,p.1.clone()),
            Some(p) => Self::new(index,p.row().clone(),epoch),
            None => Self::new(index,String::new(),epoch),
        }
    }
    fn row(&self)->&String {
        static EMPTY:String=String::new();
        self.1.as_ref().map_or(&EMPTY,|r| &r.0)
    }
    fn epoch(&self)->u64 { self.1.as_ref().map_or(0,|r|r.1) }
}
impl std::fmt::Debug for Key {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        let mut tuple=f.debug_tuple("Key");
        tuple.field(&self.0).field(self.row());
        // @debug_epoch
        tuple.finish()
    }
}

// Native radio groups carry the lexical depth of the model. Retain only
// that many length-prefixed segments from the native view's stable row key.
// Script groups use identifiers and retain the original whole-row scope.
fn radio_owner<'a>(group: &str, row: &'a str) -> Result<&'a str, String> {
    let Some((depth, _)) = group.split_once(':') else { return Ok(row) };
    let mut rest = row;
    for _ in 0..depth.parse::<usize>().map_err(|_| "Invalid radio scope")? {
        let (size, tail) = rest.split_once(':').ok_or("Missing radio owner")?;
        rest = tail.get(size.parse::<usize>().map_err(|_| "Invalid radio key")?..)
            .ok_or("Invalid radio owner")?;
    }
    Ok(&row[..row.len()-rest.len()])
}
impl Template {
    fn editor_ink(&self, variant: usize, inline: &[Inline]) -> ui::Ink {
        inline
            .iter()
            .rev()
            .find_map(|v| match v {
                Inline::Paint("color", c, true) => Some(ui::Ink::Rgba(*c)),
                Inline::Paint("color", c, false) => Some(ui::Ink::Rgb(*c)),
                _ => None,
            })
            .unwrap_or(self.editor_inks[variant])
    }
}
// Recompute the static table coordinates from the mounted source order.
// Component expansion and keyed rows may differ from the template order.
fn table_positions(specs:&[Template], desired:&mut [Desired])->Result<(),String>{
    let mut tables=BTreeMap::<Key,usize>::new();
    let mut groups=BTreeMap::<Key,usize>::new();
    let mut rows=BTreeMap::<Key,(usize,usize,usize)>::new();
    for i in 0..desired.len() {
        let d=&desired[i];
        let spec=&specs[d.key.0];
        // ARIA grids share logical row/column indexing with tables, without
        // installing a table formatting context or a virtual grid.
        let role=d.semantics.bound_role.or(spec.role);
        let is_grid=matches!((spec.source_tag,role),("div",Some("grid"|"row"|"rowgroup"|"columnheader"|"gridcell"))|("button",Some("gridcell")));
        let parent=if is_grid {d.parent.as_ref()} else {d.layout_parent.as_ref()};
        let tag=if is_grid {role.unwrap()} else {spec.source_tag};
        match tag {
            "grid" => {
                groups.insert(d.key.clone(),i);
                desired[i].semantics.table_position=Some(Box::new([0,0]));
            }
            "table" => {
                tables.insert(d.key.clone(),i);
                desired[i].semantics.table_position=Some(Box::new([0,0]));
            }
            "rowgroup" => {
                let grid=*parent.and_then(|k|groups.get(k)).ok_or("Expected grid around rowgroup")?;
                if parent!=Some(&desired[grid].key){return Err("Expected direct grid parent".into())}
                groups.insert(d.key.clone(),grid);
            }
            "thead"|"tbody" => {
                let table=*parent.and_then(|k|tables.get(k)).ok_or("Expected a table parent for row group")?;
                groups.insert(d.key.clone(),table);
            }
            "tr"|"row" => {
                let table=*parent.and_then(|k|groups.get(k)).ok_or("Expected a table row group or grid around row")?;
                if (desired[table].semantics.bound_role.or(specs[desired[table].key.0].role)==Some("grid"))!=is_grid {return Err("Invalid grid row parent".into())}
                let key=d.key.clone();
                let dimensions=desired[table].semantics.table_position.as_mut().unwrap();
                let row=dimensions[0];
                dimensions[0]+=1;
                rows.insert(key,(table,row,0));
                desired[i].semantics.table_position=Some(Box::new([row,0]));
            }
            "th"|"td"|"gridcell"|"columnheader" => {
                let (table,row,column)=parent.and_then(|k|rows.get_mut(k)).ok_or("Expected a row parent for cell")?;
                if (desired[*table].semantics.bound_role.or(specs[desired[*table].key.0].role)==Some("grid"))!=is_grid {return Err("Invalid grid cell parent".into())}
                desired[i].semantics.table_position=Some(Box::new([*row,*column]));
                *column+=1;
                let dimensions=desired[*table].semantics.table_position.as_mut().unwrap();
                dimensions[1]=dimensions[1].max(*column);
            }
            _=>{}
        }
    }
    Ok(())
}

struct Desired {
    preserved:Option<Vec<String>>,
    graphics: Option<(bool, String)>,

    key: Key,
    parent: Option<Key>,
    layout_parent: Option<Key>,
    text: Option<String>,
    span_ids: Vec<String>,
    sections: Vec<String>,
    inline: Vec<Inline>,
    disabled: bool,
    classes: usize,
    generation: Option<String>,
    versions: std::rc::Rc<[Option<String>]>,
    semantics: NodeSemantics,
    state: bool,
    value_text: Option<String>,
    readonly: bool,
    constraint_required: bool,
    invalid: bool,
    placeholder: Option<String>,
    label: Option<String>,
}
// The virtual binding and the reflected DOM string have different lifetimes.
struct SpinAttribute {
    declared: Option<String>,
    raw: std::cell::RefCell<Option<String>>,
    overwritten: std::cell::Cell<bool>,
}
impl SpinAttribute {
    fn number(&self)->Option<f64> {
        self.raw.borrow().as_deref()?.trim().parse::<f64>().ok().filter(|v|v.is_finite())
    }
    fn accessible(&self, min:Option<f64>,max:Option<f64>)->Option<f64>{
        // Only a present, nonnumeric IDL override uses the existing zero fallback.
        // A missing value stays absent, even when a minimum is declared.
        let n=match self.number(){
            Some(n)=>n,
            None if self.overwritten.get() && self.raw.borrow().is_some()=>0.,
            None=>return None,
        };
        Some(n.max(min.unwrap_or(f64::NEG_INFINITY)).min(max.unwrap_or(f64::INFINITY)))
    }
    fn reflect(&self,value:Option<String>){
        self.raw.replace(value);
        self.overwritten.set(true);
    }
}
// The ordered map walks these fields on every fixed-tree visual update.
// Cold metadata stays owned by this entry, outside the map's leaf pages.
// @mount_table
struct Mounted {
    handle: Handle,
    instance: u64,
    variant: usize,
    classes: usize,
    text: Option<String>,
    paint_targets: [Option<ui::Ink>; 2],
    parent: Option<Key>,
    reset_editor: std::cell::Cell<bool>,
    details: std::rc::Rc<MountedDetails>,
}
impl std::ops::Deref for Mounted {
    type Target = MountedDetails;
    fn deref(&self) -> &Self::Target { &self.details }
}
impl std::ops::DerefMut for Mounted {
    fn deref_mut(&mut self) -> &mut Self::Target { std::rc::Rc::make_mut(&mut self.details) }
}
#[derive(Clone)]
struct MountedDetails {
    semantics: NodeSemantics,
    // A projected node may have a different parent, including no parent.
    projected_parent: Option<Box<Option<Key>>>,
    color_motion: Option<Box<(u64, ui::Easing)>>,
    content: std::rc::Rc<MountedContent>,
    // Keep declared dimensions separate from the sampled size.
    width: Dimension,
    height: Dimension,
    state: bool,
    disabled: bool,
    readonly: bool,
    invalid: bool,
    css_scroll: bool,
    rtl: bool,
    hidden: bool,
    ancestor_hidden: bool,
    opened_without_focus: bool,
    constraint_required: bool,
}
// A node without inline styles, generated runs or form metadata retains
// one shared empty record. Text, identity and editor cells stay per mount.
#[derive(Default)]
struct MountedContent {
    inherited_motion: Option<std::sync::Arc<CssPlan>>,
    spin_attr:Option<std::rc::Rc<SpinAttribute>>,
    spans: Box<[(u64,String)]>,
    sections: Vec<String>,
    inline: Vec<Inline>,
    generation: Option<String>,
    versions: std::rc::Rc<[Option<String>]>,
    value_text: Option<String>,
    placeholder: Option<String>,
    label: Option<String>,
}
impl Mounted {
    // Only empty content can be shared by distinct instances. Detach the
    // empty sentinel without cloning text, spans or editor bindings.
    fn inline_mut(&mut self,empty:&std::rc::Rc<MountedContent>)->&mut Vec<Inline>{
        if std::rc::Rc::ptr_eq(&self.content,empty){self.content=Default::default();}
        &mut std::rc::Rc::get_mut(&mut self.content).expect("exclusive instance content").inline
    }
}
impl std::ops::Deref for MountedDetails {
    type Target = MountedContent;
    fn deref(&self) -> &MountedContent { &self.content }
}
// Only ordinary, newly appended boxes start with Ruvis defaults. Root,
// control and retained styles must still submit resets after Scene::apply.
struct NativeStyle<'a> {
    h: Handle,
    sync_axes: bool,
    extra: Extras,
    disabled: bool,
    clip_children: bool,
    typography: &'a TypographySpec,
    document_text: Option<ui::DocumentText>,
    overscroll: [u8; 2],
    bars: bool,
}
impl NativeStyle<'_> {
    fn apply(self, scene: &mut Scene, fresh: bool) -> Result<(), String> {
        let Self { h, sync_axes, extra, disabled, clip_children, typography, document_text, overscroll, bars } = self;
        let err = |e| format!("Native style error: {e:?}");
        if !fresh || disabled { scene.set_disabled(h, disabled).map_err(err)?; }
        match extra {
            Extras::Panel(dec, scroll, _visible, _colors, _layers, themed_button) => {
                if !fresh || themed_button { scene.set_button_theme(h, themed_button).map_err(err)?; }
                let rounded = dec.radii.iter().any(|radius| *radius > 0.);
                if !fresh || dec != ui::Decoration::default() { scene.set_decoration(h, dec).map_err(err)?; }
                let clip = clip_children && rounded;
                if !fresh || clip { scene.set_clip_children(h, clip).map_err(err)?; }
                // @apply_box_shadows
                // @apply_border_colors
                // @apply_overflow_visible
                if sync_axes && (!fresh || scroll[0] || scroll[1]) {scene.set_scroll_axes(h, scroll[0], scroll[1], bars).map_err(err)?;}
                if scroll[0] || scroll[1] {
                    /* @scroll_axes */ scene.set_scroll_chain(h, if overscroll[0]!=0 { ui::ScrollChain::Contain } else { ui::ScrollChain::Edge }).map_err(err)?;
                }
            }
            Extras::Text(text, _visible, border, _colors, radii) => {
                if !fresh || border.is_some() || radii != [0.; 4] {
                    scene.set_decoration(h, ui::Decoration { border, radii, shadow: None }).map_err(err)?;
                }
                // @apply_border_colors
                if !fresh || text != ui::TextStyle::default() { scene.set_text_style(h, text).map_err(err)?; }
                if !fresh || document_text.is_some() {
                    scene.set_document_text(h, document_text).map_err(err)?;
                }
                let (letter_spacing, features, variations) = typography;
                if !fresh || *letter_spacing != 0. || !features.is_empty() || !variations.is_empty() {
                    scene.set_typography(h, ui::Typography {
                        letter_spacing: *letter_spacing, features: features.to_vec(), variations: variations.to_vec(),
                    }).map_err(err)?;
                }
                // @apply_overflow_visible
            }
        }
        Ok(())
    }
}
// Blink ClampLineWidth works in device pixels, before transforms.
fn snap_css_border(layout: &mut Style, scale: f32, ua: u8) {
    if !scale.is_finite() || scale <= 0. { return; }
    let b = &mut layout.border;
    let p = &mut layout.padding;
    let length_tag = LengthPercentage::length(0.).into_raw().tag();
    for (i, (edge, pad)) in [(&mut b.top, &mut p.top), (&mut b.right, &mut p.right),
                             (&mut b.bottom, &mut p.bottom), (&mut b.left, &mut p.left)].into_iter().enumerate() {
        let raw = edge.into_raw();
        if raw.tag() != length_tag || raw.value() <= 0. { continue; }
        let pixels = (raw.value() * scale).floor().clamp(1., 33554431.);
        let padding = pad.into_raw();
        if ua & (1 << i) != 0 && padding.tag() == length_tag {
            let stroke = scale.floor().max(1.).min(pixels);
            *edge = length(stroke / scale);
            *pad = length(padding.value() + (pixels - stroke) / scale);
        } else {
            *edge = length(pixels / scale);
        }
    }
}
fn media_scale(_scene:&Scene) -> Option<f32> {
    /* @media_scale */ None
}
fn style_group(reduce: bool, viewport_sensitive: bool, scene: &Scene, switches: usize, theme: usize) -> usize {
    let viewport=scene.logical_size();
    let width = viewport[0];
    let band = BREAKPOINTS.partition_point(|&n| n < width)
        + BREAKPOINTS.partition_point(|&n| n <= width);
    let mut bands = BREAKPOINTS.len()*2+1;
    let mut band=band;
    for (axis,value) in [viewport[1],width/viewport[1]].into_iter().enumerate() {
        let points=&EXTRA_AXES[axis];
        band+=bands*(points.partition_point(|&n|n<value)+points.partition_point(|&n|n<=value));
        bands*=points.len()*2+1;
    }
    // Compare in logical pixels using the same f32 division as Scene.
    // This avoids rounding a fractional scale twice at exact boundaries.
    let resolution=&EXTRA_AXES[2];
    if !resolution.is_empty() {
        let physical=scene.physical_size();
        let scale=media_scale(scene);
        let compare=|edge:f32| {
            if let Some(scale)=scale {return scale.total_cmp(&edge);}
            if edge==0. {return std::cmp::Ordering::Greater;}
            for i in 0..2 {
                if physical[i]==0 {continue;}
                let order=(physical[i] as f32 / edge).total_cmp(&viewport[i]);
                if !order.is_eq(){return order;}
            }
            std::cmp::Ordering::Equal
        };
        band+=bands*(resolution.partition_point(|&n|compare(n).is_gt())+resolution.partition_point(|&n|!compare(n).is_lt()));
        bands*=resolution.len()*2+1;
    }
    let band = if viewport_sensitive { band + bands * usize::from(ORIENTATION_MEDIA && width > viewport[1]) } else { 0 };
    let band = if MOTION_MEDIA && reduce {band + (bands << usize::from(ORIENTATION_MEDIA))} else {band};
    ((band << SWITCH_COUNT) + switches) * 2 + theme
}
#[derive(Default)]
struct SyncProfile {
    moved: usize,
    reordered_parents: usize,
    partial: usize,
    planned_rows: usize,
    fallback: BTreeMap<&'static str,usize>,
    corrections: usize,
    planning: std::time::Duration,
    style: std::time::Duration,
    planned: usize,
    styled: usize,
}
#[derive(Clone, Copy, PartialEq)]
struct Interaction {
    focus: Option<Handle>,
    hover: Option<Handle>,
    press: Option<Handle>,
    keyboard_navigation: bool,
    focus_visible: bool,
    pressed: bool,
}
impl Interaction {
    fn press(scene: &Scene) -> Option<Handle> {
        scene./* @style_press */pressed_node()
    }
    fn read(scene: &Scene) -> Self {
        Self::sample(scene, true)
    }
    fn sample(scene: &Scene, hover: bool) -> Self {
        let focus = scene.focused();
        let state = focus.and_then(|h| scene.control_state(h).ok()).unwrap_or_default();
        Self {
            focus, press: Self::press(scene),
            hover: if hover { scene./* @style_hover */hovered_node() } else { None },
            keyboard_navigation: scene.last_input_modality() == Some(ui::InputModality::Keyboard),
            focus_visible: state.focus_visible, pressed: state.pressed,
        }
    }
}
#[derive(Default)]
struct RowChanges {
    scalars: Vec<&'static str>,
    indices: BTreeMap<String, BTreeSet<usize>>,
    structural: bool,
    fields: BTreeMap<String,BTreeSet<String>>,
}
// Only an independent flat repeat can be narrowed. The index is rebuilt after
// any structural sync. Handles identify old as well as new pseudo-class targets.
#[derive(Default)]
struct FlatRows {
    handles: HashMap<Handle, (&'static str, usize)>,
    widths: BTreeMap<String,usize>,
    base: BTreeSet<usize>,
    containers: BTreeSet<Option<usize>>,
    switches: usize,
}
// Experimental fixed-height scene projection. Worker instances and their
// generations remain independent of this half-open scene interval.
#[derive(Clone, Copy)]
struct RowWindow {
    parent: usize,
    root: usize,
    height: f32,
    view: f32,
    len: usize,
    first: usize,
    end: usize,
}
impl RowWindow {
    fn range(&self, offset: f64) -> (usize,usize) {
        let h=f64::from(self.height);
        let view=f64::from(self.view);
        let top=offset.clamp(0.,(self.len as f64*h-view).max(0.));
        ((top/h).floor() as usize, (((top+view)/h).ceil() as usize).min(self.len))
    }
}
// @dom_route_module
// @html_popovers
// @fixed_bindings
#[derive(Clone,Copy,Default,PartialEq)]
struct WebDeclarations {
    // (template bits at write, local class bit). A changed binding takes ownership back.
    class: Option<(usize,usize)>,
    opacity: Option<(f32,bool)>,
}
impl WebDeclarations {
    fn opacity_value(self,t:&Template,variant:usize)->Option<f32>{
        self.opacity.and_then(|(value,important)|
            (important || !t.important[variant].contains(&"opacity")).then_some(value))
    }
    fn project_opacity(self,t:&Template,variant:usize,items:&mut Vec<Inline>){
        if let Some(value)=self.opacity_value(t,variant){
            items.push(Inline::Measure("opacity",UsedScalar::Number(value)));
        }
    }
}
struct Live {
    declarations: BTreeMap<Key,WebDeclarations>,
    declaration_edit: Option<usize>,
    empty_semantics: NodeSemantics,
    empty_content: std::rc::Rc<MountedContent>,
    fixed:Option<FixedView>,
    force_full:bool,
    light_dismiss: std::rc::Rc<std::cell::RefCell<LightDismiss>>,
    html_popovers: std::cell::RefCell<HtmlPopovers>,
    // A reset changes checkedness independently of the bound model.
    // Store only divergent controls, indexed by the actual mounted handle.
    reset_choices: std::rc::Rc<std::cell::RefCell<HashMap<Handle,(bool,bool)>>>,
    choice_dirty: std::cell::Cell<bool>,
    // @dom_route_state
    window_id: Option<String>,
    window_parent: Option<usize>,
    row_window: Option<RowWindow>,
    parked_focus: Option<(Key,Option<String>)>,
    parked_selection: Option<(std::hash::RandomState,u64,[usize;2])>,
    // @revision_state
    // @graphics_state
    flat:Option<FlatRows>,
    global_in_row:std::cell::Cell<bool>,
    // @surface_state
    images: Images,
    interaction: Option<Interaction>,
    profile: Option<SyncProfile>,
    editors: Vec<Key>,
    // Only editors whose projected text differs from their binding need
    // a separate copy of the declaration. Never use the draft as that key.
    editor_sources: HashMap<Handle, String>,
    popups: Vec<Key>,
    reduce_motion: bool,
    viewport: [f32; 2],
    physical_viewport: [u32;2],
    media_scale: Option<f32>,
    logical_border_grid: bool,
    measure_without_navigation: bool,
    appearance: ui::Appearance,
    watched: Vec<Key>,
    specs: ViewTable<Template>,
    // @provider_buffer
    order: Vec<Key>,
    // @size_index
        // @ix_size_index
    mounted: MountTable<Mounted>,
    listeners: HashMap<Handle, Key>,
    navigation: std::rc::Rc<std::cell::RefCell<Navigation>>,
    keys: std::rc::Rc<std::cell::RefCell<Vec<RoutedCall>>>,
    serial: u64,
    // Numeric offsets only. Reuse the existing order and mount keys.
    positions:std::cell::OnceCell<std::collections::HashMap<u64,usize>>,
    motion: HashMap<(Handle, usize), ui::ClockId>,
    css_clocks: HashMap<Handle,CssClocks>,
    animations: HashMap<(Handle,u8), PaintClock>,
}
impl Template {
    fn source_element(&self)->bool {
        !self.source_tag.is_empty() && !self.source_tag.starts_with('$')
    }
}
impl Mounted {
    fn layout_parent(&self) -> &Option<Key> {
        self.projected_parent.as_deref().unwrap_or(&self.parent)
    }
    fn apply_spin(&self,scene:&mut ui::Scene)->bool{
        let Some((min,max,_))=self.semantics.spin else{return false};
        let Some(attr)=&self.spin_attr else{return false};
        scene.set_spin_value(self.handle,min,max,attr.accessible(min,max),self.value_text.clone()).is_ok()
    }

    // Attribute reflection must not synthesize AX selection from focus.
    fn aria_selected(&self, spec: &Template) -> Option<bool> {
        (matches!(self.semantics.bound_role.or(spec.role), Some("option"|"tab"|"gridcell"|"row"|"treeitem"))
            && spec.state.is_some() && !self.semantics.tab_unspecified).then_some(self.state)
    }
    fn html_disabled(&self,tag:&str)->bool{
        self.disabled && !self.semantics.focusable_disabled &&
            matches!(tag,"button"|"input"|"select"|"textarea"|"option"|"optgroup"|"fieldset")
    }
    fn with_source_text(&self,t:&Template,append:impl FnOnce(&str)){
        if t.editor.is_some() || t.source_tag.starts_with('$'){return}
        if t.runs.iter().any(|r|r.0==GENERATED_RUN){
            let text:String=t.runs.iter().zip(&self.sections).filter(|(r,_)|r.0!=GENERATED_RUN).map(|(_,s)|s.as_str()).collect();
            append(&text)
        }else if let Some(text)=self.text.as_deref(){append(text)}
        else if let Some(index)=t.literal_text {append(&STRINGS[index])}
    }
    // Anonymous CSS boxes participate in layout and inheritance only.
    fn logical_parent<'a>(&self, mounted:&'a MountTable<Mounted>,specs:&[Template])->Option<(&'a Key,&'a Mounted)>{
        let mut next=self.parent.as_ref();
        while let Some((key,parent))=next.and_then(|key|mounted.get_key_value(key)) {
            // The native window still owns key capture above CSS html/body boxes.
            if specs[key.0].source_element() || specs[key.0].source_tag=="$viewport"{return Some((key,parent))}
            next=parent.parent.as_ref();
        }
        None
    }
}
impl Template {
    fn project_editor_text(
        &self,
        sources: &mut HashMap<Handle, String>,
        h: Handle,
        text: &mut Option<String>,
        display: &str,
        protected: bool,
    ) {
        // On first mount the template already knows the input type, but
        // set_password runs only after the native editor has been created.
        if text.as_deref() != Some(display)
            && let Some(source) = text.replace(display.to_owned())
            && !self.password && !protected
        {
            sources.insert(h, source);
        } else if !sources.is_empty() {
            sources.remove(&h);
        }
    }
}
impl Live {
    // Selector tables index the declaration parent, even when the physical
    // parent has a different set of variants. Resolve the omitted marker
    // with the same active media and appearance as the rest of the tree.
    fn teleport_variant(&self, scene:&Scene, model:&Model, index:usize, row:&str)->usize {
        let t=&self.specs[index];
        let parent=t.parent.map_or(0,|i|{
            self.mounted.iter().find(|(k,_)| k.0==i && (k.row().is_empty() || k.row()==row))
                .map(|(_,m)|m.variant)
                .unwrap_or_else(||self.teleport_variant(scene,model,i,row))
        });
        let theme=usize::from(t.system && scene.appearance()==ui::Appearance::Dark);
        (t.select)(style_group(self.reduce_motion && t.motion_sensitive,t.viewport_sensitive,scene,model.switches,theme),parent,0)
    }

    fn present_bitmaps(&mut self, _scene: &mut Scene) -> Result<(), String> {
        // @graphics_present
        // @surface_bitmaps
        Ok(())
    }
    fn has_bitmaps(&self) -> bool {
        /* @has_bitmaps */ false
    }
    // Resolve ordered ID references from this frame, including targets declared
    // after the owner. Read text descendants, never editor values or recursive
    // references. Recompute before diffing so target-only updates reach owners.
    fn resolve_references(
        &self,
        desired: &mut [Desired],
        focused: Option<Handle>,
        ids: &BTreeMap<String, Key>,
    ) -> Result<(), String> {
        let content_label=|d:&Desired|{
            let t=&self.specs[d.key.0];
            (t.source_tag=="div" && matches!(t.role,Some("row"|"treeitem"))) || names_from_content(t.role) || t.source_tag=="button" && matches!(d.semantics.bound_role.or(t.role),Some("combobox"|"option"|"button")) || t.source_tag=="div" && t.role==Some("option") || t.source_tag=="li" && (d.semantics.bound_role.or(t.role)==Some("option") || self.mounted.get(&d.key).is_some_and(|m|Some(m.handle)==focused))
        };
        if !desired.iter().any(|d| {
            self.specs[d.key.0].role == Some("img") || d.semantics.labelled_by.is_some() || d.semantics.described_by.is_some()
                || self.specs[d.key.0].label_for.is_some()
                || (self.specs[d.key.0].editor.is_some() || self.specs[d.key.0].native_choice || content_label(d)) && d.label.is_none()
        }) {
            return Ok(());
        }
        let mut names = BTreeMap::new();
        let mut labels: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut children: BTreeMap<&Key, Vec<&Desired>> = BTreeMap::new();
        for d in desired.iter() {
            if let Some(p) = &d.parent {
                children.entry(p).or_default().push(d);
            }
        }
        // @name_strings
        for target in desired.iter().filter(|d| {
            d.semantics.element_id.is_some() || self.specs[d.key.0].label_for.is_some()
                || content_label(d) && d.label.is_none()
        }) {
            let mut name=String::new();
            let mut generated=false;
            let mut join_next=false;
            let mut add=|text:&str,tag:&str|{
                if text.is_empty(){return}
                if !name.is_empty() && !join_next && tag!="$after"{name.push(' ')}
                name.push_str(text);
                join_next=tag=="$before";
            };
            let mut stack = vec![target];
            while let Some(d) = stack.pop() {
                if d.semantics.aria_hidden && d.key != target.key { continue; }
                if target.key!=d.key && self.specs[target.key.0].role==Some("treeitem") {
                    match d.semantics.bound_role.or(self.specs[d.key.0].role) {
                        Some("tree") => {
                            // A distinct embedded tree contributes its own label, never its items.
                            if let Some(label)=d.label.as_deref() {add(label,"");}
                            continue;
                        }
                        Some("treeitem"|"group") => continue,
                        _ => {}
                    }
                }
                let t = &self.specs[d.key.0];
                // A focusable separator is a range widget. Its value contributes to
                // an ancestor's name from content, but its own label stays intact.
                if target.key != d.key && t.role == Some("separator") && d.semantics.index.is_some()
                    && let Some(value) = d.value_text.as_deref() {
                    add(value,"");
                    continue;
                }
                if let Some(label) = d.label.as_deref() {
                    add(label,"");
                } else if t.editor.is_none() {
                    if t.runs.iter().any(|r|r.0==GENERATED_RUN) {
                        generated=true;
                        add(&section_name(t.runs.as_ref(),&d.sections),t.source_tag);
                    }else if let Some(text) = d.text.as_deref().or_else(|| t.literal_text.map(|i| STRINGS[i])) {
                        add(text,t.source_tag);
                    }
                    if let Some(nodes) = children.get(&d.key) {
                        stack.extend(nodes.iter().rev().copied());
                    }
                }
            }
            let text=flatten_name(&name,generated);
            if !text.is_empty() && let Some(id) = &target.semantics.label_for {
                labels.entry(id.clone()).or_default().push(text.clone());
            }
            names.insert(target.key.clone(), text);
        }
        let mut embedded_checks=std::collections::BTreeSet::new();
        for item in desired.iter().filter(|d| {
            let t=&self.specs[d.key.0];
            t.source_tag=="li" && d.semantics.bound_role.or(t.role)==Some("option")
        }) {
            let mut pending=vec![item];
            while let Some(parent)=pending.pop() {
                for child in children.get(&parent.key).into_iter().flatten() {
                    let spec=&self.specs[child.key.0];
                    if spec.native_choice && spec.role==Some("checkbox") && child.semantics.index==Some(-1) {
                        embedded_checks.insert(child.key.clone());
                    } else if !matches!(spec.source_tag,"ul"|"li") { pending.push(*child); }
                }
            }
        }
        let mut run_names=BTreeMap::new();
        for d in desired.iter() {
            for (id,&(start,len,..)) in d.span_ids.iter().zip(self.specs[d.key.0].run_ids.iter()){
                if id.is_empty() {continue}
                let end=start.checked_add(len).ok_or("Invalid inline span range")?;
                let sections=d.sections.get(start as usize..end as usize).ok_or("Invalid inline span range")?;
                let runs=self.specs[d.key.0].runs.get(start as usize..end as usize).ok_or("Invalid inline text range")?;
                let text=flatten_name(&section_name(runs,sections),runs.iter().any(|r|r.0==GENERATED_RUN));
                if ids.contains_key(id) || id.chars().any(char::is_whitespace) || run_names.insert(id.clone(),text).is_some(){
                    return Err(format!("Invalid or duplicate id {id}"));
                }
            }
        }
        let resolve = |source: &mut Option<String>| {
            let raw = source.take()?;
            let mut live = Vec::new();
            let mut text = Vec::new();
            for id in raw.split_whitespace() {
                if let Some(value)=run_names.get(id) && !live.contains(&id){
                    live.push(id);
                    if !value.is_empty(){text.push(value.as_str());}
                    continue;
                }
                if let Some(k) = ids.get(id) && !live.contains(&id) {
                    live.push(id);
                    if !names[k].is_empty() {
                        text.push(names[k].as_str());
                    }
                }
            }
            *source = (!live.is_empty()).then(|| live.join(" "));
            (!text.is_empty()).then(|| text.join(" "))
        };
        for d in desired {
            let t = &self.specs[d.key.0];
            // An empty IDREF list contributes no name requirement. An explicit
            // nonempty reference must still resolve or have a fallback for
            // controls. A group may have no accessible name, including while
            // its optional heading is not mounted.
            let has_name_ref=d.semantics.labelled_by.as_deref().is_some_and(|v|!v.trim().is_empty());
            let referenced = if d.semantics.labelled_by.is_some() {
                resolve(&mut d.semantics.labelled_by)
            } else { None };
            d.label = referenced
                .or_else(|| d.label.take())
                .or_else(|| {
                    if t.label_for.is_some() || content_label(d) {
                        names.get(&d.key).filter(|s| !s.is_empty()).cloned()
                    } else {
                        if t.role == Some("radiogroup") { return None; }
                        labels.get(d.semantics.element_id.as_ref()?).map(|parts| parts.join(" "))
                    }
                });
            // An empty live region may receive its first message on a later update.
            if (t.role == Some("alert") || !has_name_ref && embedded_checks.contains(&d.key)) && d.label.is_none() {
                d.label = Some(String::new());
            }
            if t.role == Some("img") && d.semantics.aria_hidden {
                d.label = None;
            } else if (t.editor.is_some() || t.native_choice || (has_name_ref && !matches!(t.role,Some("group"|"toolbar"))) || (names_from_content(t.role) && t.source_tag!="td" && t.source_tag!="th" && !(t.source_tag=="div" && matches!(t.role,Some("gridcell"|"columnheader")))) || t.role == Some("img")) && d.label.is_none() {
                return Err("Expected a mounted accessible name or an aria-label fallback".into());
            }
            if d.semantics.described_by.is_some()
                && let Some(text) = resolve(&mut d.semantics.described_by) {
                d.semantics.description = Some(text);
            }
        }
        Ok(())
    }

    fn new() -> Self {Self::with_specs(templates())}
    fn with_specs(specs:ViewTable<Template>) -> Self {
        Self {
            empty_semantics: Default::default(),
            empty_content: Default::default(),
            // @dom_route_init
            flat:None,
            fixed:None,
            force_full:std::env::var_os("RUVUE_FORCE_FULL_SYNC").as_deref()==Some(std::ffi::OsStr::new("1")),
            window_parent:specs.iter().position(|t|t.windowed),
            window_id:std::env::var("RUVUE_EXPERIMENTAL_WINDOW").ok().filter(|s|!s.is_empty()),
            row_window:None,
            parked_focus:None, parked_selection:None,
            // @revision_init
            // @graphics_init
            global_in_row:Default::default(),
            images: Default::default(),
    // @surface_init
            light_dismiss: Default::default(),
            html_popovers: Default::default(),
            interaction: None,
            profile: None,
            editors: vec![],
            editor_sources: HashMap::new(),
            popups: vec![],
            specs,
            reduce_motion: ui::prefers_reduced_motion(),
            viewport: [0.; 2],
            physical_viewport: [0;2],
            media_scale: None,
            logical_border_grid: false,
            measure_without_navigation: false,
            appearance: ui::Appearance::Light,
            watched: vec![],
            // @provider_default
            order: vec![],
            // @size_init
        // @ix_size_init
            declarations: Default::default(),
            declaration_edit: None,
            mounted: MountTable::default(),
            listeners: HashMap::new(),
            navigation: Default::default(),
            reset_choices:Default::default(),choice_dirty:Default::default(),
            keys: Default::default(),
            serial: 0,
            positions:Default::default(),
            css_clocks: HashMap::new(),
            animations: HashMap::new(),
            motion: HashMap::new(),
        }
    }

    fn commit_declarations(&mut self,key:Key,next:WebDeclarations){
        if next==WebDeclarations::default(){self.declarations.remove(&key);}
        else{self.declarations.insert(key,next);}
    }
    // Publish only after the single native write succeeds. A clock or a
    // transition requires the regular cascade, including its sampled base.
    fn apply_opacity(&self,scene:&mut Scene,key:&Key,node:&Mounted,value:Option<f32>)->Result<bool,String>{
        let t=&self.specs[key.0];
        if !std::rc::Rc::ptr_eq(&node.content,&self.empty_content)
            && (std::rc::Rc::strong_count(&node.details)!=1 || std::rc::Rc::strong_count(&node.content)!=1
                || std::rc::Rc::weak_count(&node.content)!=0) {return Ok(false)}
        if self.force_full || node.hidden || t.contents || node.handle==scene.root()
            || self.motion.contains_key(&(node.handle,0)) || self.css_clocks.contains_key(&node.handle)
            || self.animations.contains_key(&(node.handle,0)) {return Ok(false)}
        let fx=(t.effects)(node.variant);
        if fx.plan.is_some() || fx.opacity_ns!=0 {return Ok(false)}
        let target=value.unwrap_or(fx.opacity);
        if target!=Inline::opacity(&node.inline).unwrap_or(fx.opacity){
            scene.set_opacity(node.handle,target).map_err(|e|format!("Opacity: {e:?}"))?;
        }
        Ok(true)
    }
    fn by_instance(&self,id:u64)->Option<(&Key,&Mounted)>{
        Self::lookup_instance(&self.positions,&self.order,&self.mounted,id)
    }
    fn lookup_instance<'a>(positions:&std::cell::OnceCell<std::collections::HashMap<u64,usize>>,order:&'a [Key],mounted:&'a MountTable<Mounted>,id:u64)->Option<(&'a Key,&'a Mounted)>{
        let positions=positions.get_or_init(||order.iter().enumerate()
            .filter_map(|(index,key)|Some((mounted.get(key)?.instance,index))).collect());
        let key=order.get(*positions.get(&id)?)?;
        let node=mounted.get(key)?;
        (node.instance==id).then_some((key,node))
    }
    // Resolve and validate all links before touching the scene.
    fn plan<'m>(&self, expired:&mut Vec<Key>, scene:&Scene, model: &'m Model, changed:Option<(&RowChanges,bool)>,
        local:Option<&LocalPlan>, reads:Option<&std::cell::RefCell<BindingReads>>) -> Result<Vec<Desired>, String> {
        // A full refresh usually preserves the previous population. A partial
        // row update must not allocate for the entire mounted list.
        let rows_only=changed.is_some_and(|(_,only)|only);
        let changed=changed.map(|(delta,_)|delta);
        let capacity = match (changed,&self.flat) {
            (Some(rows),Some(index)) => (if rows_only {0}else{index.base.len()})+rows.indices.iter().map(|(name,selected)|
                selected.len()*index.widths.get(name).copied().unwrap_or(0)).sum::<usize>(),
            // Binding reads are collected only for a fixed candidate. Each
            // declaration already represents one occurrence on first mount.
            (None, _) if reads.is_some() && self.order.is_empty() => self.specs.len(),
            _=>local.map_or_else(||self.order.len(),|plan|plan.nodes.len()),
        };
        let mut result: Vec<Desired> = Vec::with_capacity(capacity);
        // A multi-root v-for emits siblings in iteration order, even though
        // the binding table visits one physical element at a time.
        let grouped = local.is_none() && self.specs.iter().any(|t| t.fragments.iter().any(|f| f.1));
        let mut fragments=Vec::new();
        let empty_versions=std::rc::Rc::<[Option<String>]>::default();
        // Each template emits a contiguous range until the fragment reorder.
        // Borrow keys from the plan and keep only the corresponding row references.
        let mut scopes = vec![0usize..0; if local.is_some(){0}else{self.specs.len()}];
        let mut scope_rows: Vec<Option<&'m Row>> = Vec::with_capacity(capacity);
        let mut parents = Vec::new();
        for slot in 0..local.map_or_else(||self.specs.len(), |plan|plan.nodes.len()) {
            let i = local.map_or(slot,|plan|plan.nodes[slot]);
            let t = &self.specs[i];
            // In a flat projection the first row borrows its unchanged parent.
            // Descendants still use the normal parent and scope machinery.
            if rows_only && t.list.is_none() && t.parent.is_none_or(|p|scopes[p].is_empty()) {continue;}
            if let Some((id, ..)) = t.popup
                && !model.fields.get(id).is_some_and(|v| v == "true")
            {
                continue;
            }
            let start = result.len();
            match t.parent {
                None => parents.push((None, None, Vec::new())),
                Some(p) if rows_only && t.list.is_some()=>parents.push((Some(Key(p,None)),None,Vec::new())),
                Some(p) if local.is_some() => parents.push((Some(self.order[p].clone()),None,Vec::new())),
                Some(p) => parents.extend(scopes[p].clone().map(|index|
                    (Some(result[index].key.clone()), scope_rows[index], Vec::new())
                )),
            }
            for &(start, repeat, field) in t.fragments.iter() {
                if repeat {
                    let mut next = vec![];
                    for (parent, row, path) in parents {
                        for (index, item) in model.rows(field, row)?.iter().enumerate() {
                            let mut position = path.clone();
                            position.extend([start, index]);
                            next.push((parent.clone(), Some(item), position));
                        }
                    }
                    parents = next;
                } else {
                    parents.retain(|(_, row, _)| match field.strip_prefix('.') {
                        Some(col) => row.and_then(|r| r.get(col)),
                        None => model.fields.get(field),
                    }.is_some_and(|v| v == "true"));
                }
            }
            for (parent, inherited, fragment) in parents.drain(..) {
                let mut keys = BTreeSet::new();
                let mut visit = |row: Option<&'m Row>, pos:usize| -> Result<(), String> {
                    let path = if let Some(field) = t.key {
                        let id = row
                            .and_then(|r| r.get(field))
                            .filter(|v| !v.is_empty())
                            .ok_or_else(|| format!("Missing key {field}"))?;
                        if !keys.insert(id) {
                            return Err(format!("Duplicate key {id}"));
                        }
                        Some(id.clone())
                    } else if !fragment.is_empty() {
                        Some(row.and_then(|r| r.get("rvKey")).cloned().ok_or("Missing fragment key")?)
                    } else {
                        None
                    };
                    let lookup = |path: &str| {
                        if let Some(log)=reads {log.borrow_mut().record(path,i);}
                        if row.is_some() && !path.starts_with('.') {self.global_in_row.set(true);}
                        let value = match path.strip_prefix('.') {
                            Some(field) => row.and_then(|r| r.get(field)),
                            None => model.fields.get(path),
                        };
                        value.ok_or_else(|| format!("Missing state {path}"))
                    };
                    let direct = |path: &str| lookup(path).cloned();
                    let read = |path: &str| {
                        // A field shared with an attribute, event, or any other
                        // nonvisual input must follow normal reconciliation.
                        if let Some(log)=reads { log.borrow_mut().1.insert(i); }
                        direct(path)
                    };
                    if let Some(condition) = t.condition {
                        match read(condition)?.as_str() {
                            "false" => return Ok(()),
                            "true" => {}
                            _ => return Err(format!("Expected boolean {condition}")),
                        }
                    }
                    let epoch = 0u64 /* @native_epoch */;
                    let key = match path {
                        Some(value) => Key::new(i,value,epoch),
                        None => Key::child(i,parent.as_ref(),epoch),
                    };
                    let modes=t.text_case.as_ref();
                    let always_pre=!modes.is_empty() && modes.iter().all(|m|m&4!=0);
                    let sections = shape_content(t.runs.as_ref(),always_pre,read)?;
                    let preserved=if !always_pre && modes.iter().any(|m|m&4!=0) {
                        Some(shape_content(t.runs.as_ref(),true,read)?)
                    }else{None};
                    let span_ids=t.run_ids.iter().map(|&(_,_,bound,name,..)|{
                        if bound{read(name)}else{Ok(name.to_owned())}
                    }).collect::<Result<Vec<_>,String>>()?;
                    let text = if sections.is_empty() {
                        t.editor.or(t.text).map(direct).transpose()?
                    } else {
                        Some(sections.concat())
                    };
                    let generation = t.generation.map(read).transpose()?;
                    let mut label = t
                        .label_field
                        .map(read)
                        .transpose()?
                        .or_else(|| t.label.map(str::to_owned))
                        // Ignore a blank bound aria-label when the logical tree can
                        // still provide a label. resolve_references validates the result.
                        .filter(|s| t.label_field.is_none() || !s.trim().is_empty()
                            || (t.role_field.is_none() && !matches!(t.role,Some("tree"|"group"|"treeitem")) && t.editor.is_none() && !t.native_choice && t.label_for.is_none()
                                && t.labelled_by.is_none() && !names_from_content(t.role)
                                && t.source_tag!="button" && !matches!(t.role, Some("img" | "button" | "toolbar" | "note"))));
                    if let Some((dynamic,raw))=t.slot_label {
                        let text=if dynamic {read(raw)?} else {raw.to_owned()};
                        if !text.trim().is_empty(){label=Some(text);}
                    }
                    if t.image.is_none() && label.as_ref().is_some_and(|s| s.trim().is_empty()) {
                        return Err("Expected a nonempty accessible label".into());
                    }
                    let mut inline = Vec::new();
                    for (slot, &(key, field)) in t.inline.iter().enumerate() {
                        if let Some(name)=key.strip_prefix("$reset=") {
                            if field.is_empty() || read(field)?=="true" {
                                inline.retain(|item:&Inline|matches!(item,Inline::Hidden) || !item.covered_by(t,name));
                            }
                            continue;
                        }
                        let value=read(field)?;
                        if key.starts_with("--") {
                            inline.push(Inline::Variable(slot,CssScalar::parse(&value)));
                        } else if key=="$css" {
                            for decl in value.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                                let (name,raw)=decl.split_once(':').ok_or("Expected a CSS declaration")?;
                                let key=inline_properties::inline_property(name.trim()).filter(|p|p.string)
                                    .ok_or_else(||format!("Unsupported bound style {name}"))?.name;
                                if let Some(item)=Inline::parse(key,raw)?{item.append(&mut inline)}
                            }
                        } else if let Some(item) = Inline::parse(key, &value)? {
                            item.append(&mut inline)
                        }
                    }
                    let disabled = match t.disabled {
                        None | Some("false") => false,
                        Some("true") => true,
                        Some(k) => read(k)?
                            .parse::<bool>()
                            .map_err(|_| format!("Expected boolean {k}"))?,
                    };
                    let mut classes = 0;
                    for (index, path) in t.class_fields.iter().enumerate() {
                        if *path=="$popover-open" && t.popover.is_some() {
                            if self.html_open(&key){classes |= 1 << (index + 13);}
                            continue;
                        }
                        // Short-circuiting must not hide a later class dependency.
                        if let Some(log)=reads && path.contains('|') {
                            for field in path.split('|') {log.borrow_mut().record(field,i);}
                        }
                        for field in path.split('|') {
                        match lookup(field)?.as_str() {
                            "true" => {classes |= 1 << (index + 13);break;},
                            "false" => {}
                            _ => return Err(format!("Expected boolean class field {field}")),
                        }
                        }
                    }
                    if let Some((base,bit))=self.declarations.get(&key).and_then(|v|v.class)
                        {if base==classes {classes ^= bit;}else{expired.push(key.clone());}}
                    if grouped {
                        fragments.push(fragment.clone());
                    }
                    let resolve = |(dynamic, raw): (bool, &str)| {
                        if dynamic {
                            read(raw)
                        } else {
                            Ok(raw.to_owned())
                        }
                    };
                    let bound_role = match t.role_field.map(read).transpose()?.as_deref() {
                        None=>None,
                        Some("list") if t.source_tag=="ul"=>Some("list"),
                        Some("listbox") if t.source_tag=="ul"=>Some("listbox"),
                        Some("listitem") if t.source_tag=="li"=>Some("listitem"),
                        Some("option") if t.source_tag=="li"=>Some("option"),
                        Some("") if matches!(t.source_tag,"ul"|"li")=>None,
                        Some(other) if matches!(t.source_tag,"ul"|"li")=>return Err(format!("Invalid list role: {other}")),
                        Some("listbox") if t.source_tag=="div" && (t.role==Some("listbox") || (t.role==Some("dialog") && t.aria_modal.is_none()))=>Some("listbox"),
                        Some("menu") if t.source_tag=="div" && (t.role==Some("listbox") || (t.role==Some("dialog") && t.aria_modal.is_none()))=>Some("menu"),
                        Some("option") if t.source_tag=="div" && t.role==Some("option")=>Some("option"),
                        Some("menuitemcheckbox") if t.source_tag=="div" && t.role==Some("option")=>Some("menuitemcheckbox"),
                        Some("tree") if t.source_tag=="div" && matches!(t.role,Some("dialog"|"listbox"))=>Some("tree"),
                        Some("group") if t.source_tag=="div" && matches!(t.role,Some("dialog"|"listbox"))=>Some("group"),
                        Some("dialog") if t.source_tag=="div" && t.role==Some("dialog")=>Some("dialog"),
                        Some("alertdialog") if t.source_tag=="div" && t.role==Some("dialog")=>Some("alertdialog"),
                        Some("grid") if t.source_tag=="div" && t.role==Some("dialog") && t.aria_modal.is_none()=>Some("grid"),
                        Some("radiogroup") if t.source_tag=="div" && t.role==Some("dialog") && t.aria_modal.is_none()=>Some("radiogroup"),
                        Some("option") if t.source_tag=="button"=>Some("option"),
                        Some("gridcell") if t.source_tag=="button"=>Some("gridcell"),
                        Some("radio") if t.source_tag=="button"=>Some("radio"),
                        Some(other) if t.source_tag=="div"=>return Err(format!("Unsupported bound role on div: {other}")),
                        Some("menuitem")=>Some("menuitem"),
                        Some("menuitemcheckbox")=>Some("menuitemcheckbox"),
                        Some("menuitemradio")=>Some("menuitemradio"),
                        Some("button")=>Some("button"),
                        Some(other)=>return Err(format!("Unsupported role on button: {other}")),
                    };
                    let boolean = |source: Option<(bool, &str)>| -> Result<bool, String> {
                        match source.map(resolve).transpose()?.as_deref() {
                            Some("true") => Ok(true),
                            Some("false") | None => Ok(false),
                            _ => Err("Expected boolean semantic state".into()),
                        }
                    };
                    let effective_role=bound_role.or(t.role);
                    let tab_unspecified = t.role == Some("tab") || (t.source_tag=="div" && matches!(effective_role,Some("row"|"gridcell"|"treeitem"))) || (matches!(t.source_tag,"li"|"div"|"button") && effective_role==Some("option"));
                    let tab_unspecified = tab_unspecified
                        && t.state.map(resolve).transpose()?.is_none_or(|s| s.is_empty());
                    let mixed = t.role == Some("checkbox")
                        && (boolean(t.indeterminate)? || t.state.map(resolve).transpose()?.as_deref() == Some("mixed"));
                    let index = match t.tab_index.map(resolve).transpose()?.as_deref() {
                        Some("0") => Some(0),
                        Some("-1") => Some(-1),
                        None | Some("") => None,
                        _ => return Err("Expected tabindex 0 or -1".into()),
                    };
                    let vertical = match t.orientation.map(resolve).transpose()?.as_deref() {
                        Some("vertical") => true,
                        None | Some("horizontal") => false,
                        _ => return Err("Invalid aria-orientation".into()),
                    };
                    let number = |v: Option<(bool, &str)>| -> Result<Option<f64>, String> {
                        v.map(resolve)
                            .transpose()?
                            .filter(|s| !matches!(t.role,Some("spinbutton"|"progressbar")) || !s.is_empty())
                            .map(|s| {
                                s.parse::<f64>()
                                    .ok()
                                    .filter(|x| x.is_finite())
                                    .ok_or_else(|| "Expected finite numeric value".to_string())
                            })
                            .transpose()
                    };
                    let range = if t.role == Some("progressbar") {
                        let lower=number(t.value_min)?;
                        let upper=number(t.value_max)?;
                        let min = lower.unwrap_or(0.);
                        let max = upper.unwrap_or(100.);
                        let now = number(t.value_now)?;
                        let max = if t.native_choice && max <= 0. { 1. } else { max };
                        let now = if t.native_choice { now.map(|v|v.clamp(0.,max)) } else { now };
                        if min >= max || now.is_some_and(|x| x < min || x > max) {
                            return Err("Invalid progress range".into());
                        }
                        if !t.native_choice && lower.is_none() && upper.is_none() && now.is_none() {None} else {Some((min, max, now))}
                    } else {
                        None
                    };
                    let optional_bool=|source:Option<(bool,&str)>| -> Result<Option<bool>,String> {
                        match source.map(resolve).transpose()?.as_deref() {
                            None|Some("")=>Ok(None),Some("true")=>Ok(Some(true)),Some("false")=>Ok(Some(false)),
                            _=>Err("Expected optional boolean state".into())
                        }
                    };
                    let placement = t.popup_placement.map(resolve).transpose()?;
                    let (placement, ordered_placements) = match placement.as_deref() {
                        Some(list) if list.contains(',') => {
                            let entries = list.split(',').map(|item| Ok(match item.trim() {
                                // @overlay_candidates
                                _ => return Err(format!("Invalid physical overlay placement: {item}")),
                            })).collect::<std::result::Result<Box<[_]>,String>>()?;
                            (None, Some(entries))
                        }
                        single => (single, None),
                    };
                    let accessible_disabled = optional_bool(t.aria_disabled)?;
                    let container = matches!(effective_role,Some("tree"|"treeitem"|"group"|"listbox"|"menu")) || matches!(t.source_tag,"ul"|"li") || t.source_tag == "div" && matches!(t.role,None|Some("toolbar"|"group"|"listbox"|"menu"|"option"|"menuitemcheckbox"));
                    let focusable_disabled = !disabled && !container && accessible_disabled==Some(true);
                    let disabled = disabled || focusable_disabled;
                    let controls = t
                        .controls
                        .map(resolve)
                        .transpose()?
                        .filter(|s| !s.is_empty());
                    // @single_control_check
                    if let Some(w)=self.row_window.filter(|w|w.root==i) {
                        if pos==w.first && pos>0 {inline.push(Inline::Measure("$window-top",UsedScalar::Px(pos as f32*w.height)));}
                        if pos+1==w.end && w.end<w.len {inline.push(Inline::Measure("$window-bottom",UsedScalar::Px((w.len-w.end) as f32*w.height)));}
                    }
                    scope_rows.push(row);
                    result.push(Desired {
                        preserved,
                        graphics: t.graphics.map(|(drawing, path)| read(path).map(|key| (drawing, key))).transpose()?,
                        semantics: Semantics {
                            table_position: None,
                            data_attrs: if t.data_attrs.is_empty() && t.orientation.is_none(){None}else{
                                let mut attrs=Vec::with_capacity(t.data_attrs.len()+1);
                                if t.orientation.is_some(){attrs.push(("aria-orientation".into(),if vertical{"vertical"}else{"horizontal"}.to_owned()));}
                                for &(name,dynamic,raw) in t.data_attrs.iter(){
                                    let value=if dynamic{read(raw)?}else{raw.to_owned()};
                                    if value.is_empty() && matches!(name,"aria-roledescription"|"aria-owns"|"aria-level"|"aria-posinset"|"aria-setsize"){continue;}
                                    attrs.push((name.to_ascii_lowercase(),value));
                                }
                                (!attrs.is_empty()).then(||attrs.into_boxed_slice())
                            },
                            button_attrs:if (t.source_tag=="button" || t.source_tag=="input" && matches!(t.role,Some("radio"|"checkbox"|"switch"))) && (t.entry_name.is_some() || t.entry_value.is_some() || t.choice_name.is_some() || t.choice_value.is_some()){
                                Some(Box::new([t.choice_name.map(read).transpose()?.or_else(||t.entry_name.map(str::to_owned)),
                                    t.choice_value.map(read).transpose()?.or_else(||t.entry_value.map(str::to_owned))]))
                            }else{None},
                            bound_role,
                            choice:if t.source_tag=="input" && matches!(t.role,Some("checkbox"|"radio"|"switch")) {
                                let name=t.choice_name.map(read).transpose()?.unwrap_or_else(||t.entry_name.unwrap_or_default().to_owned());
                                let value=t.choice_value.map(read).transpose()?.unwrap_or_else(||t.entry_value.unwrap_or("on").to_owned());
                                let group=(t.role==Some("radio")).then(||{
                                    if !name.is_empty(){format!("0:name:{name}")}
                                    else if let Some(model)=t.radio_group{model.to_owned()}
                                    else {format!("0:single:{key:?}")}
                                });
                                Some(Box::new(ChoiceFields{name,value,group}))
                            }else{None},
                            draggable:t.draggable.map(resolve).transpose()?.and_then(|s|match s.to_ascii_lowercase().as_str(){"true"=>Some(true),"false"=>Some(false),_=>None}),
                            vector_fields:match t.vector_fields {Some([b,d])=>Some(Box::new([resolve(b)?,resolve(d)?])),None=>None},
                            href:match t.href_field {
                                Some((_,Some(test))) if read(test)?=="false"=>None,
                                Some((path,_))=>Some(read(path)?),
                                None=>t.href.map(str::to_owned),
                            },
                            proposal:t.selection.map(|s|read(s[0])).transpose()?.filter(|s|!s.is_empty() && !s.starts_with('~')),
                            popup_candidates: ordered_placements,
                            popup_placement: match placement {
                                // @top_start_branch
                                Some("above-center") => Some(ui::OverlayPlacement::TopCenter),
                                Some("below-start") => Some(ui::OverlayPlacement::BottomStart),
                                Some("below-left") => Some(ui::OverlayPlacement::BottomLeft),
                                Some("below-right") => Some(ui::OverlayPlacement::BottomRight),
                                Some("left-start") => Some(ui::OverlayPlacement::LeftStart),
                                Some("right-start") => Some(ui::OverlayPlacement::RightStart),
                                None => None,
                                _ => return Err("Invalid popover placement".into()),
                            },
                            popup_point: match (t.popup_x,t.popup_y) {
                                (Some(x),Some(y))=>{
                                    let coordinate=|raw:String|raw.parse::<f32>().ok().filter(|v|v.is_finite()).ok_or("Expected finite point anchor");
                                    Some([coordinate(resolve(x)?)?,coordinate(resolve(y)?)?])
                                }
                                (None,None)=>None,
                                _=>return Err("Incomplete point anchor".into()),
                            },
                            popup_cross_offset:t.popup_cross_offset.map(resolve).transpose()?.map(|raw|raw.trim().strip_suffix("px").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()).ok_or("Expected cross-offset in px")).transpose()?,
                            popup_gap: t.popup_gap_field.map(resolve).transpose()?.map(|raw| {
                                raw.trim().strip_suffix("px").and_then(|v|v.parse::<f32>().ok())
                                    .filter(|v|v.is_finite() && *v>=0.).ok_or("Expected a nonnegative popover gap in px")
                            }).transpose()?,
                            popup_height: t.popup_height.map(resolve).transpose()?.map(|raw| {
                                raw.parse::<f32>().ok().filter(|x| x.is_finite() && *x>0.).ok_or("Expected a positive finite popover height")
                            }).transpose()?,
                            // Optional component IDs project to an empty string when absent.
                            element_id: t.element_id.map(resolve).transpose()?.filter(|id| !id.is_empty()),
                            aria_hidden: boolean(t.aria_hidden)?,
                            label_for: t.label_for.map(resolve).transpose()?.filter(|id| !id.is_empty()),
                            required: boolean(t.required)? || boolean(t.aria_required)?,
                            labelled_by: t.labelled_by.map(resolve).transpose()?,
                            described_by: match (t.described_by.map(resolve).transpose()?,t.slot_description.map(resolve).transpose()?) {
                                (Some(a),Some(b))=>Some(format!("{a} {b}")),
                                (a,b)=>a.or(b),
                            },
                            description: t.aria_description.map(resolve).transpose()?.filter(|s|!s.is_empty()),
                            aria_sort: t.aria_sort.map(resolve).transpose()?.filter(|v| !v.is_empty()),
                            aria_current: t.aria_current.map(resolve).transpose()?.filter(|v| !v.is_empty()),
                            aria_modal: t.aria_modal.map(|v| boolean(Some(v))).transpose()?,
                            inert: boolean(t.inert)?,
                            tree_checked: if effective_role==Some("treeitem"){
                                match t.checked_field.map(resolve).transpose()?.as_deref(){
                                    Some("mixed")=>Some(None),
                                    _=>optional_bool(t.checked_field)?.map(Some)
                                }
                            }else{None},
                            aria_multiselectable: if matches!(effective_role,Some("listbox"|"tree")){optional_bool(t.aria_multiselectable)?}else{None},
                            aria_busy: match t.aria_busy.map(resolve).transpose()?.as_deref() {
                                Some("true")=>Some(true),Some("false")=>Some(false),None|Some("")=>None,
                                _=>return Err("Expected boolean aria-busy".into()),
                            },
                            aria_pressed: match t.aria_pressed.map(resolve).transpose()?.as_deref() {
                                None|Some("")=>None,
                                Some(_) if effective_role!=Some("button")=>return Err("aria-pressed requires a button".into()),
                                Some("true")=>Some(true),Some("false")=>Some(false),
                                _=>return Err("Expected boolean aria-pressed".into()),
                            },
                            expanded: if effective_role==Some("treeitem"){optional_bool(t.expanded)?}else{t.expanded.map(|v| boolean(Some(v))).transpose()?},
                            active_descendant:t.active_descendant.map(resolve).transpose()?.filter(|id|!id.is_empty()),
                            owns: t.owns_binding().map(resolve).transpose()?.filter(|s|!s.is_empty()),
                            controls,
                            accessible_disabled,
                            focusable_disabled,
                            mixed,
                            tab_unspecified,
                            index,
                            vertical,
                            range,
                            slider: if t.role==Some("slider"){
                                let field=|x:Option<(bool,&str)>|x.map(resolve).transpose().map(|s|s.unwrap_or_default());
                                let value=field(t.value_now)?;
                                let attr=if matches!(t.value_now,Some((false,_))){value.as_str()}else{""};
                                let limits=ruvue_runtime::range::Range::new(&field(t.value_min)?,&field(t.value_max)?,&field(t.range_step)?,attr);
                                Some((limits,limits.value(&value)))
                            }else{None},
                            spin_binding: if t.role==Some("spinbutton"){t.value_now.map(resolve).transpose()?.filter(|v|!v.is_empty())}else{None},
                            spin: if t.role == Some("spinbutton") {
                                Some((number(t.value_min)?, number(t.value_max)?, number(t.value_now)?))
                            } else { None },
                        }.shared(&self.empty_semantics),
                        state: {
                            let value=match bound_role {
                                Some("grid"|"radiogroup"|"tree"|"group")=>false,
                                Some("radio")=>optional_bool(t.checked_field)?.ok_or("Missing aria-checked on radio")?,
                                Some("row"|"gridcell"|"treeitem")=>optional_bool(t.state)?.unwrap_or(false),
                                Some("list"|"listitem"|"listbox"|"menu")=>false,
                                Some("menuitemcheckbox") if t.source_tag=="div"=>optional_bool(t.checked_field)?.ok_or("Missing aria-checked")?,
                                Some("option")=>!tab_unspecified && boolean(t.state)?,
                                Some("button"|"menuitem"|"dialog"|"alertdialog")=>false,
                                Some(_) if t.state.map(resolve).transpose()?.is_none_or(|v|v.is_empty())=>return Err("Checkable menu items require aria-checked".into()),
                                _=>!mixed && !tab_unspecified && boolean(t.state)?,
                            };
                            if t.native_choice && let Some(m)=self.mounted.get(&key) {
                                let mut resets=self.reset_choices.borrow_mut();
                                match resets.get(&m.handle).copied() {
                                    Some((baseline,reset)) if m.generation==generation && baseline==value=>reset,
                                    // Retire even if the new model equals the reset value.
                                    Some(_)=>{resets.remove(&m.handle);value}
                                    None=>value,
                                }
                            } else {value}
                        },
                        readonly: boolean(t.readonly)?,
                        constraint_required: boolean(t.required)?,
                        invalid: boolean(t.invalid)?,
                        placeholder: t.placeholder.map(resolve).transpose()?,
                        value_text: t
                            .value_text
                            .map(resolve)
                            .transpose()?
                            .filter(|text|!text.trim().is_empty())
                            .or_else(|| range.and_then(|(_, _, n)| n.map(|x| x.to_string()))),
                        key,
                        parent: parent.clone(),
                        layout_parent: None,
                        text,
                        span_ids,
                        sections,
                        inline,
                        disabled,
                        classes,
                        generation,
                        versions: if t.standard.is_empty(){empty_versions.clone()}else{t.standard.iter().map(|b| b.2.map(read).transpose())
                            // Append reactive names after the fixed generation slots. Changing
                            // just the name must not remount the element or reset other sites.
                            .chain(t.standard.iter().filter_map(|(name,_,_)| {
                                let (field,_)=name.strip_prefix('[')?.split_once(']')?;
                                let field=field.split(':').next()?;
                                Some(read(field).map(Some))
                            }))
                            .collect::<Result<_, _>>()?},
                        label,
                    });
                    Ok(())
                };
                if let Some(list) = t.list {
                    let rows=model.rows(list,inherited)?;
                    if let Some(changes)=changed {
                        if let Some(indices)=changes.indices.get(list){
                            for &index in indices {
                                visit(Some(rows.get(index).ok_or("Missing changed row")?),index)?;
                            }
                        }
                    } else {
                        let indices=self.row_window.filter(|w|w.root==i).map_or(0..rows.len(),|w|w.first..w.end);
                        for index in indices {visit(Some(&rows[index]),index)?;}
                    }
                } else {
                    visit(inherited,0)?
                }
            }
            if local.is_none() {scopes[i] = start..result.len();}
        }
        if grouped {
            // Sort siblings locally and visit them in preorder. A node never
            // needs a copy of the path from the root to its parent.
            let mut siblings=BTreeMap::<Option<&Key>,Vec<usize>>::new();
            for (index,d) in result.iter().enumerate(){
                siblings.entry(d.parent.as_ref()).or_default().push(index);
            }
            for row in siblings.values_mut(){
                row.sort_by(|&a,&b|{
                    let local=|i:usize|fragments[i].iter().copied().chain([result[i].key.0,i]);
                    local(b).cmp(local(a))
                });
            }
            let mut stack=siblings.remove(&None).unwrap_or_default();
            let mut rank=vec![0;result.len()];
            let mut next=0;
            while let Some(i)=stack.pop(){
                rank[i]=next;
                next+=1;
                if let Some(children)=siblings.remove(&Some(&result[i].key)){stack.extend(children)}
            }
            if next!=result.len(){return Err("Invalid fragment parent".into())}
            drop(siblings);
            for i in 0..rank.len(){
                while rank[i]!=i{
                    let j=rank[i];
                    rank.swap(i,j);
                    result.swap(i,j);
                }
            }
        }
        if result.iter().any(|d| self.specs[d.key.0].source_tag=="$teleport") {
            // Keys, model bindings and component scopes stay at the declaration.
            // Only DOM edges change. Project before selectors and layout ordering.
            let mut targets = BTreeMap::new();
            for (i,d) in result.iter().enumerate() {
                if self.specs[d.key.0].source_tag!="$teleport" {continue}
                let attr=|name:&str|d.semantics.data_attrs.as_deref()?.iter().find(|a|a.0==name).map(|a|a.1.as_str());
                let disabled=attr("data-disabled")==Some("true");
                let to=attr("data-to").unwrap_or("");
                let dest=if disabled {d.parent.clone()} else {
                    result.iter().enumerate().find(|(j,n)| {
                        let matches=if to=="body" {n.parent.is_none()} else {
                            to.strip_prefix('#').is_some_and(|id| !id.is_empty() && n.semantics.element_id.as_deref()==Some(id))
                        };
                        matches && (*j<i || attr("data-defer")==Some("true") || self.mounted.contains_key(&n.key))
                    }).map(|(_,n)|n.key.clone())
                };
                targets.insert(d.key.clone(),(dest,disabled));
            }
            let mut edges=BTreeMap::<Option<Key>,Vec<usize>>::new();
            let mut tail=Vec::new();
            for (i,d) in result.iter_mut().enumerate(){
                if targets.contains_key(&d.key){continue}
                let mut append=false;
                while let Some((dest,disabled))=d.parent.as_ref().and_then(|k|targets.get(k)){
                    let Some(dest)=dest else {break};
                    append |= !disabled;
                    d.parent=Some(dest.clone());
                }
                if append {tail.push(i)} else {edges.entry(d.parent.clone()).or_default().push(i)}
            }
            for i in tail {edges.entry(result[i].parent.clone()).or_default().push(i)}
            let mut stack=edges.remove(&None).unwrap_or_default();
            stack.reverse();
            let mut nodes=std::mem::take(&mut result).into_iter().map(Some).collect::<Vec<_>>();
            while let Some(i)=stack.pop(){
                let d=nodes[i].take().ok_or("Cyclic Teleport")?;
                if let Some(children)=edges.remove(&Some(d.key.clone())){stack.extend(children.into_iter().rev())}
                result.push(d);
            }
        }
        // Projection and row expansion are complete. Group by actual parent
        // key, not template index. Hidden elements still occupy their slot.
        if local.map_or_else(||self.specs.iter().any(|t| t.mask & 0xf80 != 0), |_|result.iter().any(|d| self.specs[d.key.0].mask & 0xf80 != 0)) {
            let mut edges = BTreeMap::new();
            for (i, d) in result.iter().enumerate() {
                let tag = self.specs[d.key.0].source_tag;
                if matches!(tag,"$before"|"$after"|"$details-content"|"$progress-track"|"$progress-value"){continue;}
                for kind in [None, Some(tag)] {
                    let entry = edges.entry((d.parent.as_ref(), kind)).or_insert((i, None, i));
                    if entry.0 != i && entry.1.is_none() { entry.1 = Some(i); }
                    entry.2 = i;
                }
            }
            let mut positions = vec![0usize; result.len()];
            for ((_, kind), (first, second, last)) in edges {
                if kind.is_some() {
                    positions[first] |= 512;
                    positions[last] |= 1024;
                } else {
                    positions[first] |= 128;
                    positions[last] |= 256;
                    if let Some(i) = second { positions[i] |= 2048; }
                }
            }
            for (d, position) in result.iter_mut().zip(positions) {
                d.classes |= position & self.specs[d.key.0].mask;
            }
        }
        // Evaluate relations on the projected tree. Template adjacency is not
        // sufficient for repeated rows, slots and conditional siblings.
        if result.iter().any(|d| !self.specs[d.key.0].relations.is_empty()) {
            let transient = if let Some(plan)=local {
                plan.states.clone()
            } else if self.has_transient_relations() {
                Self::style_states(scene, &self.mounted)
            } else {BTreeMap::new()};
            // Only real children affect :empty, including display:none nodes.
            let needs_empty=result.iter().any(|d|self.specs[d.key.0].relations.iter().any(|&[_,kind,states,_]|
                kind==11 || (matches!(kind,0..=4|15..=17) && states & (3<<18)!=0)));
            let parents=if needs_empty {
                result.iter().filter(|d| !matches!(self.specs[d.key.0].source_tag,"$before"|"$after"|"$details-content"|"$progress-track"|"$progress-value"))
                    .filter_map(|d| d.parent.as_ref()).collect::<std::collections::BTreeSet<_>>()
            } else {Default::default()};
            // Single email address syntax. A missing optional value is
            // handled by the caller before testing type mismatch.
            fn email_address(value:&str)->bool{
                let Some((local,domain))=value.split_once('@') else {return false;};
                !local.is_empty() && local.bytes().all(|b|b.is_ascii_alphanumeric()
                    || b".!#$%&'*+/=?^_`{|}~-".contains(&b))
                    && domain.split('.').all(|part| (1..=63).contains(&part.len())
                        && !part.starts_with('-') && !part.ends_with('-')
                        && part.bytes().all(|b| b.is_ascii_alphanumeric() || b==b'-'))
            }
            let relation_state=|d:&Desired|{
                let flags=transient.get(&d.key).copied().unwrap_or_default() & 63;
                // ARIA-disabled controls can still be hovered, pressed and focused.
                // Only HTML-disabled controls match :disabled.
                let flags=if d.disabled && !d.semantics.focusable_disabled {(flags & !3)|8} else {flags};
                // Read the projected value, including edits and model resets,
                // before mounting. An empty editor without a hint is distinct.
                let hint=d.placeholder.is_some() && d.text.as_deref()==Some("") && self.specs[d.key.0].editor.is_some();
                let leaf=matches!(self.specs[d.key.0].source_tag,"input"|"img"|"br"|"hr");
                let has_text=!leaf && (!d.inline.is_empty() || if d.sections.is_empty() {
                    d.text.as_ref().is_some_and(|v|!v.is_empty())
                }else{
                    self.specs[d.key.0].runs.iter().zip(&d.sections).any(|(r,v)|r.0!=GENERATED_RUN && !v.is_empty())
                });
                let empty=needs_empty && !has_text && !parents.contains(&d.key);
                // A missing progress value is indeterminate. A numeric zero is
                // determinate. Do not change checkbox or ARIA semantics.
                let indeterminate=d.semantics.mixed || (self.specs[d.key.0].source_tag=="progress"
                    && matches!(d.semantics.range,Some((_,_,None))));
                let spec=&self.specs[d.key.0];
                let mut validation=if d.constraint_required {1<<21} else {1<<22};
                if !d.disabled && !d.readonly {
                    let valid=if matches!(spec.role,Some("checkbox"|"switch")) {
                        !d.constraint_required || d.state
                    } else {
                        let text=d.text.as_deref().unwrap_or_default();
                        let email=spec.relations.iter().any(|row|matches!(row[1],0..=4|15..=17) && row[2]&(1<<29)!=0);
                        let value=if email {text.trim_matches(|c:char|c.is_ascii_whitespace())} else {text};
                        if value.is_empty(){ !d.constraint_required } else { !email || email_address(value) }
                    };
                    validation |= if valid {1<<23} else {1<<24};
                }
                validation | (usize::from(empty)<<18) | (flags<<2) | usize::from(d.state) | (usize::from(indeterminate)<<1) | (usize::from(hint)<<8)
            };
            // Rows carry required and forbidden states in two nine-bit
            // fields. Forbidden local classes occupy bits 0..7 of the last
            // column, separate from the positive class bits at 13..20.
            let satisfies=|actual:usize,active:usize,states:usize,classes:usize|{
                // Preserve both nine-bit fields. Bits 18 and 19 require or forbid :empty.
                let positive=states & (511 | (1<<18) | (15<<21));
                let forbidden=((states>>9)&511) | ((states & (1<<19))>>1) | ((states>>4)&(15<<21));
                let required=classes & (255<<13);
                actual & positive == positive && actual & forbidden == 0
                    && active & required == required && active & ((classes & 255)<<13) == 0
            };
            // Filter against all projected siblings before applying the subject selector.
            let mut filtered=BTreeMap::new();
            let mut filtered_counts=BTreeMap::new();
            // Count actual element siblings, including hidden nodes, after expansion.
            let positional = result.iter().any(|d|self.specs[d.key.0].relations.iter().any(|r|matches!(r[1],5..=15|18..=29)));
            let mut totals = BTreeMap::new();
            let mut ranks = Vec::new();
            if positional {
                for (i,d) in result.iter().enumerate() {
                    if matches!(self.specs[d.key.0].source_tag,"$before"|"$after"|"$details-content"|"$progress-track"|"$progress-value"){ranks.push([0,0]);continue;}
                    let actual=relation_state(d);
                    for &[bit,kind,states,classes] in self.specs[d.key.0].relations.iter(){
                        if kind==15 && satisfies(actual,d.classes,states,classes) {
                            filtered.entry((i,bit)).or_insert_with(||{
                                let n=filtered_counts.entry((d.parent.as_ref(),bit)).or_insert(0i64);
                                *n+=1;
                                *n
                            });
                        }
                    }
                    let mut rank=[0i64;2];
                    for (slot,tag) in [None,Some(self.specs[d.key.0].source_tag)].into_iter().enumerate(){
                        let n=totals.entry((d.parent.as_ref(),tag)).or_insert(0i64);
                        *n+=1;
                        rank[slot]=*n;
                    }
                    ranks.push(rank);
                }
            }
            let mut inherited = BTreeMap::new();
            let mut siblings = BTreeMap::new();
            let mut bits = vec![0usize; result.len()];
            let mut pending_paths=Vec::new();
            let mut pending_siblings=Vec::new();
            // A following sibling contributes to earlier subjects. Keep a separate
            // adjacent and cumulative mask per parent, even across nested rows.
            if result.iter().any(|d|self.specs[d.key.0].relations.iter().any(|r|matches!(r[1],16|17))) {
                let mut following=BTreeMap::new();
                for (i,d) in result.iter().enumerate().rev() {
                    let t=&self.specs[d.key.0];
                    if matches!(t.source_tag,"$before"|"$after"|"$details-content"|"$progress-track"|"$progress-value"){continue;}
                    let pair=following.entry(d.parent.as_ref()).or_insert((0usize,0usize));
                    bits[i]|=pair.0|pair.1;
                    pair.0=0;
                    let actual=relation_state(d);
                    for &[bit,kind,states,classes] in t.relations.iter(){
                        if matches!(kind,16|17) && satisfies(actual,d.classes,states,classes) {
                            if kind==16 {pair.0|=bit;} else {pair.1|=bit;}
                        }
                    }
                }
            }
            for (i,d) in result.iter().enumerate() {
                if matches!(self.specs[d.key.0].source_tag,"$before"|"$after"|"$details-content"|"$progress-track"|"$progress-value"){continue;}
                let mut sources=[0usize;5];
                let actual=relation_state(d);
                for &[bit,kind,checked,classes] in self.specs[d.key.0].relations.iter(){
                    if matches!(kind,15..=17|30) {continue;}
                    if kind>=5 {
                        if kind==11 {
                            if actual & (1<<18)!=0 {bits[i]|=bit;}
                            continue;
                        }
                        // Kinds 18..23 test direct children, 24..29 descendants.
                        // The subject must match, but the rank counts all siblings.
                        let axis=if kind>=18 {
                            if !filtered.contains_key(&(i,bit)){continue;}
                            5+(kind-18)%6
                        } else {kind};
                        let typed=matches!(axis,7|8|10);
                        let tag=typed.then_some(self.specs[d.key.0].source_tag);
                        let (count,rank)=if matches!(kind,13|14) {
                            let Some(&rank)=filtered.get(&(i,bit)) else {continue;};
                            (filtered_counts[&(d.parent.as_ref(),bit)],rank)
                        } else {(totals[&(d.parent.as_ref(),tag)],ranks[i][typed as usize])};
                        let position=if matches!(axis,6|8|14){count+1-rank}else{rank};
                        let step=checked as i32 as i64;
                        let delta=position-(classes as i32 as i64);
                        let matched=if matches!(axis,9|10) {count==1} else if step==0 {delta==0}
                            else {delta%step==0 && delta/step>=0};
                        if matched {
                            match kind {
                                12|18..=23=>sources[2]|=bit,
                                24..=29=>sources[1]|=bit,
                                _=>bits[i]|=bit,
                            }
                        }
                        continue;
                    }
                    if satisfies(actual,d.classes,checked,classes) { sources[kind]|=bit; }
                }
                // A link may only propagate after its suffix has matched
                // on this exact node. Resolve deepest projected nodes first.
                for &[bit,kind,dependency,_] in self.specs[d.key.0].relations.iter(){
                    if kind==30 && (sources[3]|sources[4]) & bit != 0 {
                        pending_siblings.push((i,bit,dependency,sources[3]&bit!=0));
                        sources[3]&=!bit;
                        sources[4]&=!bit;
                    }
                    if kind==30 && (sources[1]|sources[2]) & bit != 0 {
                        pending_paths.push((i,bit,dependency,sources[2]&bit!=0));
                        sources[1]&=!bit;
                        sources[2]&=!bit;
                    }
                }
                bits[i]|=sources[0];
                let previous=siblings.entry(d.parent.as_ref()).or_insert((0usize,0usize));
                bits[i]|=previous.0|previous.1;
                previous.0=sources[3];
                previous.1|=sources[4];
                let mut parent=d.parent.as_ref();
                let mut flags=sources[1]|sources[2];
                while let Some(key)=parent {
                    if flags==0 {break;}
                    let Some(&index)=inherited.get(key) else {
                        // Fixed plans include the outermost potential subject
                        // and all witnesses. No omitted ancestor consumes flags.
                        if local.is_some() { break; }
                        return Err("Missing parent for CSS relation".into());
                    };
                    bits[index]|=flags;
                    flags=sources[1];
                    let ancestor:&Desired=&result[index];
                    parent=ancestor.parent.as_ref();
                }
                inherited.insert(&d.key,i);
            }
            for (i,bit,dependency,direct) in pending_paths.into_iter().rev(){
                if bits[i]&dependency==0 {continue;}
                let mut parent=result[i].parent.as_ref();
                while let Some(key)=parent {
                    let Some(&index)=inherited.get(key) else {return Err("Missing parent for CSS path".into());};
                    bits[index]|=bit;
                    if direct {break;}
                    parent=result[index].parent.as_ref();
                }
            }
            // Descendant evidence is complete now. Distribute only from
            // siblings whose own tests and relative predicate both matched.
            if !pending_siblings.is_empty() {
                siblings.clear();
                let mut pending=pending_siblings.into_iter().peekable();
                for (i,d) in result.iter().enumerate() {
                    if matches!(self.specs[d.key.0].source_tag,"$before"|"$after"|"$details-content"|"$progress-track"|"$progress-value"){continue;}
                    let previous=siblings.entry(d.parent.as_ref()).or_default();
                    bits[i]|=previous.0|previous.1;
                    previous.0=0;
                    while let Some((_,bit,dependency,adjacent))=pending.next_if(|row|row.0==i) {
                        if bits[i]&dependency==0 {continue;}
                        if adjacent {previous.0|=bit;} else {previous.1|=bit;}
                    }
                }
            }
            for (d,flags) in result.iter_mut().zip(bits){
                d.classes|=flags & self.specs[d.key.0].mask;
            }
        }
        // Selector ranks and relations use the source tree. Only layout groups
        // disclosure body siblings under the generated content box.
        if local.is_none() && self.specs.iter().any(|t|t.source_tag=="$details-content") {
            let mut boxes=BTreeMap::new();
            for d in &mut result {
                let Some(parent)=&d.parent else {continue};
                match self.specs[d.key.0].source_tag {
                    "$details-content"=>{boxes.insert(parent.clone(),d.key.clone());}
                    "summary"|"$before"|"$after"=>{}
                    _=>if let Some(wrapper)=boxes.get(parent){d.parent=Some(wrapper.clone());}
                }
            }
        }
        // Preserve logical parentage for cascade, events and focus. Only native
        // sibling order and scene attachment use the flattened layout tree.
        let mut projections = BTreeMap::new();
        let viewport = result.first().map(|d|d.key.clone());
        for d in &mut result {
            d.layout_parent = d.parent.as_ref().map(|p|projections.get(p).unwrap_or(p).clone());
            if self.specs[d.key.0].fixed {
                d.layout_parent = viewport.clone();
            }
            if self.specs[d.key.0].contents {
                let owner = d.layout_parent.clone().ok_or("Root cannot have display:contents")?;
                projections.insert(d.key.clone(), owner);
            }
        }
        Ok(result)
    }
    fn style_states(scene: &Scene, mounted: &MountTable<Mounted>) -> BTreeMap<Key, usize> {
        let mut states = BTreeMap::new();
        let focus = scene.focused();
        let hover = scene./* @style_hover */hovered_node();
        let pressed = scene./* @style_press */pressed_node();
        if focus.is_none() && hover.is_none() && pressed.is_none() {return states;}
        for (key, m) in mounted.iter() {
            let h = Some(m.handle);
            let mut flags = usize::from(h == hover) | (usize::from(h == pressed) << 1);
            if h == focus {
                let state = scene.control_state(m.handle).unwrap_or_default();
                flags |= 16
                    | 32
                    | (if scene.last_input_modality() == Some(ui::InputModality::Keyboard) { 64 | 4096 } else { 0 })
                    | ((state.focus_visible as usize) << 2)
                    | ((state.pressed as usize) << 1);
            }
            if flags == 0 {
                continue;
            }
            *states.entry(key.clone()).or_default() |= flags;
            flags &= 1 | 2 | 16 | 4096;
            let mut parent = m.parent.as_ref();
            while let Some(k) = parent {
                *states.entry(k.clone()).or_default() |= flags;
                parent = mounted[k].parent.as_ref();
            }
        }
        states
    }
    fn window_offset(&self,scene:&Scene,parent:usize)->f64 {
        self.mounted.iter().find(|(k,_)|k.0==parent)
            .and_then(|(_,m)|scene.scroll_range(m.handle)).map_or(0.,|r|r.0)
    }
    fn fixed_window(&self, scene:&Scene, model:&Model, parent:usize)->Result<RowWindow,String>{
        if self.specs[parent+1..].iter().any(|t|t.windowed) {
            return Err("Only one fixed windowing viewport per view is supported".into());
        }
        let mut children=self.specs.iter().enumerate().filter(|(_,t)|t.parent==Some(parent));
        let (root,t)=children.next().ok_or("Window requires a keyed repeat")?;
        if children.next().is_some() || t.key.is_none() || !t.fragments.is_empty(){
            return Err("Window requires one direct keyed repeat".into());
        }
        let list=t.list.ok_or("Missing window list")?;
        let len=model.rows(list,None)?.len();
        let (container,_,extra)=(self.specs[parent].style)(0,scene.logical_size());
        let (row,_,_)=(t.style)(0,scene.logical_size());
        let fixed=|d:Dimension|->Result<f32,String>{
            let raw=d.into_raw();
            if raw.tag()!=Dimension::length(0.).into_raw().tag() || !(raw.value()>0.) {
                return Err("Window requires positive fixed CSS heights".into());
            }
            Ok(raw.value())
        };
        if !matches!(extra,Extras::Panel(_,[_,true],..))
            || container.flex_direction!=ui::taffy::FlexDirection::Column || row.flex_shrink!=0. {
            return Err("Window requires vertical scrolling and non-shrinking rows".into());
        }
        let plain:Style=Default::default();
        if container.display!=ui::taffy::Display::Flex || container.flex_wrap!=plain.flex_wrap
            || container.gap.height!=plain.gap.height || container.padding.top!=plain.padding.top
            || container.padding.bottom!=plain.padding.bottom || container.border.top!=plain.border.top
            || container.border.bottom!=plain.border.bottom || row.margin.top!=plain.margin.top
            || row.margin.bottom!=plain.margin.bottom || row.flex_grow!=0. || row.position==ui::taffy::Position::Absolute {
            return Err("Fixed windowing requires unwrapped flex, no vertical gap, padding, border or row margins, and no growing or absolute rows".into());
        }
        let mut w=RowWindow{parent,root,height:fixed(row.size.height)?,view:fixed(container.size.height)?,len,first:0,end:0};
        (w.first,w.end)=w.range(self.window_offset(scene,parent));
        Ok(w)
    }
    fn has_transient_relations(&self) -> bool {
        self.specs.iter().any(|t|t.relations.iter().any(|r|(r[1]<5 || matches!(r[1],15..=17)) && (r[2] | (r[2]>>9)) & 0xdc != 0))
    }
    fn viewport_changed(&self,scene:&Scene)->bool {
        self.viewport != scene.logical_size() || self.media_scale!=media_scale(scene) || (!EXTRA_AXES[2].is_empty() && self.physical_viewport!=scene.physical_size())
    }
    fn layout_hover_changed(&self, scene: &Scene) -> bool {
        self.interaction.is_some_and(|last| last.hover != scene./* @style_hover */hovered_node())
    }
    fn needs_refresh(&self, scene: &Scene, model: &Model) -> bool {
        self.sample_refresh(scene, model, &mut None)
    }
    fn sample_refresh(&self, scene: &Scene, model: &Model, sampled: &mut Option<Interaction>) -> bool {
        if let Some(w)=self.row_window
            && w.range(self.window_offset(scene,w.parent))!=(w.first,w.end) {return true}
        if !self.html_popovers.borrow().pending.is_empty() || self.light_dismiss.borrow().tab.is_some() || !self.light_dismiss.borrow().queue.is_empty(){return true;}
        if self.viewport_changed(scene) || self.appearance != scene.appearance() {
            return true;
        }
        // All pseudo-class inputs used by style_states are unchanged. Model
        // updates, appearance and viewport changes take their own paths.
        let input = self.fixed.as_ref().map_or_else(|| Interaction::read(scene),
            |index| self.fixed_input(scene, index));
        if self.interaction == Some(input) {return false;}
        // A fixed tree has no overlays, editors or portals. Only the immediate
        // refresh may reuse this sample, before any changes to the scene.
        if self.fixed.is_some() && self.html_popovers.borrow().restore.is_none() {
            *sampled = Some(input);
        }
        // @reconcile_stationary
        // @scroll_navigation_refresh
        if let Some(index)=&self.fixed {
            let states=self.fixed_states(index, input);
            return !self.changed_states(index,&states).is_empty();
        }
        if self.has_transient_relations() {return true;}
        if self.watched.is_empty() {
            return false;
        }
        let states = Self::style_states(scene, &self.mounted);
        self.watched.iter().any(|k| {
            let m = &self.mounted[k];
            let t = &self.specs[k.0];
            let flags = states.get(k).copied().unwrap_or_default();
            let flags = if m.disabled && !m.semantics.focusable_disabled {
                8 | (flags & (4 | 16 | 32 | 64 | 4096))
            } else {
                flags
            };
            let theme = usize::from(t.system && scene.appearance() == ui::Appearance::Dark);
            let parent = if let Some(i)=t.parent.filter(|i|self.specs[*i].source_tag=="$teleport"){self.teleport_variant(scene,model,i,k.row())}else{m.parent.as_ref().map_or(0, |k| self.mounted[k].variant)};
            m.variant
                != (t.select)(
                    style_group(self.reduce_motion && t.motion_sensitive, t.viewport_sensitive, scene, model.switches, theme),
                    parent,
                    (flags & t.mask) | m.classes,
                )
        })
    }
    fn popup_ancestor(&self, index: usize) -> Option<usize> {
        let mut parent = self.specs[index].parent;
        while let Some(i) = parent {
            if self.specs[i].popup.is_some() {
                return Some(i);
            }
            parent = self.specs[i].parent;
        }
        None
    }

    fn image_events(&self, events: Vec<ImageEvent>) {
        // @resource_events
        let _ = events;
    }
    fn needs_standard_input(&self)->bool {
        self.specs.iter().any(|s|s.role==Some("slider") || matches!(s.draggable,Some((true,_)|(false,"true"))) || !s.standard.is_empty() /* @auto_drag */ || s.popover.is_some_and(|p|!p[0].is_empty()))
    }

    fn sync(&mut self, scene: &mut Scene, model: &Model) -> Result<(), String> {
        self.sync_sampled(scene, model, None)
    }

    fn sync_sampled(&mut self, scene: &mut Scene, model: &Model, sampled: Option<Interaction>) -> Result<(), String> {
        css_batch(scene, |scene| self.sync_batch(scene, model, sampled,None))
    }

    fn sync_batch(&mut self, scene: &mut Scene, model: &Model, sampled: Option<Interaction>,source:Option<(&Live,&Scene)>) -> Result<(), String> {
        // @retained_hover_start
        // @scroll_navigation_start
        self.dismiss_popovers(scene);
        // @blur_closed_popover
        // @dom_route_start
        let focus = scene.focused();
        self.sync_view(scene, model, sampled.filter(|input| input.focus == focus),source)?;
        self.popover_autofocus(scene)?;
        // Mounting or dismissing an overlay can transfer focus after style selection.
        // Resolve the affected selectors once before presenting the same frame.
        if focus != scene.focused() && self.needs_refresh(scene, model) {
            self.sync_view(scene, model, None,source)?;
        }
        if !self.reset_choices.borrow().is_empty() {
            let mut resets=self.reset_choices.borrow_mut();
            resets.retain(|h,_|scene.properties(*h).is_ok());
        }
        // @dom_route_sync
        if self.needs_standard_input(){return Err("Standard events require Ruvis raw-input, edit-preview, activation-preview and motion-events revision 1".into())}
        // @dom_route_sync_end
        // @surface_sync
        // @graphics_sync
        // @image_sync
        self.commit_popovers(scene)?;
        // @scroll_navigation_end
        Ok(())
    }

    // @native_order_methods

    fn reconcile_order(
        &mut self,
        scene: &mut Scene,
        desired: &[Desired],
        top: Option<usize>,
        branch: bool,
        _orders: &mut Vec<(Key, Vec<Key>)>,
    ) -> Result<(Vec<bool>, MountTable<Mounted>, Option<usize>), String> {
        // No previous handles can be retained, retired or moved on first mount.
        if !branch && self.order.is_empty() && self.mounted.is_empty() {
            return Ok((vec![false;desired.len()], std::mem::take(&mut self.mounted), top));
        }
        // Old positions are shared by the prefix fallback and native reorder preflight.
        let positions: std::collections::HashMap<_, _> = self
            .order
            .iter()
            .filter(|k| !branch || k.row().is_empty())
            .enumerate()
            .map(|(i, k)| (k.clone(), i))
            .collect();
        // Count changes of ordinal among surviving siblings. A prepend alone
        // does not move every retained row, and a new generation is not a move.
        if let Some(profile) = &mut self.profile {
            let mut groups = BTreeMap::new();
            for d in desired {
                if let Some(old) = self.mounted.get(&d.key)
                    && old.layout_parent() == &d.layout_parent && old.generation == d.generation
                    && let Some(&index) = positions.get(&d.key)
                {
                    groups.entry(&d.layout_parent).or_insert_with(Vec::new).push(index);
                }
            }
            for order in groups.values().filter(|v|!v.is_sorted()) {
                let mut previous = order.clone();
                previous.sort_unstable();
                profile.moved += order.iter().zip(previous).filter(|(a,b)|**a!=*b).count();
            }
        }
        let mut moved=BTreeSet::new();
        if self.specs.iter().any(|t|t.source_tag=="$teleport") {
            for d in desired {
                if let Some(old)=self.mounted.get(&d.key)
                    && old.layout_parent() != &d.layout_parent && old.generation==d.generation
                    && let Some(dest)=d.layout_parent.as_ref()
                    && let Some(parent)=self.mounted.get(dest)
                {
                    if let Some(focus)=scene.focused(){
                        let mut ancestor=Some(focus);
                        while let Some(node)=ancestor {
                            if node==old.handle {
                                scene.blur_if_focused(focus).map_err(|e|format!("Teleport blur: {e:?}"))?;
                                break
                            }
                            ancestor=scene.node_parent(node);
                        }
                    }
                    // @reparent
                    moved.insert(dest.clone());
                }
            }
        }
        let batch = if moved.is_empty(){
            !branch && self.plan_child_order(scene,desired,&positions,_orders)?
        }else{
            for parent in moved {
                let keys=desired.iter().filter(|d|d.layout_parent.as_ref()==Some(&parent)).map(|d|d.key.clone()).collect();
                _orders.push((parent,keys));
            }
            true
        };
        let mut cursor = BTreeMap::new();
        let mut keep = std::collections::HashSet::with_capacity(positions.len().min(desired.len()));
        for d in desired {
            if batch {
                if positions.contains_key(&d.key) { keep.insert(&d.key); }
                continue;
            }
            // Prefix fallback for partial branches and independent floating roots.
            let start = cursor.entry(d.layout_parent.clone()).or_insert(0);
            if d.layout_parent.as_ref().is_none_or(|k| keep.contains(k))
                && let Some(pos) = positions.get(&d.key).filter(|pos| **pos >= *start)
            {
                keep.insert(&d.key);
                *start = pos + 1;
            } else {
                *start = usize::MAX
            }
        }
        // @graphics_remove
        // Each overlay lives under the scene root, even when logically nested.
        // Remove inner overlays first so restoration targets are still live.
        for k in self.order.iter().rev() {
            if (self.specs[k.0].popup.is_some() || self.specs[k.0].popover.is_some_and(|p|!p[0].is_empty())) && !keep.contains(k) {
                let h = self.mounted[k].handle;
                if scene.properties(h).is_ok() {
                    // @retire_dialog_handle
                    scene.remove(h).map_err(|e| format!("Close popup: {e:?}"))?;
                }
                // @tab_origin
                // @anchored_toggle_close
            }
        }
        let opening = top.filter(|i| !keep.iter().any(|k| k.0 == *i));
        let mut old = if branch {
            positions
                .into_keys()
                .map(|k| {
                    let m = self.mounted.remove(&k).unwrap();
                    (k, m)
                })
                .collect()
        } else {
            std::mem::take(&mut self.mounted)
        };
        // @blur_removed_element
        for (k, m) in old.iter() {
            if !self.editor_sources.is_empty() && !keep.contains(k) {
                self.editor_sources.remove(&m.handle);
            }
            // @drop_editor_assignment
            if !keep.contains(k) && m.layout_parent().as_ref().is_some_and(|p| keep.contains(p)) {
                if scene.properties(m.handle).is_ok() {
                    scene.remove(m.handle).map_err(|e| format!("{e:?}"))?;
                }
            }
        }
        // For a plain keyed repeat, drop retired entries while the validated
        // membership set is available. A replaced generation still needs
        // its predecessor during reconciliation, so leave that case alone.
        if !branch && self.flat.is_some() && self.editors.is_empty()
            && old.len()>keep.len() && !keep.is_empty()
            && desired.iter().all(|d|keep.contains(&d.key) || !old.contains_key(&d.key))
            && let MountTable::Keyed(map)=&mut old
        {
            map.retain(|key,_|keep.contains(key));
        }
        // Retain borrowed keys only for retirement. Mount in desired order
        // with a compact positional mask, without holding another owned key set.
        let retained=desired.iter().map(|d|keep.contains(&d.key)).collect();
        Ok((retained, old, opening))
    }

    fn flat_index(&self, model: &Model) -> Option<FlatRows> {
        if self.specs.iter().any(|t|t.source_tag=="$teleport"){return None}
        if model.revisions.is_empty() || self.global_in_row.get() {
            return None;
        }
        let mut index = FlatRows {
            switches: model.switches,
            ..Default::default()
        };
        let mut scope: Vec<Option<&'static str>> = Vec::new();
        let mut keys = Vec::with_capacity(self.specs.len());
        for t in self.specs.iter() {
            // Composite navigation and grouped fragments may cross row boundaries.
            if !t.fragments.is_empty()
                || t.element_id.is_some()
                || t.active_descendant.is_some() || t.controls.is_some() || t.owns_binding().is_some()
                || t.labelled_by.is_some()
                || t.described_by.is_some()
                || t.label_for.is_some()
                || t.slot_description.is_some()
                || t.tab_index.is_some()
                || t.popup.is_some()
                || t.popover.is_some()
                || t.switch.is_some()
                || t.native_choice
                || !matches!(t.role, None | Some("button"))
            {
                return None;
            }
            let parent = t.parent.and_then(|p| scope[p]);
            if t.list.is_some() {
                if parent.is_some() || t.key.is_none() {
                    return None;
                }
                let mut ancestor = t.parent;
                while let Some(p) = ancestor {
                    index.containers.insert(Some(p));
                    let a = &self.specs[p];
                    if a.mask != 0
                        || !a.class_fields.is_empty()
                        || !a.inline.is_empty()
                        || a.condition.is_some()
                        || a.role.is_some()
                        || a.disabled.is_some()
                    {
                        return None;
                    }
                    ancestor = a.parent;
                }
            }
            let name = t.list.or(parent);
            if name.is_some() && (t.condition.is_some() || t.editor.is_some() || t.image.is_some())
            {
                return None;
            }
            if let Some(list)=name {
                *index.widths.entry(list.to_owned()).or_default()+=1;
            }
            keys.push(t.key.or_else(||t.parent.and_then(|p|keys[p])));
            scope.push(name);
        }
        // The partial plan contains every non-row node. Removing unchanged rows
        // can affect sibling order at the repeat parent, and can remove evidence
        // for :has() from any row descendant. Keep both boundaries complete.
        // Relations in other branches still see their entire projected tree.
        let parents:BTreeSet<_>=self.specs.iter().filter(|t|t.list.is_some()).map(|t|t.parent).collect();
        // Unfiltered ordinal predicates are emitted on every template so the
        // planner can count siblings. Their result is local and discarded on
        // nodes without that mask bit. Path dependencies may still consume it.
        let path_bits=self.specs.iter().flat_map(|t|t.relations.iter())
            .filter(|r|r[1]==30).fold(0usize,|bits,r|bits|r[2]);
        if self.specs.iter().zip(&scope).any(|(t, row)|
            (row.is_some() || parents.contains(&t.parent))
                && (t.mask & 0xf80 != 0 || t.relations.iter().any(|&[bit,kind,_,_]|
                    !matches!(kind,5..=10) || (t.mask|path_bits)&bit!=0))) {
            return None;
        }
        let mut positions = BTreeMap::new();
        for key in &self.order {
            if let Some(list) = scope[key.0] {
                let position = positions.entry(key.0).or_insert(0usize);
                if model.lists.get(list)?.get(*position)?.get(keys[key.0]?)? != key.row() {
                    return None;
                }
                index
                    .handles
                    .insert(self.mounted[key].handle, (list, *position));
                *position += 1;
            } else {
                index.base.insert(key.0);
            }
        }
        Some(index)
    }

    // flat_index already rules out witnesses in a repeat and dependencies
    // across its sibling boundary. Only skip selectors whose participants
    // are mounted in the unchanged base. Missing templates fail closed.
    fn row_selectors_local(&self,flat:&FlatRows)->bool {
        self.specs.iter().enumerate().all(|(i,t)|
            (t.relations.is_empty() && t.mask & 0xf80==0) || flat.base.contains(&i))
    }

    fn selection(
        &self,
        scene: &Scene,
        model: &Model,
        changes: &mut RowChanges,
    ) -> Result<(), &'static str> {
        if changes.structural {
            return Err("structure");
        }
        let Some(index) = &self.flat else {
            return Err("scope");
        };
        if !changes.fields.is_empty() && self.specs.iter().any(|t|
            t.list.zip(t.key).is_some_and(|(name,key)|changes.fields.get(name).is_some_and(|fields|fields.contains(key)))) {
            return Err("key");
        }
        if index.switches != model.switches
            || self.viewport_changed(scene)
            || self.appearance != scene.appearance()
        {
            return Err("environment");
        }
        let next = Interaction::read(scene);
        if self.interaction != Some(next) {
            for state in self.interaction.into_iter().chain([next]) {
                for handle in [state.focus, state.hover, state.press]
                    .into_iter()
                    .flatten()
                {
                    if let Some(&(list, i)) = index.handles.get(&handle) {
                        changes.indices.entry(list.into()).or_default().insert(i);
                    }
                }
            }
        }
        Ok(())
    }
    fn sync_view(&mut self, scene: &mut Scene, model: &Model, sampled: Option<Interaction>,source:Option<(&Live,&Scene)>) -> Result<(), String> {
        if model.switches >= (1usize << SWITCH_COUNT) {
            return Err("Unknown switch state".into());
        }
        let timer = self.profile.as_ref().map(|_| std::time::Instant::now());
        let mut changes = model.changes.take();
        let previous_window=self.row_window;
        let result=self.sync_changes(scene,model,sampled,timer,&mut changes,source);
        if result.is_err(){
            self.row_window=previous_window;
            // Hand the original work back without cloning row or field sets.
            model.changes.replace(changes);
        }
        result
    }

    fn sync_changes(&mut self,scene:&mut Scene,model:&Model,sampled:Option<Interaction>,
        timer:Option<std::time::Instant>,changes:&mut RowChanges,source:Option<(&Live,&Scene)>)->Result<(),String>{
        let previous_window=self.row_window;
        // A fresh declaration trial has no scroll or input handles. Resolve
        // the same interval from the real viewport, including pending scrolls.
        self.row_window=if let Some((live,active))=source && let Some(w)=live.row_window {
            Some(live.fixed_window(active,model,w.parent)?)
        } else if let Some(parent)=self.window_parent {
            Some(self.fixed_window(scene,model,parent)?)
        } else if let Some(id)=self.window_id.as_deref(){
            let parent=self.specs.iter().position(|t|t.element_id==Some((false,id))).ok_or("Window viewport ID not found")?;
            Some(self.fixed_window(scene,model,parent)?)
        } else { None };
        let local = self.local_plan(scene,model,changes,sampled);
        let mut selection = if self.force_full {Err("forced")}else if local.is_some(){Ok(())}else if self.declaration_edit.is_some(){Err("declaration")}else if !self.html_popovers.borrow().pending.is_empty(){Err("popover")}else if self.row_window.is_some(){Err("window")}else{self.selection(scene, model, changes)};
        let reads = (selection.is_err() && !self.force_full && self.row_window.is_none()
            && self.fixed_candidate()).then(||std::cell::RefCell::new(BindingReads::default()));
        let mut expired=Vec::new();
        // Only explicit row-only deltas can omit the stable part of a flat
        // projection. Keep interaction changes, selectors and resets on their
        // existing paths. The flat proof excludes nested repeats and portals.
        let rows_only=selection.is_ok() && local.is_none()
            && !changes.indices.is_empty() && changes.scalars.is_empty()
            && self.interaction==Some(Interaction::read(scene))
            && self.editors.iter().all(|k|self.mounted.get(k).is_some_and(|m|
                !m.reset_editor.get() && scene.editor(m.handle).is_some_and(|e|Some(e.text())==m.text.as_deref())))
            && self.flat.as_ref().is_some_and(|flat|self.row_selectors_local(flat))
            && self.specs.iter().all(|t|!t.fixed && !t.contents
                && !matches!(t.source_tag,"$details-content"|"table"|"thead"|"tbody"|"tr"|"td"|"th")
                && (t.list.is_none() || t.parent.is_none_or(|p|self.mounted.contains_key(&Key(p,None)))));
        let mut desired = self.plan(&mut expired,scene,model, selection.is_ok().then_some((&*changes,rows_only)),local.as_ref(),reads.as_ref())?;
        // Conditional content under an independent parent cannot affect the order
        // of a repeat. Reconcile that branch without expanding the repeat again.
        let mut branch = false;
        let mut extra = 0;
        let mut extra_rows = 0;
        if selection.is_ok() && let Some(flat)=&self.flat {
            if rows_only {
                let expected=changes.indices.iter().map(|(list,ids)|
                    ids.len()*flat.widths.get(list).copied().unwrap_or_default()).sum::<usize>();
                if desired.len()!=expected || !desired.iter().all(|d|{
                    let Some(m)=self.mounted.get(&d.key) else{return false};
                    let Some(&(list,i))=flat.handles.get(&m.handle) else{return false};
                    m.parent==d.parent && changes.indices.get(list).is_some_and(|ids|ids.contains(&i))
                        && self.specs[d.key.0].key.is_none_or(|field|
                            model.lists.get(list).and_then(|rows|rows.get(i)).and_then(|r|r.get(field))
                                .is_some_and(|v|v==d.key.row()))
                }) { selection=Err("row identity"); }
            } else {
                let base:BTreeSet<_>=desired.iter().filter(|d|d.key.row().is_empty()).map(|d|d.key.0).collect();
                if base!=flat.base {
                    if changes.indices.is_empty() && base.symmetric_difference(&flat.base)
                        .all(|&i|!flat.containers.contains(&self.specs[i].parent)) {
                        branch=true;
                    } else { selection=Err("condition"); }
                }
            }
            if selection.is_err() {
                extra=desired.len();
                extra_rows=desired.iter().filter(|d|!d.key.row().is_empty()).count();
                expired.clear();
                desired=self.plan(&mut expired,scene,model,None,None,None)?;
            }
        }
        let partial = selection.is_ok() && !branch;
        // @selection_render
        if let (Some(start), Some(p)) = (timer, &mut self.profile) {
            p.planning += start.elapsed();
            p.planned += desired.len() + extra + local.as_ref().map_or(0, |plan| plan.paint_nodes.len());
            p.planned_rows += extra_rows + desired.iter().filter(|d| !d.key.row().is_empty()).count();
            if let Err(reason) = selection {
                *p.fallback.entry(reason).or_default() += 1;
            } else {
                p.partial += 1;
            }
        }
        // Only one active chain is legal. Dormant descendants are skipped by
        // plan when their enclosing popup has no mounted scope.
        let mut top = None;
        let mut hint = false;
        for d in &desired {
            if self.specs[d.key.0].hint {
                if hint {return Err("Only one hint can open at a time".into());}
                hint=true;
                continue;
            }
            if let Some((_, _, _, anchored)) = self.specs[d.key.0].popup {
                if self.popup_ancestor(d.key.0) != top || (top.is_some() && !anchored && !self.specs[d.key.0].viewport_modal) {
                    return Err("Active popovers must form one nested chain".into());
                }
                top = Some(d.key.0);
            }
        }
        let mut ids = BTreeMap::new();
        let mut table_tree = false;
        for d in &desired {
            table_tree |= matches!(d.semantics.bound_role.or(self.specs[d.key.0].role),Some("grid"|"row"|"rowgroup"|"gridcell"|"columnheader")) || matches!(self.specs[d.key.0].source_tag,"table"|"thead"|"tbody"|"tr"|"td"|"th");
            if let Some(id) = &d.semantics.element_id
                && (id.is_empty()
                    || id.chars().any(char::is_whitespace)
                    || ids.insert(id.clone(), d.key.clone()).is_some())
            {
                return Err(format!("Invalid or duplicate id {id}"));
            }
        }
        if table_tree {
            table_positions(&self.specs,&mut desired)?;
        }
        self.resolve_references(&mut desired, scene.focused(), &ids)?;
        let mut associations = Vec::new();
        for d in &desired {
            if let Some(id) = &d.semantics.label_for {
                if id.chars().any(char::is_whitespace) {
                    return Err("Expected a nonempty label target".into());
                }
                let target = ids.get(id).cloned();
                if let Some(k) = &target {
                    let t = &self.specs[k.0];
                    // A group may be referenced by id, but is not labelable.
                    // Clear an earlier binding when a dynamic for changes to a group.
                    if t.role == Some("radiogroup") {
                        associations.push((d.key.clone(), None));
                        continue;
                    }
                    if !t.has_activation() && !t.native_choice && t.source_tag != "button" && t.role != Some("button") && t.editor.is_none() && t.switch.is_none() {
                        return Err(format!("Label target {id} is not a control"));
                    }
                }
                associations.push((d.key.clone(), target));
            } else if self.specs[d.key.0].label_for.is_some() {
                associations.push((d.key.clone(), None));
            }
        }
        let mut orders = Vec::new();
        // Only park a control that left the rendered interval. A hidden
        // branch in a still mounted row must never resurrect its old focus.
        if let Some(w)=self.row_window {
            let mut departing=None;
            if let Some(h)=scene.focused() {
                self.parked_focus=None; self.parked_selection=None;
                if let Some((key,m))=self.mounted.iter().find(|(_,m)|m.handle==h)
                    && !key.row().is_empty()
                    && {
                        let mut ancestor=Some(key);
                        while let Some(k)=ancestor.filter(|k|k.0!=w.root) {
                            ancestor=self.mounted.get(k).and_then(|a|a.parent.as_ref());
                        }
                        ancestor.is_some()
                    }
                    && !desired.iter().any(|d|d.key.0==w.root && d.key.row()==key.row())
                {
                    departing=self.order.iter().filter(|k|k.0==w.root).position(|k|k.row()==key.row())
                        .map(|i|i+previous_window.map_or(0,|p|p.first));
                    self.parked_focus=Some((key.clone(),m.generation.clone()));
                    // Keep committed UTF-8 offsets without retaining plaintext or IME preedit.
                    self.parked_selection=scene.editor(h).map(|e|{
                        let salt=std::hash::RandomState::new();
                        let stamp=std::hash::BuildHasher::hash_one(&salt,e.text());
                        (salt,stamp,e.selection_offsets())
                    });
                }
            }
            if changes.structural && let Some((key,_))=&self.parked_focus {
                let t=&self.specs[w.root];
                let rows=model.rows(t.list.ok_or("Missing row list")?,None)?;
                let field=t.key.ok_or("Missing row identity")?;
                if !rows.iter().any(|r|r.get(field)==Some(key.row())) {
                    // Fall back to the same visible ordinal only for an active
                    // deletion. Deleting a parked item must not steal focus.
                    self.parked_selection=None;
                    self.parked_focus=departing.and_then(|i|{
                        let value=rows.get(i.min(rows.len().saturating_sub(1)))?.get(field)?;
                        let replacement=desired.iter().find(|d|d.key.0==key.0 && d.key.row()==value)?;
                        Some((replacement.key.clone(),replacement.generation.clone()))
                    });
                }
            }
        }
        // A fixed plan has already checked the identities and excludes editors,
        // portals and structural changes. Read the old value in its slot and
        // replace it only after patching. Parents are visited before children.
        // Resolve interaction ancestry while stable parents and selected rows
        // still share a mount table.
        let row_states=(partial && rows_only && !self.watched.is_empty())
            .then(||Self::style_states(scene,&self.mounted));
        let in_place = local.is_some();
        let (keep, mut old, opening) = if in_place {
            (None, MountTable::default(), None)
        } else if partial && desired.len()==self.mounted.len() {
            // All keys are validated and stable. Move the map once instead of
            // removing every entry and rebuilding the same temporary map.
            (None,std::mem::take(&mut self.mounted),None)
        } else if partial {
            // Stable ancestors may stay mounted. Leave unrelated rows,
            // callbacks, navigation order and editor handles in place.
            let mut old = MountTable::default();
            for d in &desired {
                let mounted = self.mounted.remove(&d.key).ok_or("Stale row index")?;
                old.insert(d.key.clone(), mounted);
            }
            (None, old, None)
        } else if !branch && self.order.len() == desired.len()
            && self.order.iter().zip(&desired).all(|(key, d)| {
                key == &d.key && self.mounted.get(key).is_some_and(|m|
                    m.layout_parent() == &d.layout_parent && m.generation == d.generation)
            })
        {
            // All handles survive in place. No sibling permutation, detach or
            // overlay opening is possible. Still diff styles, content and listeners.
            (None, std::mem::take(&mut self.mounted), None)
        } else {
            let (keep, old, opening) = self.reconcile_order(scene, &desired, top, branch, &mut orders)?;
            (Some(keep), old, opening)
        };
        // @event_structure
        // Reset leaves models intact. A subsequent model patch in the same
        // form projects them again, except for a focused lazy draft.
        if self.editors.iter().any(|k|old.get(k).is_some_and(|m|m.reset_editor.get())) {
            let form_id=|key:&Key|Self::owner_key(&self.specs,&self.order,&old,key).and_then(|k|old.get(k)).map(|p|p.instance);
            let updates=desired.iter().filter_map(|d|{
                let prev=old.get(&d.key)?;
                if self.specs[d.key.0].editor.is_some() && prev.text!=d.text {form_id(&d.key)} else {None}
            }).collect::<BTreeSet<_>>();
            for k in &self.editors {
                if let Some(m)=old.get(k) && m.reset_editor.get() && form_id(k).is_some_and(|id|updates.contains(&id))
                    && self.specs[k.0].default_value.is_none() && scene.focused()!=Some(m.handle) {
                    scene.reconcile_editor(m.handle,m.text.as_deref().unwrap_or("")).map_err(|e|format!("Rebind editor: {e:?}"))?;
                    m.reset_editor.set(false);
                }
            }
        }
        // Capture before mounting: focus may move while mounting a popup.
        self.interaction = Some(local.as_ref().map_or_else(||Interaction::read(scene),|plan|plan.input));
        let mut changes = Vec::new();
        let states = if let Some(plan)=local {
            let start = self.profile.as_ref().map(|_| std::time::Instant::now());
            if !plan.paint_nodes.is_empty() {
                // Keep room for the normal properties in the same atomic batch.
                changes.reserve(plan.paint_nodes.len() + desired.len());
                self.fixed_paint(scene,model,&plan.paint_nodes,&mut changes)?;
            }
            if let (Some(start), Some(p)) = (start, &mut self.profile) {
                // Include the inline diff cost. Only full style resolutions
                // count towards styled, all visited nodes count as planned.
                p.style += start.elapsed();
            }
            plan.states
        } else if let Some((live,active))=source {
            Self::style_states(active,&live.mounted)
        } else if self.watched.is_empty() {
            BTreeMap::new()
        } else {
            row_states.unwrap_or_else(||Self::style_states(scene, &old))
        };
        self.motion.retain(|(h, _), _| scene.properties(*h).is_ok());
        self.animations.retain(|(h,_), _| scene.properties(*h).is_ok());
        if branch || !partial {self.positions.take();}
        if branch {
            self.listeners.retain(|_, k| !k.row().is_empty());
            self.order.retain(|k| !k.row().is_empty());
            self.watched.retain(|k| !k.row().is_empty());
            self.editors.clear(); // flat_index excludes repeated editors
        } else if !partial {
            self.listeners.clear();
            self.order.clear();
            self.order.reserve_exact(desired.len());
            self.editors.clear();
            self.popups.clear();
            self.watched.clear();
        }
        let resized = self.viewport_changed(scene);
        self.viewport = scene.logical_size();
        self.physical_viewport=scene.physical_size();
        self.media_scale=media_scale(scene);
        self.appearance = scene.appearance();
        self.css_clocks.retain(|h,_|scene.properties(*h).is_ok());
        let mut css_updates = vec![];
        let mut widths = vec![];
        let mut heights = vec![];
        let mut autofocus_target=None;
        // No popup anchor, editor, or existing collection can observe an
        // intermediate style during the first mount of a fixed candidate.
        let first_mount = !partial && old.is_empty() && self.mounted.is_empty();
        let direct_styles = first_mount && reads.is_some();
        // A short per-pass list owns no handles or identities. Only share
        // default metadata plus the declared size, never a mutable editor cell.
        let mut plain_sizes:Vec<std::rc::Rc<MountedDetails>>=Vec::new();
        let mut extras = Vec::with_capacity(if first_mount && !direct_styles {desired.len()} else {0});
        let specs=Clone::clone(&self.specs);
        // Reuse the keyed table itself when all remaining entries survived.
        // Read retained nodes in place, replacing only changed projections.
        // Keep document order, interaction and listener processing unchanged.
        let borrow_flat = !in_place && !branch && self.flat.is_some()
            && self.mounted.is_empty() && !old.is_empty() && matches!(old,MountTable::Keyed(_))
            && keep.as_ref().is_none_or(|mask|mask.iter().filter(|&&v|v).count()==old.len());
        if borrow_flat { self.mounted=std::mem::take(&mut old); }
        if !in_place && self.mounted.is_empty() {
            self.mounted = MountTable::for_order(desired.iter().map(|d| &d.key));
        }
        let mut styled_text = vec![];
        for (ordinal,mut d) in desired.into_iter().enumerate() {
            let t = &specs[d.key.0];
            if !partial {
                if t.editor.is_some() {
                    self.editors.push(d.key.clone());
                }
                if t.popup.is_some() {
                    self.popups.push(d.key.clone());
                }
                if t.mask & 0x1077 != 0 {
                    self.watched.push(d.key.clone());
                }
            }
            let detached = if in_place || borrow_flat { None } else { old.remove(&d.key) };
            let prev = if in_place {
                Some(self.mounted.get(&d.key).ok_or("Stale fixed node index")?)
            } else {
                if borrow_flat {self.mounted.get(&d.key)} else {detached.as_ref()}
            };
            let retained = keep.as_ref().is_none_or(|mask| mask[ordinal]);
            // Script values and lazy drafts survive while their original
            // declaration is unchanged, even after single-line normalization.
            let assigned=false /* @assigned_editor */;
            let retains_value=assigned || t.lazy_editor;
            let same_model=retained && prev.as_ref().is_some_and(|p|{
                let source=if retains_value {self.editor_sources.get(&p.handle).or(p.text.as_ref())}
                    else {p.text.as_ref()};
                p.generation==d.generation && source==d.text.as_ref()
            });
            let reset_editor=same_model && prev.as_ref().is_some_and(|p|p.reset_editor.get());
            // @discard_assignment
            if retains_value && same_model && let Some(p)=&prev && p.text!=d.text {
                // Keep the normalized projection for subsequent user edits.
                d.text.clone_from(&p.text);
            }
            let keep_draft=same_model && (retains_value || reset_editor || false /* @unhandled_edit */);
            // Preserve IME ownership when a controlled editor echoes its transient DOM value.
            let keep_draft=keep_draft || (t.editor.is_some() && retained
                && prev.as_ref().is_some_and(|p|p.generation==d.generation
                    && scene.editor(p.handle).is_some_and(|e|e.composing() && !e.is_password()
                        && d.text.as_deref()==Some(e.display_text().as_str()))));
            // An IME echo can bypass projection with a new declaration.
            // Do not let an earlier cached source shadow the new d.text.
            if keep_draft && !(retains_value && same_model) && !self.editor_sources.is_empty()
                && let Some(p)=&prev
            {
                self.editor_sources.remove(&p.handle);
            }
            // @native_reconcile
            let flags = states.get(&d.key).copied().unwrap_or_default();
            let flags = if d.disabled && !d.semantics.focusable_disabled {
                8 | (flags & (4 | 16 | 32 | 64 | 4096))
            } else {
                flags
            };
            let theme = usize::from(t.system && scene.appearance() == ui::Appearance::Dark);
            // The logical parent is stable until this occurrence is committed.
            // A display:contents projection can still choose a different layout owner.
            let parent_node = d.parent.as_ref().and_then(|k| self.mounted.get(k));
            let parent = if let Some(i)=t.parent.filter(|i|self.specs[*i].source_tag=="$teleport"){
                self.teleport_variant(scene,model,i,d.key.row())
            }else{parent_node.map_or(0, |m| m.variant)};
            let timer = self.profile.as_ref().map(|_| std::time::Instant::now());
            let variant = (t.select)(
                style_group(self.reduce_motion && t.motion_sensitive, t.viewport_sensitive, scene, model.switches, theme),
                parent,
                (flags & t.mask) | d.classes,
            );
            let text_mode=t.text_case.get(variant).copied().unwrap_or_default();
            if text_mode&4!=0 && let Some(raw)=d.preserved.take() && !raw.is_empty() {
                d.text=Some(raw.concat());
                d.sections=raw;
            }
            // @range_restore
            if let Some((limits,value))=d.semantics.slider{
                d.semantics.vertical=t.interaction[variant].8;
                d.semantics.range=Some((limits.min,limits.max,Some(value)));
            }
            let important = t.important[variant].as_ref();
            if !important.is_empty() {
                d.inline.retain(|item|!important.iter().any(|key|item.covered_by(t,key)));
            }
            if let Some(entry)=self.declarations.get(&d.key) {
                entry.project_opacity(t,variant,&mut d.inline);
            }
            // A logical parent may be boxless. Read this occurrence's slots
            // before comparing with the mounted style, even on a variant hit.
            let rules=&t.measures[variant];
            if !rules.is_empty(){
                let mut evaluated=Vec::with_capacity(rules.len());
                for (key,code) in rules.iter(){
                    let value=CssScalar::resolve(code,|depth,slot|{
                        let mut vars=&d.inline;
                        let mut parent=parent_node;
                        for _ in 0..depth {
                            let Some(m)=parent else{return CssScalar::Missing};
                            vars=&m.inline;
                            parent=m.parent.as_ref().and_then(|k|self.mounted.get(k));
                        }
                        vars.iter().find_map(|item|match item{
                            Inline::Variable(i,value) if *i==slot=>Some(*value),
                            _=>None,
                        }).unwrap_or(CssScalar::Missing)
                    }).ok_or("Invalid CSS measure program")?;
                    evaluated.push(Inline::computed(key,value)?);
                }
                evaluated.append(&mut d.inline);
                d.inline=evaluated;
            }
            let is_popover=t.popover.is_some_and(|p|!p[0].is_empty());
            // The owner keeps the semantic range and native appearance.
            // Use the same normalized range for a CSS-styled determinate value.
            if t.source_tag=="$progress-track" {
                let k=d.parent.as_ref().ok_or("Missing progress owner")?;
                let owner=&self.mounted[k];
                if !self.specs[k.0].interaction[owner.variant].3 {d.inline.push(Inline::Hidden);}
            } else if t.source_tag=="$progress-value" {
                let track=&self.mounted[d.parent.as_ref().ok_or("Missing progress track")?];
                let owner=&self.mounted[track.parent.as_ref().ok_or("Missing progress owner")?];
                if let Some((_,max,Some(now)))=owner.semantics.range {
                    if !important.contains(&"width") {
                        d.inline.push(Inline::Measure("width",UsedScalar::Fraction((now/max) as f32)));
                    }
                    if !important.contains(&"height") {
                        d.inline.push(Inline::Measure("height",UsedScalar::Fraction(1.)));
                    }
                } else {d.inline.push(Inline::Hidden);}
            }
            if is_popover && !self.html_open(&d.key){d.inline.push(Inline::Hidden);}
            if !t.local_colors[variant]
                && !d
                    .inline
                    .iter()
                    .any(|v| matches!(v, Inline::Paint("color", ..)))
                && let Some(parent) = &d.parent
                && let Some(color) = self.mounted[parent]
                    .inline
                    .iter()
                    .rev().find(|v| matches!(v, Inline::Paint("color", ..)))
            {
                d.inline.push(color.clone());
            }
            // @provider_diff
            if !d.semantics.inert && parent_node.is_some_and(|p|p.semantics.inert) {
                d.semantics.inert = true;
            }
            let ancestor_hidden = parent_node.is_some_and(|p| p.hidden);
            if !resized
                && retained
                && let Some(p) = &prev
                && p.parent == d.parent && p.layout_parent() == &d.layout_parent
                && p.variant == variant
                && p.state == d.state
                && p.semantics == d.semantics
                && p.value_text == d.value_text
                && p.readonly == d.readonly
                && p.invalid == d.invalid
                && p.constraint_required==d.constraint_required
                && p.placeholder == d.placeholder
                && p.versions == d.versions
                && p.generation == d.generation
                && p.label == d.label
                && p.text == d.text
                // A rejected edit leaves the projection unchanged but the native buffer dirty.
                && (keep_draft || t.editor.is_none() || scene.editor(p.handle).is_some_and(|e| Some(e.text()) == d.text.as_deref()))
                && p.sections == d.sections
                && p.ancestor_hidden == ancestor_hidden
                && p.disabled == d.disabled
                && p.classes == d.classes
                && t.switch.is_none()
                && (p.inline == d.inline || (in_place && Inline::opacity_only(&p.inline)
                    && Inline::opacity_only(&d.inline)
                    && self.apply_opacity(scene,&d.key,p,Inline::opacity(&d.inline))?))
            {
                if let (Some(start), Some(p)) = (timer, &mut self.profile) {
                    p.style += start.elapsed();
                }
                if t.event.is_some() || t.button_action.is_some() {
                    self.listeners.insert(p.handle, d.key.clone());
                }
                if !partial { self.order.push(d.key.clone()); }
                let update_opacity=p.inline!=d.inline;
                // @graphics_reuse
                if update_opacity {
                    let mounted=self.mounted.get_mut(&d.key).expect("in-place opacity");
                    *mounted.inline_mut(&self.empty_content)=d.inline;
                }
                if let Some(node) = detached { self.mounted.insert(d.key, node); }
                continue;
            }
            let (mut layout, mut visual, mut extra) = (t.style)(variant, scene.logical_size());
            // Fit-content measures its own minimum from the button contents.
            if (t.source_tag == "button" && layout.size.width != Dimension::fit_content()) || t.input_columns[variant].is_some() {
                layout.item_is_compressible_replaced = true;
            }
            // Keep an undecorated color-only box on the same Ruvis paint
            // primitive when a class removes its background.
            if matches!(visual, Visual::Empty) && t.local_colors.len()==2
                && t.source_tag=="div" && !t.contents && t.popup.is_none()
                && t.image.is_none() && t.background_image.is_none() && t.vector.is_none()
                && d.inline.is_empty() && t.text.is_none() && t.literal_text.is_none()
                && t.editor.is_none() && t.role.is_none() && t.switch.is_none()
                && matches!(&extra,Extras::Panel(dec,[false,false],_,None,shadows,false)
                    if *dec==ui::Decoration::default() && shadows.is_empty())
                && plain_paint_variant(t,0) && plain_paint_variant(t,1)
                && d.parent==d.layout_parent
                && std::iter::successors(t.parent,|&k|specs[k].parent).all(|k|{
                    let p=&specs[k];
                    p.inline.is_empty() && p.popup.is_none() && p.source_tag!="$teleport"
                        && (0..p.local_colors.len()).all(|v|{
                            let fx=(p.effects)(v);
                            fx.plan.is_none() && fx.transform==ui::Affine::default() && fx.transform_ns==0
                        })
                })
                && let (other,Visual::Panel(_,0.),extras)=(t.style)(1-variant,scene.logical_size())
                && other==layout && extras==extra {
                visual=Visual::Panel(ui::Ink::Rgba(0),0.);
            }
            // @watch_style
            let mut bound_radius = None;
            for binding in &d.inline {
                if let Inline::Measure("border-radius", UsedScalar::Px(radius)) = binding {
                    bound_radius = Some(*radius);
                } else {
                    binding.apply(&mut layout, &mut visual)
                }
            }
            // Page emulation changes the output DPR without changing the
            // process grid on which the browser resolves CSS border widths.
            let grid = if self.logical_border_grid { 1. } else { self.media_scale.unwrap_or(1.) };
            snap_css_border(&mut layout, grid, t.ua_inset[variant]);
            if let Some(radius) = bound_radius {
                let radii = match &mut extra {
                    Extras::Panel(dec, ..) => &mut dec.radii,
                    Extras::Text(.., radii) => radii,
                };
                for (corner, key) in radii.iter_mut().zip([
                    "border-top-left-radius", "border-top-right-radius",
                    "border-bottom-right-radius", "border-bottom-left-radius",
                ]) {
                    if !important.contains(&key) { *corner = radius; }
                }
                if let Visual::Panel(_, uniform) = &mut visual {
                    *uniform = if radii.iter().all(|r| *r == radii[0]) { radii[0] } else { 0. };
                }
            }
            // Static variants already contain the resolved CSS color. Repaint
            // only vectors with an effective inline override, including inherited ones.
            if let Some(svg) = t.vector
                && let Some((color, alpha)) = d.inline.iter().rev().find_map(|v| match v {
                    Inline::Paint("color", color, alpha) => Some((*color, *alpha)),
                    _ => None,
                })
            {
                let rgba = if alpha { color } else { (color << 8) | 255 };
                let data = ruvue_runtime::view::svg::painted(svg, rgba);
                visual = Visual::Picture(ui::Image::svg_for_web(data.as_bytes())
                    .map_err(|e| format!("SVG color: {e:?}"))?);
            }
            if let (Some(start), Some(p)) = (timer, &mut self.profile) {
                p.style += start.elapsed();
                p.styled += 1;
            }
            if let Visual::Text(value, ..) = &mut visual {
                if let Some(text)=&d.text {
                    value.clone_from(text);
                } else if let Some(i)=t.literal_text {
                    *value=STRINGS[i].to_owned();
                }
            }
            let case=text_mode&3;
            if case!=0 && t.editor.is_none() && let Visual::Text(value, ..)=&mut visual{
                *value=css_case(value,case,&mut false);
            }
            let clip_children = layout.overflow.x != ui::taffy::Overflow::Visible
                && layout.overflow.y != ui::taffy::Overflow::Visible;
            ui::resolve_web_box_sizes(&mut layout);
            let width = layout.size.width;
            let height = layout.size.height;
            let mut fx = (t.effects)(variant);
            if let Some(ops)=d.inline.iter().rev().find_map(|item|match item{Inline::Transform(ops)=>Some(ops),_=>None}) {
                let plan=std::sync::Arc::make_mut(fx.plan.get_or_insert_with(Default::default));
                plan.base.retain(|(key,_)|key!="transform");
                plan.base.push(("transform".into(),CssValue::Transform(ops.clone())));
                fx.transform=ui::Affine::default();
            }
            // Retiring transitions must see the remaining inline endpoints once.
            let retiring=fx.plan.is_none() && prev.as_ref().is_some_and(|m|self.css_clocks.contains_key(&m.handle))
                && !d.inline.is_empty();
            if retiring {fx.plan=Some(Default::default());}
            if let Some(value)=Inline::opacity(&d.inline) {
                fx.opacity=value;
                if let Some(plan)=&mut fx.plan {
                    let plan=std::sync::Arc::make_mut(plan);
                    plan.base.retain(|(key,_)|key!="opacity");
                    plan.base.push(("opacity".into(),CssValue::Scalar(value)));
                }
            }
            if let Some(plan)=&mut fx.plan
                && let Some(Inline::Durations(times))=d.inline.iter().rev().find(|v|matches!(v,Inline::Durations(_))) {
                for (index,animation) in std::sync::Arc::make_mut(plan).animations.iter_mut().enumerate(){
                    animation.timing.duration=times[index%times.len()];
                }
            }
            if let Some(plan)=&mut fx.plan
                && plan.transitions.iter().any(|t|matches!(t.name.as_str(),"max-height"|"all"))
                && let Some(limit)=d.inline.iter().rev().find(|v|matches!(v,Inline::Measure("max-height",..)|Inline::AutoSize("max-height"))) {
                let plan=std::sync::Arc::make_mut(plan);
                plan.base.retain(|(key,_)|key!="max-height");
                if let Inline::Measure(_,value)=limit {
                    plan.base.push(("max-height".into(),CssValue::Length(value.length())));
                }
            }
            if let Some(plan)=&mut fx.plan {
                for item in &d.inline {
                    if let Inline::Measure(key,value)=*item
                        && matches!(key,"row-gap"|"column-gap"|"padding-left"|"padding-right"|"padding-top"|"padding-bottom"|"margin-left"|"margin-right"|"margin-top"|"margin-bottom") {
                        let base=&mut std::sync::Arc::make_mut(plan).base;
                        base.retain(|(k,_)|k!=key);
                        base.push((key.into(),CssValue::Length(value.length())));
                    }
                }
            }
            // Inline declarations already passed the !important filter. Text has
            // no panel ink, so replace the solid layer instead of the glyph color.
            let is_text_visual = matches!(visual, Visual::Text(..));
            if is_text_visual
                && let Some(ink) = d.inline.iter().rev().find_map(|v| match v {
                    Inline::Paint("background", c, alpha) => Some(if *alpha {ui::Ink::Rgba(*c)} else {ui::Ink::Rgb(*c)}),
                    _ => None,
                })
            {
                fx.text_fill=None;
                if !NATIVE_TEXT_FILL && let Some(layer) = fx.layers.as_mut() {
                    layer.backgrounds.clear();
                    if *layer == ui::LayerStyle::default() {fx.layers=None;}
                }
                if !matches!(ink,ui::Ink::Rgba(c) if c & 255 == 0) {
                    if !NATIVE_TEXT_FILL && let Extras::Text(_,visible,_,_,radii)=&extra
                        && (visible.contains(&true) || radii.iter().any(|&r|r!=0.)) {
                        return Err("Text backgrounds require a rectangular, clipped text box".into());
                    }
                    fx=css_text_background(fx,ink);
                }
            }
            // The compositor draws fields behind the panel. Move the CSS
            // background color underneath the image, preserving its alpha.
            if let Some(layers)=fx.layers.as_mut() && !layers.backgrounds.is_empty()
                && let Visual::Panel(color,_) = &mut visual {
                layers.backgrounds.insert(0,ui::LayerFill{field:ui::Field::Solid(*color),stops:Vec::new()});
                *color=ui::Ink::Rgba(0);
            }
            // Image-only keyframes still need a paint surface if the
            // underlying element has neither a background nor a border.
            let animated_image = fx.plan.as_ref().is_some_and(|plan| plan.animations.iter()
                .any(|a| a.tracks.iter().any(|(property, _)| property == "background-image")));
            if animated_image && matches!(visual, Visual::Empty) {
                visual = Visual::Panel(ui::Ink::Rgba(0), 0.);
            }
            // Intrinsic endpoints and inline width bindings are resolved by
            // the existing measured-size clocks after child layout.
            if (fx.height_ns>0||fx.width_ns>0) && let Some(plan)=&mut fx.plan {
                std::sync::Arc::make_mut(plan).transitions.retain(|t|
                    !(t.name=="height"&&fx.height_ns>0||t.name=="width"&&fx.width_ns>0));
            }
            let parent_plan=if !t.local_colors[variant] {
                parent_node.and_then(|m|m.inherited_motion.as_deref())
            }else{None};
            // Shorthands and logical edges can supply a computed border without
            // a border-color declaration. Preserve this endpoint for transitions.
            if let Some(plan)=&mut fx.plan
                && plan.transitions.iter().any(|t| matches!(t.name.as_str(),"all"|"border-color"))
                && !plan.base.iter().any(|(name,_)|name=="border-color")
                && let Extras::Panel(dec,_,_,sides,_,_)=&extra
                && let Some(inks)=sides.or_else(||dec.border.map(|ink|[ink;4]))
                && let [Some(a),Some(b),Some(c),Some(d)]=inks.map(channels)
            {
                std::sync::Arc::make_mut(plan).base.push(("border-color".into(),CssValue::BorderColors([a,b,c,d])));
            }
            let inherited_motion=css_foreground(&mut fx.plan,parent_plan,matches!(visual,Visual::Text(..)),fx.ink);
            let color_motion = if fx.color_ns == 0 && !t.local_colors[variant] {
                parent_node.map(|m|m.color_motion.as_deref().copied().unwrap_or((0,ui::Easing::Linear)))
            } else {None}.unwrap_or((fx.color_ns,fx.easing[6]));
            let current_ink = d.inline.iter().rev().find_map(|v| match v {
                Inline::Paint("color", c, alpha) => Some(if *alpha {ui::Ink::Rgba(*c)} else {ui::Ink::Rgb(*c)}),
                _ => None,
            }).unwrap_or(fx.ink);
            let resolved_svg=if let Some(fields)=&d.semantics.vector_fields {
                let svg=ruvue_runtime::view::svg::template(&fields[0],&fields[1])?;
                let data=ruvue_runtime::view::svg::painted(&svg,channels(current_ink).unwrap_or(255));
                visual=Visual::Picture(ui::Image::svg_for_web(data.as_bytes()).map_err(|e|format!("SVG geometry: {e:?}"))?);
                Some(svg)
            }else{None};
            let vector_template=resolved_svg.as_deref().or(t.vector);
            let paint_targets = [
                match &visual {
                    Visual::Panel(c,_) | Visual::Text(_,_,_,c) => Some(*c),
                    Visual::Picture(_) if vector_template.is_some() => Some(current_ink),
                    Visual::Empty if t.transition[variant]>0 => Some(ui::Ink::Rgba(0)),
                    _ => None,
                },
                match &extra { Extras::Panel(dec,_,_,None,_,_) => dec.border, _=>None },
            ];
            let rtl = layout.direction == ui::taffy::Direction::Rtl;
            // A projected box no longer has a native parent to suppress its paint.
            if ancestor_hidden && (is_popover || d.layout_parent!=d.parent) {layout.display=ui::taffy::Display::None;}
            let hidden = ancestor_hidden || if t.contents {
                d.inline.iter().any(|v|matches!(v,Inline::Hidden))
            } else {layout.display == ui::taffy::Display::None};
            if t.autofocus && prev.is_none() && !hidden && !d.disabled
                && self.popup_ancestor(d.key.0)==opening {
                autofocus_target=Some(d.key.clone());
            }
            let tracked=|name:&str|fx.plan.as_ref().is_some_and(|p|
                p.transitions.iter().any(|t|t.name=="all"||t.name==name)
                && p.base.iter().any(|(k,_)|k==name));
            let instance = prev.as_ref().map(|m| m.instance).unwrap_or_else(|| {
                self.serial += 1;
                self.serial
            });
            let spans=d.span_ids.into_iter().enumerate().map(|(i,id)| {
                let token=prev.as_ref().and_then(|m|m.spans.get(i)).map(|v|v.0).unwrap_or_else(||{
                    self.serial+=1;
                    self.serial
                });
                (token,id)
            }).collect::<Box<[_]>>();
            // An initially focused trap has no former focus to restore. Keep its
            // source position for sequential navigation after it closes.
            // @check_tab_origin_end
            let opened_without_focus = (t.viewport_modal || (t.manual_overlay && t.overlay_trap_focus))
                && prev.as_ref().map_or_else(
                || scene.focused().is_none(), |m| m.opened_without_focus);
            let h = if retained || d.parent.is_none() {
                let h = prev.as_ref().map_or(scene.root(), |p| p.handle);
                if let Some(placement) = d.semantics.popup_placement {
                    scene.set_overlay_placement(h,placement).map_err(|e|format!("Popover placement: {e:?}"))?;
                }
                if let Some(offset)=d.semantics.popup_cross_offset && prev.as_ref().is_some_and(|p|p.semantics.popup_cross_offset!=Some(offset)) {
                    // @update_cross_offset
                }
                if let Some(gap)=d.semantics.popup_gap && prev.as_ref().is_some_and(|p|p.semantics.popup_gap!=Some(gap)) {
                    // @overlay_gap
                }
                if let Some(height) = d.semantics.popup_height {
                    scene.set_anchored_height(h,height).map_err(|e|format!("Popover height: {e:?}"))?;
                }
                let restyle = resized
                    || prev
                        .as_ref()
                        .is_none_or(|p| p.variant != variant || p.inline != d.inline || p.hidden != hidden);
                if restyle && t.popup.is_none() {
                    if let Some(p) = &prev {
                        let animate = !tracked("width") && fx.width_ns > 0 && !hidden && !p.hidden && !resized;
                        if !animate || width != p.width {
                            // Read the live ratio before cancelling the previous clock.
                            let start = if animate {
                                let percent = width.into_raw().tag() == Dimension::percent(0.).into_raw().tag();
                                let ratio = percent.then(|| scene.sampled_width_percent(h)).flatten();
                                ratio.map(|v| (v, true)).or_else(|| scene.sampled_width(h).map(|v| (v, false)))
                            } else { None };
                            if let Some(id) = self.motion.remove(&(h, 3)) {
                                scene.stop(id);
                            }
                            if let Some((from, percent)) = start {
                                widths.push((h, from, percent, fx.width_ns, fx.easing[3]));
                            }
                        } else if self.motion.contains_key(&(h, 3)) {
                            layout.size.width = scene.properties(h)
                                .map_err(|e| format!("Width sample: {e:?}"))?.1.size.width;
                        }
                        let animate = !tracked("height") && fx.height_ns > 0 && !hidden && !p.hidden && !resized;
                        if !animate || height != p.height {
                            if let Some(id) = self.motion.remove(&(h, 2)) {
                                scene.stop(id);
                            }
                            if animate && let Some(from) = scene.sampled_height(h) {
                                heights.push((h, from, fx.height_ns, fx.easing[2]));
                            }
                        } else if self.motion.contains_key(&(h, 2)) {
                            // A hover or paint change must not jump to the endpoint.
                            layout.size.height = scene
                                .properties(h)
                                .map_err(|e| format!("Height sample: {e:?}"))?
                                .1
                                .size
                                .height;
                        }
                    }
                    // Compare the resolved values after transitions and overrides.
                    // The renderer remains the owner of measurement and damage.
                    let current=if self.fixed.is_some() && partial {
                        scene.properties(h).ok().map(|(_,style)|style)
                    } else {None};
                    queue_layout(&mut changes,h,layout,current);
                }
                if restyle || prev.as_ref().is_some_and(|p| p.text != d.text || p.semantics.vector_fields != d.semantics.vector_fields) {
                    let target = || match &visual {
                        Visual::Text(s,size,w,_)=> PaintTarget::Text(s.clone(),*size,*w),
                        Visual::Picture(_) => PaintTarget::Vector(vector_template.expect("SVG template").to_owned()),
                        Visual::Panel(_,r) => PaintTarget::Panel(*r),
                        _ => PaintTarget::Panel(0.),
                    };
                    let motion = if matches!(visual, Visual::Text(..)|Visual::Picture(_)) {
                        if tracked("color") && matches!(visual,Visual::Text(..)){(0,ui::Easing::Linear)}else{color_motion}
                    } else {(if tracked("background-color"){0}else{t.transition[variant]},fx.easing[4])};
                    if let Some(ink) = paint_clock(&mut self.animations,scene,(h,0),
                        prev.as_ref().and_then(|p|p.paint_targets[0]),paint_targets[0],motion,target)?
                    {
                        visual=target().visual(ink).ok_or("Invalid transition visual")?;
                    }
                    if self.fixed.is_none() || !partial
                        || !scene.properties(h).is_ok_and(|(current,_)|*current==visual)
                    {
                        changes.push(Change::Visual(h, visual));
                    }
                }
                if let Extras::Panel(dec,..) = &mut extra {
                    if let Some(ink) = paint_clock(&mut self.animations,scene,(h,1),
                        prev.as_ref().and_then(|p|p.paint_targets[1]),paint_targets[1],
                        (if tracked("border-color"){0}else{fx.border_ns},fx.easing[5]),||PaintTarget::Border(dec.clone()))?
                    {dec.border=Some(ink);}
                }
                h
            } else if let Some((_, w, h, anchored)) = t.popup {
                let height = d.semantics.popup_height.unwrap_or(h as f32);
                if anchored {
                    let anchor = self
                        .order
                        .iter()
                        .rev()
                        .map(|k| &self.mounted[k])
                        .find(|m| m.parent == d.parent)
                        .ok_or("Popover requires a preceding trigger")?;
                    let side = self.popup_ancestor(d.key.0).is_some();
                    if t.hint {
                        let width=if t.popup_auto_width {None} else if w==0 {
                            Some(scene.layout_bounds(anchor.handle).map_err(|e|format!("Anchor: {e:?}"))?.ok_or("Invisible hint owner")?[2])
                        } else {Some(w as f32)};
                        scene.anchored_hint(anchor.handle,visual,ui::HintOptions {
                            width,height:(height>0.).then_some(height),gap:d.semantics.popup_gap.unwrap_or(t.popup_gap.unwrap_or(0) as f32),
                            placement:d.semantics.popup_placement.unwrap_or(ui::OverlayPlacement::TopCenter)
                        })
                    } else if t.popup_cross_offset.is_some() || t.overlay_pixel_snap || t.manual_overlay || t.popup_gap_field.is_some() || d.semantics.popup_point.is_some() || t.popup_auto_width || height == 0. || t.popup_autofocus || t.popup_placement.is_some() {
                        let width = if t.popup_auto_width { None } else if w == 0 {
                            Some(scene.layout_bounds(anchor.handle).map_err(|e| format!("Anchor: {e:?}"))?
                                .ok_or("Popover trigger is not visible")?[2])
                        } else { Some(w as f32) };
                        scene.anchored_overlay_with(anchor.handle, visual, ui::OverlayOptions {
                            width, height: (height > 0.).then_some(height),
                            gap: d.semantics.popup_gap.unwrap_or(t.popup_gap.unwrap_or(4) as f32), modal: false,
                            placement: d.semantics.popup_placement.unwrap_or(if side {
                                ui::OverlayPlacement::RightStart
                            } else { ui::OverlayPlacement::BottomStart }),
                            restore_on_outside: true,
                        })
                        // @overlay_tab
                        // @overlay_manual
                    } else if w == 0 && t.popup_gap.is_none() && !side {
                        scene.anchored_popup(anchor.handle, height, visual)
                    } else {
                        let width = if w == 0 {
                            scene
                                .layout_bounds(anchor.handle)
                                .map_err(|e| format!("Anchor: {e:?}"))?
                                .ok_or("Popover trigger is not visible")?[2]
                        } else {
                            w as f32
                        };
                        scene.anchored_overlay(
                            anchor.handle,
                            width,
                            height,
                            t.popup_gap.unwrap_or(4) as f32,
                            visual,
                            false,
                            side,
                        )
                    }
                } else if t.viewport_modal {
                    // During isolated validation the outer dialog has no initial
                    // focus yet. Its nested owner must already be inside that scope.
                    let owner=scene.focused().or_else(||d.parent.as_ref().map(|k|self.mounted[k].handle)).unwrap_or(scene.root());
                    scene.modal_layer(owner, visual)
                    // @modal_restore_focus
                } else {
                    scene.popup(scene.focused().unwrap_or(scene.root()), w as f32, h as f32, visual)
                }
                // @anchor_tab_order
                // @anchor_trap_focus
                // @init_cross_offset
                // @overlay_pixel_snap
                .map_err(|e| format!("Cannot open dialog: {e:?}"))?
            } else {
                scene
                    .append(
                        if is_popover {scene.root()}
                        else if d.parent==d.layout_parent {parent_node.unwrap().handle}
                        else {self.mounted[d.layout_parent.as_ref().unwrap()].handle},
                        layout,
                        visual,
                    )
                    .unwrap()
            };
            if d.semantics.popup_candidates.as_deref()
                != prev.as_ref().filter(|p|p.handle==h).and_then(|p|p.semantics.popup_candidates.as_deref()) {
                scene.set_overlay_candidates(h, d.semantics.popup_candidates.as_deref().unwrap_or_default(), ui::OverlayShift::CrossAxis)
                    .map_err(|e|format!("Overlay candidates: {e:?}"))?;
            }
            if d.semantics.popup_point.is_some() || prev.as_ref().is_some_and(|p|p.handle==h && p.semantics.popup_point.is_some()) {
                scene.set_overlay_point(h,d.semantics.popup_point).map_err(|e|format!("Point anchor: {e:?}"))?;
            }
            let old = prev
                .as_ref()
                .filter(|m| m.handle == h)
                .map(|m| {
                    let mut prior = /* @revision_effects */ (t.effects)(m.variant);
                    if let Some(value)=Inline::opacity(&m.inline) { prior.opacity=value; }
                    prior
                });
            let old = old.as_ref();
            let reset_text_bg = prev.as_ref().is_some_and(|p|p.handle==h
                && is_text_visual
                && p.inline.iter().any(|item| matches!(item, Inline::Paint("background", ..))));
            // @empty_text_collapse
            // @background_color_clip
            // @clip_polygon
            if fx.layers.is_some() || old.is_some_and(|o|o.layers.is_some()) || reset_text_bg {
                let mut layers=fx.layers.clone();
                let hard=|f:&ui::LayerFill| f.stops.windows(2).any(|w|w[0].0==w[1].0);
                let needs_precise=|s:&ui::LayerStyle|s.backgrounds.iter().chain(&s.mask).any(hard);
                let css_hard_stops=layers.as_ref().is_some_and(needs_precise);
                // @precise_layers
                scene.set_layer_style(h,layers).map_err(|e|format!("CSS layer needs the software renderer: {e:?}"))?;
            }
            if old.and_then(|o| o.mask) != fx.mask {
                scene.set_radial_mask(h, fx.mask.map(|[center, offset, radii, alpha]| {
                    ui::RadialMask { center, offset, radii, alpha }
                })).map_err(|e| format!("Mask: {e:?}"))?;
            }
            // A fresh CSS box must opt into auto even at level zero.
            if d.parent.is_some() && old.is_none_or(|o| o.z != fx.z) {
                scene
                    .set_positioned_z_index(h, fx.z)
                    .map_err(|e| format!("Stacking: {e:?}"))?;
            }
            if old.and_then(|o| o.gradient) != fx.gradient {
                scene
                    .set_gradient(h, fx.gradient)
                    .map_err(|e| format!("Gradient: {e:?}"))?;
            }
            // Hidden boxes have no active CSS plan. On re-entry CssClocks
            // initializes transform channels but expects static opacity on the scene.
            let continuous = !hidden && prev.as_ref().is_some_and(|m| !m.hidden && m.handle == h);
            let reappeared = !hidden && old.is_some() && !continuous;
            let disappeared=hidden && prev.as_ref().is_some_and(|m|!m.hidden && m.handle==h);
            let entering=!hidden && !continuous;
            for (index, changed, ns, target) in [
                (
                    0,
                    old.map_or(1., |o| o.opacity) != fx.opacity,
                    fx.opacity_ns,
                    ui::Transition::Opacity(fx.opacity),
                ),
                (
                    1,
                    old.map_or_else(ui::Affine::default, |o| o.transform) != fx.transform,
                    fx.transform_ns,
                    ui::Transition::Transform(fx.transform),
                ),
            ] {
                if (!changed && !reappeared && !disappeared) || (continuous && old.is_some_and(|o|o.plan.is_some()) && tracked(if index==0{"opacity"}else{"transform"})) {
                    continue;
                }
                if let Some(id) = self.motion.remove(&(h, index)) {
                    scene.stop(id);
                }
                // A display:none interval breaks transition continuity. Without
                // @starting-style the first rendered frame uses the target.
                if continuous && ns > 0 {
                    let id = scene
                        .transition_eased(
                            h,
                            target,
                            std::time::Duration::from_nanos(ns),
                            fx.easing[index],
                        )
                        .map_err(|e| format!("Transition: {e:?}"))?;
                    self.motion.insert((h, index), id);
                } else if index == 0 {
                    scene.set_opacity(h, fx.opacity).unwrap();
                } else {
                    scene.set_transform(h, fx.transform).unwrap();
                }
            }
            if animated_image || fx.overlay.is_some() {
                css_gradient_dither(scene,h).map_err(|e| format!("Gradient dither: {e:?}"))?;
            }
            if old.and_then(|o| o.overlay) != fx.overlay {
                scene.set_background_gradient(h,fx.overlay.map(|(start,end,stops)| ui::BackgroundGradient {
                    start,end,stops:stops.map(|(offset,color)| (offset,ui::Ink::Rgba(color)))
                })).map_err(|e| format!("Background gradient: {e:?}"))?;
            }
            if fx.plan.is_some() || self.css_clocks.contains_key(&h) {
                css_updates.push((h,fx.plan.clone(),hidden,entering,paint_targets[0],retiring));
            }
            // @inline_bidi
            // @inline_middle
            if t.inline_text[variant] || prev.as_ref().is_some_and(|m| t.inline_text[m.variant]) {
                scene.set_inline_text_box(h,t.inline_text[variant]).map_err(|e|format!("Inline text box: {e:?}"))?;
            }
            // @inline_direction
            // @text_language
            // @paragraph
            let implicit_submit = t.editor.is_some() && !t.multiline && (t.form_id.is_some() || self.form_owner_for_parent(d.parent.as_ref()).is_some());
            if implicit_submit
                || matches!(
                    t.role,
                    Some("radio" | "tab" | "menuitem" | "menuitemcheckbox" | "menuitemradio")
                )
            {
                let nav = self.navigation.clone();
                let disabled = d.disabled;
                scene
                    .on_physical_key(h, move |_, event, _| {
                        if disabled {
                            return nav.borrow_mut().route(h, event);
                        }
                        if implicit_submit && event.pressed && event.key == "Enter" && !event.ctrl && !event.alt && !event.meta {
                            nav.borrow_mut().pending.push(Route::Form(h,None));
                            return true;
                        }
                        nav.borrow_mut().route(h, event)
                    })
                    .map_err(|e| format!("Keyboard listener: {e:?}"))?;
            }
            let (cursor, selectable, overscroll, plain_control, hide_scrollbars, pointer_excluded, visibility, (_positioned,_compositing), _, image, _dark_scheme, _decoration) = t.interaction[variant];
            if d.parent.is_none() {
                set_page_background(scene, t.source_tag == "$viewport" && _dark_scheme);
            }
            if _decoration.is_some() || prev.as_ref().is_some_and(|m|t.interaction[m.variant].11.is_some()){
                // @underline_style
            }
            let media=t.box_media[variant];
            if media&1!=0 || prev.as_ref().is_some_and(|m|t.box_media[m.variant]&1!=0){
                // @pattern_css
            }
            let relative=|variant:usize,items:&[Inline]|items.iter().rev().find_map(|v|match v{Inline::BackgroundImage(s)=>Some(s.clone()),_=>None}).unwrap_or_else(||t.interaction[variant].9.map(String::from));
            if image.is_some() || d.inline.iter().any(|i|matches!(i,Inline::BackgroundImage(_))) ||
                prev.as_ref().is_some_and(|m|t.interaction[m.variant].9.is_some()||m.inline.iter().any(|i|matches!(i,Inline::BackgroundImage(_)))) {
                let image=relative(variant,&d.inline);
                let url=image.as_deref().and_then(background_url);
                if url.is_some() || prev.as_ref().is_some_and(|m|relative(m.variant,&m.inline).as_deref().and_then(background_url).is_some()){
                    if url.is_some() && media&6!=6{return Err("Local CSS backgrounds require cover and no-repeat".into())}
                    // @image_css
                }
                let image=image.filter(|s|background_url(s).is_none());
                // @relative_fill
            }
            // @positioned_paint
            // Viewport-attached content moves independently of document scrolling.
            let _compositing = _compositing || t.fixed;
            // @compositing_hint
            // @border_paint
            // @apply_visibility
            // @apply_text_fill
            if pointer_excluded || prev.as_ref().is_some_and(|m| t.interaction.get(m.variant).is_some_and(|v| v.5)) {
                /* @pointer_events */ if pointer_excluded { return Err("pointer-events requires renderer revision 1".into()); }
            }
            if cursor.is_some() || prev.as_ref().is_some_and(|m| t.interaction.get(m.variant).is_some_and(|v| v.0.is_some())) {
                let cursor = match cursor {
                    None => None,
                    Some("default") => Some(ui::Cursor::Default),
                    Some("pointer") => Some(ui::Cursor::Pointer),
                    Some("text") => Some(ui::Cursor::Text),
                    Some("grab") => Some(ui::Cursor::Grab),
                    Some("grabbing") => Some(ui::Cursor::Grabbing),
                    Some("crosshair") => Some(ui::Cursor::Crosshair),
                    Some("move") => Some(ui::Cursor::Move),
                    Some("col-resize" | "ew-resize") => Some(ui::Cursor::Horizontal),
                    Some("row-resize" | "ns-resize") => Some(ui::Cursor::Vertical),
                    Some("not-allowed" | "no-drop") => Some(ui::Cursor::Forbidden),
                    Some("none") => Some(ui::Cursor::Hidden),
                    Some(value) => return Err(format!("Unknown CSS cursor {value}")),
                };
                scene.set_cursor(h, cursor).map_err(|e|format!("Cursor: {e:?}"))?;
            }
            // Control labels participate in a range crossing them but do not
            // initiate a drag. Anonymous flex/grid items have no element box.
            let document_text = if matches!(&extra, Extras::Text(..)) && t.editor.is_none()
                && selectable != Some(false) && !d.semantics.inert && !hidden && !d.disabled
            {
                let mut control=t.source_tag=="button";
                let mut owner=d.parent.as_ref();
                while let Some(k)=owner {
                    if self.specs[k.0].source_tag=="button" { control=true; break; }
                    owner=self.mounted[k].parent.as_ref();
                }
                Some(if control && selectable.is_none() {
                    ui::DocumentText::Control
                } else if t.source_tag.is_empty() && d.layout_parent.as_ref().is_some_and(|k|
                    scene.properties(self.mounted[k].handle).is_ok_and(|(_,s)|
                        matches!(s.display, ui::taffy::Display::Flex | ui::taffy::Display::Grid)))
                {
                    ui::DocumentText::Anonymous
                } else { ui::DocumentText::Element })
            } else { None };
            // Native collections own their axes after mounting. An unchanged
            // non-scroll CSS box must not disable an attached keyed list or grid.
            let css_scroll=matches!(&extra,Extras::Panel(_,axes,..) if axes[0]||axes[1]);
            // @bidi_base_direction
            let sync_axes=css_scroll || prev.as_ref().is_none_or(|p|p.handle!=h || p.css_scroll);
            let style = NativeStyle {
                h, sync_axes, extra, disabled: d.disabled, clip_children, typography: &t.typography[variant],
                document_text, overscroll, bars: t.scrollbars && !hide_scrollbars,
            };
            // Avoid staging a second copy of every box's auxiliary style.
            // Keep input, scroll and focus side effects in their original order.
            if direct_styles && !retained && d.parent.is_some() && !css_scroll && !d.disabled
                && selectable.is_none() && t.role.is_none() && t.event.is_none() && t.standard.is_empty()
                && matches!(t.source_tag, "div" | "span" | "p" | "text")
            {
                style.apply(scene, true)?;
            } else {
                extras.push(style);
            }
            if !d.sections.is_empty() {
                let mut word=false;
                let sections=d.sections.iter().map(|s|css_case(s,case,&mut word)).collect::<Vec<_>>();
                styled_text.push((h, sections, t.run_styles[variant].as_ref()));
            } else if t.run_styles.iter().any(|runs| !runs.is_empty())
                && let Some(text) = d.text.clone().or_else(|| t.literal_text.map(|i| STRINGS[i].to_owned()))
            {
                styled_text.push((h, vec![css_case(&text,case,&mut false)], t.run_styles[variant].as_ref()));
            }
            let spin_attr=d.semantics.spin.map(|_|{
                prev.as_ref().filter(|m|m.handle==h).and_then(|m|m.spin_attr.as_ref())
                    .filter(|a|a.declared==d.semantics.spin_binding).cloned().unwrap_or_else(||{
                        let declared=d.semantics.spin_binding.clone();
                        std::rc::Rc::new(SpinAttribute{raw:declared.clone().into(),declared,overwritten:false.into()})
                    })
            });
            if t.editor.is_some() {
                let value = d.text.as_deref().unwrap();
                let name = d.label.as_deref().ok_or("Missing editor name")?;
                if !keep_draft && scene.editor(h).is_none_or(|e| e.text() != value) {
                    if t.multiline { scene.text_area(h, name, value) } else { scene.text_field(h, name, value) }.map_err(|e| format!("Editor: {e:?}"))?;
                    // @native_control
                } else if prev.as_ref().is_some_and(|p| p.label != d.label) {
                    // A name change must not reset selection, history or IME composition.
                    scene.control(h, name, Role::TextInput).map_err(|e| format!("Editor name: {e:?}"))?;
                }
                if let Some((min,max,now)) = d.semantics.spin {
                    scene.control(h, name, Role::SpinButton).map_err(|e| format!("Spin button: {e:?}"))?;
                    let now=spin_attr.as_ref().map_or(now,|a|a.accessible(min,max));
                    scene.set_spin_value(h,min,max,now,d.value_text.clone()).map_err(|e| format!("Spin value: {e:?}"))?;
                }
                // @editable_combo_role
                // @search_box_role
                // @editor_typography
                // @editor_selection_style
                // @password
                // @resize
                if t.readonly.is_some() {
                    scene
                        .set_editor_read_only(h, d.readonly)
                        .map_err(|e| format!("Editor read-only state: {e:?}"))?;
                }
                if t.placeholder.is_some() {
                    scene
                        .set_editor_placeholder(
                            h,
                            d.placeholder.clone(),
                            t.placeholder_inks[variant],
                        )
                        .map_err(|e| format!("Editor placeholder: {e:?}"))?;
                }
                let (size, weight, text_style) = (t.editor_style)(variant);
                scene
                    .set_text_style(h, text_style)
                    .map_err(|e| format!("Editor text style: {e:?}"))?;
                scene
                    .set_editor_font(h, size, weight)
                    .map_err(|e| format!("Editor font: {e:?}"))?;
                scene
                    .set_editor_layout_padding(h, true)
                    .map_err(|e| format!("Editor padding: {e:?}"))?;
                // @input_columns
                scene.set_editor_subpixel(h, true)
                    .map_err(|e| format!("Editor subpixel rendering: {e:?}"))?;
                let ink = t.editor_ink(variant, &d.inline);
                scene
                    .set_editor_color(h, ink)
                    .map_err(|e| format!("Editor color: {e:?}"))?;
            } else if let Some((index, label)) = t.switch {
                scene
                    .control(
                        h,
                        d.label.as_deref().unwrap_or(label),
                        Role::Switch(model.switches & (1 << index) != 0),
                    )
                    .unwrap();
            } else if t.label_for.is_some() {
                scene
                    .control(h, d.label.as_deref().or(d.semantics.label_for.as_deref()).unwrap_or_default(), Role::Label)
                    .map_err(|e| format!("Label: {e:?}"))?;
            } else if t.role == Some("img") {
                scene.set_image_alt(h, d.label.clone()).map_err(|e| format!("Image name: {e:?}"))?;
            } else if let Some(event) = t.event.or(t.role).or_else(||t.owns_binding().map(|_|"generic")) {
                // @list_box_reset
                if t.source_tag=="table"{
                    let columns=d.semantics.table_position.as_deref().ok_or("Missing table dimensions")?[1];
                    // @fixed_table_layout
                    /* @fixed_table_missing */ { let _=columns; return Err("Renderer requires fixed-table=1".into()); }
                }
                scene
                    .control(
                        h,
                        d.label
                            .clone()
                            .unwrap_or_else(|| if event=="generic" || d.semantics.table_position.is_some() || matches!(d.semantics.bound_role.or(t.role),Some("none"|"presentation"|"tree"|"treeitem"|"navigation"|"rowgroup"|"menu"|"list"|"listbox"|"option"|"listitem"|"group"|"note"|"dialog"|"alertdialog"|"separator")) {
                                String::new()
                            } else { format!("{} {}", event, d.key.row()) }),
                        match d.semantics.bound_role.or(t.role) {
                            // @generic_owner
                            // @form_role
                            Some("combobox") => Role::Select(d.state),
                            // @list_box_role
                            Some("option") => Role::Option(d.state),
                            Some("menu") => Role::Menu,
                            Some("menuitem") => Role::MenuItem,
                            Some("menuitemcheckbox") => Role::MenuItemCheckbox(d.state),
                            Some("menuitemradio") => Role::MenuItemRadio(d.state),
                            Some("navigation") => Role::Navigation,
                            Some("list") => Role::List,
                            Some("listitem") => Role::ListItem,
                            // @tree_role
                            Some("grid") => Role::Grid(**d.semantics.table_position.as_ref().unwrap()),
                            // @data_grid_role
                            // @grid_button_role
                            Some("table") => Role::Table(**d.semantics.table_position.as_ref().unwrap()),
                            Some("row") => Role::Row(d.semantics.table_position.as_ref().unwrap()[0]),
                            Some(kind @ ("cell"|"rowheader"|"columnheader"))=>{
                                let start=**d.semantics.table_position.as_ref().unwrap();
                                let cell=ui::GridCell{range:ui::GridRange{start,end:[start[0]+1,start[1]+1]},selected:false};
                                match kind{
                                    "columnheader"=>Role::ColumnHeader(cell),
                                    "rowheader"=>Role::RowHeader(cell),
                                    _=>Role::Cell(cell),
                                }
                            }
                            Some("group") => Role::Group,
                            Some("dialog") => Role::Dialog,
                            // @alert_dialog
                            // @document_roles
                            Some("alert") => Role::Alert,
                            Some("tooltip") => Role::Tooltip,
                            Some("separator") => Role::Separator,
                            Some("tab") if d.semantics.tab_unspecified => Role::TabUnspecified,
                            Some("tab") => Role::Tab(d.state),
                            Some("tablist") => Role::TabList,
                            // @note_role
                            // @toolbar_role
                            Some("radiogroup") => Role::RadioGroup,
                            // @range_role
                            Some("progressbar") => Role::ProgressBar,
                            Some("checkbox") if d.semantics.mixed => Role::CheckboxMixed,
                            Some("checkbox") => Role::Checkbox(d.state),
                            Some("switch") => Role::Switch(d.state),
                            Some("radio") => Role::Radio(d.state),
                            _ => Role::Button,
                        },
                    )
                    .map_err(|e| if t.role==Some("separator") && d.label.as_deref().is_none_or(str::is_empty) {
                        format!("Unnamed separator requires unnamed-separator=1: {e:?}")
                    } else {format!("Control: {e:?}")})?;
                // ARIA describes the accessible role; it does not give a div
                // implicit focusability or a native keyboard default action.
                if d.semantics.bound_role.or(t.role)==Some("grid") {
                    // @passive_grid
                }
                if t.source_tag=="div" && matches!(t.role,Some("gridcell"|"columnheader")) {
                    scene.set_pointer_click(h,!d.disabled).map_err(|e|format!("Grid pointer: {e:?}"))?;
                }
                if t.source_tag=="div" && matches!(t.role,Some("row"|"gridcell")) && t.state.is_some(){
                    // @grid_aria_selected
                }
                if t.role==Some("separator") && t.has_activation() {
                    // @separator_click
                }
                // @tree_setup
                // @list_box_setup
                if matches!(t.source_tag,"li"|"ul") && (t.tab_index.is_some() || t.role_field.is_some() || t.role==Some("option")) || t.source_tag=="a" && (t.href_field.is_some() || t.role==Some("menuitem")) || t.source_tag=="div" && (d.semantics.index.is_some() || matches!(t.role,Some("separator"|"tabpanel"|"region"|"gridcell"|"columnheader")) && t.tab_index.is_some() ||
                    matches!(t.role, Some("button"|"combobox"|"option"|"menuitem"|"menuitemcheckbox"|"menuitemradio"|"tab"|"checkbox"|"switch"|"radio"))) {
                    // @behavior_begin
                    return Err("Requires Ruvis element-behavior 1".into());
                    // @behavior_end
                    if t.source_tag=="a" && t.role==Some("menuitem"){
                        // @anchor_activation
                    }
                }
                if t.source_tag == "button" && matches!(d.semantics.bound_role.or(t.role),Some("radio"|"combobox"|"option")) {
                    // @button_activation
                }
                if t.role == Some("group") && t.has_activation() {
                    scene.set_pointer_click(h, !d.disabled)
                        .map_err(|e| format!("Group pointer click: {e:?}"))?;
                    if t.dismiss_within {
                        // @backdrop_focus
                    } else if t.dismiss_clear {
                        scene.set_modal_backdrop(h, true)
                            .map_err(|e| format!("Modal backdrop: {e:?}"))?;
                    }
                }
            }
            if d.semantics.index.is_some() || t.editor.is_some() || t.switch.is_some() || (t.role.is_some() && t.has_activation() && !matches!(t.role,Some("group"|"toolbar"))) || t.source_tag == "button" || matches!(t.role, Some("button" | "link")) {
                scene
                    .set_focus_ring(h, t.outlines[variant])
                    .map_err(|e| format!("Focus outline: {e:?}"))?;
                // @web_focus_ring
            }
            if t.aria_disabled.is_some() || prev.as_ref().is_some_and(|p|p.handle==h && p.semantics.accessible_disabled.is_some()) {
                // @accessible_disabled
                scene
                    .set_focusable_disabled(h, d.semantics.focusable_disabled)
                    .map_err(|e| format!("Focusable disabled: {e:?}"))?;
            }
            if t.aria_sort.is_some() {
                // @sort_write
            }
            if t.aria_current.is_some() {
                use ui::AriaCurrent as Current;
                let current = match d.semantics.aria_current.as_deref() {
                    None => None,
                    Some("page") => Some(Current::Page),
                    Some("step") => Some(Current::Step),
                    Some("location") => Some(Current::Location),
                    Some("date") => Some(Current::Date),
                    Some("time") => Some(Current::Time),
                    Some("true") => Some(Current::True),
                    Some("false") => Some(Current::False),
                    _ => return Err("Invalid aria-current token".into()),
                };
                scene.set_aria_current(h, current).map_err(|e| format!("Current state: {e:?}"))?;
            }
            if t.aria_modal.is_some() {
                scene.set_aria_modal(h, d.semantics.aria_modal)
                    .map_err(|e| format!("Dialog modality: {e:?}"))?;
            }
            if d.semantics.inert || prev.as_ref().is_some_and(|p|p.handle==h && p.semantics.inert) {
                // @html_inert
            }
            if t.aria_busy.is_some() || prev.as_ref().is_some_and(|p|p.handle==h && p.semantics.aria_busy.is_some()) {
                // @aria_busy
            }
            if t.aria_pressed.is_some() {
                scene.set_aria_pressed(h, d.semantics.aria_pressed)
                    .map_err(|e| format!("Button toggle state: {e:?}"))?;
            }
            if t.expanded.is_some() {
                scene
                    .set_expanded(h, d.semantics.expanded)
                    .map_err(|e| format!("Expanded: {e:?}"))?;
            }
            if (t.orientation.is_some() || t.role == Some("toolbar")) && d.semantics.slider.is_none() {
                scene.set_orientation_vertical(h, d.semantics.vertical)
                    .map_err(|e| format!("Orientation: {e:?}"))?;
            }
            if t.has_popup {
                scene
                    .set_has_popup(h, true)
                    .map_err(|e| format!("Has popup: {e:?}"))?;
            }
            // @apply_inset_outline
            if !t.inset_shadows[variant].is_empty()
                || prev.as_ref().is_some_and(|m| /* @revision_shadow */ !t.inset_shadows[m.variant].is_empty())
            {
                scene.set_inset_shadows(h, t.inset_shadows[variant].as_ref())
                    .map_err(|e| format!("Inset shadow: {e:?}"))?;
            }
            if t.aria_hidden.is_some() {
                scene.set_accessibility_hidden(h, d.semantics.aria_hidden)
                    .map_err(|e| format!("Accessibility visibility: {e:?}"))?;
            }
            if t.required.is_some() || t.aria_required.is_some() {
                scene.set_required(h, d.semantics.required)
                    .map_err(|e| format!("Required state: {e:?}"))?;
            }
            if t.described_by.is_some() || t.slot_description.is_some() || t.aria_description.is_some() {
                scene.set_accessible_description(h, d.semantics.description.clone())
                    .map_err(|e| format!("Accessible description: {e:?}"))?;
            }
            if t.invalid.is_some() {
                scene
                    .set_invalid(h, d.invalid)
                    .map_err(|e| format!("Invalid state: {e:?}"))?;
            }
            if t.native_choice && t.role == Some("combobox") {
                scene.set_select_indicator(h, (!plain_control).then_some(ui::Ink::Rgb(0))).map_err(|e|format!("Select indicator: {e:?}"))?;
            }
            // @range_value
            // @native_indicator
            if t.native_choice && matches!(t.role,Some("checkbox" | "radio" | "progressbar")) {
                if let Some((_, max, now)) = d.semantics.range {
                    scene.set_progress(h, now, max).map_err(|e| format!("Progress: {e:?}"))?;
                }
                scene.set_native_appearance(h, !plain_control).map_err(|e| format!("Control appearance: {e:?}"))?;
            }
            if t.role!=Some("separator") && d.semantics.spin.is_none() && (t.value_text.is_some() || t.role==Some("progressbar")) {
                scene
                    .set_accessible_value(h, d.value_text.clone())
                    .map_err(|e| format!("Accessible value: {e:?}"))?;
            }
            if t.switch.is_some() || t.event.is_some() || t.button_action.is_some() {
                self.listeners.insert(h, d.key.clone());
            }
            if !partial { self.order.push(d.key.clone()); }
            let next = Mounted {
                    paint_targets,
                    handle: h,
                    instance,
                    variant,
                    text: d.text,
                    classes: d.classes,
                    reset_editor: std::cell::Cell::new(reset_editor),
                    details: {
                    let details=MountedDetails {
                        opened_without_focus,
                        constraint_required:d.constraint_required,
                        css_scroll,
                        color_motion: (!matches!(color_motion,(0,ui::Easing::Linear))).then(|| Box::new(color_motion)),
                        projected_parent: (d.layout_parent != d.parent).then(|| Box::new(d.layout_parent)),
                        content: if inherited_motion.is_none() && spin_attr.is_none() && d.sections.is_empty() && spans.is_empty() && d.inline.is_empty()
                            && d.generation.is_none() && d.versions.is_empty() && d.value_text.is_none()
                            && d.placeholder.is_none() && d.label.is_none() {
                            self.empty_content.clone()
                        } else {
                            std::rc::Rc::new(MountedContent {
                                spin_attr, inherited_motion,
                                sections: d.sections,
                                spans,
                                inline: d.inline,
                                generation: d.generation,
                                versions: d.versions,
                                value_text: d.value_text,
                                placeholder: d.placeholder,
                                label: d.label,
                            })
                        },
                        disabled: d.disabled,
                        width,
                        height,
                        rtl,
                        hidden,
                        ancestor_hidden,
                        semantics: d.semantics,
                        state: d.state,
                        readonly: d.readonly,
                        invalid: d.invalid,
                    };
                    if direct_styles && !opened_without_focus && !d.constraint_required
                        && !css_scroll && details.color_motion.is_none() && details.projected_parent.is_none()
                        && !d.disabled && !rtl && !hidden && !ancestor_hidden && !d.state && !d.readonly && !d.invalid
                        && std::rc::Rc::ptr_eq(&details.semantics.0,&self.empty_semantics.0)
                        && std::rc::Rc::ptr_eq(&details.content,&self.empty_content) {
                        if let Some(shared)=plain_sizes.iter().find(|m|m.width==width && m.height==height) {
                            shared.clone()
                        } else {
                            let fresh=std::rc::Rc::new(details);
                            if plain_sizes.len()<32 {plain_sizes.push(fresh.clone());}
                            fresh
                        }
                    } else {std::rc::Rc::new(details)}
                    },
                    parent: d.parent,
                };
            // @event_update
            // @graphics_bind
            if in_place && let Some(index) = &mut self.fixed {
                index.paint.variants[d.key.0] = next.variant;
            }
            self.mounted.insert(d.key, next);
        }
        if branch {
            // Flat, single-root repeats are already ordered within each template.
            self.order.sort_by_key(|k| k.0);
            self.watched.sort_by_key(|k| k.0);
        }
        self.apply_child_order(scene, orders)?;
        // @navigation_order
        // Preserve the original keyed editor notification order, independently of layout order.
        self.editors.sort_unstable();
        if !changes.is_empty() {
            scene.apply(changes).map_err(|e| format!("{e:?}"))?
        }
        for style in extras {
            style.apply(scene, false)?;
        }
        // @set_text_runs
        // Resolve relationships after mounting. A closed popup has no live target.
        if !partial {
            // @role_descriptions
            // @apply_owns
            for key in &self.order {
                if self.specs[key.0].controls.is_some() {
                    let owner = &self.mounted[key];
                    // @control_targets
                }
                if self.specs[key.0].active_descendant.is_some() {
                    let owner=&self.mounted[key];
                    let target=owner.semantics.active_descendant.as_ref().and_then(|id|ids.get(id)).map(|k|self.mounted[k].handle);
                    // @apply_active_descendant
                }
            }
        }
        for (h,plan,hidden,entering,paint,retiring) in css_updates {
            let mut state=self.css_clocks.remove(&h).unwrap_or_default();
            state.apply(scene,h,if hidden {None} else {plan.as_deref()},entering,paint).map_err(|e|format!("CSS motion: {e:?}"))?;
            if !hidden && !retiring && plan.is_some(){self.css_clocks.insert(h,state);}
        }
        // Measure intrinsic targets after all children and text styles are in place.
        for (h, from, percent, ns, easing) in widths {
            let duration = std::time::Duration::from_nanos(ns);
            let id = if percent {
                scene.transition_width_percent(h, from, duration, easing)
            } else {
                scene.transition_width(h, from, duration, easing)
            }.map_err(|e| format!("Width transition: {e:?}"))?;
            self.motion.insert((h, 3), id);
        }
        for (h, from, ns, easing) in heights {
            let duration = std::time::Duration::from_nanos(ns);
            let id = scene
                .transition_height(h, from, duration, easing)
                .map_err(|e| format!("Height transition: {e:?}"))?;
            self.motion.insert((h, 2), id);
        }
        if !partial {
            self.configure_navigation(scene, opening)?;
            self.fixed = reads.and_then(|log| self.fixed_index(model,log.into_inner()));
            self.flat = if self.force_full || self.fixed.is_some() || self.row_window.is_some(){None}else{self.flat_index(model)};
        }
        let mut focused_explicitly=false;
        if let Some(key)=autofocus_target && let Some(control)=self.mounted.get(&key) {
            let mut ancestor=control.parent.as_ref();
            let mut visible=!scene.accessibility_hidden(control.handle);
            while let Some(parent)=ancestor.and_then(|k| self.mounted.get(k)) {
                visible &= !parent.hidden;
                ancestor=parent.parent.as_ref();
            }
            if visible {
                scene.focus_preserving_modality(control.handle).map_err(|e|format!("Control autofocus: {e:?}"))?;
                focused_explicitly=true;
            }
        }
        if let Some(i) = opening.filter(|&i| !focused_explicitly && self.specs[i].popup_autofocus) {
            if let Some(key) = self.popups.iter().find(|key| key.0 == i) {
                scene.focus_first_descendant(self.mounted[key].handle)
                    .map_err(|e|format!("Popover autofocus: {e:?}"))?;
            }
        }
        if let Some(w)=self.row_window && let Some((key,generation))=&self.parked_focus
            && (scene.focused().is_some() || opening.is_some() ||
                self.mounted.keys().any(|k|k.0==w.root && k.row()==key.row()))
        {
            if scene.focused().is_none() && opening.is_none()
                && let Some(m)=self.mounted.get(key)
                && m.generation==*generation && !m.disabled && !m.hidden
                && !scene.accessibility_hidden(m.handle)
            {
                scene.focus_preserving_modality(m.handle).map_err(|e|format!("Window row focus: {e:?}"))?;
                if let Some((salt,stamp,[anchor,caret]))=&self.parked_selection
                    && let Some(editor)=scene.editor(m.handle)
                    && std::hash::BuildHasher::hash_one(salt,editor.text())==*stamp
                {
                    scene.set_editor_selection(m.handle,*anchor,*caret)
                        .map_err(|e|format!("Window row selection: {e:?}"))?;
                }
            }
            self.parked_focus=None; self.parked_selection=None;
        }
        if !self.images.validate_only && !self.declarations.is_empty() {
            for key in expired {if let Some(entry)=self.declarations.get_mut(&key){entry.class=None;}}
            let mounted=&self.mounted;
            self.declarations.retain(|key,entry|mounted.get(key).is_some() && *entry!=WebDeclarations::default());
        }
        // @bind_labels
        Ok(())
    }

    fn configure_navigation(&self, scene: &mut Scene, mut opening: Option<usize>) -> Result<(), String> {
        scene.set_tab_boundary(TAB_BOUNDARY);
        // @composing_key_preview
        // @disabled_blur
        // @pointer_tab_origin
        let mut nav = self.navigation.borrow_mut();
        nav.routes.clear();
        nav.horizontal.clear();
        let mut groups: BTreeMap<&Key, Vec<&Mounted>> = BTreeMap::new();
        let mut radios: BTreeMap<(&str, &str, Option<&Key>), Vec<&Mounted>> = BTreeMap::new();
        let mut focus=self.light_dismiss.borrow_mut();
        focus.excluded.clear();
        focus.cycle=matches!(TAB_BOUNDARY,ui::TabBoundary::Cycle);
        let mut stop = |scene: &mut Scene, h, yes:bool| {
            if yes {focus.excluded.remove(&h);}else{focus.excluded.insert(h);}
            scene
                .set_tab_stop(h, yes)
                .map_err(|e| format!("Tab stop: {e:?}"))
        };
        for k in &self.order {
            let item = &self.mounted[k];
            let role = item.semantics.bound_role.or(self.specs[k.0].role);
            if let Some(index) = item.semantics.index.or_else(|| (self.specs[k.0].source_tag=="a").then_some(0)) {
                stop(scene, item.handle, index == 0)?
            }
            if let Some(name) = item.semantics.radio_group() {
                let form=self.form_owner(k);
                let mut owner = item.parent.as_ref();
                let mut active = !item.disabled && !item.hidden;
                while let Some(pk) = owner {
                    let p = &self.mounted[pk];

                    active &= !p.hidden && !p.disabled;
                    owner = p.parent.as_ref();
                }
                if active {
                    // Unnamed radios share arrow navigation within a form, but
                    // each retains its own checked state and sequential stop.
                    let route=if name.starts_with("0:single:"){("", "",form)}else{(name,radio_owner(name,k.row())?,form)};
                    radios.entry(route).or_default().push(item);
                }
                else { stop(scene,item.handle,false)?; }
                continue;
            }
            let group = match role {
                // An authored button retains its native tab order. The list
                // owns roving tabindex and any arrow-key policy.
                Some("tab" | "radio") if self.specs[k.0].source_tag == "button" => continue,
                Some("tab") => "tablist",
                Some("radio") => "radiogroup",
                Some("menuitem" | "menuitemcheckbox" | "menuitemradio") => "menu",
                _ => continue,
            };
            let mut parent = item.parent.as_ref();
            let mut eligible =
                (!item.disabled || item.semantics.focusable_disabled) && !item.hidden;
            while let Some(pk) = parent {
                let p = &self.mounted[pk];
                eligible &= !p.disabled && !p.hidden;
                if self.specs[pk.0].role == Some(group) {
                    if eligible {
                        groups.entry(pk).or_default().push(item)
                    } else {
                        stop(scene, item.handle, false)?
                    }
                    break;
                }
                parent = p.parent.as_ref();
            }
        }
        // Repeated components can mount one template column at a time. For
        // radios in different containers, recover logical preorder by keeping
        // the projected sibling order under each parent. Layout order may
        // differ for RTL, explicitly ordered flex items and floating roots.
        if radios.values().any(|items| items.windows(2).any(|pair| pair[0].parent != pair[1].parent)) {
            let mut children = BTreeMap::<&Key, Vec<&Key>>::new();
            let mut stack = Vec::new();
            for key in self.order.iter().rev() {
                if let Some(parent) = self.mounted[key].parent.as_ref() {
                    children.entry(parent).or_default().push(key);
                } else {
                    stack.push(key);
                }
            }
            let mut rank = std::collections::HashMap::new();
            while let Some(key) = stack.pop() {
                let node = &self.mounted[key];
                if node.semantics.radio_group().is_some() {
                    rank.insert(node.handle, rank.len());
                }
                if let Some(row) = children.remove(key) {
                    stack.extend(row);
                }
            }
            for items in radios.values_mut() {
                items.sort_unstable_by_key(|node| rank[&node.handle]);
            }
        }
        for ((name,_,_),items) in &radios {
            let selected = items.iter().position(|m|m.state).unwrap_or(0);
            let len = items.len();
            for (i, item) in items.iter().enumerate() {
                stop(scene, item.handle, (name.is_empty() || i == selected) && item.semantics.index != Some(-1))?;
                let prev = Some(items[(i+len-1)%len].handle);
                let next = Some(items[(i+1)%len].handle);
                let (left,right) = if item.rtl {(next,prev)}else{(prev,next)};
                nav.routes.insert(item.handle,([left,right,prev,next,None,None],true));
            }
        }
        for (k, items) in groups {
            let group = &self.mounted[k];
            let radio = self.specs[k.0].role == Some("radiogroup");
            let menu = self.specs[k.0].role == Some("menu");
            let vertical = menu || group.semantics.vertical;
            let popup = self.popup_ancestor(k.0);
            let nested = menu && popup.is_some_and(|i| self.popup_ancestor(i).is_some());
            if menu && opening.is_some() && opening == popup {
                scene
                    .focus_preserving_modality(items[0].handle)
                    .map_err(|e| format!("Initial menu focus: {e:?}"))?;
                opening = None;
            }
            let current = items
                .iter()
                .position(|m| Some(m.handle) == scene.focused())
                .or_else(|| items.iter().position(|m| m.semantics.index == Some(0)))
                .or_else(|| {
                    items
                        .iter()
                        .position(|m| m.state && m.semantics.index != Some(-1))
                })
                .or_else(|| items.iter().position(|m| m.semantics.index != Some(-1)));
            let n = items.len();
            for (i, item) in items.iter().enumerate() {
                // An explicit menu tabindex was already applied before grouping.
                if !menu || item.semantics.index.is_none() {
                    stop(scene, item.handle, current == Some(i))?;
                }
                let prev = items[(i + n - 1) % n].handle;
                let next = items[(i + 1) % n].handle;
                let (left, right) = if group.rtl {
                    (next, prev)
                } else {
                    (prev, next)
                };
                if menu {
                    let back = usize::from(group.rtl);
                    if !item.disabled && scene.has_popup(item.handle) {
                        nav.horizontal.insert((item.handle, 1 - back), Route::Focus(item.handle, true));
                    }
                    if nested && let Some(h) = scene.active_popup() {
                        nav.horizontal.insert((item.handle, back), Route::Dismiss(h));
                    }
                }
                let x = radio || !vertical;
                let y = radio || vertical;
                nav.routes.insert(
                    item.handle,
                    (
                        [
                            x.then_some(left),
                            x.then_some(right),
                            y.then_some(prev),
                            y.then_some(next),
                            (!radio).then_some(items[0].handle),
                            (!radio).then_some(items[n - 1].handle),
                        ],
                        radio,
                    ),
                );
            }
        }
        Ok(())
    }

    fn required_missing(
        t: &Template,
        m: &Mounted,
        scene: &Scene,
        model: &Model,
        radio_selected: impl FnOnce() -> bool,
    ) -> bool {
        if m.disabled || m.readonly || !m.semantics.required {
            return false;
        }
        if t.editor.is_some() {
            return scene.editor(m.handle).is_some_and(|e| e.text().is_empty());
        }
        if !t.native_choice {
            return false;
        }
        match t.role {
            Some("checkbox" | "switch") => !m.state,
            Some("radio") => !radio_selected(),
            Some("combobox") => t.choice_model
                .and_then(|field| model.fields.get(field))
                .is_none_or(String::is_empty),
            _ => false,
        }
    }
    fn form_owner(&self, key: &Key) -> Option<&Key> {
        Self::owner_key(&self.specs,&self.order,&self.mounted,key)
    }
    fn owner_key<'a>(specs:&[Template],order:&'a [Key],mounted:&'a MountTable<Mounted>,key:&Key)->Option<&'a Key>{
        if let Some(id)=specs[key.0].form_id {
            // An explicit association overrides ancestry even when unresolved.
            return order.iter().find(|k|mounted.get(*k).is_some_and(|m|m.semantics.element_id.as_deref()==Some(id)))
                .filter(|k|specs[k.0].source_tag=="form");
        }
        let mut parent=mounted.get(key)?.parent.as_ref();
        while let Some(k)=parent {
            if specs[k.0].source_tag=="form"{return Some(k);}
            parent=mounted.get(k)?.parent.as_ref();
        }
        None
    }
    fn form_owner_for_parent<'a>(&'a self, mut parent: Option<&'a Key>) -> Option<&'a Key> {
        while let Some(k) = parent {
            if self.specs[k.0].source_tag=="form" {return Some(k);}
            parent = self.mounted.get(k)?.parent.as_ref();
        }
        None
    }
    fn commit_choice(&self,key:&Key,h:Handle,checked:bool)->bool {
        let mut resets=self.reset_choices.borrow_mut();
        if !resets.is_empty() {
            let old=resets.remove(&h);
            if let Some(group)=self.mounted[key].semantics.radio_group() {
                let owner=self.form_owner(key);
                for k in &self.order {
                    if self.mounted[k].semantics.radio_group()==Some(group) && self.form_owner(k)==owner
                        && radio_owner(group,key.row()).ok()==radio_owner(group,k.row()).ok() {
                        resets.remove(&self.mounted[k].handle);
                    }
                }
                self.choice_dirty.set(true);
            } else if let Some((model,_))=old {
                self.choice_dirty.set(true);
                // The generated boolean action toggles the model. If the
                // user just restored its value, no model write is due.
                if checked==model {return false;}
            }
        }
        true
    }
    fn dispatch(
        &self,
        model: &mut Model,
        h: Handle,
        action: impl FnOnce(&mut Model, &str, &str),
    ) -> bool {
        let Some(key) = self.listeners.get(&h) else {
            return false;
        };
        if self.mounted[key].disabled {
            return false;
        }
        let spec = &self.specs[key.0];
        // @dom_choice_model
        if spec.native_choice && matches!(spec.role,Some("checkbox"|"radio"|"switch"))
            && !self.commit_choice(key,h,!self.mounted[key].state){return false;}
        if let Some((bit, _)) = spec.switch {
            model.switches ^= 1 << bit;
        } else if let Some(event) = spec.event {
            if event.contains('.') {
                return false;
            }
            action(model, event, key.row())
        }
        if spec.popover.is_some(){self.invoke_popover(key);}
        true
    }
}
