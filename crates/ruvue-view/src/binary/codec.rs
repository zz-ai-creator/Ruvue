use super::*;
use crate::{
    Each, Event, Expr, ListSource, Op, Scalar, SelectAction, Selection, Site, Slot, Target, Type,
};
use motion::*;
use scalar::{CssScalar, CssStep};
type R<T> = Result<T, &'static str>;
const BAD: &str = "invalid native table";
const NODE: usize = 24;
const STYLE: usize = 16;

#[derive(Default)]
struct Writer {
    invalid: bool,
    bytes: Vec<u8>,
    ids: std::collections::HashMap<String, u32>,
    pool: Vec<u8>,
    offsets: Vec<u32>,
}
impl Writer {
    fn patch(&mut self, at: usize, n: usize) {
        self.bytes[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
    }
    fn intern(&mut self, s: &str) -> u32 {
        if let Some(id) = self.ids.get(s) {
            return *id;
        }
        let id = self.ids.len() as u32;
        self.ids.insert(s.to_owned(), id);
        self.offsets.push(self.pool.len() as u32);
        self.pool.extend_from_slice(s.as_bytes());
        id
    }
}
// Text paths and source offsets are row-local in the immutable host.
// Use slices of the validated input as keys, avoiding strings or a second
// field-by-field representation for sharing.
type BindingKey<'a> = (&'a [u8], &'a [u8], &'a [u8]);

