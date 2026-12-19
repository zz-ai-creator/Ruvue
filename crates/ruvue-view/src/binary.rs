//! RVUI v1. Positional MessagePack records for the hot tables. The separate
//! named plan section preserves optional fields in the existing Plan schema.
//! Field order is part of the binary ABI. Bump FORMAT before changing it.
use crate::Plan;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Cursor};

const FORMAT: u16 = 1;
const HEADER: usize = 20;
pub const LIMIT: usize = 128 << 20;
pub const MAGIC: &[u8; 4] = b"RVUI";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View<M> {
    pub version: u32,
    pub contract: u16,
    pub engine: String,
    pub renderer: String,
    pub mode: String,
    pub title: String,
    pub tab_boundary: String,
    pub size: (u32, u32),
    pub switches: usize,
    pub motion_media: bool,
    pub breakpoints: Vec<u32>,
    pub strings: Vec<String>,
    pub script: Option<String>,
    pub bridge: Option<Bridge>,
    pub nodes: Vec<Node>,
    pub styles: Vec<Paint<M>>,
}

#[derive(Serialize, Deserialize)]
pub struct Bridge {
    pub slots: Vec<String>,
    pub arrays: Vec<String>,
    pub flags: Vec<usize>,
    pub kinds: Vec<String>,
    pub catalog: Option<String>,
    pub adapter: Option<String>,
    pub plan: Option<Plan>,
}

