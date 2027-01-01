//! Coordinates are anchored at each output, never scaled about the desktop origin.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rectangle {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    id: u64,
    bounds: Rectangle,
    work_area_supported: bool,
    work_area: Option<Rectangle>,
    scale_factor: f64,
}
impl Display {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn bounds(&self) -> Rectangle {
        self.bounds
    }
    pub fn work_area(&self) -> Outcome<Rectangle> {
        if !self.work_area_supported {
            return Err(WindowError::Unsupported);
        }
        self.work_area.ok_or(WindowError::Unavailable)
    }
    pub fn scale_factor(&self) -> f64 {
        self.scale_factor
    }
}
/// A live, weak view of one native observation stream.
pub struct Screen(BrowserWindow);

fn round(n: f64) -> Option<i32> {
    let n = n.round();
    (n >= i32::MIN as f64 && n <= i32::MAX as f64).then_some(n as i32)
}
fn dimensions([w, h]: [u32; 2], scale: f64) -> Option<[u32; 2]> {
    if !scale.is_finite() || scale <= 0. {
        return None;
    }
    let dim = |x| {
        round(f64::from(x) * scale)
            .filter(|n| *n > 0)
            .map(|n| n as u32)
    };
    Some([dim(w)?, dim(h)?])
}
impl Rectangle {
    fn new([x, y]: [i32; 2], [width, height]: [u32; 2]) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    fn edges(self) -> [i64; 4] {
        let (x, y) = (i64::from(self.x), i64::from(self.y));
        [x, y, x + i64::from(self.width), y + i64::from(self.height)]
    }
    // Maximize intersection, then minimize squared distance. Half-open edges
    // put the first pixel across a seam on the new output.
    fn score(self, other: Self) -> (i128, i128) {
        let [x, y, r, b] = self.edges();
        let [a, c, d, e] = other.edges();
        let dx = i128::from(r.min(d) - x.max(a));
        let dy = i128::from(b.min(e) - y.max(c));
        (
            dx.max(0) * dy.max(0),
            -((1 - dx).max(0).pow(2) + (1 - dy).max(0).pow(2)),
        )
    }
}
fn physical(m: &Monitor) -> Rectangle {
    Rectangle::new(m.position, m.size)
}
fn nearest(ms: &[Monitor], rect: Rectangle, bounds: impl Fn(usize) -> Rectangle) -> Option<usize> {
    (0..ms.len()).max_by_key(|&i| {
        (
            bounds(i).score(rect),
            ms[i].primary,
            std::cmp::Reverse(ms[i].id),
        )
    })
}
fn point([x, y]: [i32; 2], from: [i32; 2], to: [i32; 2], scale: f64) -> Option<[i32; 2]> {
    let axis =
        |v: i32, i: usize| round(f64::from(to[i]) + (f64::from(v) - f64::from(from[i])) * scale);
    Some([axis(x, 0)?, axis(y, 1)?])
}
fn origin(r: Rectangle) -> [i32; 2] {
    [r.x, r.y]
}
fn logical(m: &Monitor, d: Display, p: [i32; 2]) -> Option<[i32; 2]> {
    point(p, m.position, origin(d.bounds), 1. / m.scale)
}
fn output(m: &Monitor, pos: [i32; 2]) -> Option<Display> {
    let mut d = Display {
        id: m.id,
        scale_factor: m.scale,
        bounds: Rectangle::new(pos, dimensions(m.size, 1. / m.scale)?),
        work_area_supported: m.work_area_supported,
        work_area: None,
    };
    if let Some([x, y, r, b]) = m.work_area {
        let [x, y] = logical(m, d, [x, y])?;
        let [r, b] = logical(m, d, [r, b])?;
        d.work_area = Some(Rectangle::new(
            [x, y],
            [
                u32::try_from(r.checked_sub(x)?).ok()?,
                u32::try_from(b.checked_sub(y)?).ok()?,
            ],
        ));
    }
    Some(d)
}
// Extend from the primary across the closest edges. Align shared leading
// or trailing edges using each display's own rounded logical extent.
fn adjacent(a: &Monitor, parent: Display, b: &Monitor) -> Option<Display> {
    let mut pos = logical(a, parent, b.position)?;
    let size = dimensions(b.size, 1. / b.scale)?;
    for k in 0..2 {
        let delta = i64::from(b.position[k]) - i64::from(a.position[k]);
        let len = [parent.bounds.width, parent.bounds.height][k];
        let start = i64::from(origin(parent.bounds)[k]);
        let gap = delta + i64::from(b.size[k]);
        if gap <= 0 {
            pos[k] =
                i32::try_from(start + i64::from(round(gap as f64 / a.scale)?) - i64::from(size[k]))
                    .ok()?;
        } else if gap == i64::from(a.size[k]) && delta != 0 {
            pos[k] = i32::try_from(start + i64::from(len) - i64::from(size[k])).ok()?;
        }
    }
    output(b, pos)
}