struct Reader<'a, 'b> {
    bytes: &'a [u8],
    archive: &'b Archive<'a>,
    budget: &'b mut usize,
    depth: u8,
}
impl Reader<'_, '_> {
    fn reserve(&mut self, n: usize) -> R<()> {
        *self.budget = self
            .budget
            .checked_sub(n)
            .ok_or("expanded view too large")?;
        Ok(())
    }
    fn take<const N: usize>(&mut self) -> R<[u8; N]> {
        let (x, tail) = self.bytes.split_first_chunk::<N>().ok_or(BAD)?;
        self.bytes = tail;
        Ok(*x)
    }
    fn end(self) -> R<()> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(BAD)
        }
    }
    fn get<T: Wire>(&mut self) -> R<T> {
        T::read(self)
    }
    fn string(&mut self, id: u32) -> R<String> {
        let s = self.archive.string(id).ok_or(BAD)?;
        self.reserve(s.len())?;
        Ok(s.to_owned())
    }
    fn count<T>(&mut self) -> R<usize> {
        let n = self.get::<usize>()?;
        if n > self.bytes.len() {
            return Err(BAD);
        }
        self.reserve(n.saturating_mul(size_of::<T>()))?;
        Ok(n)
    }
}
trait Wire: Sized {
    fn put(&self, w: &mut Writer);
    fn read(r: &mut Reader) -> R<Self>;
}
macro_rules! numbers {
    ($($t:ty),*) => { $(
 impl Wire for $t{
 fn put(&self,w:&mut Writer){w.bytes.extend_from_slice(&self.to_le_bytes())}
 fn read(r:&mut Reader)->R<Self>{Ok(Self::from_le_bytes(r.take()?))}
 }
)* };
}
numbers!(u8, u16, u32, u64, i32, i64, f32, f64);
// Counts and indices below 255 occupy one byte. The escape is followed by LE u64.
impl Wire for usize {
    fn put(&self, w: &mut Writer) {
        if *self < 255 {
            (*self as u8).put(w)
        } else {
            255u8.put(w);
            (*self as u64).put(w)
        }
    }
    fn read(r: &mut Reader) -> R<Self> {
        match r.get::<u8>()? {
            255 => u64::read(r)?.try_into().map_err(|_| BAD),
            n => Ok(n as usize),
        }
    }
}
// Preserve the three zero bytes of documents without drag handlers.
// A leading 2 is invalid for the former optional handler ID.
impl Wire for DragMode {
    fn put(&self, w: &mut Writer) {
        match &self.0 {
            None => [0u8; 3].put(w),
            Some((false, value)) => [2u8, u8::from(value == "true"), 0].put(w),
            Some((true, path)) => {
                [3u8, 0, 0].put(w);
                path.put(w);
            }
        }
    }
    fn read(r: &mut Reader) -> R<Self> {
        match r.get::<[u8; 3]>()? {
            [0, 0, 0] => Ok(Self(None)),
            [2, v @ 0..=1, 0] => Ok(Self(Some((false, (v == 1).to_string())))),
            [3, 0, 0] => {
                let path = r.get::<String>()?;
                if path.is_empty() {
                    return Err(BAD);
                }
                Ok(Self(Some((true, path))))
            }
            _ => Err(BAD),
        }
    }
}
impl Wire for bool {
    fn put(&self, w: &mut Writer) {
        (*self as u8).put(w)
    }
    fn read(r: &mut Reader) -> R<Self> {
        match r.get::<u8>()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(BAD),
        }
    }
}
impl Wire for String {
    fn put(&self, w: &mut Writer) {
        w.intern(self).put(w)
    }
    fn read(r: &mut Reader) -> R<Self> {
        let id = r.get()?;
        r.string(id)
    }
}
impl<T: Wire> Wire for Option<T> {
    fn put(&self, w: &mut Writer) {
        self.is_some().put(w);
        if let Some(v) = self {
            v.put(w)
        }
    }
    fn read(r: &mut Reader) -> R<Self> {
        if r.get()? {
            Ok(Some(r.get()?))
        } else {
            Ok(None)
        }
    }
}
impl<T: Wire> Wire for Box<T> {
    fn put(&self, w: &mut Writer) {
        (**self).put(w)
    }
    fn read(r: &mut Reader) -> R<Self> {
        r.reserve(size_of::<T>())?;
        Ok(Box::new(r.get()?))
    }
}
impl<T: Wire> Wire for Vec<T> {
    fn put(&self, w: &mut Writer) {
        self.len().put(w);
        for v in self {
            v.put(w)
        }
    }
    fn read(r: &mut Reader) -> R<Self> {
        let n = r.count::<T>()?;
        let mut v = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            v.push(r.get()?)
        }
        Ok(v)
    }
}
impl<T: Wire, const N: usize> Wire for [T; N] {
    fn put(&self, w: &mut Writer) {
        for v in self {
            v.put(w)
        }
    }
    fn read(r: &mut Reader) -> R<Self> {
        let mut a = [const { None }; N];
        for v in &mut a {
            *v = Some(r.get()?)
        }
        Ok(a.map(Option::unwrap))
    }
}
impl<K: Wire + Ord, V: Wire> Wire for BTreeMap<K, V> {
    fn put(&self, w: &mut Writer) {
        self.len().put(w);
        for (k, v) in self {
            k.put(w);
            v.put(w)
        }
    }
    fn read(r: &mut Reader) -> R<Self> {
        let mut m = Self::new();
        for _ in 0..r.count::<(K, V)>()? {
            if m.insert(r.get()?, r.get()?).is_some() {
                return Err(BAD);
            }
        }
        Ok(m)
    }
}
macro_rules! tuple{($($t:ident:$i:tt),*)=>{
 impl<$($t:Wire),*> Wire for ($($t,)*){
 fn put(&self,w:&mut Writer){$(self.$i.put(w);)*}
 fn read(r:&mut Reader)->R<Self>{Ok(($($t::read(r)?,)*))}
 }
}}
tuple!(A:0,B:1);
tuple!(A:0,B:1,C:2);
tuple!(A:0,B:1,C:2,D:3);
tuple!(A:0,B:1,C:2,D:3,E:4,F:5);
tuple!(A:0,B:1,C:2,D:3,E:4,F:5,G:6,H:7,I:8);
macro_rules! record{($name:ident{$($field:ident),*$(,)?} $(skip $extra:ident)?)=>{
 impl Wire for $name{
 fn put(&self,w:&mut Writer){$(self.$field.put(w);)*}
 fn read(r:&mut Reader)->R<Self>{
 if r.depth>=64{return Err(BAD)}r.depth+=1;
 let v=Self{$($field:r.get()?,)* $($extra:Default::default(),)?};
 r.depth-=1;Ok(v)
 }
 }
}}
// Tags are explicit so that Rust declaration order cannot silently change them.
macro_rules! variants{($name:ident{$($tag:literal => $variant:ident $(($($a:ident),*))? $({$($f:ident),*})?),*$(,)?} $(skip $extra:ident)*)=>{
 impl Wire for $name{
 fn put(&self,w:&mut Writer){match self{
 $(Self::$variant $(($($a),*))? $({$($f),*})?=>{($tag as u8).put(w);$($($a.put(w);)*)? $($($f.put(w);)*)?},)*
 $(Self::$extra(_)=>w.invalid=true,)*
 }}
 fn read(r:&mut Reader)->R<Self>{
 if r.depth>=64{return Err(BAD)}r.depth+=1;
 let v=match r.get::<u8>()?{
 $($tag=>Self::$variant $(($({let $a=r.get()?;$a}),*))? $({$($f:r.get()?),*})?,)*
 _=>return Err(BAD)};
 r.depth-=1;Ok(v)
 }
 }
}}
variants!(CssScalar {
    0 => Missing, 1 => Invalid, 2 => Number(n), 3 => Px(n), 4 => Percent(n)
});
variants!(CssStep {
    0 => Literal(n), 1 => Read(depth,slot), 2 => Fallback, 3 => Add, 4 => Sub,
    5 => Mul, 6 => Div, 7 => Min, 8 => Max
});
variants!(Type {
    0 => F32,
    1 => F64,
    2 => Bool,
    3 => Int,
    4 => String,
    5 => Rows,
    6 => Strings,
    7 => StringPairs
});
variants!(Scalar {
    0 => F32(x),
    1 => F64(x),
    2 => Absent(x),
    3 => Bool(x),
    4 => Int(x),
    5 => String(x)
} skip Rows skip Strings skip StringPairs);
variants!(Op {
    0 => Add,
    1 => Sub,
    2 => Mul,
    3 => Div,
    4 => Rem,
    5 => Eq,
    6 => Ne,
    7 => Lt,
    8 => Le,
    9 => Gt,
    10 => Ge,
    11 => And,
    12 => Or
});
variants!(Selection {
    0 => Label(x),
    1 => Open,
    2 => Selected(x),
    3 => Proposal,
    4 => Validity(x),
    5 => Entry(x),
    6 => ControlledProposal(x)
});
variants!(SelectAction {
    0 => Toggle,
    1 => Close,
    2 => Previous,
    3 => Next,
    4 => First,
    5 => Last,
    6 => Pick(x),
    7 => Reset(x),
    8 => Apply(x),
    9 => Restore,
    10 => PageUp,
    11 => PageDown
});
variants!(Expr {
    0 => Select{field,slot,read,initial},
    1 => Read(x),
    2 => Local(x,y),
    3 => Length(x),
    4 => Index(a,b,c,d),
    5 => Const(x),
    6 => Text(x),
    7 => HasClass(x,y),
    8 => Not(x),
    9 => Binary(a,b,c),
    10 => Choose(a,b,c),
    11 => Disclosure(slot,initial)
});
variants!(Target {
    0 => Select(x,y),
    1 => Field(x),
    2 => Column{list,column},
    3 => ToggleDisclosure(slot)
});
variants!(ListSource {
    0 => Field(x),
    1 => Column{list,column},
    2 => Range(x)
});
variants!(LayoutValue {
    0 => Literal(x),
    1 => Formula(x,y),
    2 => Comparison(x,y),
    3 => Grid(x)
});
variants!(GridValue {
    0 => Names(groups),
    1 => Areas(rows,cols,areas),
    2 => Line(name,n),
    3 => Span(name,n)
});
variants!(CssOp {
    0 => Translate(x),
    1 => Rotate(x),
    2 => Scale(x),
    3 => Matrix(x),
    4 => ViewportTranslate(x),
    5 => Translate3d(x)
});
variants!(CssValue {
    0 => Scalar(x),
    1 => Pair(x),
    2 => Position(x),
    3 => Transform(x),
    4 => Ink(x),
    5 => Gradient(x,y,z),
    6 => BorderColors(x),
    7 => Shadows(x),
    8 => Length(x),
    9 => Path(x,y),
    10 => Travel(x,y,z)
});
record!(Bridge {
    slots,
    arrays,
    flags,
    kinds,
    catalog,
    plan
});
record!(Image { literal, paths });
record!(FontSource {
    family,
    min,
    max,
    files
});
record!(FontFile { key, path, copy });
// Keep the optional text field in its original wire order. Split at
// the actual cursor positions so variable-width fields around it remain
// part of the key, including the mask that distinguishes absence.
macro_rules! binding_field {
    ($r:ident, $prefix:ident, $start:ident, text) => {{
        $prefix = &$start[..$start.len() - $r.bytes.len()];
        let value = $r.get()?;
        $start = $r.bytes;
        value
    }};
    ($r:ident, $prefix:ident, $start:ident, $field:ident) => {
        $r.get()?
    };
}
// Bit 63 introduces optional event fields. Bit 62 carries the range step.
macro_rules! bindings {($($bit:literal:$opt:ident),* ; $($head:ident),* ; byte ; $($tail:ident),* ; $($field:ident),*)=>{
 impl Wire for Bindings{
 fn put(&self,w:&mut Writer){
 let point=self.popup_x.is_some() || self.popup_y.is_some();
 let standard=!self.standard.is_empty(); let ext=((!self.fonts.is_empty() as u8)<<5)|((!self.font_masks.is_empty() as u8)<<6)|((self.value_property as u8)<<4) | ((self.tab_origin_end as u8)<<3) | self.overlay_tab_anchor as u8 | ((self.overlay_trap_focus as u8)<<2) | ((self.popup_cross_offset.is_some() as u8)<<1); let extra=ext!=0 || self.aria_sort.is_some() || self.skip_restore || self.render_root || self.dismiss_within || self.overlay_pixel_snap || self.popup_gap_field.is_some() || self.manual_overlay || self.popover.is_some() || self.selection.is_some() || self.reset_action.is_some() || self.lazy_editor || standard || point || self.windowed || self.scrollbars || self.gestures.is_some();
 let mask=((extra as u64)<<63) $(| ((self.$opt.is_some() as u64)<<$bit))*;
 mask.put(w);
 if extra { self.gestures.put(w); (((ext!=0) as u8)<<7 | (self.aria_sort.is_some() as u8)<<6 | (self.skip_restore as u8)<<5 | (self.render_root as u8)<<4 | (self.dismiss_within as u8)<<3 | (self.overlay_pixel_snap as u8)<<2 | self.manual_overlay as u8 | (self.popup_gap_field.is_some() as u8)<<1).put(w); if ext!=0 {ext.put(w);if let Some(x)=&self.popup_cross_offset{x.put(w);}if ext&32!=0{self.fonts.put(w);}if ext&64!=0{self.font_masks.put(w);}}
 if let Some(sort)=&self.aria_sort {sort.put(w);} if let Some(gap)=&self.popup_gap_field {gap.put(w);} ((self.scrollbars as u8) | ((self.windowed as u8)<<1) | ((point as u8)<<2) | ((standard as u8)<<3) | ((self.popover.is_some() as u8)<<4) | ((self.lazy_editor as u8)<<5) | ((self.reset_action.is_some() as u8)<<6) | ((self.selection.is_some() as u8)<<7)).put(w); if let Some(s)=&self.selection{s.put(w);} if let Some(reset)=&self.reset_action{reset.put(w);} if standard { self.standard.put(w); } if point {self.popup_x.put(w); self.popup_y.put(w);} if let Some(popover)=&self.popover {popover.put(w);} }
 $(if let Some(v)=&self.$opt{v.put(w)})*
 $(self.$head.put(w);)* self.byte.put(w); $(self.$tail.put(w);)*
 // Reserved bytes. Retired edge listeners are not a valid source of events.
 let bound=self.choice_name.is_some() || self.choice_value.is_some();
 if self.background_image.is_some() || !self.data_attrs.is_empty() || self.aria_autocomplete.is_some() || self.active_descendant.is_some() || self.aria_multiselectable.is_some() || self.inert.is_some() || self.aria_busy.is_some() || self.role_field.is_some() || self.authored_role.is_some() || self.vector_fields.is_some() || self.href_field.is_some() || bound || self.form_id.is_some() || self.no_validate || self.entry_name.is_some() || self.entry_value.is_some() {
    [2u8+u8::from(bound)+2*u8::from(self.href_field.is_some())+4*u8::from(self.vector_fields.is_some())+8*u8::from(self.authored_role.is_some())+16*u8::from(self.role_field.is_some())+32*u8::from(self.aria_busy.is_some())+64*u8::from(self.inert.is_some()),self.no_validate as u8 + 2*u8::from(self.aria_multiselectable.is_some()) + 4*u8::from(self.active_descendant.is_some()) + 8*u8::from(self.aria_autocomplete.is_some()) + 16*u8::from(!self.data_attrs.is_empty()) + 32*u8::from(self.background_image.is_some()),self.form_id.is_some() as u8,if self.entry_name.is_some(){1}else if self.entry_value.is_some(){2}else{0}].put(w);
    if let Some(bg)=&self.background_image{bg.put(w);}
    if !self.data_attrs.is_empty(){self.data_attrs.put(w);}
    if let Some(field)=&self.aria_autocomplete{field.put(w);}
    if let Some(field)=&self.active_descendant{field.put(w);}
    if let Some(field)=&self.aria_multiselectable{field.put(w);}
    if let Some(field)=&self.inert{field.put(w);}
    if let Some(field)=&self.aria_busy{field.put(w);}
    if let Some(field)=&self.role_field{field.put(w);}
    if let Some(role)=&self.authored_role{role.put(w);}
    if let Some(fields)=&self.vector_fields{fields.put(w);}
    if let Some(field)=&self.href_field{field.put(w);}
    if bound {self.choice_name.put(w);self.choice_value.put(w);}
    if let Some(id)=&self.form_id{id.put(w);}
    if let Some(name)=&self.entry_name{name.put(w);self.entry_value.put(w);}else if let Some(value)=&self.entry_value{value.put(w);}
 }else{[0u8;4].put(w);}
 // Preserve the canonical empty count. Positional handlers are invalid.
 0u8.put(w);
 $(self.$field.put(w);)*
 // Retired direct form handlers used three optional strings. Reject their
 // presence bits. A distinct tag stores only literal HTML defaults.
 match &self.default_value {
    None=>[0u8;3].put(w),
    Some(value)=>{2u8.put(w);value.put(w);}
 }
 }
 fn read(r:&mut Reader)->R<Self>{
    Self::read_keyed(r).map(|(value,_)|value)
 }
 }
 impl Bindings {
 fn read_keyed<'a>(r:&mut Reader<'a,'_>)->R<(Self,BindingKey<'a>)>{
 let mut start = r.bytes;
 let mut prefix = &start[..0];
 let middle;
 let tail;
 let mask=r.get::<u64>()?;
 let extra=mask>>63 != 0;
 let mask=mask & !(1u64<<63);
 if mask & !(0u64 $(| (1u64<<$bit))*) !=0{return Err(BAD)}
 let mut fonts=Vec::new();let mut font_masks=Vec::new();
 let (gestures,aria_sort,skip_restore,render_root,dismiss_within,overlay_pixel_snap,manual_overlay,overlay_tab_anchor,overlay_trap_focus,tab_origin_end,value_property,popup_cross_offset,popup_gap_field,flags)=if extra {
 let gestures=r.get()?;
 let overlay=r.get::<u8>()?;
 let ext=if overlay&128!=0{let x=r.get::<u8>()?;if !(1..=127).contains(&x){return Err(BAD)} x}else{0}; let cross=if ext&2!=0{Some(r.get()?)}else{None};
 if ext&32!=0{fonts=r.get()?;if fonts.is_empty()||fonts.len()>16{return Err(BAD)}}if ext&64!=0{font_masks=r.get()?;if font_masks.is_empty(){return Err(BAD)}}
 let sort=if overlay&64!=0{Some(r.get()?)}else{None};
 let gap=if overlay&2!=0{Some(r.get()?)}else{None};
 (gestures,sort,overlay&32!=0,overlay&16!=0,overlay&8!=0,overlay&4!=0,overlay&1!=0,ext&1!=0,ext&4!=0,ext&8!=0,ext&16!=0,cross,gap,r.get::<u8>()?)
 } else {(None,None,false,false,false,false,false,false,false,false,false,None,None,0)};

 let selection=if flags&128!=0{Some(r.get::<[String;3]>()?)}else{None};
 let reset_action=if flags&64!=0{Some(r.get::<String>()?)}else{None};
 let standard:Vec<(String,String,Option<String>)>=if flags&8!=0{r.get()?}else{vec![]};
 if standard.iter().any(|(name,handler,_)|{
    use crate::event_binding::{choice_notification,dynamic_path,lower,native_fields,Handler};
    handler.is_empty() || (handler.starts_with("@control/") && crate::event_binding::control_steps(handler).is_none()) || if name.starts_with('[') {
        dynamic_path(name).is_none()
    } else {
        (native_fields(name).is_none() && !choice_notification(name)) || lower(&format!("@{name}"),Handler::Any,0).is_err()
    }
 }){return Err(BAD)}
 let (popup_x,popup_y)=if flags&4!=0{match (r.get()?,r.get()?){(Some(x),Some(y))=>(Some(x),Some(y)),_=>return Err(BAD)}}else{(None,None)};
 let (scrollbars,windowed)=(flags&1!=0,flags&2!=0);
 let mut background_image=None;let mut data_attrs=Vec::new();let mut aria_autocomplete=None;let mut active_descendant=None;let mut aria_multiselectable=None;let mut inert=None;let mut aria_busy=None;let mut role_field:Option<String>=None;let mut authored_role=None;let mut vector_fields=None;let mut href_field:Option<(String,Option<String>)>=None;let mut choice_name=None;let mut choice_value=None;let mut entry_name=None;let mut entry_value=None;let mut form_id=None; let mut no_validate=false;
 let popover=if flags&16!=0{Some(r.get()?)}else{None};
 let result=Self{fonts,font_masks,aria_sort,skip_restore,render_root,dismiss_within,overlay_pixel_snap,manual_overlay,overlay_tab_anchor,overlay_trap_focus,tab_origin_end,value_property,popup_cross_offset,popup_gap_field,popover,selection,reset_action,lazy_editor:flags&32!=0,standard,gestures,scrollbars,windowed,popup_x,popup_y,$($opt:if mask&(1<<$bit)!=0{Some(binding_field!(r,prefix,start,$opt))}else{None},)* $($head:r.get()?,)*
 byte: {
    middle = &start[..start.len()-r.bytes.len()];
    let byte = r.get()?;
    tail = r.bytes;
    byte
 },
 $($tail:r.get()?,)* inert: { match r.get::<[u8;4]>()? {
    [0,0,0,0]=>{},
    [tag @ 2..=129,skip @ 0..=63,owner @ 0..=1,entry @ 0..=2] if tag>=3 || skip|owner|entry!=0=>{
        if skip&32!=0{background_image=Some(r.get()?);}
        if skip&16!=0{data_attrs=r.get()?;}
        if skip&8!=0{aria_autocomplete=Some(r.get()?);}
        if skip&4!=0{active_descendant=Some(r.get()?);}
        if skip&2!=0{aria_multiselectable=Some(r.get()?);}
        if (tag-2)&64!=0 {inert=Some(r.get()?);}
        if (tag-2)&32!=0 {aria_busy=Some(r.get()?);}
        if (tag-2)&16!=0 {role_field=Some(r.get()?);}
        if (tag-2)&8!=0 {authored_role=Some(r.get()?);}
        if (tag-2)&4!=0 {vector_fields=Some(r.get()?);}
        if (tag-2)&2!=0 {let field:(String,Option<String>)=r.get()?;if field.0.is_empty()||field.1.as_deref()==Some(""){return Err(BAD);}href_field=Some(field);}
        if tag&1!=0 {choice_name=r.get()?;choice_value=r.get()?;if choice_name.is_none() && choice_value.is_none(){return Err(BAD);}}
        no_validate=skip&1!=0;
        if owner!=0{form_id=Some(r.get()?);}
        if entry==1{entry_name=Some(r.get()?);entry_value=r.get()?;}else if entry==2{entry_value=Some(r.get()?);}
    }
    _=>return Err(BAD),
 } if r.get::<u8>()? != 0 {return Err(BAD);} inert },background_image,data_attrs,aria_autocomplete,active_descendant,aria_multiselectable,aria_busy,role_field,authored_role,vector_fields,href_field,choice_name,choice_value,entry_name,entry_value,form_id,no_validate, $($field:r.get()?,)*default_value:match r.get::<u8>()?{
    0 if r.get::<[u8;2]>()?==[0;2]=>None,
    2=>Some(r.get()?),
    _=>return Err(BAD)
 }};
 for (i,&(start,len,bound,ref name,parent,_)) in result.run_ids.iter().enumerate(){
     let end=start.checked_add(len).ok_or(BAD)?;
     if end as usize>result.runs.len() || parent as usize>i || (bound && name.is_empty()){return Err(BAD)}
     if parent>0{
         let ancestor=&result.run_ids[parent as usize-1];
         if ancestor.0>start || ancestor.0+ancestor.1<end{return Err(BAD)}
     }
 }
 if let Some(fields)=&result.vector_fields && (result.vector.is_some() || !fields.iter().any(|f|f.0) || fields.iter().any(|f|f.1.is_empty())){return Err(BAD)}
 if result.href_field.is_some() && result.href.is_some(){return Err(BAD)}
 if result.selection.as_ref().is_some_and(|s|s.iter().any(String::is_empty) || result.reset_action.is_none() || s[1]==s[2]){return Err(BAD)}
 if let Some(role)=result.authored_role.as_deref(){
    let semantic=result.role.as_deref().ok_or(BAD)?;
    if role.is_empty() || (role!=semantic && !(role=="heading" && matches!(semantic,"h1"|"h2"|"h3"|"h4"|"h5"|"h6"))){return Err(BAD);}
 }
 if result.reset_action.as_ref().is_some_and(|key|key.is_empty() || result.role.as_deref()!=Some("combobox") || result.choice_model.is_none()){return Err(BAD)}
 if result.default_value.is_some() && result.editor.is_none() &&
    !(matches!(result.role.as_deref(),Some("checkbox"|"radio")) && result.default_value.as_deref()==Some("checked")){return Err(BAD)}
 if result.value_property && (result.editor.is_none() || result.password || result.lazy_editor){return Err(BAD)}
 if result.lazy_editor && (result.editor.is_none() || !result.standard.iter().any(|(name,_,_)|name=="change")){return Err(BAD)}
 // A controlled editor may have only a capture/once listener. Never poll it as well.
 if result.editor_input.is_some()
    && result.standard.iter().any(|(name,_,_)|crate::event_binding::editor_input_listener(name)){return Err(BAD)}
 if result.gestures.is_some() || result.pick.is_some(){return Err(BAD)}
 let suffix=&tail[..tail.len()-r.bytes.len()];
 Ok((result,(prefix,middle,suffix)))
 }
 }
}}
bindings!(
    0: href,
    1: vector,
    2: image,
    3: surface,
    4: graphics,
    5: pick,
    9: model_owner,
    10: generation,
    11: label_field,
    12: disabled,
    13: list,
    14: key,
    15: condition,
    16: text,
    17: click,
    18: close,
    23: slot_label,
    24: slot_description,
    25: editor_input,
    26: role,
    27: element_id,
    28: label_for,
    29: aria_current,
    30: aria_pressed,
    31: aria_modal,
    32: expanded,
    33: controls,
    34: aria_disabled,
    35: popup_gap,
    36: popup_placement,
    37: popup_height,
    38: selected,
    39: checked,
    40: radio_group,
    41: choice_model,
    42: value_text,
    43: tab_index,
    44: orientation,
    45: value_min,
    46: value_max,
    47: value_now,
    48: readonly,
    49: placeholder,
    50: invalid,
    51: required,
    52: aria_hidden,
    53: aria_description,
    54: indeterminate,
    55: aria_required,
    56: labelled_by,
    57: described_by,
    58: label,
    59: editor,
    60: button_action,
    61: popup,
    62: range_step;
    run_ids,
    runs,
    inline;
    byte;
    fragments,
    draggable,
    hint;
    dismiss_clear,
    viewport_modal,
    has_popup,
    popup_auto_width,
    popup_autofocus,
    autofocus,
    multiline,
    password);
