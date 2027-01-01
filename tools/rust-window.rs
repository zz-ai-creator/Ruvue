// Compiled only in the copy made by check-rust-window.py. One static text leaf
// per row, no event handlers, inline overrides or varying styles on the rows.
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::Instant;

const HEIGHT: f32 = 24.;
type Path = (usize, String);
type Version = (u64, Option<String>);

#[derive(Default)]
struct Index {
    last: u64,
    ids: BTreeMap<Path, (Version, u64)>,
    labels: HashMap<u64, String>,
    heights: Vec<(u64, f32)>,
}

impl Index {
    // Build privately, so a duplicate or an exhausted token cannot mutate live rows.
    fn next(
        &self,
        items: impl Iterator<Item = (Key, Option<String>, String)>,
    ) -> Result<Self, &'static str> {
        let mut result = Self {
            last: self.last,
            ..Self::default()
        };
        for (key, generation, label) in items {
            let path = (key.0, key.row().clone());
            let version = (key.epoch(), generation);
            let id = match self.ids.get(&path) {
                Some((old, id)) if old == &version => *id,
                _ => {
                    result.last = result.last.checked_add(1).ok_or("token overflow")?;
                    result.last
                }
            };
            if result.ids.insert(path, (version, id)).is_some() {
                return Err("duplicate path");
            }
            result.labels.insert(id, label);
            result.heights.push((id, HEIGHT));
        }
        Ok(result)
    }

    fn project(&self, live: &Live, scene: &Scene, model: &Model) -> Self {
        let plan = live.plan(scene, model, None, None, None).unwrap();
        self.next(
            plan.into_iter()
                .filter(|d| !d.key.row().is_empty())
                .map(|d| {
                    assert!(d.inline.is_empty() && d.classes == 0 && d.sections.is_empty());
                    (d.key, d.generation, d.text.unwrap())
                }),
        )
        .unwrap()
    }
}

fn check_ids() {
    let row = |site, epoch| (Key::new(site, "key".into(), epoch), None, String::new());
    let old = Index::default()
        .next([row(1, 0), row(2, 0)].into_iter())
        .unwrap();
    assert_eq!(
        old.next([row(1, 0), row(1, 1)].into_iter()).err(),
        Some("duplicate path")
    );
    let next = old.next([row(2, 0), row(1, 1)].into_iter()).unwrap();
    assert_eq!(next.heights, [(2, HEIGHT), (3, HEIGHT)]);
    let updated = (Key::new(1, "key".into(), 0), Some("new".into()), String::new());
    let changed = old.next([updated].into_iter()).unwrap();
    assert_eq!(changed.heights, [(3, HEIGHT)]);
    let empty = next.next(std::iter::empty()).unwrap();
    assert!(empty.ids.is_empty() && empty.labels.is_empty());
    assert_eq!(empty.next([row(1, 1)].into_iter()).unwrap().heights[0].0, 4);
}

struct Window {
    data: Rc<RefCell<Index>>,
    text: Visual,
}

fn label(text: &Visual, value: &str) -> Visual {
    let Visual::Text(_, size, weight, ink) = text else {
        panic!("expected static text")
    };
    Visual::Text(value.to_owned(), *size, *weight, *ink)
}

fn viewport(live: &Live, scene: &Scene) -> ui::Handle {
    live.mounted
        .values()
        .map(|m| m.handle)
        .find(|h| scene.scroll_range(*h).is_some())
        .unwrap()
}

