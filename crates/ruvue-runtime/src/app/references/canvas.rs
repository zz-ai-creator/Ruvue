use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TextBaseline {
    Top,
    Middle,
    Alphabetic,
    Bottom,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GradientShape {
    Linear([f32; 2], [f32; 2]),
    Radial([f32; 2], f32, [f32; 2], f32),
    Conic(f32, [f32; 2]),
}
#[derive(Clone)]
pub struct CanvasGradient {
    target: WebElement,
    id: u32,
}
impl CanvasGradient {
    pub fn add_color_stop(&self, offset: f32, rgba: [u8; 4]) -> bool {
        self.target.test(WebOp::ColorStop(self.id, offset, rgba))
    }
}
pub enum CanvasStyle {
    Color(String),
    Gradient(CanvasGradient),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ImageFormat {
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/webp")]
    WebP,
}
impl ImageFormat {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
        }
    }
}
#[derive(Debug, Serialize)]
pub struct CanvasBlob {
    pub format: ImageFormat,
    #[serde(serialize_with = "blob_hex::serialize")]
    pub data: Vec<u8>,
}
impl CanvasBlob {
    pub fn data_url(&self) -> String {
        // Write the padded, standard alphabet directly into the final URL.
        // No second image-sized encoded string is needed.
        const DIGITS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mime = self.format.mime();
        let mut url = String::with_capacity(13 + mime.len() + self.data.len().div_ceil(3) * 4);
        url.push_str("data:");
        url.push_str(mime);
        url.push_str(";base64,");
        for chunk in self.data.chunks(3) {
            let a = chunk[0];
            let b = chunk.get(1).copied().unwrap_or(0);
            let c = chunk.get(2).copied().unwrap_or(0);
            let digit = |n: u8| char::from(DIGITS[usize::from(n & 63)]);
            url.push(digit(a >> 2));
            url.push(digit((a << 4) | (b >> 4)));
            url.push(if chunk.len() > 1 {
                digit((b << 2) | (c >> 6))
            } else {
                '='
            });
            url.push(if chunk.len() > 2 { digit(c) } else { '=' });
        }
        url
    }
}
impl WebElement {
    pub fn to_blob(&self, format: ImageFormat, quality: Option<f32>) -> Option<CanvasBlob> {
        if let WebValue::Blob(blob) = self.call(WebOp::ExportCanvas(format, quality, false)) {
            Some(blob)
        } else {
            None
        }
    }
    pub fn to_data_url(&self, format: ImageFormat, quality: Option<f32>) -> Option<String> {
        self.to_blob(format, quality).map(|blob| blob.data_url())
    }
}
/// The supported shorthand is an optional numeric weight, px size and family list.
#[doc(hidden)]
pub fn parse_canvas_font(css: &str) -> Option<(u16, f32, Vec<String>)> {
    if css.len() > 1024 {
        return None;
    }
    let (head, tail) = css.trim().split_once(char::is_whitespace)?;
    let (weight, size, families) = if head.ends_with("px") {
        (400, head, tail)
    } else {
        let weight = match head {
            "normal" => 400,
            "bold" => 700,
            _ => head.parse().ok()?,
        };
        let (size, families) = tail.trim().split_once(char::is_whitespace)?;
        (weight, size, families)
    };
    let size = size.strip_suffix("px")?.parse::<f32>().ok()?;
    if !(1..=1000).contains(&weight) || !(size > 0. && size <= 65536.) {
        return None;
    }
    let families: Vec<_> = families
        .split(',')
        .map(|s| s.trim().trim_matches(['"', '\'']).to_owned())
        .collect();
    if families.len() > 16
        || families
            .iter()
            .any(|s| s.is_empty() || !s.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)))
    {
        return None;
    }
    Some((weight, size, families))
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LineCap {
    Butt,
    Round,
    Square,
}
#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}
#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CompositeOperation {
    SourceOver,
    Multiply,
    Screen,
    Darken,
    Lighten,
    Difference,
    Exclusion,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum FillRule {
    Nonzero,
    EvenOdd,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMetrics {
    pub width: f32,
    pub font_bounding_box_ascent: f32,
    pub font_bounding_box_descent: f32,
    pub actual_bounding_box_left: f32,
    pub actual_bounding_box_right: f32,
    pub actual_bounding_box_ascent: f32,
    pub actual_bounding_box_descent: f32,
}
/// Straight RGBA8. The binary bridge owns each upload snapshot and each readback.
#[derive(Debug)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}
impl ImageData {
    pub fn byte_len([w, h]: [u32; 2]) -> Option<usize> {
        let n = u64::from(w) * u64::from(h);
        (1..=WebChanges::MAX_PIXELS)
            .contains(&n)
            .then(|| n as usize * 4)
    }
    pub fn new(size: [u32; 2]) -> Option<Self> {
        Some(Self {
            width: size[0],
            height: size[1],
            data: vec![0; Self::byte_len(size)?],
        })
    }
    pub fn valid(&self) -> bool {
        Self::byte_len([self.width, self.height]) == Some(self.data.len())
    }
}
mod blob_hex {
    use serde::Serializer;
    const HEX: &[u8] = b"0123456789abcdef";
    pub fn serialize<S: Serializer>(data: &[u8], s: S) -> Result<S::Ok, S::Error> {
        let mut hex = String::with_capacity(data.len() * 2);
        for &b in data {
            hex.push(HEX[(b >> 4) as usize] as char);
            hex.push(HEX[(b & 15) as usize] as char)
        }
        s.serialize_str(&hex)
    }
}

/// Numeric commands and ImageData. Only owned Rust values cross the worker boundary.
/// Trial revisions cannot read or mutate the live canvas.
#[doc(hidden)]
pub struct CanvasPort {
    pub(crate) host: Host,
    pub(crate) trial: std::rc::Rc<std::cell::Cell<bool>>,
}

impl CanvasPort {
    /// Read only primitive numbers. Never retain VM views across a UI request.
    pub fn paint(&self, token: &str, len: usize, read: impl FnMut(usize) -> Option<f64>) -> bool {
        if self.trial.get() {
            return false;
        }
        let Ok(target) = token.parse::<u64>() else {
            return false;
        };
        if target == 0 {
            return false;
        }
        let Some(op) = decode_paint(len, read) else {
            return false;
        };
        matches!(self.host.invoke(target, op), WebValue::Bool(true))
    }

    pub fn transfer(
        &self,
        token: &str,
        args: [f64; 4],
        upload: bool,
        snapshot: impl FnOnce(usize) -> Option<Vec<u8>>,
    ) -> Option<Vec<u8>> {
        if self.trial.get() || args.iter().any(|&n| n != f64::from(n as i32)) {
            return None;
        }
        let target = token.parse::<u64>().ok()?;
        if target == 0 {
            return None;
        }
        let [x, y, w, h] = args.map(|v| v as i32);
        let size = [u32::try_from(w).ok()?, u32::try_from(h).ok()?];
        let len = ImageData::byte_len(size)?;
        let op = if upload {
            let data = snapshot(len)?;
            if data.len() != len {
                return None;
            }
            WebOp::PutImageData(
                ImageData {
                    width: size[0],
                    height: size[1],
                    data,
                },
                [x, y],
            )
        } else {
            WebOp::GetImageData([x, y], size)
        };
        match self.host.invoke(target, op) {
            WebValue::Bool(true) if upload => Some(Vec::new()),
            WebValue::Pixels(image)
                if !upload && [image.width, image.height] == size && image.valid() =>
            {
                Some(image.data)
            }
            _ => None,
        }
    }
}

pub struct CanvasRenderingContext2D(WebElement);

/// Reusable window-local path. Geometry stays in the Ruvis path builder.
pub struct Path2D {
    host: Host,
    id: u32,
}
impl WebWindow {
    pub fn new_path_2d(&self) -> Option<Path2D> {
        let WebValue::Number(id) = self.0.invoke(0, WebOp::NewPath) else {
            return None;
        };
        Some(Path2D {
            host: self.0.clone(),
            id: id as u32,
        })
    }
}
impl Drop for Path2D {
    fn drop(&mut self) {
        self.host.release(0, WebOp::DropPath(self.id))
    }
}
impl Path2D {
    fn send(&self, p: Paint) -> bool {
        matches!(
            self.host.invoke(0, WebOp::PathCommand(self.id, p)),
            WebValue::Bool(true)
        )
    }
    pub fn rect(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.send(Paint::Rect([x, y, width, height]))
    }
    pub fn move_to(&self, x: f32, y: f32) -> bool {
        self.send(Paint::Move([x, y]))
    }
    pub fn line_to(&self, x: f32, y: f32) -> bool {
        self.send(Paint::Line([x, y]))
    }
    pub fn close_path(&self) -> bool {
        self.send(Paint::Close)
    }
    pub fn quadratic_curve_to(&self, c: [f32; 2], end: [f32; 2]) -> bool {
        self.send(Paint::Quadratic(c, end))
    }
    pub fn bezier_curve_to(&self, c: [f32; 2], d: [f32; 2], end: [f32; 2]) -> bool {
        self.send(Paint::Cubic(c, d, end))
    }
}
impl CanvasRenderingContext2D {
    fn paint_path(&self, p: &Path2D, paint: Paint) -> bool {
        Arc::ptr_eq(&self.0.host.0, &p.host.0) && self.0.test(WebOp::PaintPath(p.id, paint))
    }
    pub fn fill_path(&self, p: &Path2D, rule: FillRule) -> bool {
        self.paint_path(
            p,
            match rule {
                FillRule::Nonzero => Paint::Fill,
                FillRule::EvenOdd => Paint::FillEvenOdd,
            },
        )
    }
    pub fn stroke_path(&self, p: &Path2D) -> bool {
        self.paint_path(p, Paint::Stroke)
    }
    pub fn clip_path(&self, p: &Path2D, rule: FillRule) -> bool {
        self.paint_path(
            p,
            match rule {
                FillRule::Nonzero => Paint::Clip,
                FillRule::EvenOdd => Paint::ClipEvenOdd,
            },
        )
    }
}

impl WebElement {
    pub fn get_context_2d(&self) -> Option<CanvasRenderingContext2D> {
        self.test(WebOp::Context(None))
            .then(|| CanvasRenderingContext2D(self.clone()))
    }
}
impl CanvasRenderingContext2D {
    pub fn line_cap(&self) -> Option<LineCap> {
        if let WebValue::LineCap(v) = self.0.call(WebOp::LineCap) {
            Some(v)
        } else {
            None
        }
    }
    pub fn set_line_cap(&self, v: LineCap) -> bool {
        self.0.test(WebOp::SetLineCap(v))
    }
    pub fn line_join(&self) -> Option<LineJoin> {
        if let WebValue::LineJoin(v) = self.0.call(WebOp::LineJoin) {
            Some(v)
        } else {
            None
        }
    }
    pub fn set_line_join(&self, v: LineJoin) -> bool {
        self.0.test(WebOp::SetLineJoin(v))
    }
    pub fn global_composite_operation(&self) -> Option<CompositeOperation> {
        if let WebValue::CompositeOperation(v) = self.0.call(WebOp::GlobalCompositeOperation) {
            Some(v)
        } else {
            None
        }
    }
    pub fn set_global_composite_operation(&self, v: CompositeOperation) -> bool {
        self.0.test(WebOp::SetGlobalCompositeOperation(v))
    }
    pub fn image_smoothing_enabled(&self) -> Option<bool> {
        if let WebValue::Bool(v) = self.0.call(WebOp::ImageSmoothingEnabled) {
            Some(v)
        } else {
            None
        }
    }
    pub fn set_image_smoothing_enabled(&self, v: bool) -> bool {
        self.0.test(WebOp::SetImageSmoothingEnabled(v))
    }
    pub fn miter_limit(&self) -> Option<f32> {
        if let WebValue::Number(v) = self.0.call(WebOp::MiterLimit) {
            Some(v as f32)
        } else {
            None
        }
    }
    pub fn set_miter_limit(&self, v: f32) -> bool {
        self.0.test(WebOp::SetMiterLimit(v))
    }
    pub fn shadow_blur(&self) -> Option<f32> {
        if let WebValue::Number(v) = self.0.call(WebOp::ShadowBlur) {
            Some(v as f32)
        } else {
            None
        }
    }
    pub fn set_shadow_blur(&self, v: f32) -> bool {
        self.0.test(WebOp::SetShadowBlur(v))
    }
    pub fn shadow_offset_x(&self) -> Option<f32> {
        if let WebValue::Number(v) = self.0.call(WebOp::ShadowOffsetX) {
            Some(v as f32)
        } else {
            None
        }
    }
    pub fn set_shadow_offset_x(&self, v: f32) -> bool {
        self.0.test(WebOp::SetShadowOffsetX(v))
    }
    pub fn shadow_offset_y(&self) -> Option<f32> {
        if let WebValue::Number(v) = self.0.call(WebOp::ShadowOffsetY) {
            Some(v as f32)
        } else {
            None
        }
    }
    pub fn set_shadow_offset_y(&self, v: f32) -> bool {
        self.0.test(WebOp::SetShadowOffsetY(v))
    }
    pub fn shadow_color(&self) -> Option<[u8; 4]> {
        if let WebValue::ShadowColor(v) = self.0.call(WebOp::ShadowColor) {
            Some(v)
        } else {
            None
        }
    }
    pub fn set_shadow_color(&self, v: [u8; 4]) -> bool {
        self.0.test(WebOp::SetShadowColor(v))
    }
    pub fn get_transform(&self) -> Option<DomMatrix> {
        if let WebValue::Matrix(m) = self.0.call(WebOp::GetTransform) {
            Some(DomMatrix::new(m.map(f64::from)))
        } else {
            None
        }
    }
    pub fn measure_text(&self, text: &str) -> Option<TextMetrics> {
        if text.len() > 65536 {
            return None;
        }
        if let WebValue::Metrics(m) = self.0.call(WebOp::MeasureText(text.into())) {
            Some(m)
        } else {
            None
        }
    }
    pub fn is_point_in_path(&self, point: [f32; 2], even_odd: bool) -> bool {
        self.0.test(WebOp::IsPointInPath(point, even_odd))
    }
    pub fn is_point_in_stroke(&self, point: [f32; 2]) -> bool {
        self.0.test(WebOp::IsPointInStroke(point))
    }
    pub fn line_dash_offset(&self) -> Option<f32> {
        if let WebValue::Number(n) = self.0.call(WebOp::LineDashOffset) {
            Some(n as f32)
        } else {
            None
        }
    }
    pub fn set_line_dash_offset(&self, offset: f32) -> bool {
        self.0.test(WebOp::SetLineDashOffset(offset))
    }
    pub fn get_line_dash(&self) -> Option<Vec<f32>> {
        if let WebValue::Dash(v) = self.0.call(WebOp::GetLineDash) {
            Some(v)
        } else {
            None
        }
    }
    pub fn create_image_data(&self, size: [u32; 2]) -> Option<ImageData> {
        ImageData::new(size)
    }
    pub fn get_image_data(&self, at: [i32; 2], size: [u32; 2]) -> Option<ImageData> {
        ImageData::byte_len(size)?;
        if let WebValue::Pixels(data) = self.0.call(WebOp::GetImageData(at, size)) {
            Some(data)
        } else {
            None
        }
    }
    pub fn put_image_data(&self, data: ImageData, at: [i32; 2]) -> bool {
        data.valid() && self.0.test(WebOp::PutImageData(data, at))
    }
    /// Source is a mounted 2D canvas in this window.
    pub fn draw_image(
        &self,
        source: &WebElement,
        crop: Option<[f32; 4]>,
        at: [f32; 2],
        size: Option<[f32; 2]>,
    ) -> bool {
        Arc::ptr_eq(&self.0.host.0, &source.host.0)
            && self
                .0
                .test(WebOp::DrawImage(source.instance, crop, at, size))
    }
    pub fn text_align(&self) -> Option<TextAlign> {
        if let WebValue::Align(v) = self.0.call(WebOp::TextAlign) {
            Some(v)
        } else {
            None
        }
    }
    pub fn set_text_align(&self, v: TextAlign) -> bool {
        self.0.test(WebOp::SetTextAlign(v))
    }
    pub fn text_baseline(&self) -> Option<TextBaseline> {
        if let WebValue::Baseline(v) = self.0.call(WebOp::TextBaseline) {
            Some(v)
        } else {
            None
        }
    }
    pub fn set_text_baseline(&self, v: TextBaseline) -> bool {
        self.0.test(WebOp::SetTextBaseline(v))
    }
    pub fn font(&self) -> Option<String> {
        self.0.string(WebOp::Font)
    }
    pub fn set_font(&self, value: &str) -> bool {
        self.0.test(WebOp::SetFont(value.into()))
    }
    fn gradient(&self, shape: GradientShape) -> Option<CanvasGradient> {
        if let WebValue::Gradient(id) = self.0.call(WebOp::CreateGradient(shape)) {
            Some(CanvasGradient {
                target: self.0.clone(),
                id,
            })
        } else {
            None
        }
    }
    pub fn create_linear_gradient(&self, start: [f32; 2], end: [f32; 2]) -> Option<CanvasGradient> {
        self.gradient(GradientShape::Linear(start, end))
    }
    pub fn create_radial_gradient(
        &self,
        a: [f32; 2],
        r: f32,
        b: [f32; 2],
        s: f32,
    ) -> Option<CanvasGradient> {
        self.gradient(GradientShape::Radial(a, r, b, s))
    }
    pub fn create_conic_gradient(&self, radians: f32, center: [f32; 2]) -> Option<CanvasGradient> {
        self.gradient(GradientShape::Conic(radians, center))
    }
    fn style(&self, op: WebOp) -> Option<CanvasStyle> {
        match self.0.call(op) {
            WebValue::Text(s) => Some(CanvasStyle::Color(s)),
            WebValue::Gradient(id) => Some(CanvasStyle::Gradient(CanvasGradient {
                target: self.0.clone(),
                id,
            })),
            _ => None,
        }
    }
    pub fn fill_style(&self) -> Option<CanvasStyle> {
        self.style(WebOp::FillStyle)
    }
    pub fn stroke_style(&self) -> Option<CanvasStyle> {
        self.style(WebOp::StrokeStyle)
    }
    pub fn set_fill_gradient(&self, g: &CanvasGradient) -> bool {
        self.0.is_same_node(&g.target) && self.0.test(WebOp::SetGradient(g.id, false))
    }
    pub fn set_stroke_gradient(&self, g: &CanvasGradient) -> bool {
        self.0.is_same_node(&g.target) && self.0.test(WebOp::SetGradient(g.id, true))
    }
    pub fn set_stroke_style(&self, [r, g, b]: [u8; 3]) -> bool {
        self.send(Paint::StrokeColor([r, g, b, 255]))
    }
    pub fn line_width(&self) -> Option<f32> {
        if let WebValue::Number(n) = self.0.call(WebOp::LineWidth) {
            Some(n as f32)
        } else {
            None
        }
    }
    pub fn global_alpha(&self) -> Option<f32> {
        if let WebValue::Number(n) = self.0.call(WebOp::GlobalAlpha) {
            Some(n as f32)
        } else {
            None
        }
    }
    pub fn set_line_width(&self, width: f32) -> bool {
        self.send(Paint::LineWidth(width))
    }
    pub fn set_global_alpha(&self, a: f32) -> bool {
        self.send(Paint::Alpha(a))
    }
    pub fn reset(&self) -> bool {
        self.send(Paint::Reset)
    }
    pub fn reset_transform(&self) -> bool {
        self.send(Paint::ResetTransform)
    }
    pub fn set_transform(&self, matrix: DomMatrix) -> bool {
        let DomMatrix { a, b, c, d, e, f } = matrix;
        let m = [a, b, c, d, e, f].map(|n| n as f32);
        m.iter().all(|v| v.is_finite()) && self.send(Paint::SetTransform(m))
    }
    pub fn transform(&self, m: [f32; 6]) -> bool {
        m.iter().all(|v| v.is_finite()) && self.send(Paint::Transform(m))
    }
    pub fn set_line_dash(&self, d: &[f32]) -> bool {
        d.len() <= WebChanges::MAX_DASH && self.send(Paint::SetLineDash(d.to_vec()))
    }
    pub fn arc_to(&self, p: [f32; 2], q: [f32; 2], radius: f32) -> bool {
        self.send(Paint::ArcTo(p, q, radius))
    }
    pub fn ellipse(
        &self,
        center: [f32; 2],
        radii: [f32; 2],
        rotation: f32,
        start: f32,
        end: f32,
        ccw: bool,
    ) -> bool {
        self.send(Paint::Ellipse(center, radii, rotation, start, end, ccw))
    }
    pub fn round_rect(&self, rect: [f32; 4], radii: [f32; 4]) -> bool {
        self.send(Paint::RoundRect(rect, radii))
    }
    pub fn arc(&self, center: [f32; 2], radius: f32, start: f32, end: f32, ccw: bool) -> bool {
        self.send(Paint::Arc(center, radius, start, end, ccw))
    }
    pub fn quadratic_curve_to(&self, control: [f32; 2], end: [f32; 2]) -> bool {
        self.send(Paint::Quadratic(control, end))
    }
    pub fn bezier_curve_to(&self, a: [f32; 2], b: [f32; 2], end: [f32; 2]) -> bool {
        self.send(Paint::Cubic(a, b, end))
    }
    pub fn fill_text(&self, text: String, at: [f32; 2]) -> bool {
        self.send(Paint::FillText(text, at))
    }
    pub fn stroke_text(&self, text: String, at: [f32; 2]) -> bool {
        self.send(Paint::StrokeText(text, at))
    }
    fn send(&self, p: Paint) -> bool {
        self.0.test(WebOp::Context(Some(p)))
    }
    pub fn set_fill_style(&self, [r, g, b]: [u8; 3]) -> bool {
        self.send(Paint::FillColor([r, g, b, 255]))
    }
    pub fn save(&self) -> bool {
        self.send(Paint::Save)
    }
    pub fn restore(&self) -> bool {
        self.send(Paint::Restore)
    }
    pub fn begin_path(&self) -> bool {
        self.send(Paint::Begin)
    }
    pub fn close_path(&self) -> bool {
        self.send(Paint::Close)
    }
    pub fn fill_with_rule(&self, rule: FillRule) -> bool {
        self.send(match rule {
            FillRule::Nonzero => Paint::Fill,
            FillRule::EvenOdd => Paint::FillEvenOdd,
        })
    }
    pub fn clip_with_rule(&self, rule: FillRule) -> bool {
        self.send(match rule {
            FillRule::Nonzero => Paint::Clip,
            FillRule::EvenOdd => Paint::ClipEvenOdd,
        })
    }
    pub fn fill(&self) -> bool {
        self.send(Paint::Fill)
    }
    pub fn stroke(&self) -> bool {
        self.send(Paint::Stroke)
    }
    pub fn clip(&self) -> bool {
        self.send(Paint::Clip)
    }
    pub fn fill_rect(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.send(Paint::FillRect([x, y, width, height]))
    }
    pub fn stroke_rect(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.send(Paint::StrokeRect([x, y, width, height]))
    }
    pub fn clear_rect(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.send(Paint::ClearRect([x, y, width, height]))
    }
    pub fn rect(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.send(Paint::Rect([x, y, width, height]))
    }
    pub fn move_to(&self, x: f32, y: f32) -> bool {
        self.send(Paint::Move([x, y]))
    }
    pub fn line_to(&self, x: f32, y: f32) -> bool {
        self.send(Paint::Line([x, y]))
    }
    pub fn translate(&self, x: f32, y: f32) -> bool {
        self.send(Paint::Translate([x, y]))
    }
    pub fn scale(&self, x: f32, y: f32) -> bool {
        self.send(Paint::Scale([x, y]))
    }
    pub fn rotate(&self, radians: f32) -> bool {
        self.send(Paint::Rotate(radians))
    }
}

#[cfg(test)]
mod data_url_tests {
    use super::*;

    #[test]
    fn image_bytes_use_standard_padded_base64() {
        for (data, encoded) in [
            (b"".as_slice(), ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"fooba", "Zm9vYmE="),
            (b"foobar", "Zm9vYmFy"),
            (&[251, 255, 255, 0], "+///AA=="),
        ] {
            for (format, mime) in [
                (ImageFormat::Png, "image/png"),
                (ImageFormat::Jpeg, "image/jpeg"),
                (ImageFormat::WebP, "image/webp"),
            ] {
                let blob = CanvasBlob {
                    format,
                    data: data.to_vec(),
                };
                assert_eq!(blob.data_url(), format!("data:{mime};base64,{encoded}"));
            }
        }
    }
}