record!(Typography {
    spacing,
    features,
    variations
});
record!(Gradient {
    start,
    end,
    from,
    to
});
record!(Transform {
    translate,
    degrees,
    scale
});
record!(Length {
    px,
    vw,
    vh,
    percent
});
variants!(LayerField {
    0=>Conic(center,turns),
    1=>Radial(center,radii),2=>Linear(start,end)
});
record!(LayerFill { field, stops });
variants!(LayerFilter { 0=>Blur(radius),1=>Matrix(values),2=>Shadow(offset,sigma,rgba) });
record!(Composite {
    filters,
    backdrop,
    blend
});
// Tag 2 carries additional paint fields when a layer is needed.
impl Wire for Effects {
    fn put(&self, w: &mut Writer) {
        self.motion.put(w);
        self.overlay.put(w);
        self.mask.put(w);
        self.opacity.put(w);
        self.z.put(w);
        if let Some(clip) = self.background_clip {
            match clip {
                super::BackgroundClip::Padding => 8u8,
                super::BackgroundClip::Content => 9u8,
            }
            .put(w);
        }
        if let Some(sides) = self.clip_inset {
            7u8.put(w);
            sides.put(w);
        } else if self.empty_clip {
            6u8.put(w);
        } else if !self.clip_polygon.is_empty() {
            5u8.put(w);
            self.clip_polygon.put(w);
        }
        let composite = self.composite != Composite::default();
        if composite || self.layer_background.is_some() || self.layer_mask.is_some() {
            if !self.underlays.is_empty() {
                4u8.put(w);
                self.underlays.put(w);
                self.composite.put(w);
            } else if composite {
                3u8.put(w);
                self.composite.put(w);
            } else {
                2u8.put(w);
            }
            self.gradient.put(w);
            self.layer_background.put(w);
            self.layer_mask.put(w);
        } else {
            self.gradient.put(w);
        }
        self.transform.put(w);
        self.opacity_ns.put(w);
        self.transform_ns.put(w);
        self.height_ns.put(w);
        self.width_ns.put(w);
        self.border_ns.put(w);
        self.color_ns.put(w);
        self.easing.put(w);
    }
    fn read(r: &mut Reader) -> R<Self> {
        if r.depth >= 64 {
            return Err(BAD);
        }
        r.depth += 1;
        let motion = r.get()?;
        let overlay = r.get()?;
        let mask = r.get()?;
        let opacity = r.get()?;
        let z = r.get()?;
        let mut composite = Composite::default();
        let mut underlays: Vec<LayerFill> = Vec::new();
        let mut tag = r.get::<u8>()?;
        let background_clip = match tag {
            8 => Some(super::BackgroundClip::Padding),
            9 => Some(super::BackgroundClip::Content),
            _ => None,
        };
        if background_clip.is_some() {
            tag = r.get()?;
        }
        let mut clip_polygon: Vec<[f32; 2]> = Vec::new();
        let empty_clip = tag == 6;
        let mut clip_inset = None;
        if tag == 7 {
            let sides = r.get()?;
            if !super::valid_clip_inset(&sides) {
                return Err(BAD);
            }
            clip_inset = Some(sides);
            tag = r.get()?;
        } else if empty_clip {
            tag = r.get()?;
        } else if tag == 5 {
            clip_polygon = r.get()?;
            if !super::valid_clip_polygon(&clip_polygon) {
                return Err(BAD);
            }
            tag = r.get()?;
        }
        let (gradient, layer_background, layer_mask) = match tag {
            0 => (None, None, None),
            1 => (Some(r.get()?), None, None),
            tag @ (2..=4) => {
                if tag == 4 {
                    underlays = r.get()?;
                    if !(1..=14).contains(&underlays.len()) || underlays.iter().any(|f| !f.valid())
                    {
                        return Err(BAD);
                    }
                }
                if tag >= 3 {
                    composite = r.get()?;
                    if !composite.valid() || tag == 3 && composite == Composite::default() {
                        return Err(BAD);
                    }
                }
                let gradient: Option<Gradient> = r.get()?;
                let bg: Option<LayerFill> = r.get()?;
                let alpha: Option<LayerFill> = r.get()?;
                if tag == 4 && bg.is_none()
                    || tag == 2 && bg.is_none() && alpha.is_none()
                    || bg.is_some() && (gradient.is_some() || Option::is_some(&overlay))
                    || alpha.is_some() && Option::is_some(&mask)
                    || bg.iter().chain(&alpha).any(|v| !v.valid())
                {
                    return Err(BAD);
                }
                (gradient, bg, alpha)
            }
            _ => return Err(BAD),
        };
        let value = Self {
            background_clip,
            clip_polygon,
            clip_inset,
            empty_clip,
            motion,
            overlay,
            mask,
            opacity,
            z,
            gradient,
            layer_background,
            underlays,
            layer_mask,
            composite,
            transform: r.get()?,
            opacity_ns: r.get()?,
            transform_ns: r.get()?,
            height_ns: r.get()?,
            width_ns: r.get()?,
            border_ns: r.get()?,
            color_ns: r.get()?,
            easing: r.get()?,
        };
        r.depth -= 1;
        Ok(value)
    }
}
record!(CssTiming {
    duration,
    delay,
    easing,
    iterations,
    direction,
    fill,
    paused,
    name
});
record!(CssPath {
    start,
    cubics,
    closed
});
record!(CssKey {
    offset,
    value,
    easing
});
record!(CssPlayer { timing, tracks });
// An impossible animation count prefixes plans with an entry style.
// Older readers fail closed. Unextended plans retain their original bytes.
impl Wire for CssPlan {
    fn put(&self, w: &mut Writer) {
        if !self.starting.is_empty() {
            w.bytes.extend_from_slice(&[255; 9]);
            self.starting.put(w);
        }
        self.animations.put(w);
        self.transitions.put(w);
        self.base.put(w);
    }
    fn read(r: &mut Reader) -> R<Self> {
        let starting = if r.bytes.starts_with(&[255; 9]) {
            r.take::<9>()?;
            let values: Vec<(String, CssValue)> = r.get()?;
            if values.is_empty()
                || values.len() > 5
                || values.iter().enumerate().any(|(i, (name, value))| {
                    values[..i].iter().any(|(k, _)| k == name)
                        || !matches!(
                            (name.as_str(), value),
                            ("opacity" | "rotate", CssValue::Scalar(_))
                                | ("scale", CssValue::Pair(_))
                                | ("translate", CssValue::Position(_))
                                | ("transform", CssValue::Transform(_))
                        )
                })
            {
                return Err(BAD);
            }
            values
        } else {
            vec![]
        };
        Ok(Self {
            starting,
            animations: r.get()?,
            transitions: r.get()?,
            base: r.get()?,
        })
    }
}

