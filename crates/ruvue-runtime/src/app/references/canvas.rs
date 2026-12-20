use super::*;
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
}
/// Straight RGBA8. The script bridge uses a packed string, never a JSON number array.
#[derive(Debug, Serialize, Deserialize)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    #[serde(with = "rgba")]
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
mod rgba {
    use serde::{Deserialize, Deserializer, Serializer};
    const HEX: &[u8] = b"0123456789abcdef";
    pub fn serialize<S: Serializer>(data: &[u8], s: S) -> Result<S::Ok, S::Error> {
        let mut hex = String::with_capacity(data.len() * 2);
        for &b in data {
            hex.push(HEX[(b >> 4) as usize] as char);
            hex.push(HEX[(b & 15) as usize] as char)
        }
        s.serialize_str(&hex)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(d)?;
        if text.len() > 2097152 || !text.len().is_multiple_of(2) || !text.is_ascii() {
            return Err(serde::de::Error::custom("Invalid RGBA length"));
        }
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(serde::de::Error::custom))
            .collect()
    }
}
pub struct CanvasRenderingContext2D(WebElement);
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
    pub fn fill_style(&self) -> Option<String> {
        if let WebValue::Text(s) = self.0.call(WebOp::FillStyle) {
            Some(s)
        } else {
            None
        }
    }
    pub fn stroke_style(&self) -> Option<String> {
        self.0.string(WebOp::StrokeStyle)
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
    pub fn set_transform(&self, m: [f32; 6]) -> bool {
        self.send(Paint::SetTransform(m))
    }
    pub fn transform(&self, m: [f32; 6]) -> bool {
        self.send(Paint::Transform(m))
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
