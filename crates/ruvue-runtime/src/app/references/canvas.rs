use super::*;
pub struct CanvasRenderingContext2D(WebElement);
impl WebElement {
    pub fn get_context_2d(&self) -> Option<CanvasRenderingContext2D> {
        self.test(WebOp::Context(None))
            .then(|| CanvasRenderingContext2D(self.clone()))
    }
}
impl CanvasRenderingContext2D {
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
        d.len() <= 1024 && self.send(Paint::SetLineDash(d.to_vec()))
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
