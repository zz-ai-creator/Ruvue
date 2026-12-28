// Shared by the CSS compiler and the generated native host. The latter
// receives typed Rust literals or a deserialized development view.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CssTiming {
    pub duration: u64,
    pub delay: i64,
    pub easing: Option<[f32; 4]>,
    pub iterations: Option<f64>,
    pub direction: String,
    pub fill: String,
    pub paused: bool,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CssPath {
    pub start: [f32; 2],
    pub cubics: Vec<[f32; 6]>,
    pub closed: bool,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CssOp {
    Translate([[f32; 2]; 2]),
    Rotate(f32),
    Scale([f32; 2]),
    Matrix([f32; 6]),
    /// Per axis: logical pixels, box fraction, viewport width and height fractions.
    ViewportTranslate([[f32; 4]; 2]),
    /// As above, with a zero Z length and an explicit three-dimensional function.
    Translate3d([[f32; 4]; 2]),
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CssValue {
    Scalar(f32),
    Pair([f32; 2]),
    Position([[f32; 2]; 2]),
    Transform(Vec<CssOp>),
    Ink(u32),
    Gradient([f32; 2], [f32; 2], [(f32, u32); 3]),
    BorderColors([u32; 4]),
    Shadows(Vec<([f32; 4], u32)>),
    Length([f32; 2]),
    Path(Vec<CssPath>, u32),
    Travel(CssPath, f32, bool),
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CssKey {
    pub offset: f64,
    pub value: Option<CssValue>,
    pub easing: Option<[f32; 4]>,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CssPlayer {
    pub timing: CssTiming,
    pub tracks: Vec<(String, Vec<CssKey>)>,
}
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CssPlan {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starting: Vec<(String, CssValue)>,
    pub animations: Vec<CssPlayer>,
    pub transitions: Vec<CssTiming>,
    pub base: Vec<(String, CssValue)>,
}