fn layout(ms: &[Monitor]) -> Option<Vec<Display>> {
    let primary = ms
        .iter()
        .position(|m| m.primary)
        .or_else(|| ms.iter().position(|m| m.position == [0, 0]))?;
    let m = &ms[primary];
    let seed = output(m, point(m.position, [0, 0], [0, 0], 1. / m.scale)?)?;
    let mut out = vec![None; ms.len()];
    out[primary] = Some(seed);
    for _ in 1..ms.len() {
        let mut best = None;
        for (i, d) in out.iter().enumerate() {
            if d.is_none() {
                continue;
            }
            for (j, v) in out.iter().enumerate() {
                if v.is_some() {
                    continue;
                }
                let rank = (
                    physical(&ms[i]).score(physical(&ms[j])),
                    ms[i].primary,
                    std::cmp::Reverse((ms[i].id, ms[j].id)),
                    i,
                    j,
                );
                if best.as_ref().is_some_and(|(prev, _)| *prev >= rank) {
                    continue;
                }
                let candidate = adjacent(&ms[i], (*d)?, &ms[j])?;
                if out
                    .iter()
                    .flatten()
                    .any(|prev| prev.bounds.score(candidate.bounds).0 > 0)
                {
                    continue;
                }
                best = Some((rank, candidate));
            }
        }
        let ((_, _, _, _, j), d) = best?;
        out[j] = Some(d);
    }
    out.into_iter().collect()
}

