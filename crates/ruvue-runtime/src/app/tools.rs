//! Portable requests. UI resources and native clock ids stay with the window.
use serde::{Deserialize, Serialize};
#[doc(hidden)]
pub use serde_json::{Value as Data, json as payload};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Listener {
    Shortcut(Chord),
    ClearShortcuts,
    Unlisten(String),
    Gesture,
    Contact,
    Touch(f64, u32),
    DragSource(Option<String>),
    Drop(bool),
    Events,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Chord {
    pub key: String,
    pub physical: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    pub repeat: bool,
}
impl Listener {
    pub(super) fn valid(&self) -> bool {
        match self {
            Self::Shortcut(c) => !c.key.is_empty() && c.key.len() <= 128,
            Self::Touch(s, ms) => s.is_finite() && *s >= 0. && *ms > 0,
            Self::Unlisten(t) => t.parse::<u64>().is_ok_and(|n| n != 0),
            Self::DragSource(Some(s)) => s.len() <= 65536,
            _ => true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Paint {
    Save,
    Restore,
    Translate([f32; 2]),
    Scale([f32; 2]),
    Rotate(f32),
    Alpha(f32),
    FillColor([u8; 4]),
    StrokeColor([u8; 4]),
    LineWidth(f32),
    FillRect([f32; 4]),
    StrokeRect([f32; 4]),
    ClearRect([f32; 4]),
    Begin,
    Close,
    Move([f32; 2]),
    Line([f32; 2]),
    Rect([f32; 4]),
    Reset,
    ResetTransform,
    SetTransform([f32; 6]),
    Transform([f32; 6]),
    SetLineDash(Vec<f32>),
    Ellipse([f32; 2], [f32; 2], f32, f32, f32, bool),
    ArcTo([f32; 2], [f32; 2], f32),
    RoundRect([f32; 4], [f32; 4]),
    Arc([f32; 2], f32, f32, f32, bool),
    Quadratic([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Fill,
    FillEvenOdd,
    Stroke,
    Clip,
    ClipEvenOdd,
    FillText(String, [f32; 2]),
    StrokeText(String, [f32; 2]),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Draw {
    Rect(u32, [f32; 4], u32),
    Polygon(u32, Vec<[f32; 2]>, u32),
    Remove(u32),
    Clear,
    Pan([f32; 2]),
    ZoomAt([f32; 2], f32),
    Project([f32; 2]),
    Unproject([f32; 2]),
    Hit([f32; 2]),
    Export([f32; 4], f32),
}
fn finite(a: &[f32]) -> bool {
    a.iter().all(|v| v.is_finite())
}
pub(super) fn valid_canvas(cmds: &[Paint]) -> bool {
    let mut bytes = 0;
    let mut depth = 0;
    cmds.len() <= 4096 && cmds.iter().all(|cmd| cmd.validate(&mut depth, &mut bytes)) && depth == 0
}
impl Paint {
    #[doc(hidden)]
    pub fn validate(&self, depth: &mut i32, bytes: &mut usize) -> bool {
        use Paint::*;
        match self {
            Save => {
                *depth += 1;
                *depth <= 64
            }
            Restore => {
                *depth -= 1;
                *depth >= 0
            }
            Alpha(v) => (0.0..=1.0).contains(v),
            Rotate(v) => v.is_finite(),
            LineWidth(v) => v.is_finite() && *v > 0.,
            FillRect(a) | StrokeRect(a) | ClearRect(a) | Rect(a) => finite(a),
            Translate(a) | Scale(a) | Move(a) | Line(a) => finite(a),
            Reset => {
                *depth = 0;
                true
            }
            Transform(m) | SetTransform(m) => finite(m),
            SetLineDash(d) => {
                d.len() <= super::WebChanges::MAX_DASH && finite(d) && d.iter().all(|&x| x >= 0.)
            }
            Ellipse(p, r, t, s, e, _) => {
                finite(p) && finite(r) && finite(&[*t, *s, *e]) && r.iter().all(|&x| x >= 0.)
            }
            ArcTo(p, q, r) => finite(p) && finite(q) && r.is_finite() && *r >= 0.,
            RoundRect(b, r) => finite(b) && finite(r) && r.iter().all(|&x| x >= 0.),
            Arc(a, r, s, e, _) => finite(a) && finite(&[*r, *s, *e]) && *r >= 0.,
            Quadratic(a, b) => finite(a) && finite(b),
            Cubic(a, b, c) => finite(a) && finite(b) && finite(c),
            FillText(t, a) | StrokeText(t, a) => {
                *bytes += t.len();
                finite(a) && *bytes <= 65536
            }
            _ => true,
        }
    }
}
pub(super) fn valid_drawing(cmds: &[Draw]) -> bool {
    use Draw::*;
    let mut count = 0;
    cmds.len() <= 4096
        && cmds.iter().enumerate().all(|(i, op)| match op {
            Rect(_, r, c) => finite(r) && r[2] > 0. && r[3] > 0. && *c <= 0xffffff,
            Polygon(_, p, c) => {
                count += p.len();
                count <= 65536 && p.len() >= 3 && *c <= 0xffffff && p.iter().all(|q| finite(q))
            }
            Pan(p) | Project(p) | Unproject(p) | Hit(p) => finite(p),
            ZoomAt(p, z) => finite(p) && (1. / 1024.0..=1024.).contains(z),
            Export(r, s) => {
                i + 1 == cmds.len()
                    && finite(r)
                    && s.is_finite()
                    && *s > 0.
                    && r[2] > 0.
                    && r[3] > 0.
                    && r[2] * s <= 512.
                    && r[3] * s <= 512.
            }
            _ => true,
        })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Motion {
    Play(Animation),
    Update(Animation),
    Sample,
    Presented,
    Pause,
    Resume,
    Cancel,
    Freeze,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Animation {
    pub duration: u32,
    #[serde(default)]
    pub delay: i32,
    #[serde(default)]
    pub iterations: Option<f64>,
    #[serde(default)]
    pub alternate: bool,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub fill: Fill,
    pub frames: Vec<Keyframe>,
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fill {
    None,
    Backwards,
    Both,
    #[default]
    Forwards,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Keyframe {
    pub offset: f64,
    pub easing: Option<[f32; 4]>,
    pub opacity: Option<f32>,
    pub translate: Option<[f32; 2]>,
    pub rotate: Option<f32>,
    pub scale: Option<[f32; 2]>,
}
impl Motion {
    pub(super) fn valid(&self) -> bool {
        let (Self::Play(a) | Self::Update(a)) = self else {
            return true;
        };
        let f = &a.frames;
        (2..=4096).contains(&f.len())
            && a.iterations.is_none_or(|n| n.is_finite() && n > 0.)
            && f[0].offset == 0.
            && f.last().unwrap().offset == 1.
            && f.windows(2).all(|p| p[0].offset < p[1].offset)
            && f.iter().all(|k| {
                k.opacity.is_none_or(|v| (0.0..=1.0).contains(&v))
                    && k.rotate.is_none_or(f32::is_finite)
                    && k.scale.is_none_or(|v| finite(&v))
                    && k.translate.is_none_or(|v| finite(&v))
                    && k.easing.is_none_or(|e| {
                        finite(&e) && (0.0..=1.0).contains(&e[0]) && (0.0..=1.0).contains(&e[2])
                    })
            })
    }
}

// The facade and generated hosts share one Ruvis dispatcher. The runtime
// itself stays independent of the renderer and its feature graph.
#[doc(hidden)]
#[macro_export]
macro_rules! canvas_painter {
    ($name:ident, $batch:ident, $ui:ident) => {
        // The caller has already validated the whole geometry packet. Group only
        // adjacent fills, so path and transform changes remain ordering barriers.
        fn $batch(
            c: &mut $ui::Canvas2D,
            mut commands: &[$crate::app::Paint],
        ) -> Result<bool, $ui::Error> {
            use $crate::app::Paint::*;
            let mut dirty = false;
            while let Some((cmd, tail)) = commands.split_first() {
                if matches!(cmd, FillRect(_)) {
                    let n = 1 + tail.iter().take_while(|p| matches!(p, FillRect(_))).count();
                    let (run, rest) = commands.split_at(n);
                    c.fill_rects(run.iter().map(|p| match p {
                        FillRect(r) => *r,
                        _ => unreachable!(),
                    }));
                    commands = rest;
                    dirty = true;
                } else {
                    $name(c, cmd, 1.)?;
                    dirty |= matches!(cmd, StrokeRect(_) | ClearRect(_) | Fill | Stroke);
                    commands = tail;
                }
            }
            Ok(dirty)
        }

        fn $name(
            c: &mut $ui::Canvas2D,
            cmd: &$crate::app::Paint,
            scale: f32,
        ) -> Result<(), $ui::Error> {
            use $crate::app::Paint::*;
            use $ui::canvas::{Brush, FillRule};
            match cmd {
                Reset => {
                    c.reset();
                    c.scale(scale, scale);
                }
                ResetTransform => {
                    c.reset_transform();
                    c.scale(scale, scale);
                }
                SetTransform(m) | Transform(m) => {
                    if matches!(cmd, SetTransform(_)) {
                        c.reset_transform();
                        c.scale(scale, scale);
                    }
                    c.transform($ui::Matrix::from(*m))
                }
                SetLineDash(d) => c.set_line_dash(d, 0.)?,
                ArcTo(a, b, r) => c.arc_to(*a, *b, *r)?,
                Ellipse(p, r, t, a, b, ccw) => c.ellipse(*p, *r, *t, *a, *b, *ccw)?,
                RoundRect(b, r) => c.round_rect(*b, *r)?,
                Save => c.save(),
                Restore => c.restore(),
                Translate([x, y]) => c.translate(*x, *y),
                Scale([x, y]) => c.scale(*x, *y),
                Rotate(r) => c.rotate(*r),
                Alpha(a) => c.state.alpha = *a,
                FillColor(rgba) => c.state.fill = Brush::Solid(*rgba),
                StrokeColor(rgba) => c.state.stroke = Brush::Solid(*rgba),
                LineWidth(w) => c.state.line.width = *w,
                FillRect(r) => c.fill_rect(*r),
                StrokeRect(r) => c.stroke_rect(*r),
                ClearRect(r) => c.clear_rect(*r),
                Begin => c.begin_path(),
                Close => c.close_path(),
                Move([x, y]) => c.move_to(*x, *y),
                Line([x, y]) => c.line_to(*x, *y),
                Rect(r) => c.rect(*r),
                Arc(p, r, a, b, ccw) => c.arc(*p, *r, *a, *b, *ccw)?,
                Quadratic(a, b) => c.quadratic_curve_to(*a, *b),
                Cubic(a, b, d) => c.bezier_curve_to(*a, *b, *d),
                Fill => c.fill(FillRule::Winding),
                FillEvenOdd => c.fill(FillRule::EvenOdd),
                ClipEvenOdd => c.clip(FillRule::EvenOdd),
                Stroke => c.stroke(),
                Clip => c.clip(FillRule::Winding),
                FillText(t, p) => c.fill_text(t, *p),
                StrokeText(t, p) => c.stroke_text(t, *p),
            }
            Ok(())
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_batches() {
        assert!(!valid_canvas(&[Paint::Save]));
        assert!(!valid_canvas(&[Paint::Restore]));
        assert!(!valid_canvas(&[Paint::Alpha(f32::NAN)]));
        assert!(!valid_canvas(&vec![Paint::Begin; 4097]));
        assert!(!valid_drawing(&[Draw::ZoomAt([0., 0.], 2048.)]));
        assert!(!valid_drawing(&[Draw::Export([0., 0., 513., 1.], 1.)]));
        assert!(!valid_drawing(&[
            Draw::Export([0., 0., 1., 1.], 1.),
            Draw::Clear
        ]));
    }
    #[test]
    #[ignore = "release microbenchmark"]
    fn batch_cost() {
        use crate::app::NativeOp;
        for n in [1, 1000, 4096] {
            let a = NativeOp::Canvas(vec![Paint::FillRect([0., 0., 20., 20.]); n]);
            let wire = serde_json::to_vec(&a).unwrap();
            for decode in [false, true] {
                let mut times = vec![];
                for i in 0..330 {
                    let start = std::time::Instant::now();
                    let op = if decode {
                        serde_json::from_slice(&wire).unwrap()
                    } else {
                        a.clone()
                    };
                    let NativeOp::Canvas(cmds) = op else {
                        unreachable!()
                    };
                    assert!(valid_canvas(&cmds));
                    if i >= 30 {
                        times.push(start.elapsed().as_nanos())
                    }
                }
                times.sort_unstable();
                println!(
                    "n={n} json={decode} ns p50={} p95={}",
                    times[149], times[284]
                );
            }
        }
    }
}
