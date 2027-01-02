//! RVUI. Field order, table widths and enum tags are wire ABI.
pub mod motion;
pub mod scalar;
pub const SCALAR_SOURCE: &str = include_str!("binary/scalar.rs");
pub const MOTION_SOURCE: &str = include_str!("binary/motion.rs");
mod codec;
use crate::Plan;
pub use codec::{
    Archive, NodeRow, StyleRow, decode, decode_measured, decode_shared_measured, encode,
};
use motion::CssPlan;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: usize = 12;
pub const IR_VERSION: u32 = 49;

pub fn format_name() -> String {
    format!("rvui-binary-v{FORMAT}")
}

/// Checks only the magic and format prefix. Archive::open validates the complete file.
pub fn check_prefix(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.starts_with(MAGIC) && bytes.get(4..8) == Some(&(FORMAT as u32).to_le_bytes()) {
        Ok(())
    } else {
        Err("unsupported RVUI format, rebuild with ruvue prepare")
    }
}
const HEADER: usize = 44;
pub const LIMIT: usize = 128 << 20;
pub const MAGIC: &[u8; 4] = b"RVUI";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(Default))]
// The binary codec owns Paint values. A watch host can deserialize the
// same wire rows into Arc<Paint> and share retained rows across transactions.
pub struct View<B = Bindings, P = Paint> {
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
    #[serde(default)]
    pub orientation_media: bool,
    pub breakpoints: Vec<f32>,
    #[serde(default)]
    pub extra_axes: [Vec<f32>; 2],
    #[serde(default)]
    pub resolution: Vec<f32>,
    pub strings: Vec<String>,
    pub bridge: Option<Bridge>,
    pub nodes: Vec<Node<B>>,
    pub styles: Vec<P>,
}

#[derive(Serialize, Deserialize)]
pub struct Bridge {
    pub slots: Vec<String>,
    pub arrays: Vec<String>,
    pub flags: Vec<usize>,
    pub kinds: Vec<String>,
    pub catalog: Option<String>,
    pub plan: Option<Plan>,
}