impl Window {
    fn mount(live: &mut Live, scene: &mut Scene, model: &mut Model) -> Self {
        let index = Index::default().project(live, scene, model);
        let sites: Vec<_> = live
            .specs
            .iter()
            .enumerate()
            .filter(|(_, spec)| spec.list.is_some())
            .map(|(i, _)| i)
            .collect();
        let [site] = sites[..] else {
            panic!("exactly one list expected")
        };
        assert!(index.ids.keys().all(|(i, _)| *i == site));
        // Mount the surrounding controls normally, reserving the empty viewport.
        assert_eq!(model.lists.len(), 1);
        let table = std::mem::take(model.lists.values_mut().next().unwrap());
        live.sync(scene, model).unwrap();
        *model.lists.values_mut().next().unwrap() = table;
        let h = viewport(live, scene);
        let parent = live
            .mounted
            .values()
            .find(|m| m.handle == h)
            .unwrap()
            .variant;
        let t = &live.specs[site];
        let size = scene.logical_size();
        let theme = usize::from(t.system && scene.appearance() == ui::Appearance::Dark);
        let group = style_group(
            live.reduce_motion && t.motion_sensitive,
            t.viewport_sensitive,
            scene,
            model.switches,
            theme,
        );
        let variant = (t.select)(group, parent, 0);
        let (style, text, extra) = (t.style)(variant, size);
        let Extras::Text(font, visible, ..) = extra else {
            panic!("expected text style")
        };
        assert_eq!(style.size.height, ui::taffy::style_helpers::length(HEIGHT));
        let data = Rc::new(RefCell::new(index));
        let rows = data.clone();
        let template = text.clone();
        scene.set_scroll_y(h, false).unwrap();
        scene
            .keyed_list(h, &data.borrow().heights, move |s, row, id| {
                s.apply(vec![ui::Change::Visual(
                    row,
                    label(&template, &rows.borrow().labels[&id]),
                )])?;
                s.set_text_style(row, font.clone())?;
                s.set_overflow_visible(row, visible[0], visible[1])
            })
            .unwrap();
        Self { data, text }
    }

    fn update(&self, live: &Live, model: &Model, scene: &mut Scene, h: ui::Handle) {
        let mut data = self.data.borrow_mut();
        // Only this fixture's sole repeat can change. A non-structural delta
        // carries indices validated by the native mirror. Recheck identities.
        let delta = model.changes.take();
        if !delta.structural && !delta.indices.is_empty() {
            let mut updates = Vec::new();
            let changed = live.plan(scene, model, Some(&delta), None, None).unwrap();
            for d in changed.into_iter().filter(|d| !d.key.row().is_empty()) {
                let (version, id) = &data.ids[&(d.key.0, d.key.row().clone())];
                assert_eq!(*version, (d.key.epoch(), d.generation));
                let id = *id;
                let value = d.text.unwrap();
                if let Some(row) = scene.keyed_row(h, id) {
                    updates.push(ui::Change::Visual(row, label(&self.text, &value)));
                }
                data.labels.insert(id, value);
            }
            scene.apply(updates).unwrap();
            return;
        }
        let next = data.project(live, scene, model);
        scene.update_keyed(h, &next.heights).unwrap();
        // The mount callback is not invoked for a retained key.
        let mut changes = Vec::new();
        for (id, value) in &next.labels {
            if data.labels.get(id) != Some(value)
                && let Some(row) = scene.keyed_row(h, *id)
            {
                changes.push(ui::Change::Visual(row, label(&self.text, value)));
            }
        }
        scene.apply(changes).unwrap();
        *data = next;
    }
}