record!(Plan {
    slots,
    events,
    sites
});
// Provider entries keep the two original indices. A site number outside
// the document limit introduces a typed missing optional input.
impl Wire for crate::ContextSource {
    fn put(&self, w: &mut Writer) {
        match self {
            Self::SlotProp { port, site, field } => {
                ((u32::MAX - 1) as usize).put(w);
                port.put(w);
                site.put(w);
                field.put(w)
            }
            Self::Provider(site, field) => {
                site.put(w);
                field.put(w)
            }
            Self::Absent(ty) => {
                (u32::MAX as usize).put(w);
                ty.put(w)
            }
        }
    }
    fn read(r: &mut Reader) -> R<Self> {
        let site = r.get::<usize>()?;
        Ok(if site == (u32::MAX - 1) as usize {
            Self::SlotProp {
                port: r.get()?,
                site: r.get()?,
                field: r.get()?,
            }
        } else if site == u32::MAX as usize {
            Self::Absent(r.get()?)
        } else {
            Self::Provider(site, r.get()?)
        })
    }
}
record!(Site {
    module,
    identity,
    keyed,
    parent,
    props,
    context,
    reference,
    listeners,
    models,
    local_models,
    model_events,
    depth
});
record!(Slot {
    site,
    guard,
    ty,
    expr,
    write,
    mount,
    each
});
record!(Each {
    source,
    key,
    offset,
    parent,
    parent_guard,
    columns
});
record!(Event {
    prevent_default,
    stop_propagation,
    site,
    list,
    name,
    args,
    assign,
    next
});