pub type Lookup = ((usize, usize, usize), usize);
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(Default))]
pub struct Node<B = Bindings> {
    pub source_tag: String,
    pub tag: String,
    pub parent: Option<usize>,
    pub literal: Option<usize>,
    pub classes: Vec<String>,
    #[serde(default)]
    pub query_classes: Vec<(String, usize, usize)>,
    pub mask: usize,
    #[serde(default)]
    pub relations: Vec<[usize; 4]>,
    #[serde(default)]
    /// Bits 0..1 encode text-transform, bit 2 preserves white space.
    pub text_case: Vec<u8>,
    pub switch: Option<(usize, String)>,
    pub bindings: B,
    #[serde(rename = "styleOwner")]
    pub style_owner: Option<usize>,
    #[serde(default)]
    pub inherited: Vec<usize>,
    #[serde(default)]
    pub lookup: Vec<Lookup>,
    #[serde(default)]
    pub styles: Vec<usize>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Image {
    pub literal: Option<String>,
    pub paths: BTreeMap<String, (String, Option<String>)>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct DragMode(pub Option<(bool, String)>);

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct FontSource {
    pub family: String,
    pub min: u16,
    pub max: u16,
    pub files: Vec<FontFile>,
}
impl FontSource {
    pub fn alias(&self) -> String {
        format!(
            ":rv:{}:{}:{}",
            self.family.to_ascii_lowercase(),
            self.min,
            self.max
        )
    }
    pub fn overlaps(&self, other: &Self) -> bool {
        self.family.eq_ignore_ascii_case(&other.family)
            && self.min <= other.max
            && other.min <= self.max
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct FontFile {
    pub key: String,
    pub path: Option<String>,
    pub copy: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(Default))]
pub struct Bindings {
    #[serde(default)]
    pub fonts: Vec<FontSource>,
    #[serde(default)]
    pub font_masks: Vec<u16>,
    #[serde(default)]
    pub run_ids: Vec<(u32, u32, bool, String, u32, String)>,
    /// 0 literal, 1 interpolation, 2 line break, 3 CSS-generated literal.
    pub runs: Vec<(u8, String)>,
    pub href: Option<String>,
    #[serde(default)]
    pub href_field: Option<(String, Option<String>)>,
    pub vector: Option<String>,
    #[serde(default)]
    pub vector_fields: Option<[(bool, String); 2]>,
    pub image: Option<Image>,
    #[serde(default)]
    pub background_image: Option<Image>,
    pub surface: Option<[String; 3]>,
    pub graphics: Option<(bool, String)>,
    pub pick: Option<(String, String)>,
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
    #[serde(default)]
    pub draggable: DragMode,
    #[serde(default)]
    pub standard: Vec<(String, String, Option<String>)>,
    pub gestures: Option<[Option<String>; 2]>,
    pub scrollbars: bool,
    #[serde(default)]
    pub windowed: bool,
    #[serde(default)]
    pub lazy_editor: bool,
    #[serde(default)]
    pub value_property: bool,
    pub hint: bool,
    pub manual_overlay: bool,
    #[serde(default)]
    pub overlay_pixel_snap: bool,
    pub popup_gap_field: Option<(bool, String)>,
    pub overlay_tab_anchor: bool,
    #[serde(default)]
    pub overlay_trap_focus: bool,
    pub popup_cross_offset: Option<(bool, String)>,
    pub slot_label: Option<(bool, String)>,
    pub slot_description: Option<(bool, String)>,
    pub editor_input: Option<String>,
    pub role: Option<String>,
    #[serde(default)]
    pub authored_role: Option<String>,
    pub role_field: Option<String>,
    pub element_id: Option<(bool, String)>,
    pub label_for: Option<(bool, String)>,
    pub aria_sort: Option<(bool, String)>,
    pub aria_current: Option<(bool, String)>,
    pub inert: Option<(bool, String)>,
    #[serde(default)]
    pub aria_multiselectable: Option<(bool, String)>,
    pub aria_busy: Option<(bool, String)>,
    pub aria_pressed: Option<(bool, String)>,
    pub aria_modal: Option<(bool, String)>,
    pub dismiss_clear: bool,
    #[serde(default)]
    pub dismiss_within: bool,
    #[serde(default)]
    pub skip_restore: bool,
    pub tab_origin_end: bool,
    pub viewport_modal: bool,
    pub expanded: Option<(bool, String)>,
    pub controls: Option<(bool, String)>,
    #[serde(default)]
    pub active_descendant: Option<(bool, String)>,
    pub aria_disabled: Option<(bool, String)>,
    #[serde(default)]
    pub data_attrs: Vec<(String, bool, String)>,
    pub aria_autocomplete: Option<String>,
    pub has_popup: bool,
    pub popup_gap: Option<u32>,
    pub popup_auto_width: bool,
    pub popup_autofocus: bool,
    pub popup_placement: Option<(bool, String)>,
    #[serde(default)]
    pub popup_x: Option<(bool, String)>,
    #[serde(default)]
    pub popup_y: Option<(bool, String)>,
    pub popup_height: Option<(bool, String)>,
    pub selected: Option<(bool, String)>,
    pub checked: Option<(bool, String)>,
    pub radio_group: Option<String>,
    pub choice_model: Option<String>,
    pub value_text: Option<(bool, String)>,
    pub tab_index: Option<(bool, String)>,
    pub orientation: Option<(bool, String)>,
    pub range_step: Option<(bool, String)>,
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
    #[serde(default)]
    pub default_value: Option<String>,
    #[serde(default)]
    pub reset_action: Option<String>,
    #[serde(default)]
    pub selection: Option<[String; 3]>,
    #[serde(default)]
    pub render_root: bool,
    #[serde(default)]
    pub choice_name: Option<String>,
    #[serde(default)]
    pub choice_value: Option<String>,
    #[serde(default)]
    pub entry_name: Option<String>,
    #[serde(default)]
    pub entry_value: Option<String>,
    #[serde(default)]
    pub form_id: Option<String>,
    #[serde(default)]
    pub no_validate: bool,
    pub button_action: Option<String>,
    /// HTML popover mode, invoker target ID and action, independent of dialog bindings.
    #[serde(default)]
    pub popover: Option<[String; 3]>,
    pub popup: Option<(String, u32, u32, bool)>,
}
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(Default))]
pub struct Typography {
    pub spacing: f32,
    pub features: Vec<([u8; 4], u16)>,
    pub variations: Vec<([u8; 4], f32)>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Gradient {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub from: String,
    pub to: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Transform {
    pub translate: [f32; 2],
    pub degrees: f32,
    pub scale: [f32; 2],
}
type Stops = ([f32; 2], [f32; 2], [(f32, u32); 3]);
pub type Paragraph = (f32, u8, u8, u8);
pub type RunPaint = (
    f32,
    u16,
    u32,
    bool,
    bool,
    bool,
    (Vec<String>, Option<u32>, bool, bool),
    (f32, Vec<([u8; 4], u16)>, Vec<([u8; 4], f32)>),
    (Option<String>, Option<Paragraph>),
);
#[derive(Clone, Serialize, Deserialize)]
pub struct Length {
    pub px: f32,
    pub vw: f32,
    pub vh: f32,
    pub percent: f32,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LayoutValue {
    Literal(String),
    Formula(Length, bool),
    Comparison(u8, Vec<Length>),
    Grid(GridValue),
}

/// Structured grid metadata shared by the compiler and dynamic layout host.
#[derive(Clone, Serialize, Deserialize)]
pub enum GridValue {
    Names(Vec<Vec<String>>),
    Areas(u16, u16, Vec<(String, [u16; 4])>),
    Line(String, i32),
    Span(String, u16),
}
impl GridValue {
    fn valid(&self, key: &str) -> bool {
        let placement = matches!(
            key,
            "grid_row.start" | "grid_row.end" | "grid_column.start" | "grid_column.end"
        );
        match self {
            Self::Names(groups) => {
                matches!(
                    key,
                    "grid_template_column_names" | "grid_template_row_names"
                ) && (2..=257).contains(&groups.len())
                    && groups.iter().flatten().all(|n| !n.is_empty())
            }
            Self::Areas(rows, cols, areas) => {
                if key != "grid_template_areas"
                    || !(1..=256).contains(rows)
                    || !(1..=256).contains(cols)
                {
                    return false;
                }
                let mut names = std::collections::BTreeSet::new();
                let mut used = vec![false; usize::from(*rows) * usize::from(*cols)];
                for (name, [t, l, b, r]) in areas {
                    if name.is_empty()
                        || !names.insert(name)
                        || *t == 0
                        || *l == 0
                        || t >= b
                        || l >= r
                        || *b > *rows + 1
                        || *r > *cols + 1
                    {
                        return false;
                    }
                    for y in *t..*b {
                        for x in *l..*r {
                            let i = usize::from(y - 1) * usize::from(*cols) + usize::from(x - 1);
                            if std::mem::replace(&mut used[i], true) {
                                return false;
                            }
                        }
                    }
                }
                true
            }
            Self::Line(name, n) => placement && !name.is_empty() && (-32767..=32767).contains(n),
            Self::Span(name, n) => placement && !name.is_empty() && *n <= 32767,
        }
    }
}
pub type Layout = BTreeMap<String, LayoutValue>;
/// Relative geometry in the border box. Conic turns start on the positive x axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LayerField {
    Linear([f32; 2], [f32; 2]),
    Conic([f32; 2], f32),
    Radial([f32; 2], [f32; 2]),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerFill {
    pub field: LayerField,
    pub stops: Vec<(f32, u32)>,
}
impl LayerFill {
    pub fn valid(&self) -> bool {
        let finite = |point: [f32; 2]| point.into_iter().all(f32::is_finite);
        let geometry = match self.field {
            LayerField::Linear(a, b) => finite(a) && finite(b) && a != b,
            LayerField::Conic(center, turns) => finite(center) && turns.is_finite(),
            LayerField::Radial(center, radii) => {
                finite(center) && finite(radii) && radii.iter().all(|v| *v > 0.)
            }
        };
        geometry
            && (2..=256).contains(&self.stops.len())
            && self.stops.iter().all(|(pos, _)| (0.0..=1.).contains(pos))
            && self.stops.windows(2).all(|w| {
                w[0].0 < w[1].0
                    || (matches!(self.field, LayerField::Conic(..) | LayerField::Linear(..))
                        && w[0].0 == w[1].0)
            })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum LayerFilter {
    /// Signed offset, CSS standard deviation and packed RGBA.
    Shadow([f32; 2], f32, u32),
    Blur(f32),
    Matrix([f32; 20]),
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Composite {
    pub filters: Vec<LayerFilter>,
    pub backdrop: f32,
    pub blend: u8,
}
impl Composite {
    fn valid(&self) -> bool {
        self.blend <= 15
            && (0.0..=128.).contains(&self.backdrop)
            && self.filters.len() <= 16
            && self.filters.iter().all(|f| match f {
                LayerFilter::Shadow(offset, sigma, _) => {
                    offset.iter().all(|n| n.abs() <= 4096.) && (0.0..=64.).contains(sigma)
                }
                LayerFilter::Blur(v) => (0.0..=128.).contains(v),
                LayerFilter::Matrix(m) => m.iter().all(|x| x.is_finite()),
            })
    }
}

pub fn valid_clip_inset(sides: &[[f32; 2]; 4]) -> bool {
    sides
        .iter()
        .all(|[px, fraction]| px.is_finite() && fraction.is_finite() && fraction.abs() <= 4096.)
}

pub fn valid_clip_polygon(points: &[[f32; 2]]) -> bool {
    if !(3..=32).contains(&points.len())
        || !points
            .iter()
            .flatten()
            .all(|x| x.is_finite() && x.abs() <= 4096.)
    {
        return false;
    }
    let mut sign = 0.;
    for (i, &[x, y]) in points.iter().enumerate() {
        let [u, v] = points[(i + 1) % points.len()];
        if points[..i].contains(&[x, y]) {
            return false;
        }
        for &[a, b] in points {
            let cross = (u - x) * (b - y) - (v - y) * (a - x);
            if !cross.is_finite() {
                return false;
            }
            if cross != 0. {
                if sign != 0. && sign != cross.signum() {
                    return false;
                }
                sign = cross.signum();
            }
        }
    }
    sign != 0.
}
/// An inner painting edge for solid backgrounds. An absent value uses the border box.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BackgroundClip {
    Padding,
    Content,
}

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(Default))]
pub struct Effects {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_clip: Option<BackgroundClip>,
    #[serde(default)]
    pub clip_polygon: Vec<[f32; 2]>,
    #[serde(default)]
    pub empty_clip: bool,
    /// Top, right, bottom and left as [logical px, fraction of the local axis].
    #[serde(default)]
    pub clip_inset: Option<[[f32; 2]; 4]>,
    pub motion: Option<CssPlan>,
    pub overlay: Option<Stops>,
    pub mask: Option<[[f32; 2]; 4]>,
    pub opacity: Option<f32>,
    /// None is CSS auto. An explicit zero establishes a stacking context.
    pub z: Option<i32>,
    pub gradient: Option<Gradient>,
    pub layer_background: Option<LayerFill>,
    #[serde(default)]
    pub underlays: Vec<LayerFill>,
    #[serde(default)]
    pub composite: Composite,
    pub layer_mask: Option<LayerFill>,
    pub transform: Option<Transform>,
    pub opacity_ns: u64,
    pub transform_ns: u64,
    pub height_ns: u64,
    pub width_ns: u64,
    pub border_ns: u64,
    pub color_ns: u64,
    pub easing: [Option<[f32; 4]>; 7],
}
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(Default))]
pub struct Paint {
    #[serde(default)]
    pub important: Vec<String>,
    #[serde(default)]
    pub measures: Vec<(String, Vec<scalar::CssStep>)>,
    pub layout: Layout,
    pub effects: Effects,
    pub background: Option<u32>,
    pub propagate_body: bool,
    pub themed_button: bool,
    pub cursor: Option<String>,
    pub selectable: Option<bool>,
    pub overscroll: [u8; 2],
    pub visibility: Option<bool>,
    #[serde(default)]
    pub hide_scrollbars: bool,
    #[serde(default)]
    pub pointer_excluded: bool,
    #[serde(default)]
    pub range_vertical: bool,
    #[serde(default)]
    pub compositing_hint: bool,
    #[serde(default)]
    pub html_rtl: bool,
    #[serde(default)]
    pub scheme: Option<String>,
    #[serde(default)]
    pub relative_background: Option<String>,
    #[serde(default)]
    pub box_media: u8,
    #[serde(default)]
    pub editor_rows: Option<(u16, bool)>,
    #[serde(default)]
    /// UA border edges (low four bits), editor metrics (bit 4), explicit auto outline (bit 5).
    pub ua_inset: u8,
    #[serde(default)]
    pub input_columns: Option<u16>,
    #[serde(default)]
    pub underline_style: Option<(bool, Option<u32>)>,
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
    #[serde(default)]
    pub inline_direction: Option<bool>,
    #[serde(default)]
    pub inline_middle: bool,
    #[serde(default)]
    pub inline_text: bool,
    #[serde(default)]
    pub inline_bidi: u8,
    pub paragraph: Option<Paragraph>,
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

/// Read-only host projection. Source positions and text paths belong to the row,
/// while rows with identical behavior can use the same immutable payload.
pub type SharedView = View<SharedBindings>;
pub type SharedNode = Node<SharedBindings>;

pub struct SharedBindings {
    pub byte: usize,
    pub text: Option<String>,
    payload: std::sync::Arc<Bindings>,
}

impl std::ops::Deref for SharedBindings {
    type Target = Bindings;
    /// The shared payload excludes the source offset and text path. Read
    /// these from the row itself before dereferencing its bindings.
    fn deref(&self) -> &Self::Target {
        &self.payload
    }
}

impl AsRef<Bindings> for SharedBindings {
    fn as_ref(&self) -> &Bindings {
        self
    }
}

impl AsRef<Bindings> for Bindings {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl FontFile {
    // RVUI is a trusted build artifact. Source paths are compiler-manifest paths,
    // not user URLs. Provider URLs must already be canonical and policy-checked.
    fn valid(&self) -> bool {
        use ruvue_web::resource::{Resource, resolve_resource};

        let mut key = self.key.as_str();
        if let Some((version, id)) = key.split_once('\0') {
            if self.path.is_none() || version.parse::<u64>().is_err() {
                return false;
            }
            key = id;
        }
        if key.contains(':') {
            return self.path.is_none()
                && !self.copy
                && matches!(resolve_resource(key),Ok(Resource::External(url)) if url==key);
        }
        if key.contains(['\\', '?', '#']) || key.chars().any(char::is_control) {
            return false;
        }
        let relative = if key.starts_with("@assets/") || key.starts_with("./") {
            key
        } else {
            let Some((package, relative)) = key.split_once('/') else {
                return false;
            };
            let Some((name, version)) = package.split_once('@') else {
                return false;
            };
            if name.is_empty()
                || version.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || !version
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
            {
                return false;
            }
            relative
        };
        let asset = relative.starts_with("@assets/");
        let Some(tail) = relative
            .strip_prefix("@assets/")
            .or_else(|| relative.strip_prefix("./"))
        else {
            return false;
        };
        if tail.split('/').any(|s| matches!(s, "" | "." | ".."))
            || ![".ttf", ".otf"]
                .iter()
                .any(|ext| tail.to_ascii_lowercase().ends_with(ext))
        {
            return false;
        }
        match &self.path {
            None => asset && !self.copy,
            Some(path) => {
                let path = std::path::Path::new(path);
                (!self.copy || asset)
                    && path.is_absolute()
                    && !path
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir))
                    && path.ends_with(tail)
            }
        }
    }
}

impl<B: AsRef<Bindings>, P: std::borrow::Borrow<Paint>> View<B, P> {
    fn valid_font_row(&self, i: usize) -> bool {
        let node = &self.nodes[i];
        let b = node.bindings.as_ref();
        if b.fonts.is_empty() && b.font_masks.is_empty() {
            return true;
        }
        let faces = &self.nodes[0].bindings.as_ref().fonts;
        if faces.len() > 16 || i != 0 && !b.fonts.is_empty() {
            return false;
        }
        if i == 0
            && faces.iter().enumerate().any(|(idx, f)| {
                !ruvue_web::valid_font_family(&f.family)
                    || f.min == 0
                    || f.max > 1000
                    || f.min > f.max
                    || !(1..=8).contains(&f.files.len())
                    || !f.files.iter().all(FontFile::valid)
                    || faces[..idx].iter().any(|other| other.overlaps(f))
            })
        {
            return false;
        }
        b.font_masks.is_empty()
            || self
                .nodes
                .get(node.style_owner.unwrap_or(i))
                .is_some_and(|owner| {
                    b.font_masks.len() == owner.styles.len()
                        && b.font_masks
                            .iter()
                            .all(|mask| u32::from(*mask) >> faces.len() == 0)
                })
    }

