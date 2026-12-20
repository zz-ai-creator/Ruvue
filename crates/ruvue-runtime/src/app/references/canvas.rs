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