fn active() -> usize {
    rv_component_1::ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

fn frame(scene: &Scene) -> Json {
    let mut hash = DefaultHasher::new();
    scene.pixels().hash(&mut hash);
    let mut text = Vec::new();
    for draw in scene.display_list() {
        if let Visual::Text(value, ..) = scene.properties(draw.node).unwrap().0 {
            assert!(!scene.accessibility_hidden(draw.node));
            text.push(json!([
                value,
                format!("{:?}", draw.bounds),
                format!("{:?}", draw.clip)
            ]));
        }
    }
    json!({"pixels":hash.finish(),"text":text})
}

fn report(stats: &ui::Stats) -> Json {
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.;
    json!({
        "layoutMs":ms(stats.layout_time),"collectMs":ms(stats.collect_time),
        "scrollMs":ms(stats.scroll_time),"paintMs":ms(stats.paint_time),
        "computeMs":ms(stats.compute_time),"shapeCalls":stats.shape_calls,
        "layoutPasses":stats.layout_passes,"collected":stats.collected,
        "rasterized":stats.rasterized,"measured":stats.measurements,"painted":stats.painted,
    })
}

// Drive each wheel event before layout. present_time ends at the desktop
// backend's successful present, and does not include display scan-out.
fn present(mut scene: Scene, area: ui::Handle, gpu: bool) {
    #[cfg(feature = "gpu")]
    scene.prefer_gpu(gpu);
    let count = active();
    let bottom = (count - 10) as f64 * 24.;
    let targets = [
        1.,
        24.,
        48.,
        49.,
        71.,
        72.,
        bottom / 2.,
        bottom,
        bottom - 1.,
        bottom - 24.,
        0.,
    ];
    let mut turns = targets.into_iter().cycle().take(55);
    let mut first = true;
    let mut frames = 0;
    ruvis::desktop::run_with_frame_at_scale(
        "Ruvue static list probe",
        scene,
        1.,
        |_, _| {},
        move |scene| {
            if first {
                first = false;
                return;
            }
            if let Some(top) = turns.next() {
                let offset = scene.scroll_range(area).unwrap().0;
                assert!(scene.wheel(80, 120, top - offset));
            }
        },
        |scene, stats, wake| {
            if frames >= 56 {
                return;
            }
            let mut r = report(stats);
            r["top"] = json!(scene.scroll_range(area).unwrap().0);
            r["presentMs"] = json!(stats.present_time.unwrap().as_secs_f64() * 1000.);
            #[cfg(feature = "gpu")]
            if gpu {
                assert!(stats.hardware_accelerated(), "GPU presentation required");
                r["renderer"] = json!(stats.gpu_renderer);
                r["fallback"] = json!(stats.gpu_fallback);
            }
            if !gpu {
                r["frame"] = frame(scene);
            }
            assert_eq!(active(), count);
            println!("{r}");
            frames += 1;
            if frames == 56 {
                wake.close();
            } else {
                wake.request_redraw();
            }
        },
    )
    .unwrap();
    assert_eq!(frames, 56);
}

pub(super) fn run() {
    check_ids();
    let args: Vec<_> = std::env::args().collect();
    let windowed = args[1] == "window";
    let scale: f32 = args[2].parse().unwrap();
    let verify = args[4] == "verify";
    let start = Instant::now();
    let size = ((360. * scale) as u32, (280. * scale) as u32);
    let mut scene = scene_for_template(size);
    if scale != 1. {
        scene.resize(size.0, size.1, scale).unwrap();
    }
    scene.set_render_timing(true);
    scene.set_appearance(if args[3] == "dark" {
        ui::Appearance::Dark
    } else {
        ui::Appearance::Light
    });
    let (notify, progress) = std::sync::mpsc::sync_channel(1);
    let mut bridge = Bridge::start(false, |_|{}, move || {
        let _ = notify.try_send(());
    })
    .unwrap();
    let mut live = Live::new();
    bridge.settle(&mut live, &mut scene, &progress).unwrap();
    let window = if windowed {
        Some(Window::mount(&mut live, &mut scene, &mut bridge.model))
    } else {
        live.sync(&mut scene, &bridge.model).unwrap();
        None
    };
    let area = viewport(&live, &scene);
    // Acknowledge only after either the full or the projected rows are in place.
    let commit = |bridge: &mut Bridge, live: &mut Live, scene: &mut Scene| {
        while bridge.session.worker.commit_view().unwrap() {
            if bridge.settle(live, scene, &progress).unwrap() {
                if let Some(w) = &window {
                    w.update(live, &bridge.model, scene, area);
                } else {
                    live.sync(scene, &bridge.model).unwrap();
                }
            }
        }
    };
    commit(&mut bridge, &mut live, &mut scene);
    if matches!(args[4].as_str(), "software" | "gpu") {
        present(scene, area, args[4] == "gpu");
        return;
    }
    let next = *live.listeners.keys().next().unwrap();
    assert_eq!(live.listeners.len(), 1);
    let fixed = live
        .order
        .iter()
        .filter(|k| k.row().is_empty() && live.mounted[*k].handle != scene.root())
        .count() as u64;
    let mut previous = HashMap::new();
    let mut input = std::io::stdin().lines();
    let mut timer = start;
    let mut original = None;
    loop {
        let stats = scene.render().unwrap();
        scene.drain_records().for_each(drop);
        let elapsed = timer.elapsed().as_secs_f64() * 1000.;
        let (top, max) = scene.scroll_range(area).unwrap();
        let [mounted, disposed] = scene.lifecycle_counts();
        let count = bridge.model.lists.values().next().unwrap().len();
        let rows = mounted - disposed - fixed;
        assert_eq!(active(), count);
        let last = ((top + 240.) / 24.).ceil() as usize;
        let first = (top / 24.).floor() as usize;
        assert_eq!(
            rows as usize,
            if windowed {
                last.min(count) - first
            } else {
                count
            }
        );
        let mut data = report(&stats);
        data["ms"] = json!(elapsed);
        data["range"] = json!([top, max]);
        data["originalTop"] = json!(original.take());
        data["rows"] = json!(rows);
        data["logical"] = json!(active());
        data["created"] = json!(rv_component_1::CREATED.load(std::sync::atomic::Ordering::Relaxed));
        data["items"] = json!(count);
        data["mounted"] = json!(mounted - fixed);
        data["disposed"] = json!(disposed);
        if verify {
            data["frame"] = frame(&scene);
            if let Some(w) = &window {
                let index = w.data.borrow();
                assert_eq!((index.ids.len(), index.labels.len()), (count, count));
                let mut current = HashMap::new();
                for (i, &(id, _)) in index.heights.iter().enumerate() {
                    let row = scene.keyed_row(area, id);
                    assert_eq!(row.is_some(), (first..last).contains(&i));
                    if let Some(row) = row {
                        if let Some(old) = previous.get(&id) {
                            assert_eq!(row, *old);
                        }
                        let Visual::Text(value, ..) = scene.properties(row).unwrap().0 else {
                            unreachable!()
                        };
                        assert_eq!(value, &index.labels[&id]);
                        current.insert(id, row);
                    }
                }
                for (id, handle) in &previous {
                    if !current.contains_key(id) {
                        assert!(scene.properties(*handle).is_err());
                    }
                }
                previous = current;
            }
        }
        println!("{data}");
        let Some(line) = input.next() else { break };
        let req: Json = serde_json::from_str(&line.unwrap()).unwrap();
        timer = Instant::now();
        if let Some(to) = req["scroll"].as_f64() {
            let delta = to - scene.scroll_range(area).unwrap().0;
            scene.wheel((80. * scale) as i32, (120. * scale) as i32, delta);
        } else if req["change"] == true {
            let action = scene.dispatch(ui::Input::Click(next));
            bridge.keyboard(&live, &mut scene).unwrap();
            if let Some(h) = action {
                bridge.input(&live, h).unwrap();
            }
            bridge.settle(&mut live, &mut scene, &progress).unwrap();
            if let Some(w) = &window {
                w.update(&live, &bridge.model, &mut scene, area);
            } else {
                live.sync(&mut scene, &bridge.model).unwrap();
            }
            commit(&mut bridge, &mut live, &mut scene);
            if !windowed {
                // The ordinary list retains a numeric offset. Only the verification
                // oracle applies the independently calculated top-key position.
                if let Some(anchor) = req["anchor"].as_f64() {
                    assert!(verify);
                    scene.render().unwrap();
                    original = Some(scene.scroll_range(area).unwrap().0);
                    scene.scroll_to(area, anchor).unwrap();
                }
            }
        } else if req["drop"] == true {
            break;
        } else {
            assert_eq!(req["stop"], true);
        }
    }
    drop((window, live, scene, bridge));
    // The worker disposes instances on its own thread.
    let wait = Instant::now();
    while active() != 0 {
        assert!(
            wait.elapsed().as_secs() < 10,
            "worker did not release row states"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    println!("{}", json!({"dropped":true}));
    assert!(input.next().is_none());
}