    /// Check all indices used during template materialization before interning symbols.
    pub fn validate_tables(&self) -> Result<(), String> {
        if self.engine != "native" {
            return Err("RVUI requires native execution".into());
        }
        let mut bands = self.breakpoints.len() * 2 + 1;
        for axis in self.extra_axes.iter().chain([&self.resolution]) {
            if axis.len() > 32
                || axis.iter().any(|x| !x.is_finite() || *x < 0.)
                || axis.windows(2).any(|w| w[0] >= w[1])
            {
                return Err("invalid additional viewport breakpoints".into());
            }
            bands *= axis.len() * 2 + 1;
        }
        if bands > 512
            || self.breakpoints.len() > 32
            || self
                .breakpoints
                .iter()
                .any(|n| !(0.0..u32::MAX as f32).contains(n))
            || self.breakpoints.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("invalid viewport breakpoints".into());
        }
        if self.nodes.is_empty()
            || self.switches > 4
            || self.size.0 == 0
            || self.size.1 == 0
            || u64::from(self.size.0) * u64::from(self.size.1) > 32_000_000
        {
            return Err(error("invalid root"));
        }
        for style in &self.styles {
            let style = style.borrow();
            use scalar::{CSS_MEASURES, CssScalar, CssStep};
            if style.measures.len() > CSS_MEASURES.len() {
                return Err(error("too many CSS measure targets"));
            }
            for (i, (key, code)) in style.measures.iter().enumerate() {
                if !CSS_MEASURES.contains(&key.as_str())
                    || style.measures[..i].iter().any(|(other, _)| other == key)
                    || code.len() > 256
                    || code.iter().any(|op| match op {
                        CssStep::Literal(
                            CssScalar::Number(n) | CssScalar::Px(n) | CssScalar::Percent(n),
                        ) => !n.is_finite(),
                        CssStep::Literal(CssScalar::Invalid) => true,
                        _ => false,
                    })
                    || CssScalar::resolve(code, |_, _| CssScalar::Missing).is_none()
                {
                    return Err(error("invalid CSS measure program"));
                }
            }
            for (key, value) in &style.layout {
                if let LayoutValue::Grid(grid) = value
                    && !grid.valid(key)
                {
                    return Err(error("invalid grid metadata"));
                }
                if let LayoutValue::Comparison(op, terms) = value
                    && (*op > 2
                        || !(1..=64).contains(&terms.len())
                        || *op == 2 && terms.len() != 3
                        || terms.iter().any(|t| {
                            t.percent != 0. || ![t.px, t.vw, t.vh].into_iter().all(f32::is_finite)
                        }))
                {
                    return Err(error("invalid dimension comparison"));
                }
            }
        }
        for paint in &self.styles {
            let paint = paint.borrow();
            if paint.overscroll.iter().any(|&v| v > 2) {
                return Err("Invalid scroll policy".into());
            }
            let fx = &paint.effects;
            if (!fx.clip_polygon.is_empty()
                && (fx.empty_clip || !valid_clip_polygon(&fx.clip_polygon)))
                || fx.clip_inset.as_ref().is_some_and(|s| {
                    fx.empty_clip || !fx.clip_polygon.is_empty() || !valid_clip_inset(s)
                })
                || fx.underlays.len() > 14
                || (!fx.underlays.is_empty() && fx.layer_background.is_none())
                || !fx.composite.valid()
                || fx.layer_background.is_some() && (fx.gradient.is_some() || fx.overlay.is_some())
                || fx.layer_mask.is_some() && fx.mask.is_some()
                || fx
                    .layer_background
                    .iter()
                    .chain(&fx.underlays)
                    .chain(&fx.layer_mask)
                    .any(|fill| !fill.valid())
            {
                return Err(error("invalid CSS paint layer"));
            }
        }
        for (i, node) in self.nodes.iter().enumerate() {
            if !self.valid_font_row(i) {
                return Err(error("invalid font sources or variant masks"));
            }
            // Query metadata is independent of style pooling. A conditional
            // class refers to exactly one global switch or local field.
            if node.classes.len() > 19
                || node.query_classes.iter().any(|(name, global, local)| {
                    name.is_empty()
                        || name.bytes().any(|c| c.is_ascii_whitespace())
                        || (*global != 0
                            && (*local != 0
                                || !global.is_power_of_two()
                                || *global >= 1 << self.switches))
                        || (*local != 0
                            && (!local.is_power_of_two()
                                || *local < 1 << 13
                                || *local > u32::MAX as usize
                                || *local & node.mask != 0
                                || local.trailing_zeros() as usize - 13 >= node.classes.len()))
                })
            {
                return Err(error("invalid query class binding"));
            }
            let bindings = node.bindings.as_ref();
            if let Some([mode, target, action]) = &bindings.popover
                && (!matches!(mode.as_str(), "" | "manual" | "auto" | "hint")
                    || !matches!(action.as_str(), "show" | "hide" | "toggle")
                    || mode.is_empty() && target.is_empty()
                    || target.chars().any(char::is_whitespace)
                    || !target.is_empty() && node.tag != "button"
                    || bindings.popup.is_some()
                    || node.parent.is_none())
            {
                return Err(error("invalid HTML popover binding"));
            }
            if let Some((bound, field)) = &bindings.popup_gap_field
                && (!bound
                    || field.is_empty()
                    || bindings.popup_gap.is_some()
                    || !matches!(bindings.popup, Some((_, _, _, true))))
            {
                return Err(error("invalid overlay gap binding"));
            }
            if bindings.dismiss_within && bindings.dismiss_clear {
                return Err(error("conflicting backdrop focus policies"));
            }
            if bindings.tab_origin_end
                && !matches!(
                    bindings.popup,
                    Some((_, _, _, false)) if bindings.viewport_modal
                )
                && !(matches!(bindings.popup, Some((_, _, _, true)))
                    && bindings.manual_overlay
                    && bindings.overlay_trap_focus)
            {
                return Err(error(
                    "tab-origin=end requires a viewport modal or a manual focus trap",
                ));
            }
            if bindings.skip_restore
                && (!bindings.viewport_modal || !matches!(bindings.popup, Some((_, _, _, false))))
            {
                return Err(error("restore-focus requires a viewport modal dialog"));
            }
            if (bindings.overlay_trap_focus || bindings.overlay_tab_anchor)
                && !bindings.manual_overlay
            {
                return Err(error("anchor tab order requires manual popover"));
            }
            if bindings
                .popup_cross_offset
                .as_ref()
                .is_some_and(|(bound, value)| {
                    !matches!(bindings.popup, Some((_, _, _, true)))
                        || value.is_empty()
                        || !bound
                            && !value
                                .trim()
                                .strip_suffix("px")
                                .and_then(|s| s.parse::<f32>().ok())
                                .is_some_and(f32::is_finite)
                })
            {
                return Err(error("invalid overlay cross offset"));
            }
            if bindings.overlay_pixel_snap && !matches!(bindings.popup, Some((_, _, _, true))) {
                return Err(error("pixel snapping requires an anchored popover"));
            }
            if bindings.manual_overlay
                && (bindings.hint || !matches!(bindings.popup, Some((_, _, _, true))))
            {
                return Err(error("invalid manual overlay"));
            }
            // Ten predicate bits. Each filtered rank can carry up to 64 alternatives.
            if node.relations.len() > 10 * 66
                || node.relations.iter().any(|&[bit, kind, checked, classes]| {
                    !bit.is_power_of_two()
                        || bit & (1023 << 21) == 0
                        || match kind {
                            // State polarities 0..17, :empty 18..19, reserved 20,
                            // constraint states 21..28 and email metadata 29.
                            0..=4 | 15..=17 => {
                                checked & !(((1 << 20) - 1) | (0x1ff << 21)) != 0
                                    || (checked & (1 << 29) != 0 && checked & (0xff << 21) == 0)
                                    || classes & !((255 << 13) | 255) != 0
                            }
                            5..=8 | 12..=14 | 18..=21 | 24..=27 => {
                                checked > u32::MAX as usize || classes > u32::MAX as usize
                            }
                            // A path link requires a lower-numbered suffix predicate.
                            30 => {
                                !checked.is_power_of_two()
                                    || checked < (1 << 21)
                                    || checked >= bit
                                    || classes != 0
                            }
                            9..=11 | 22..=23 | 28..=29 => checked != 0 || classes != 0,
                            _ => true,
                        }
                })
            {
                return Err(error("invalid relative selector"));
            }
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
            for &style in &node.styles {
                for (_, code) in &self.styles[style].borrow().measures {
                    for op in code {
                        if let scalar::CssStep::Read(depth, slot) = *op {
                            let mut source = node;
                            for _ in 0..depth {
                                source = &self.nodes[source
                                    .parent
                                    .ok_or_else(|| error("invalid CSS measure scope"))?];
                            }
                            if !source
                                .bindings
                                .as_ref()
                                .inline
                                .get(slot)
                                .is_some_and(|(key, _)| key.starts_with("--") && key.len() > 2)
                            {
                                return Err(error("invalid CSS measure slot"));
                            }
                        }
                    }
                }
            }
            if !node.text_case.is_empty()
                && (node.text_case.len() != self.nodes[node.style_owner.unwrap_or(i)].styles.len()
                    || node.text_case.iter().any(|&v| v > 7))
            {
                return Err(error("invalid text transform table"));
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