impl Screen {
    pub fn get_all_displays(&self) -> Outcome<Vec<Display>> {
        self.0.observed(|s| layout(&s.monitors))
    }
    pub fn get_primary_display(&self) -> Outcome<Display> {
        self.0
            .observed(|s| Some(layout(&s.monitors)?[s.monitors.iter().position(|m| m.primary)?]))
    }
    pub fn get_display_nearest_point(&self, point: Point) -> Outcome<Display> {
        self.get_display_matching(Rectangle::new([point.x, point.y], [1, 1]))
    }
    pub fn get_display_matching(&self, rect: Rectangle) -> Outcome<Display> {
        if rect.width == 0 || rect.height == 0 {
            return Err(WindowError::InvalidArgument);
        }
        self.0.observed(|s| {
            let ds = layout(&s.monitors)?;
            Some(ds[nearest(&s.monitors, rect, |i| ds[i].bounds)?])
        })
    }
    pub fn get_cursor_screen_point(&self) -> Outcome<Point> {
        self.0.entry(|e| {
            if e.driver.is_some_and(|d| d.cursor) {
                Ok(())
            } else {
                Err(WindowError::Unsupported)
            }
        })?;
        self.0.observed(|s| {
            let p = s.cursor?;
            let i = nearest(&s.monitors, Rectangle::new(p, [1, 1]), |i| {
                physical(&s.monitors[i])
            })?;
            let m = &s.monitors[i];
            let bounds = layout(&s.monitors)?[i].bounds;
            let pixel = |axis: usize, len: u32| {
                let offset = i64::from(p[axis]) - i64::from(m.position[axis]);
                if !(0..i64::from(m.size[axis])).contains(&offset) {
                    return None;
                }
                let local = ((offset as f64 / m.scale).floor() as i64).min(i64::from(len) - 1);
                i32::try_from(i64::from(origin(bounds)[axis]) + local).ok()
            };
            let (x, y) = (pixel(0, bounds.width)?, pixel(1, bounds.height)?);
            Some(Point { x, y })
        })
    }
}
impl BrowserWindow {
    pub fn screen(&self) -> Screen {
        Screen(self.clone())
    }
    fn rect(&self, client: bool) -> Outcome<Rectangle> {
        self.observed(|s| {
            let p = if client {
                s.client_position?
            } else {
                s.position?
            };
            let size = if client { s.size } else { s.outer_size };
            let i = s
                .current_monitor
                .filter(|i| *i < s.monitors.len())
                .or_else(|| {
                    nearest(&s.monitors, Rectangle::new(p, size), |i| {
                        physical(&s.monitors[i])
                    })
                })?;
            let d = layout(&s.monitors)?[i];
            Some(Rectangle::new(
                logical(&s.monitors[i], d, p)?,
                dimensions(size, 1. / s.scale)?,
            ))
        })
    }
    pub fn get_bounds(&self) -> Outcome<Rectangle> {
        self.rect(false)
    }
    pub fn get_content_bounds(&self) -> Outcome<Rectangle> {
        self.rect(true)
    }
    pub fn get_position(&self) -> Outcome<[i32; 2]> {
        self.get_bounds().map(origin)
    }
    pub fn get_size(&self) -> Outcome<[u32; 2]> {
        self.observed(|s| dimensions(s.outer_size, 1. / s.scale))
    }
    pub fn set_bounds(&self, bounds: Rectangle) -> Outcome<()> {
        self.frame(Some(origin(bounds)), Some([bounds.width, bounds.height]))
    }
    fn require_driver(&self, supported: fn(DesktopCapabilities) -> bool) -> Outcome<()> {
        self.entry(|e| {
            e.driver
                .filter(|d| supported(*d))
                .map(|_| ())
                .ok_or(WindowError::Unsupported)
        })
    }
    /// Last native title. A queued title change does not update this observation.
    pub fn get_title(&self) -> Outcome<String> {
        self.require_driver(|d| d.properties)?;
        self.observed(|s| s.title.clone())
    }
    pub fn is_resizable(&self) -> Outcome<bool> {
        self.require_driver(|d| d.properties)?;
        self.observed(|s| s.resizable)
    }
    pub fn is_always_on_top(&self) -> Outcome<bool> {
        self.require_driver(|d| d.topmost)?;
        self.observed(|s| s.topmost)
    }
    pub fn set_always_on_top(&self, flag: bool) -> Outcome<()> {
        self.require_driver(|d| d.topmost)?;
        self.command(WindowCommand::Topmost(flag))
    }
    pub fn set_skip_taskbar(&self, skip: bool) -> Outcome<()> {
        self.require_driver(|d| d.taskbar)?;
        self.command(WindowCommand::SkipTaskbar(skip))
    }
    /// Transfer one 32x32 straight RGBA8 window icon.
    pub fn set_icon(&self, rgba: Vec<u8>) -> Outcome<()> {
        if rgba.len() != 4096 {
            return Err(WindowError::InvalidArgument);
        }
        self.require_driver(|d| d.icon)?;
        self.command(WindowCommand::Icon(rgba))
    }
    /// Center the outer frame in the current display's work area in physical pixels.
    pub fn center(&self) -> Outcome<()> {
        self.require_driver(|d| d.frame)?;
        let p = self.observed(|s| {
            let m = s.monitors.get(s.current_monitor?)?;
            let area = m.work_area?;
            let mut p = [0; 2];
            for i in 0..2 {
                if area[i + 2] <= area[i] || s.outer_size[i] == 0 {
                    return None;
                }
                p[i] = i32::try_from(
                    (i64::from(area[i]) + i64::from(area[i + 2]) - i64::from(s.outer_size[i]))
                        .div_euclid(2),
                )
                .ok()?;
            }
            Some(p)
        })?;
        self.command(WindowCommand::Frame(Some(p), None))
    }
    pub fn set_minimum_size(&self, width: u32, height: u32) -> Outcome<()> {
        self.set_limit(0, [width, height])
    }
    pub fn set_maximum_size(&self, width: u32, height: u32) -> Outcome<()> {
        self.set_limit(1, [width, height])
    }
    fn set_limit(&self, index: usize, size: [u32; 2]) -> Outcome<()> {
        if size != [0, 0] && size.iter().any(|d| !(1..=16384).contains(d)) {
            return Err(WindowError::InvalidArgument);
        }
        self.require_driver(|d| d.frame)?;
        // Reserve only this pair across delivery. The host may re-enter the registry.
        let pair = self.entry(|e| {
            if e.sending_limits {
                return Err(WindowError::Rejected);
            }
            let mut pair = e.frame_limits;
            pair[index] = (size != [0, 0]).then_some(size);
            if let [Some(a), Some(b)] = pair
                && (a[0] > b[0] || a[1] > b[1])
            {
                return Err(WindowError::InvalidArgument);
            }
            e.sending_limits = true;
            Ok(pair)
        })?;
        let result = self.command(WindowCommand::FrameLimits(pair));
        self.entry(|e| {
            e.sending_limits = false;
            if result.is_ok() {
                e.frame_limits = pair;
            }
            result
        })
    }
    pub fn set_size(&self, width: u32, height: u32) -> Outcome<()> {
        self.frame(None, Some([width, height]))
    }
    pub fn set_position(&self, x: i32, y: i32) -> Outcome<()> {
        self.frame(Some([x, y]), None)
    }
    fn frame(&self, pos: Option<[i32; 2]>, size: Option<[u32; 2]>) -> Outcome<()> {
        if size.is_some_and(|v| v.iter().any(|d| !(1..=16384).contains(d))) {
            return Err(WindowError::InvalidArgument);
        }
        {
            let cmd = self.entry(|e| {
                if !e.driver.is_some_and(|d| d.frame) {
                    return Err(WindowError::Unsupported);
                }
                let s = e.snapshot.as_ref().ok_or(WindowError::Unavailable)?;
                let (pos, k) = if let Some(p) = pos {
                    let ds = layout(&s.monitors).ok_or(WindowError::Unavailable)?;
                    // Physical and logical intersections can pick different monitors.
                    // For an unchanged origin keep both its pixels and its native scale.
                    let current = s.current_monitor.filter(|i| *i < ds.len()).or_else(|| {
                        let frame = Rectangle::new(s.position?, s.outer_size);
                        nearest(&s.monitors, frame, |i| physical(&s.monitors[i]))
                    });
                    let same_output = current.and_then(|i| {
                        let m = &s.monitors[i];
                        let old = s.position?;
                        let original = logical(m, ds[i], old)?;
                        let mut px = point(p, origin(ds[i].bounds), m.position, m.scale)?;
                        for axis in 0..2 {
                            if original[axis] == p[axis] {
                                px[axis] = old[axis];
                            }
                        }
                        let extent = match size {
                            Some(v) => dimensions(v, s.scale)?,
                            None => s.outer_size,
                        };
                        let owner = nearest(&s.monitors, Rectangle::new(px, extent), |n| {
                            physical(&s.monitors[n])
                        })?;
                        let physical_overlap = physical(m).score(Rectangle::new(px, extent)).0 > 0;
                        let requested = Rectangle::new(
                            p,
                            size.or_else(|| dimensions(s.outer_size, 1. / s.scale))?,
                        );
                        let fully_on_other = ds.iter().enumerate().any(|(j, d)| {
                            j != i
                                && d.bounds.score(requested).0
                                    == i128::from(requested.width) * i128::from(requested.height)
                        });
                        let unchanged = p == original
                            && (size.is_none() || size == dimensions(s.outer_size, 1. / s.scale));
                        (unchanged || (owner == i && physical_overlap && !fully_on_other))
                            .then_some(px)
                    });
                    if let Some(px) = same_output {
                        (Some(px), s.scale)
                    } else {
                        let i = nearest(
                            &s.monitors,
                            Rectangle::new(
                                p,
                                size.or_else(|| dimensions(s.outer_size, 1. / s.scale))
                                    .ok_or(WindowError::Unavailable)?,
                            ),
                            |i| ds[i].bounds,
                        )
                        .ok_or(WindowError::Unavailable)?;
                        let m = &s.monitors[i];
                        let px = point(p, origin(ds[i].bounds), m.position, m.scale)
                            .ok_or(WindowError::InvalidArgument)?;
                        (Some(px), m.scale)
                    }
                } else {
                    (None, s.scale)
                };
                let px = match size {
                    Some(v) if k == s.scale && dimensions(s.outer_size, 1. / k) == Some(v) => {
                        Some(s.outer_size)
                    }
                    Some(v) => Some(dimensions(v, k).ok_or(WindowError::InvalidArgument)?),
                    None => None,
                };
                Ok(WindowCommand::Frame(pos, px))
            })?;
            self.command(cmd)
        }
    }
}
pub(super) fn transitions(old: &[Monitor], new: &[Monitor], mut emit: impl FnMut(WindowEvent)) {
    if old == new {
        return;
    }
    for m in old {
        if !new.iter().any(|n| n.id == m.id) {
            emit(WindowEvent::DisplayRemoved { id: m.id })
        }
    }
    let before = layout(old);
    let after = layout(new);
    for (i, m) in new.iter().enumerate() {
        match old.iter().position(|n| n.id == m.id) {
            None => emit(WindowEvent::DisplayAdded { id: m.id }),
            Some(j)
                if old[j] != *m
                    || before.as_ref().map(|v| v[j]) != after.as_ref().map(|v| v[i]) =>
            {
                emit(WindowEvent::DisplayMetricsChanged { id: m.id })
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn monitor(id: u64, x: i32, y: i32, k: f64) -> Monitor {
        let w = (1920. * k) as u32;
        let h = (1080. * k) as u32;
        Monitor {
            id,
            name: None,
            primary: id == 1,
            position: [x, y],
            size: [w, h],
            scale: k,
            work_area_supported: true,
            work_area: Some([x, y, x + w as i32, y + h as i32 - 40]),
        }
    }
    fn sample(monitors: Vec<Monitor>) -> WindowSnapshot {
        WindowSnapshot {
            index: 0,
            owner: None,
            modal: false,
            blocked: false,
            focused: true,
            maximized: false,
            fullscreen: false,
            visible: Some(true),
            minimized: Some(false),
            title: Some("Native".into()),
            resizable: Some(true),
            topmost: Some(false),
            dark: None,
            position: Some([1720, 100]),
            outer_size: [1600, 1000],
            client_position: Some([1736, 160]),
            cursor: None,
            size: [1568, 924],
            scale: 2.,
            current_monitor: Some(1),
            monitors,
        }
    }
    #[test]
    fn unsupported_driver_does_not_submit_or_reserve() {
        let lease = WindowLease::root(Some(Default::default()));
        let host = Host::default();
        lease.bind(&host);
        lease.ready(|cmd| {
            assert!(matches!(cmd, DesktopCommand::Notify));
            true
        });
        let win = host.browser_window().unwrap();
        let menu = Menu::build_from_template(vec![MenuItem {
            id: 1,
            label: "Open".into(),
            enabled: true,
        }])
        .unwrap();
        assert_eq!(menu.popup(&win), Err(WindowError::Unsupported));
        assert!(matches!(
            Tray::new(&win, vec![0; 4096]),
            Err(WindowError::Unsupported)
        ));
        assert_eq!(win.get_title(), Err(WindowError::Unsupported));
        assert_eq!(win.is_resizable(), Err(WindowError::Unsupported));
        assert_eq!(win.center(), Err(WindowError::Unsupported));
        assert_eq!(win.set_minimum_size(1, 1), Err(WindowError::Unsupported));
        assert_eq!(win.set_maximum_size(2, 2), Err(WindowError::Unsupported));
        assert_eq!(win.set_always_on_top(true), Err(WindowError::Unsupported));
        assert_eq!(win.is_always_on_top(), Err(WindowError::Unsupported));
        assert_eq!(win.set_skip_taskbar(true), Err(WindowError::Unsupported));
        assert_eq!(win.set_icon(vec![0; 4096]), Err(WindowError::Unsupported));
        assert_eq!(win.set_size(40, 30), Err(WindowError::Unsupported));
        assert_eq!(
            win.screen().get_cursor_screen_point(),
            Err(WindowError::Unsupported)
        );
        win.entry(|e| {
            assert!(!e.popup && e.tray.is_none());
            Ok(())
        })
        .unwrap();
        let mut m = monitor(1, 0, 0, 1.);
        m.work_area = None;
        assert_eq!(
            layout(&[m.clone()]).unwrap()[0].work_area(),
            Err(WindowError::Unavailable)
        );
        m.work_area_supported = false;
        assert_eq!(
            layout(&[m]).unwrap()[0].work_area(),
            Err(WindowError::Unsupported)
        );
    }
    #[test]
    fn stacked_displays_and_half_open_pixels() {
        let lease = WindowLease::root(test_driver());
        let host = Host::default();
        lease.bind(&host);
        lease.ready(|_| true);
        let screen = host.browser_window().unwrap().screen();
        assert_eq!(screen.get_all_displays(), Err(WindowError::Unavailable));
        let mut s = sample(vec![
            monitor(1, 0, 0, 2.),
            monitor(2, 3840, 0, 1.),
            monitor(3, 3840, 1080, 1.),
            monitor(4, -2400, 0, 1.25),
        ]);
        for (physical, expected, id) in [
            ([3839, 2159], [1919, 1079], 1),
            ([3840, 0], [1920, 0], 2),
            ([3840, 1080], [1920, 1080], 3),
            ([-1, 0], [-1, 0], 4),
            ([-2400, 0], [-1920, 0], 4),
        ] {
            s.cursor = Some(physical);
            host.observe_window(s.clone(), WindowEvent::Snapshot);
            let p = screen.get_cursor_screen_point().unwrap();
            assert_eq!([p.x, p.y], expected);
            assert_eq!(screen.get_display_nearest_point(p).unwrap().id(), id);
        }
        let d = screen.get_primary_display().unwrap();
        assert_eq!(d.scale_factor(), 2.);
        assert_eq!(d.bounds(), Rectangle::new([0, 0], [1920, 1080]));
        assert_eq!(d.work_area().unwrap().height, 1060);
        assert_eq!(
            screen
                .get_display_matching(Rectangle::new([1900, 10], [120, 20]))
                .unwrap()
                .id(),
            2
        );
        assert_eq!(
            screen.get_display_matching(Rectangle::new([0, 0], [0, 1])),
            Err(WindowError::InvalidArgument)
        );
        s.monitors.reverse();
        host.observe_window(s.clone(), WindowEvent::Changed);
        assert_eq!(screen.get_primary_display().unwrap(), d);
        s.monitors[0].scale = 0.;
        host.observe_window(s, WindowEvent::Changed);
        assert_eq!(screen.get_all_displays(), Err(WindowError::Unavailable));
        drop(lease);
        assert_eq!(screen.get_primary_display(), Err(WindowError::Destroyed));
    }
    #[test]
    fn reordering_is_not_hotplug() {
        let a = monitor(1, 0, 0, 1.);
        let b = monitor(2, 1920, 0, 1.5);
        let mut events = Vec::new();
        transitions(&[a.clone(), b.clone()], &[b.clone(), a.clone()], |e| {
            events.push(e)
        });
        assert!(events.is_empty());
        let mut changed = b.clone();
        changed.work_area = None;
        transitions(&[a.clone(), b], &[a.clone(), changed.clone()], |e| {
            events.push(e)
        });
        transitions(&[a.clone(), changed], std::slice::from_ref(&a), |e| {
            events.push(e)
        });
        transitions(
            std::slice::from_ref(&a),
            &[a.clone(), monitor(3, -1920, 0, 1.)],
            |e| events.push(e),
        );
        assert_eq!(
            events,
            [
                WindowEvent::DisplayMetricsChanged { id: 2 },
                WindowEvent::DisplayRemoved { id: 2 },
                WindowEvent::DisplayAdded { id: 3 }
            ]
        );
    }
    #[test]
    fn frame_controls() {
        let lease = WindowLease::root(test_driver());
        let host = Host::default();
        lease.bind(&host);
        lease.ready(|_| true);
        let (tx, rx) = std::sync::mpsc::channel();
        host.connect(move |op| tx.send(op).is_ok());
        let w = host.browser_window().unwrap();
        assert_eq!(w.get_title(), Err(WindowError::Unavailable));
        host.observe_window(
            sample(vec![monitor(1, 0, 0, 1.), monitor(2, -3840, -120, 2.)]),
            WindowEvent::Opened,
        );
        w.set_title("queued".into()).unwrap();
        w.set_resizable(false).unwrap();
        w.set_always_on_top(true).unwrap();
        assert_eq!(w.get_title().unwrap(), "Native");
        assert!(w.is_resizable().unwrap());
        assert!(!w.is_always_on_top().unwrap());
        w.center().unwrap();
        w.set_minimum_size(300, 200).unwrap();
        assert_eq!(
            w.set_maximum_size(299, 500),
            Err(WindowError::InvalidArgument)
        );
        assert_eq!(w.set_minimum_size(0, 1), Err(WindowError::InvalidArgument));
        w.set_maximum_size(600, 400).unwrap();
        w.set_minimum_size(0, 0).unwrap();
        w.set_skip_taskbar(true).unwrap();
        assert_eq!(w.set_icon(vec![]), Err(WindowError::InvalidArgument));
        w.set_icon(vec![0; 4096]).unwrap();
        use WindowCommand::*;
        assert!(matches!(rx.try_iter().collect::<Vec<_>>().as_slice(),[
            Title(_),Resizable(false),Topmost(true),Frame(Some([-2720,440]),None),
            FrameLimits([Some([300,200]),None]),FrameLimits([Some([300,200]),Some([600,400])]),
            FrameLimits([None,Some([600,400])]),SkipTaskbar(true),Icon(p)] if p.len()==4096));
        host.connect(|_| false);
        assert_eq!(w.set_maximum_size(50, 50), Err(WindowError::Rejected));
        host.connect(|_| true);
        w.set_minimum_size(200, 100).unwrap();
    }
    #[test]
    fn straddling_frame_round_trips_in_destination_scale() {
        let lease = WindowLease::root(test_driver());
        let host = Host::default();
        lease.bind(&host);
        lease.ready(|_| true);
        let (tx, rx) = std::sync::mpsc::channel();
        host.connect(move |op| tx.send(op).is_ok());
        let w = host.browser_window().unwrap();
        let s = sample(vec![monitor(1, 0, 0, 1.), monitor(2, 1920, 0, 2.)]);
        host.observe_window(s, WindowEvent::Opened);
        assert_eq!(
            w.get_bounds().unwrap(),
            Rectangle::new([1820, 50], [800, 500])
        );
        assert_eq!(
            w.get_content_bounds().unwrap(),
            Rectangle::new([1828, 80], [784, 462])
        );
        assert_eq!(w.get_size().unwrap(), [800, 500]);
        let [x, y] = w.get_position().unwrap();
        w.set_position(x, y).unwrap();
        w.set_position(x + 1, y).unwrap();
        w.set_bounds(Rectangle::new([30, 40], [800, 500])).unwrap();
        w.set_size(600, 400).unwrap();
        let mut crossing = sample(vec![monitor(1, 0, 0, 1.), monitor(2, 1920, 0, 2.)]);
        crossing.position = Some([1000, 950]);
        crossing.outer_size = [1600, 600];
        host.observe_window(crossing, WindowEvent::Changed);
        let original = w.get_bounds().unwrap();
        assert_eq!(original, Rectangle::new([1460, 475], [800, 300]));
        w.set_bounds(original).unwrap();
        w.set_position(original.x + 1, original.y).unwrap();
        w.set_bounds(Rectangle {
            width: 801,
            ..original
        })
        .unwrap();
        w.set_bounds(Rectangle::new([1110, 780], [800, 290]))
            .unwrap();
        let mut below = sample(vec![monitor(1, 0, 0, 1.), monitor(2, 1920, 0, 2.)]);
        below.position = Some([1000, 1200]);
        below.outer_size = [1600, 600];
        host.observe_window(below, WindowEvent::Changed);
        assert_eq!(w.get_position().unwrap(), [1460, 600]);
        w.set_bounds(Rectangle::new([1460, 600], [400, 200]))
            .unwrap();
        assert_eq!(w.set_size(0, 400), Err(WindowError::InvalidArgument));
        assert!(matches!(
            rx.try_iter().collect::<Vec<_>>().as_slice(),
            [
                WindowCommand::Frame(Some([1720, 100]), None),
                WindowCommand::Frame(Some([1722, 100]), None),
                WindowCommand::Frame(Some([30, 40]), Some([800, 500])),
                WindowCommand::Frame(None, Some([1200, 800])),
                WindowCommand::Frame(Some([1000, 950]), Some([1600, 600])),
                WindowCommand::Frame(Some([1002, 950]), None),
                WindowCommand::Frame(Some([1000, 950]), Some([1602, 600])),
                WindowCommand::Frame(Some([1110, 780]), Some([800, 290])),
                WindowCommand::Frame(Some([1460, 600]), Some([400, 200]))
            ]
        ));
    }
}