pub type Lookup = ((usize, usize, usize), usize);
#[derive(Serialize, Deserialize)]
pub struct Node {
    pub source_tag: String,
    pub tag: String,
    pub parent: Option<usize>,
    pub literal: Option<usize>,
    pub classes: Vec<String>,
    pub mask: usize,
    pub switch: Option<(usize, String)>,
    pub bindings: Bindings,
    #[serde(rename = "styleOwner")]
    pub style_owner: Option<usize>,
    #[serde(default)]
    pub inherited: Vec<usize>,
    #[serde(default)]
    pub lookup: Vec<Lookup>,
    #[serde(default)]
    pub styles: Vec<usize>,
}
#[derive(Serialize, Deserialize)]
pub struct Image {
    pub literal: Option<String>,
    pub paths: BTreeMap<String, (String, String)>,
}
#[derive(Serialize, Deserialize)]
pub struct Bindings {
    pub runs: Vec<(u8, String)>,
    pub href: Option<String>,
    pub vector: Option<String>,
    pub image: Option<Image>,
    pub surface: Option<[String; 3]>,
    pub graphics: Option<(bool, String)>,
    pub pick: Option<(String, String)>,
    pub load: Option<String>,
    pub layout_event: Option<(String, Option<String>)>,
    pub error: Option<String>,
    pub model_owner: Option<(usize, String)>,
    pub generation: Option<String>,
    pub label_field: Option<String>,
    pub inline: Vec<(String, String)>,
    pub disabled: Option<String>,
    pub byte: usize,
    pub fragments: Vec<(usize, bool, String)>,
    pub list: Option<String>,
    pub key: Option<String>,
    pub condition: Option<String>,
    pub text: Option<String>,
    pub click: Option<String>,
    pub close: Option<String>,
    pub focus: Option<String>,
    pub blur: Option<String>,
    pub pointer_enter: Option<String>,
    pub drag: [Option<String>; 3],
    pub pointer_leave: Option<String>,
    pub hint: bool,
    pub slot_label: Option<(bool, String)>,
    pub slot_description: Option<(bool, String)>,
    pub edge_versions: [Option<String>; 4],
    pub editor_input: Option<String>,
    pub keys: Vec<KeyBinding>,
    pub role: Option<String>,
    pub element_id: Option<(bool, String)>,
    pub label_for: Option<(bool, String)>,
    pub aria_current: Option<(bool, String)>,
    pub aria_pressed: Option<(bool, String)>,
    pub aria_modal: Option<(bool, String)>,
    pub dismiss_clear: bool,
    pub viewport_modal: bool,
    pub expanded: Option<(bool, String)>,
    pub controls: Option<(bool, String)>,
    pub aria_disabled: Option<(bool, String)>,
    pub has_popup: bool,
    pub popup_gap: Option<u32>,
    pub popup_auto_width: bool,
    pub popup_autofocus: bool,
    pub popup_placement: Option<(bool, String)>,
    pub popup_height: Option<(bool, String)>,
    pub selected: Option<(bool, String)>,
    pub checked: Option<(bool, String)>,
    pub radio_group: Option<String>,
    pub choice_model: Option<String>,
    pub value_text: Option<(bool, String)>,
    pub tab_index: Option<(bool, String)>,
    pub orientation: Option<(bool, String)>,
    pub value_min: Option<(bool, String)>,
    pub value_max: Option<(bool, String)>,
    pub value_now: Option<(bool, String)>,
    pub readonly: Option<(bool, String)>,
    pub placeholder: Option<(bool, String)>,
    pub invalid: Option<(bool, String)>,
    pub required: Option<(bool, String)>,
    pub aria_hidden: Option<(bool, String)>,
    pub aria_description: Option<(bool, String)>,
    pub indeterminate: Option<(bool, String)>,
    pub autofocus: bool,
    pub aria_required: Option<(bool, String)>,
    pub labelled_by: Option<(bool, String)>,
    pub described_by: Option<(bool, String)>,
    pub label: Option<String>,
    pub editor: Option<String>,
    pub multiline: bool,
    pub password: bool,
    pub form_events: [Option<String>; 3],
    pub button_action: Option<String>,
    pub popup: Option<(String, u32, u32, bool)>,
}
#[derive(Serialize, Deserialize)]
pub struct KeyBinding {
    pub key: String,
    pub pressed: bool,
    pub prevent: bool,
    pub handler: String,
    pub generation: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Typography {
    pub spacing: f32,
    pub features: Vec<([u8; 4], u16)>,
    pub variations: Vec<([u8; 4], f32)>,
}
#[derive(Serialize, Deserialize)]
pub struct Gradient {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub from: String,
    pub to: String,
}
#[derive(Serialize, Deserialize)]
pub struct Transform {
    pub translate: [f32; 2],
    pub degrees: f32,
    pub scale: [f32; 2],
}
type Stops = ([f32; 2], [f32; 2], [(f32, u32); 3]);
pub type RunPaint = (f32, u16, u32, bool, bool, bool);
#[derive(Serialize, Deserialize)]
pub struct Length {
    pub px: f32,
    pub vw: f32,
    pub vh: f32,
    pub percent: f32,
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum LayoutValue {
    Literal(String),
    Formula(Length, bool),
}
pub type Layout = BTreeMap<String, LayoutValue>;
#[derive(Serialize, Deserialize)]
pub struct Effects<M> {
    pub motion: Option<M>,
    pub animation: Option<(u32, bool, [f32; 3])>,
    pub overlay: Option<Stops>,
    pub mask: Option<[[f32; 2]; 4]>,
    pub opacity: Option<f32>,
    pub z: i32,
    pub gradient: Option<Gradient>,
    pub transform: Option<Transform>,
    pub opacity_ns: u64,
    pub transform_ns: u64,
    pub height_ns: u64,
    pub width_ns: u64,
    pub border_ns: u64,
    pub color_ns: u64,
    pub easing: [Option<[f32; 4]>; 7],
}
#[derive(Serialize, Deserialize)]
pub struct Paint<M> {
    #[serde(default)]
    pub important: Vec<String>,
    pub layout: Layout,
    pub effects: Effects<M>,
    pub background: Option<u32>,
    pub propagate_body: bool,
    pub themed_button: bool,
    pub cursor: Option<String>,
    pub selectable: Option<bool>,
    pub contain_scroll: bool,
    pub plain_control: bool,
    pub transition: u64,
    pub hide_outline: bool,
    pub inset_outline: Option<(f32, String)>,
    pub outer_outline: Option<(f32, String)>,
    pub inset_shadows: Vec<(f32, String)>,
    pub outline_offset: Option<f32>,
    pub typography: Typography,
    pub radii: [f32; 4],
    pub image_radius: Option<f32>,
    pub object_fit: Option<String>,
    pub object_position: Option<[f32; 2]>,
    pub border: Option<String>,
    pub sides: [Option<String>; 4],
    pub visible_overflow: [bool; 2],
    pub shadows: Vec<[String; 5]>,
    pub scroll: [bool; 2],
    pub families: Vec<String>,
    pub language: Option<String>,
    pub line: Option<f32>,
    pub align: Option<String>,
    pub resize: u8,
    pub wrap: bool,
    pub italic: bool,
    pub underline: bool,
    pub runs: Vec<RunPaint>,
    pub white_space: Option<bool>,
    pub ellipsis: bool,
    pub alpha: Option<u32>,
    pub text_alpha: Option<u32>,
    pub placeholder: Option<String>,
    pub local_color: bool,
    pub color: Option<u32>,
    pub size: Option<f32>,
    pub weight: Option<u16>,
    pub svg: Option<String>,
}

fn error(e: impl std::fmt::Display) -> String {
    format!("RVUI: {e}")
}

pub fn encode<M: Serialize>(mut view: View<M>) -> Result<Vec<u8>, String> {
    let plan = view.bridge.as_mut().and_then(|b| b.plan.take());
    let mut bytes = vec![0; HEADER];
    rmp_serde::encode::write(&mut bytes, &view).map_err(error)?;
    let split = bytes.len();
    if let Some(plan) = plan {
        rmp_serde::encode::write_named(&mut bytes, &plan).map_err(error)?;
    }
    if bytes.len() > LIMIT {
        return Err(error("exceeds 128 MiB"));
    }
    let len = bytes.len() as u32;
    bytes[..4].copy_from_slice(MAGIC);
    bytes[4..6].copy_from_slice(&FORMAT.to_le_bytes());
    bytes[8..12].copy_from_slice(&len.to_le_bytes());
    bytes[12..16].copy_from_slice(&(split as u32).to_le_bytes());
    let crc = crc32fast::hash(&bytes[HEADER..]);
    bytes[16..20].copy_from_slice(&crc.to_le_bytes());
    Ok(bytes)
}

fn section<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let mut de = rmp_serde::Deserializer::new(Cursor::new(bytes));
    de.set_max_depth(128);
    let result = T::deserialize(&mut de).map_err(error)?;
    if de.position() != bytes.len() as u64 {
        return Err(error("trailing section bytes"));
    }
    Ok(result)
}

pub fn decode<M: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<View<M>, String> {
    decode_measured(bytes, |_| {})
}

/// Call the observer immediately before and after decoding the binding section.
pub fn decode_measured<M: serde::de::DeserializeOwned>(
    bytes: &[u8],
    mut observe: impl FnMut(&'static str),
) -> Result<View<M>, String> {
    if !(HEADER..=LIMIT).contains(&bytes.len()) || !bytes.starts_with(MAGIC) {
        return Err(error("invalid header"));
    }
    let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    if word(4) != FORMAT as u32 {
        return Err(error("unsupported format or flags"));
    }
    let split = word(12) as usize;
    if word(8) as usize != bytes.len() || !(HEADER..=bytes.len()).contains(&split) {
        return Err(error("invalid length"));
    }
    if word(16) != crc32fast::hash(&bytes[HEADER..]) {
        return Err(error("checksum mismatch"));
    }
    let mut view: View<M> = section(&bytes[HEADER..split])?;
    if let Some(b) = view.bridge.as_mut() {
        if b.plan.is_some() {
            return Err(error("unexpected inline plan"));
        }
        if split < bytes.len() {
            observe("plan_begin");
            b.plan = Some(section(&bytes[split..])?);
            observe("plan_end");
        }
    } else if split != bytes.len() {
        return Err(error("unexpected plan"));
    }
    Ok(view)
}

impl<M> View<M> {
    /// Check all indices used during template materialization before interning symbols.
    pub fn validate_tables(&self) -> Result<(), String> {
        if self.nodes.is_empty()
            || self.switches > 4
            || self.size.0 == 0
            || self.size.1 == 0
            || u64::from(self.size.0) * u64::from(self.size.1) > 32_000_000
        {
            return Err(error("invalid root"));
        }
        for (i, node) in self.nodes.iter().enumerate() {
            if (i == 0 && node.parent.is_some())
                || (i > 0 && node.parent.is_none_or(|p| p >= i))
                || node.literal.is_some_and(|x| x >= self.strings.len())
                || node
                    .switch
                    .as_ref()
                    .is_some_and(|(s, _)| *s >= self.switches)
            {
                return Err(error("invalid node reference"));
            }
            if let Some(owner) = node.style_owner {
                if owner >= i || self.nodes[owner].style_owner.is_some() {
                    return Err(error("invalid style owner"));
                }
            } else if node.styles.is_empty()
                || node.inherited.is_empty()
                || node.lookup.is_empty()
                || node.styles.iter().any(|&k| k >= self.styles.len())
                || node.lookup.iter().any(|(_, v)| *v >= node.styles.len())
                || node.lookup.windows(2).any(|w| w[0].0 >= w[1].0)
            {
                return Err(error("invalid style table"));
            }
        }
        if let Some(b) = &self.bridge
            && (b.slots.len() != b.kinds.len() || b.flags.iter().any(|&i| i >= b.slots.len()))
        {
            return Err(error("invalid bridge"));
        }
        Ok(())
    }
}
