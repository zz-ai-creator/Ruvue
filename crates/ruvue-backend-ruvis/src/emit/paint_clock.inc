// Keep the sampled value separate from the declared target when reversing a transition.
struct PaintClock {
    id: ui::ClockId,
    sample: std::rc::Rc<std::cell::Cell<ui::Ink>>,
    paint: std::rc::Rc<std::cell::RefCell<PaintTarget>>,
}
#[derive(Clone)]
enum PaintTarget {
    Panel(f32),
    Text(String, f32, u16),
    Vector(&'static str),
    Border(ui::Decoration),
}
fn channels(ink: ui::Ink) -> Option<u32> {
    match ink {
        ui::Ink::Rgb(c) => Some(c << 8 | 255),
        ui::Ink::Rgba(c) => Some(c),
        ui::Ink::Accent => None,
    }
}
fn blend_ink(a: u32, b: u32, p: f32) -> ui::Ink {
    let p = p.clamp(0., 1.);
    let x = (a & 255) as f32 * (1. - p);
    let y = (b & 255) as f32 * p;
    let alpha = x + y;
    if alpha == 0. {
        return ui::Ink::Rgba(0);
    }
    let channel = |shift: u32| {
        let from = ((a >> shift) & 255) as f32;
        let to = ((b >> shift) & 255) as f32;
        let value = from + (to - from) * (y / alpha);
        (value.round() as u32) << shift
    };
    let c = channel(24) | channel(16) | channel(8) | alpha.round() as u32;
    if c & 255 == 255 {
        ui::Ink::Rgb(c >> 8)
    } else {
        ui::Ink::Rgba(c)
    }
}
impl PaintTarget {
    fn visual(&self, ink: ui::Ink) -> Option<Visual> {
        match self {
            Self::Panel(r) => Some(Visual::Panel(ink, *r)),
            Self::Text(text, size, weight) => Some(Visual::Text(text.clone(), *size, *weight, ink)),
            Self::Vector(svg) => {
                let fill = format!("#{:08x}", channels(ink)?);
                ui::Image::svg(svg.replace("currentColor", &fill).as_bytes())
                    .ok()
                    .map(Visual::Picture)
            }
            Self::Border(_) => None,
        }
    }
    fn apply(&self, scene: &mut Scene, h: Handle, ink: ui::Ink) {
        if let Self::Border(dec) = self {
            let mut dec = dec.clone();
            dec.border = Some(ink);
            scene.set_decoration(h, dec).expect("validated border");
        } else if let Some(visual) = self.visual(ink) {
            scene
                .apply(vec![Change::Visual(h, visual)])
                .expect("mounted paint target");
        }
    }
}
fn paint_clock(
    clocks: &mut HashMap<(Handle, u8), PaintClock>,
    scene: &mut Scene,
    key: (Handle, u8),
    from: Option<ui::Ink>,
    to: Option<ui::Ink>,
    motion: (u64, ui::Easing),
    paint: impl FnOnce() -> PaintTarget,
) -> Result<Option<ui::Ink>, String> {
    let (ns, ease) = motion;
    if ns > 0 && from == to && to.is_some() {
        return Ok(clocks.get(&key).map(|clock| {
            *clock.paint.borrow_mut() = paint();
            clock.sample.get()
        }));
    }
    let start = if let Some(old) = clocks.remove(&key) {
        scene.stop(old.id);
        Some(old.sample.get())
    } else {
        from
    };
    if ns == 0 || start == to {
        return Ok(None);
    }
    let (Some(start), Some(end)) = (start, to) else {
        return Ok(None);
    };
    let (Some(a), Some(b)) = (channels(start), channels(end)) else {
        return Ok(None);
    };
    let sample = std::rc::Rc::new(std::cell::Cell::new(start));
    let target = std::rc::Rc::new(std::cell::RefCell::new(paint()));
    let current = sample.clone();
    let output = target.clone();
    let id = scene
        .animate(
            key.0,
            std::time::Duration::from_nanos(ns),
            move |scene, h, p| {
                let ink = if p >= 1. {
                    end
                } else {
                    blend_ink(a, b, ease.sample(p))
                };
                if current.replace(ink) != ink {
                    output.borrow().apply(scene, h, ink);
                }
            },
        )
        .map_err(|e| format!("Paint transition: {e:?}"))?;
    clocks.insert(
        key,
        PaintClock {
            id,
            sample,
            paint: target,
        },
    );
    Ok(Some(start))
}