// The directory contains absolute starts. Each table has a fixed prefix of
// rows followed by concatenated variable payloads. No pointer casts required.
/// Borrowed RVUI directory. No per-row allocation or alignment requirements.
pub struct Archive<'a> {
    bytes: &'a [u8],
    text: &'a str,
    nodes: usize,
    styles: usize,
    plan: usize,
    pool: usize,
    node_count: usize,
    style_count: usize,
    strings: usize,
}
pub struct NodeRow<'a> {
    pub source_tag: &'a str,
    pub tag: &'a str,
    pub parent: Option<usize>,
    pub literal: Option<usize>,
    payload: &'a [u8],
}
pub struct StyleRow<'a> {
    pub transition: u64,
    payload: &'a [u8],
}
fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}
impl<'a> Archive<'a> {
    /// Validate checksum, boundaries, UTF-8 and table extents once. Field references
    /// are checked on access. Call View::validate_tables before mounting a full view.
    pub fn open(bytes: &'a [u8]) -> Result<Self, String> {
        Self::parse(bytes).map_err(error)
    }
    fn parse(bytes: &'a [u8]) -> R<Self> {
        check_prefix(bytes)?;
        if !(HEADER..=LIMIT).contains(&bytes.len()) || word(bytes, 8) != bytes.len() {
            return Err("invalid RVUI header, rebuild the view with ruvue prepare");
        }
        if crc32fast::hash(&bytes[16..]) != word(bytes, 12) as u32 {
            return Err("checksum mismatch");
        }
        let mut a = Self {
            bytes,
            text: "",
            nodes: word(bytes, 16),
            node_count: word(bytes, 20),
            styles: word(bytes, 24),
            style_count: word(bytes, 28),
            plan: word(bytes, 32),
            pool: word(bytes, 36),
            strings: word(bytes, 40),
        };
        if !(HEADER <= a.nodes
            && a.nodes <= a.styles
            && a.styles <= a.plan
            && a.plan <= a.pool
            && a.pool <= bytes.len())
            || a.strings > (bytes.len() - a.pool) / 4
            || a.strings == 0
        {
            return Err(BAD);
        }
        // Validate the pool in one pass. Every individual offset must still
        // be ordered and lie on a UTF-8 boundary, including empty strings.
        let base = a.pool + a.strings * 4;
        a.text = std::str::from_utf8(&bytes[base..]).map_err(|_| BAD)?;
        let mut start = base;
        for i in 0..a.strings {
            let end = word(bytes, a.pool + i * 4);
            if end < start || !a.text.is_char_boundary(end - base) {
                return Err(BAD);
            }
            start = end;
        }
        if start != bytes.len() {
            return Err(BAD);
        }
        for (base, n, width, end) in [
            (a.nodes, a.node_count(), NODE, a.styles),
            (a.styles, a.style_count(), STYLE, a.plan),
        ] {
            if n > (end - base) / width {
                return Err(BAD);
            }
            let mut next = base + n * width;
            for i in 0..n {
                let row = base + i * width;
                if word(bytes, row) != next {
                    return Err(BAD);
                }
                let stop = word(bytes, row + 4);
                if stop < next || stop > end {
                    return Err(BAD);
                }
                next = stop;
            }
            if next != end {
                return Err(BAD);
            }
        }
        Ok(a)
    }
    pub fn node_count(&self) -> usize {
        self.node_count
    }
    pub fn style_count(&self) -> usize {
        self.style_count
    }
    pub fn string_count(&self) -> usize {
        self.strings
    }
    pub fn string(&self, id: u32) -> Option<&'a str> {
        let i = id as usize;
        if i >= self.strings {
            return None;
        }
        let at = self.pool + 4 * i;
        let base = self.pool + self.strings * 4;
        let start = if i == 0 {
            base
        } else {
            word(self.bytes, at - 4)
        };
        self.text.get(start - base..word(self.bytes, at) - base)
    }
    fn payload(&self, p: usize) -> &'a [u8] {
        &self.bytes[word(self.bytes, p)..word(self.bytes, p + 4)]
    }
    pub fn node(&self, i: usize) -> Option<NodeRow<'a>> {
        if i >= self.node_count() {
            return None;
        }
        let p = self.nodes + NODE * i;
        let get = |k| word(self.bytes, p + k) as u32;
        let opt = |n: u32| (n != u32::MAX).then_some(n as usize);
        Some(NodeRow {
            source_tag: self.string(get(8))?,
            tag: self.string(get(12))?,
            parent: opt(get(16)),
            literal: opt(get(20)),
            payload: self.payload(p),
        })
    }
    pub fn style(&self, i: usize) -> Option<StyleRow<'a>> {
        if i >= self.style_count() {
            return None;
        }
        let p = self.styles + STYLE * i;
        Some(StyleRow {
            transition: u64::from_le_bytes(self.bytes[p + 8..p + 16].try_into().unwrap()),
            payload: self.payload(p),
        })
    }
    fn reader<'b>(&'b self, bytes: &'a [u8], budget: &'b mut usize) -> Reader<'a, 'b> {
        Reader {
            bytes,
            archive: self,
            budget,
            depth: 0,
        }
    }
    /// Decode just one row and its bindings without traversing other nodes.
    pub fn read_node(&self, i: usize) -> Result<Node, String> {
        self.node_value(i, &mut { LIMIT }, &mut |r| r.get::<Bindings>())
            .map_err(error)
    }
    /// Decode just one paint payload from its absolute byte range.
    pub fn read_style(&self, i: usize) -> Result<Paint, String> {
        self.style_value(i, &mut { LIMIT }).map_err(error)
    }
    fn node_value<B: AsRef<Bindings>>(
        &self,
        i: usize,
        budget: &mut usize,
        project: &mut impl FnMut(&mut Reader<'a, '_>) -> R<B>,
    ) -> R<Node<B>> {
        let row = self.node(i).ok_or(BAD)?;
        let mut r = self.reader(row.payload, budget);
        r.reserve(row.source_tag.len() + row.tag.len())?;
        let classes = r.get()?;
        let query_classes = r.get()?;
        let mask = r.get()?;
        let text_case = r.get()?;
        let relations = r.get()?;
        let switch = r.get()?;
        let projected = project(&mut r)?;
        let style_owner = r.get()?;
        let inherited = r.get()?;
        let lookup = r.get()?;
        let styles = r.get()?;
        r.end()?;
        // Tag-dependent rules apply to every occurrence, including cache hits.
        let bindings = projected.as_ref();
        validate_node_bindings(row.source_tag, bindings)?;
        if let Some(mode) = &bindings.aria_autocomplete
            && !matches!(mode.as_str(), "none" | "inline" | "list" | "both")
        {
            return Err(BAD);
        }
        if let Some((bound, token)) = &bindings.aria_sort
            && (!matches!(
                (row.source_tag, bindings.role.as_deref()),
                ("th", Some("columnheader" | "rowheader")) | ("div", Some("columnheader"))
            ) || token.is_empty()
                || !bound
                    && !matches!(
                        token.as_str(),
                        "none" | "ascending" | "descending" | "other"
                    ))
        {
            return Err(BAD);
        }
        Ok(Node {
            source_tag: row.source_tag.to_owned(),
            tag: row.tag.to_owned(),
            parent: row.parent,
            literal: row.literal,
            classes,
            query_classes,
            mask,
            text_case,
            relations,
            switch,
            bindings: projected,
            style_owner,
            inherited,
            lookup,
            styles,
        })
    }
    fn style_value(&self, i: usize, budget: &mut usize) -> R<Paint> {
        let row = self.style(i).ok_or(BAD)?;
        let mut r = self.reader(row.payload, budget);
        let scroll_flags;
        let control_flags;
        let media;
        let v = Paint {
            transition: row.transition,
            important: r.get()?,
            measures: r.get()?,
            layout: r.get()?,
            effects: r.get()?,
            background: r.get()?,
            propagate_body: r.get()?,
            themed_button: r.get()?,
            cursor: r.get()?,
            selectable: r.get()?,
            overscroll: {
                scroll_flags = r.get::<u8>()?;
                let x = scroll_flags & 3;
                let y = (scroll_flags >> 2) & 3;
                if x == 3 || y == 3 || scroll_flags >> 6 == 3 {
                    return Err(BAD);
                }
                [x, y]
            },
            visibility: match scroll_flags >> 6 {
                0 => None,
                1 => Some(false),
                _ => Some(true),
            },
            hide_scrollbars: scroll_flags & 16 != 0,
            pointer_excluded: scroll_flags & 32 != 0,
            plain_control: {
                control_flags = r.get::<u8>()?;
                let scheme = (control_flags >> 3) & 3;
                media = if scheme == 3 { r.get::<u8>()? } else { scheme };
                control_flags & 1 != 0
            },
            range_vertical: control_flags & 2 != 0,
            compositing_hint: control_flags & 64 != 0,
            html_rtl: control_flags & 128 != 0,
            scheme: match media & 3 {
                0 => None,
                1 => Some("light".into()),
                2 => Some("dark".into()),
                _ => return Err(BAD),
            },
            box_media: (media & 31) >> 2,
            editor_rows: if media & 128 != 0 {
                let rows = r.get::<u16>()?;
                let gutter = r.get::<u8>()?;
                if rows == 0 || gutter > 1 {
                    return Err(BAD);
                }
                Some((rows, gutter != 0))
            } else {
                None
            },
            ua_inset: if media & 64 != 0 {
                let mask = r.get::<u8>()?;
                if !(1..=63).contains(&mask) {
                    return Err(BAD);
                }
                mask
            } else {
                0
            },
            input_columns: if media & 32 != 0 {
                let columns = r.get::<u16>()?;
                if columns == 0 {
                    return Err(BAD);
                }
                Some(columns)
            } else {
                None
            },
            relative_background: if control_flags & 4 != 0 {
                Some(r.get()?)
            } else {
                None
            },
            underline_style: if control_flags & 32 != 0 {
                Some(r.get()?)
            } else {
                None
            },
            hide_outline: r.get()?,
            inset_outline: r.get()?,
            outer_outline: r.get()?,
            inset_shadows: r.get()?,
            outline_offset: r.get()?,
            typography: r.get()?,
            radii: r.get()?,
            image_radius: r.get()?,
            object_fit: r.get()?,
            object_position: r.get()?,
            border: r.get()?,
            sides: r.get()?,
            visible_overflow: r.get()?,
            shadows: r.get()?,
            scroll: r.get()?,
            families: r.get()?,
            language: r.get()?,
            line: r.get()?,
            align: r.get()?,
            resize: r.get()?,
            wrap: r.get()?,
            italic: r.get()?,
            underline: r.get()?,
            inline_direction: r.get()?,
            inline_middle: r.get()?,
            inline_text: r.get()?,
            inline_bidi: match r.get()? {
                code @ 0..=6 => code,
                _ => return Err(BAD),
            },
            paragraph: r.get()?,
            runs: r.get()?,
            white_space: r.get()?,
            ellipsis: r.get()?,
            alpha: r.get()?,
            text_alpha: r.get()?,
            placeholder: r.get()?,
            local_color: r.get()?,
            color: r.get()?,
            size: r.get()?,
            weight: r.get()?,
            svg: r.get()?,
        };
        r.end()?;
        Ok(v)
    }
    fn materialize<B: AsRef<Bindings>>(
        &self,
        mut observe: impl FnMut(&'static str),
        mut project: impl FnMut(&mut Reader<'a, '_>) -> R<B>,
    ) -> R<View<B>> {
        let mut budget = LIMIT * 2;
        let mut r = self.reader(&self.bytes[HEADER..self.nodes], &mut budget);
        let version = r.get()?;
        if version != IR_VERSION {
            return Err("unsupported view IR, rebuild with ruvue prepare");
        }
        let media_flags: u8;
        let mut view = View {
            version,
            contract: r.get()?,
            engine: r.get()?,
            renderer: r.get()?,
            mode: r.get()?,
            title: r.get()?,
            tab_boundary: r.get()?,
            size: r.get()?,
            switches: r.get()?,
            motion_media: {
                media_flags = r.get()?;
                if media_flags > 31 {
                    return Err(BAD);
                }
                media_flags & 1 != 0
            },
            orientation_media: media_flags & 2 != 0,
            extra_axes: if media_flags & 4 != 0 {
                let axes: [Vec<f32>; 2] = [r.get()?, r.get()?];
                if axes.iter().all(Vec::is_empty) {
                    return Err(BAD);
                }
                axes
            } else {
                Default::default()
            },
            resolution: if media_flags & 16 != 0 {
                let points: Vec<f32> = r.get()?;
                if points.is_empty() {
                    return Err(BAD);
                }
                points
            } else {
                vec![]
            },
            breakpoints: r.get()?,
            strings: r.get()?,
            bridge: r.get()?,
            nodes: Vec::new(),
            styles: Vec::new(),
        };
        r.reserve(self.node_count().saturating_mul(size_of::<Node>()))?;
        r.reserve(self.style_count().saturating_mul(size_of::<Paint>()))?;
        r.end()?;
        // Reserve only after checking the original expanded size, even when
        // the host uses shared bindings. A fallible collect loses the length.
        view.nodes.reserve_exact(self.node_count());
        for i in 0..self.node_count() {
            view.nodes
                .push(self.node_value(i, &mut budget, &mut project)?);
            if !view.valid_font_row(i) {
                return Err(BAD);
            }
        }
        view.styles.reserve_exact(self.style_count());
        for i in 0..self.style_count() {
            view.styles.push(self.style_value(i, &mut budget)?);
        }
        if let Some(b) = view.bridge.as_mut() {
            if b.plan.is_some() {
                return Err(BAD);
            }
            if self.plan < self.pool {
                observe("plan_begin");
                let mut r = self.reader(&self.bytes[self.plan..self.pool], &mut budget);
                b.plan = Some(r.get()?);
                r.end()?;
                observe("plan_end");
            }
        } else if self.plan != self.pool {
            return Err(BAD);
        }
        Ok(view)
    }
}
pub fn decode(bytes: &[u8]) -> Result<View, String> {
    decode_measured(bytes, |_| {})
}
pub fn decode_measured(bytes: &[u8], observe: impl FnMut(&'static str)) -> Result<View, String> {
    Archive::open(bytes)?
        .materialize(observe, |r| r.get::<Bindings>())
        .map_err(error)
}

// Keep the last payload with and without a text field. The decoder records
// exact spans on the first read. Matching these spans covers the mask and
// every field except the text index and source offset, which vary per row.
struct RecentBinding<'a> {
    key: BindingKey<'a>,
    charge: usize,
    payload: std::sync::Arc<Bindings>,
}

impl<'a> RecentBinding<'a> {
    fn reuse(&self, r: &mut Reader<'a, '_>) -> Option<SharedBindings> {
        let (prefix, middle, suffix) = self.key;
        // Speculate on an independent cursor. On any mismatch or error,
        // the ordinary decoder reports the original error in wire order.
        let mut budget = *r.budget;
        let mut cursor = r.archive.reader(r.bytes.strip_prefix(prefix)?, &mut budget);
        let text = if prefix.is_empty() {
            None
        } else {
            Some(cursor.get::<u32>().ok()?)
        };
        cursor.bytes = cursor.bytes.strip_prefix(middle)?;
        let byte = cursor.get().ok()?;
        let rest = cursor.bytes.strip_prefix(suffix)?;
        cursor.reserve(self.charge).ok()?;
        let text = text.map(|id| cursor.string(id)).transpose().ok()?;
        r.bytes = rest;
        *r.budget = budget;
        Some(SharedBindings {
            byte,
            text,
            payload: self.payload.clone(),
        })
    }
}

/// Decode immutable host bindings. The cache belongs to this archive only,
/// so an equal string index always identifies the same string. Preserve
/// all per-row reference checks and allocation charges even on reuse.
pub fn decode_shared_measured(
    bytes: &[u8],
    observe: impl FnMut(&'static str),
) -> Result<SharedView, String> {
    let mut pool = std::collections::HashMap::new();
    let mut recent: [Option<RecentBinding<'_>>; 2] = [None, None];
    Archive::open(bytes)?
        .materialize(observe, |r| {
            for entry in recent.iter().flatten() {
                if let Some(row) = entry.reuse(r) {
                    return Ok(row);
                }
            }
            let before = *r.budget;
            let (mut bindings, key) = Bindings::read_keyed(r)?;
            let byte = std::mem::take(&mut bindings.byte);
            let text = bindings.text.take();
            let payload = pool
                .entry(key)
                .or_insert_with(|| std::sync::Arc::new(bindings))
                .clone();
            recent[usize::from(text.is_some())] = Some(RecentBinding {
                key,
                charge: before - *r.budget - text.as_ref().map_or(0, String::len),
                payload: payload.clone(),
            });
            Ok(SharedBindings {
                byte,
                text,
                payload,
            })
        })
        .map_err(error)
}
// Dynamic roles store the compiler's fallback role, not the eventual
// bound value. This check needs the original element tag from the node row.
fn validate_node_bindings(tag: &str, b: &Bindings) -> R<()> {
    if b.runs.iter().any(|(kind, _)| *kind > 3) {
        return Err(BAD);
    }
    let role = b.role.as_deref();
    if let Some(field) = &b.role_field
        && (field.is_empty()
            || field.chars().any(char::is_whitespace)
            || b.authored_role.is_some()
            || !matches!(
                (tag, role),
                ("button", Some("menuitem"))
                    | ("div", Some("dialog" | "listbox" | "option"))
                    | ("ul", Some("list"))
                    | ("li", Some("listitem"))
            ))
    {
        return Err(BAD);
    }
    // Selection bindings belong to native selects. A text editor exposes
    // input/change independently, including capture and once handlers.
    if role == Some("combobox")
        && b.selection.is_none()
        && b.standard
            .iter()
            .any(|(name, _, _)| crate::event_binding::choice_notification(name))
        && !(tag == "input"
            && b.editor.as_ref().is_some_and(|field| !field.is_empty())
            && !b.password
            && b.choice_model.is_none())
    {
        return Err(BAD);
    }
    let mut owns = false;
    let mut description = false;
    let mut input_type = false;
    for (name, dynamic, value) in &b.data_attrs {
        let seen = match name.as_str() {
            "type"
                if tag == "input"
                    && !*dynamic
                    && b.password == (value == "password")
                    && matches!(
                        value.as_str(),
                        "text"
                            | "password"
                            | "search"
                            | "email"
                            | "url"
                            | "tel"
                            | "checkbox"
                            | "radio"
                            | "range"
                    ) =>
            {
                &mut input_type
            }
            "aria-owns" => &mut owns,
            "aria-roledescription" => &mut description,
            "aria-level" | "aria-posinset" | "aria-setsize" if role == Some("treeitem") => continue,
            key if key.starts_with("data-") => continue,
            _ => return Err(BAD),
        };
        if *seen || value.is_empty() || value.chars().any(char::is_whitespace) {
            return Err(BAD);
        }
        *seen = true;
    }
    Ok(())
}

pub fn encode(mut view: View) -> Result<Vec<u8>, String> {
    if view.version != IR_VERSION {
        return Err("unsupported view IR, rebuild with ruvue prepare".into());
    }
    view.validate_tables()?;
    for node in &view.nodes {
        validate_node_bindings(&node.source_tag, &node.bindings).map_err(error)?;
    }
    let plan = view.bridge.as_mut().and_then(|b| b.plan.take());
    let mut w = Writer::default();
    w.bytes.resize(HEADER, 0);
    w.bytes[..4].copy_from_slice(MAGIC);
    w.patch(4, FORMAT);
    view.version.put(&mut w);
    view.contract.put(&mut w);
    view.engine.put(&mut w);
    view.renderer.put(&mut w);
    view.mode.put(&mut w);
    view.title.put(&mut w);
    view.tab_boundary.put(&mut w);
    view.size.put(&mut w);
    view.switches.put(&mut w);
    let extra = view.extra_axes.iter().any(|v| !v.is_empty());
    (u8::from(view.motion_media)
        | (u8::from(view.orientation_media) << 1)
        | (u8::from(extra) << 2)
        | (u8::from(!view.resolution.is_empty())<<4)
        // Older hosts must not mount a flattened subtree as display:none.
        | (u8::from(view.nodes.iter().any(|node|node.tag=="contents")) << 3))
        .put(&mut w);
    if extra {
        for axis in &view.extra_axes {
            axis.put(&mut w);
        }
    }
    if !view.resolution.is_empty() {
        view.resolution.put(&mut w);
    }
    view.breakpoints.put(&mut w);
    view.strings.put(&mut w);
    view.bridge.put(&mut w);
    let base = w.bytes.len();
    w.patch(16, base);
    w.patch(20, view.nodes.len());
    w.bytes.resize(base + NODE * view.nodes.len(), 0);
    for (i, v) in view.nodes.iter().enumerate() {
        let p = base + i * NODE;
        w.patch(p, w.bytes.len());
        let source = w.intern(&v.source_tag);
        let tag = w.intern(&v.tag);
        w.patch(p + 8, source as usize);
        w.patch(p + 12, tag as usize);
        w.patch(p + 16, v.parent.unwrap_or(usize::MAX));
        w.patch(p + 20, v.literal.unwrap_or(usize::MAX));
        v.classes.put(&mut w);
        v.query_classes.put(&mut w);
        v.mask.put(&mut w);
        v.text_case.put(&mut w);
        v.relations.put(&mut w);
        v.switch.put(&mut w);
        v.bindings.put(&mut w);
        v.style_owner.put(&mut w);
        v.inherited.put(&mut w);
        v.lookup.put(&mut w);
        v.styles.put(&mut w);
        w.patch(p + 4, w.bytes.len());
    }
    let base = w.bytes.len();
    w.patch(24, base);
    w.patch(28, view.styles.len());
    w.bytes.resize(base + STYLE * view.styles.len(), 0);
    for (i, v) in view.styles.iter().enumerate() {
        let p = base + i * STYLE;
        w.patch(p, w.bytes.len());
        w.bytes[p + 8..p + 16].copy_from_slice(&v.transition.to_le_bytes());
        v.important.put(&mut w);
        v.measures.put(&mut w);
        v.layout.put(&mut w);
        v.effects.put(&mut w);
        v.background.put(&mut w);
        v.propagate_body.put(&mut w);
        v.themed_button.put(&mut w);
        v.cursor.put(&mut w);
        v.selectable.put(&mut w);
        (v.overscroll[0]
            | (v.overscroll[1] << 2)
            | (u8::from(v.hide_scrollbars) << 4)
            | (u8::from(v.pointer_excluded) << 5)
            | (v.visibility.map_or(0, |b| 1 + u8::from(b)) << 6))
            .put(&mut w);
        (u8::from(v.plain_control)
            | (u8::from(v.html_rtl) << 7)
            | (u8::from(v.range_vertical) << 1)
            | (u8::from(v.compositing_hint) << 6)
            | (u8::from(v.relative_background.is_some()) << 2)
            | (u8::from(v.underline_style.is_some()) << 5)
            | if v.box_media != 0
                || v.ua_inset != 0
                || v.editor_rows.is_some()
                || v.input_columns.is_some()
            {
                24
            } else {
                match v.scheme.as_deref() {
                    Some("light") => 8,
                    Some("dark") => 16,
                    _ => 0,
                }
            })
        .put(&mut w);
        if v.box_media != 0
            || v.ua_inset != 0
            || v.editor_rows.is_some()
            || v.input_columns.is_some()
        {
            ((v.box_media << 2)
                | (u8::from(v.input_columns.is_some()) << 5)
                | (u8::from(v.ua_inset != 0) << 6)
                | (u8::from(v.editor_rows.is_some()) << 7)
                | match v.scheme.as_deref() {
                    Some("light") => 1,
                    Some("dark") => 2,
                    _ => 0,
                })
            .put(&mut w);
        }
        if let Some((rows, gutter)) = v.editor_rows {
            rows.put(&mut w);
            u8::from(gutter).put(&mut w);
        }
        if v.ua_inset != 0 {
            v.ua_inset.put(&mut w);
        }
        if let Some(columns) = v.input_columns {
            columns.put(&mut w);
        }
        if let Some(raw) = &v.relative_background {
            raw.put(&mut w);
        }
        if let Some(style) = &v.underline_style {
            style.put(&mut w);
        }
        v.hide_outline.put(&mut w);
        v.inset_outline.put(&mut w);
        v.outer_outline.put(&mut w);
        v.inset_shadows.put(&mut w);
        v.outline_offset.put(&mut w);
        v.typography.put(&mut w);
        v.radii.put(&mut w);
        v.image_radius.put(&mut w);
        v.object_fit.put(&mut w);
        v.object_position.put(&mut w);
        v.border.put(&mut w);
        v.sides.put(&mut w);
        v.visible_overflow.put(&mut w);
        v.shadows.put(&mut w);
        v.scroll.put(&mut w);
        v.families.put(&mut w);
        v.language.put(&mut w);
        v.line.put(&mut w);
        v.align.put(&mut w);
        v.resize.put(&mut w);
        v.wrap.put(&mut w);
        v.italic.put(&mut w);
        v.underline.put(&mut w);
        v.inline_direction.put(&mut w);
        v.inline_middle.put(&mut w);
        v.inline_text.put(&mut w);
        v.inline_bidi.put(&mut w);
        v.paragraph.put(&mut w);
        v.runs.put(&mut w);
        v.white_space.put(&mut w);
        v.ellipsis.put(&mut w);
        v.alpha.put(&mut w);
        v.text_alpha.put(&mut w);
        v.placeholder.put(&mut w);
        v.local_color.put(&mut w);
        v.color.put(&mut w);
        v.size.put(&mut w);
        v.weight.put(&mut w);
        v.svg.put(&mut w);
        w.patch(p + 4, w.bytes.len());
    }
    w.patch(32, w.bytes.len());
    if let Some(plan) = plan {
        plan.put(&mut w)
    }
    w.patch(36, w.bytes.len());
    w.patch(40, w.ids.len());
    let start = w.bytes.len() + w.offsets.len() * 4;
    if start + w.pool.len() > LIMIT || w.invalid {
        return Err(error("unsupported data or size"));
    }
    for end in w
        .offsets
        .iter()
        .skip(1)
        .copied()
        .chain([w.pool.len() as u32])
    {
        w.bytes
            .extend_from_slice(&((start as u32) + end).to_le_bytes());
    }
    w.bytes.extend_from_slice(&w.pool);
    w.patch(8, w.bytes.len());
    w.patch(12, crc32fast::hash(&w.bytes[16..]) as usize);
    Ok(w.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shared_fixture() -> Vec<u8> {
        let row = |parent, byte, text: &str, hint| Node {
            source_tag: "div".into(),
            tag: "div".into(),
            parent,
            bindings: Bindings {
                byte,
                role: Some("dialog".into()),
                role_field: Some("role".into()),
                text: Some(text.into()),
                hint,
                ..Default::default()
            },
            inherited: vec![0],
            lookup: vec![((0, 0, 0), 0)],
            styles: vec![0],
            ..Default::default()
        };
        let mut different = row(Some(0), 500, "label", false);
        different.bindings.role = Some("listbox".into());
        let mut unbound = row(Some(0), 500, "label", false);
        unbound.bindings.text = None;
        encode(View {
            version: IR_VERSION,
            engine: "native".into(),
            size: (40, 20),
            nodes: vec![
                row(None, 4, "label", false),
                row(Some(0), 500, "label", false),
                row(Some(0), 500, "other", false),
                row(Some(0), 500, "label", true),
                different,
                unbound,
            ],
            styles: vec![Paint::default()],
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn font_sources_and_variant_masks_are_validated_before_delivery() {
        let mut view = decode(&shared_fixture()).unwrap();
        let font = |key: &str| FontSource {
            family: "Brand".into(),
            min: 400,
            max: 400,
            files: vec![FontFile {
                key: key.into(),
                path: None,
                copy: false,
            }],
        };
        view.nodes[0]
            .bindings
            .fonts
            .push(font("https://example.org/a.ttf"));
        view.nodes[1].bindings.font_masks = vec![1];
        let bytes = encode(view).unwrap();
        let mut view = decode(&bytes).unwrap();
        for invalid in [
            "file:///a.ttf",
            "http://name:pw@example.org/a.ttf",
            "https://EXAMPLE.org/a.ttf",
            "@assets/../secret.ttf",
            "@assets/x.png",
            "unknown.ttf",
            "./x.ttf",
        ] {
            view.nodes[0].bindings.fonts[0] = font(invalid);
            assert!(view.validate_tables().is_err(), "{invalid}");
        }
        view.nodes[0].bindings.fonts[0] = font("@assets/item.ttf");
        assert!(view.validate_tables().is_ok());
        view.nodes[0]
            .bindings
            .fonts
            .push(font("@assets/second.ttf"));
        assert!(view.validate_tables().is_err());
        view.nodes[0].bindings.fonts[1].min = 500;
        view.nodes[0].bindings.fonts[1].max = 900;
        assert!(view.validate_tables().is_ok());
        view.nodes[0].bindings.fonts[1].files.clear();
        assert!(view.validate_tables().is_err());
        view.nodes[0].bindings.fonts.pop();
        view.nodes[1].bindings.font_masks = vec![2];
        assert!(view.validate_tables().is_err());
        view.nodes[1].bindings.font_masks = vec![1, 1];
        assert!(view.validate_tables().is_err());
        view.nodes[1].bindings.font_masks.clear();
        view.nodes[1].bindings.fonts.push(font("@assets/item.ttf"));
        assert!(view.validate_tables().is_err());
    }
    #[test]
    fn shared_bindings_keep_offsets_and_check_both_sides_of_the_position() {
        let bytes = shared_fixture();
        let owned = decode(&bytes).unwrap();
        let shared = decode_shared_measured(&bytes, |_| {}).unwrap();
        shared.validate_tables().unwrap();
        assert_eq!(shared.nodes.len(), 6);
        let rows = &shared.nodes;
        let same = |i: usize| std::ptr::eq(&*rows[0].bindings, &*rows[i].bindings);
        assert!(same(1));
        assert!(same(2));
        assert!(!same(3));
        assert!(!same(4));
        assert!(!same(5));
        assert!(rows[5].bindings.text.is_none());
        assert_eq!(rows[0].bindings.byte, 4);
        assert_eq!(rows[1].bindings.byte, 500);
        assert_eq!(rows[1].bindings.text.as_deref(), Some("label"));
        assert_eq!(rows[2].bindings.text.as_deref(), Some("other"));
        assert!(rows[3].bindings.hint);
        assert_eq!(encode(owned).unwrap(), bytes);
    }

    #[test]
    fn reused_payload_charges_the_current_text_and_preserves_the_cursor_on_failure() {
        let mut view = decode(&shared_fixture()).unwrap();
        view.nodes[1].bindings.text = Some("a.longer.key".into());
        let bytes = encode(view).unwrap();
        let archive = Archive::open(&bytes).unwrap();
        // These rows encode six empty metadata fields before the bindings.
        let first = &archive.node(0).unwrap().payload[6..];
        let second = &archive.node(1).unwrap().payload[6..];
        let mut budget = LIMIT;
        let (mut payload, key) =
            Bindings::read_keyed(&mut archive.reader(first, &mut budget)).unwrap();
        let charge = LIMIT - budget - payload.text.take().unwrap().len();
        payload.byte = 0;
        let recent = RecentBinding {
            key,
            charge,
            payload: std::sync::Arc::new(payload),
        };
        let mut normal = LIMIT;
        let mut reader = archive.reader(second, &mut normal);
        let expected = reader.get::<Bindings>().unwrap();
        let rest = reader.bytes;
        let cost = LIMIT - normal;
        let mut tight = cost - 1;
        let mut reader = archive.reader(second, &mut tight);
        assert!(recent.reuse(&mut reader).is_none());
        assert_eq!(reader.bytes, second);
        assert_eq!(tight, cost - 1);
        let mut exact = cost;
        let mut reader = archive.reader(second, &mut exact);
        let hit = recent.reuse(&mut reader).unwrap();
        assert_eq!(hit.byte, expected.byte);
        assert_eq!(hit.text, expected.text);
        assert_eq!(reader.bytes, rest);
        assert_eq!(exact, 0);
    }

    #[test]
    fn valid_pool_bytes_cannot_split_a_utf8_character_between_entries() {
        let mut view = decode(&shared_fixture()).unwrap();
        view.title = "测试".into();
        let mut bytes = encode(view).unwrap();
        let archive = Archive::open(&bytes).unwrap();
        let title = (0..archive.string_count())
            .find(|&i| archive.string(i as u32) == Some("测试"))
            .unwrap();
        assert!(title + 1 < archive.string_count());
        let offset = archive.pool + title * 4;
        let bad_end = (word(&bytes, offset) - 1) as u32;
        bytes[offset..offset + 4].copy_from_slice(&bad_end.to_le_bytes());
        let crc = crc32fast::hash(&bytes[16..]);
        bytes[12..16].copy_from_slice(&crc.to_le_bytes());
        assert!(Archive::open(&bytes).is_err());
    }

    #[test]
    fn shared_rows_reject_bad_text_references_on_a_cache_hit() {
        let mut bytes = shared_fixture();
        // Six empty metadata fields and the u64 presence mask precede text.
        let second = word(&bytes, 16) + NODE;
        let text = word(&bytes, second) + 6 + 8;
        let archive = Archive::open(&bytes).unwrap();
        assert_eq!(archive.string(word(&bytes, text) as u32), Some("label"));
        bytes[text..text + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        let crc = crc32fast::hash(&bytes[16..]);
        bytes[12..16].copy_from_slice(&crc.to_le_bytes());
        assert!(Archive::open(&bytes).is_ok());
        assert_eq!(
            decode(&bytes).err().unwrap(),
            decode_shared_measured(&bytes, |_| {}).err().unwrap()
        );
    }

    #[test]
    fn shared_rows_still_validate_their_own_source_tags() {
        let mut bytes = shared_fixture();
        // The second row shares the first row's dynamic dialog binding.
        // Change its source tag to the empty renderer name and reseal the file.
        let second = word(&bytes, 16) + NODE;
        bytes[second + 8..second + 12].copy_from_slice(&1u32.to_le_bytes());
        let crc = crc32fast::hash(&bytes[16..]);
        bytes[12..16].copy_from_slice(&crc.to_le_bytes());
        let archive = Archive::open(&bytes).unwrap();
        assert_eq!(archive.node(1).unwrap().source_tag, "");
        assert!(archive.read_node(0).is_ok());
        assert!(archive.read_node(1).is_err());
        assert_eq!(
            decode(&bytes).err().unwrap(),
            decode_shared_measured(&bytes, |_| {}).err().unwrap()
        );
    }

    #[test]
    fn retired_keyboard_counts_and_form_handlers_are_rejected() {
        // The legacy empty vector was encoded as a single zero byte (Wire for usize).
        // A blank row has no optional fields, five counts, DragMode, hint and a
        // four-byte extension tag before the count. Its eight flags follow it.
        const COUNT: usize = 8 + 5 + 3 + 1 + 4;
        let empty = [0u8; COUNT + 1 + 8 + 3];
        let archive = Archive {
            bytes: &[],
            text: "",
            nodes: 0,
            styles: 0,
            plan: 0,
            pool: 0,
            node_count: 0,
            style_count: 0,
            strings: 0,
        };
        let decode = |bytes: &[u8]| {
            let mut budget = LIMIT;
            let mut reader = archive.reader(bytes, &mut budget);
            let b = reader.get::<Bindings>()?;
            reader.end()?;
            let mut w = Writer::default();
            b.put(&mut w);
            assert_eq!(w.bytes, bytes);
            Ok([
                b.dismiss_clear,
                b.viewport_modal,
                b.has_popup,
                b.popup_auto_width,
                b.popup_autofocus,
                b.autofocus,
                b.multiline,
                b.password,
            ])
        };
        assert_eq!(decode(&empty).unwrap(), [false; 8]);
        for i in 0..8 {
            let mut bytes = empty;
            bytes[COUNT + 1 + i] = 1;
            let mut expected = [false; 8];
            expected[i] = true;
            assert_eq!(decode(&bytes).unwrap(), expected);
        }
        for count in [1, 254, 255, 256, usize::MAX] {
            let mut w = Writer::default();
            count.put(&mut w);
            let mut bytes = empty.to_vec();
            bytes.splice(COUNT..=COUNT, w.bytes);
            assert_eq!(decode(&bytes), Err(BAD), "count {count}");
        }
        let mut overlong = empty.to_vec();
        overlong.splice(COUNT..=COUNT, [255, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(decode(&overlong), Err(BAD));
        for index in empty.len() - 3..empty.len() {
            let mut bytes = empty;
            bytes[index] = 1;
            assert_eq!(decode(&bytes), Err(BAD), "offset {index}");
        }
    }

    #[test]
    fn invalid_offsets_are_rejected_even_with_valid_crc() {
        let mut bytes = vec![0u8; HEADER + NODE + 5];
        bytes[..4].copy_from_slice(MAGIC);
        let end = HEADER + NODE;
        let len = bytes.len();
        for (i, n) in [
            (4, FORMAT),
            (8, len),
            (16, HEADER),
            (20, 1),
            (24, end),
            (32, end),
            (36, end),
            (40, 1),
            (HEADER, end),
            (HEADER + 4, end),
            (end, len),
        ] {
            bytes[i..i + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        let seal = |b: &mut [u8]| {
            let crc = crc32fast::hash(&b[16..]);
            b[12..16].copy_from_slice(&crc.to_le_bytes());
        };
        seal(&mut bytes);
        assert!(Archive::open(&bytes).is_ok());
        for i in [16, 20, 24, 28, 32, 36, 40, HEADER, HEADER + 4, end, len - 1] {
            let mut bad = bytes.clone();
            bad[i] = 255;
            seal(&mut bad);
            assert!(Archive::open(&bad).is_err(), "offset {i}");
        }
    }
}
