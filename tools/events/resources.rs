//! Run the generated image worker with deterministic application transport barriers.
use ruvis::ui::{self, Change, Handle, Scene, Visual};
use ruvue_runtime::events::Kind;
use ruvue_runtime::images::{ImageLoader, set_image_loader};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(usize, Option<String>);
include!("../../crates/ruvue-backend-ruvis/src/emit/mount_table.inc");
type ImageEvent = (Handle, ruvue_runtime::events::Kind);
use ruvue_runtime::images::css_url as background_url;
enum Inline {
    BackgroundImage(Option<String>),
}
type ViewTable<T> = &'static [T];
struct Template {
    fonts: &'static [FontSpec],
    font_masks: &'static [u16],
    interaction: [((), (), (), (), (), (), (), (), (), Option<&'static str>); 1],
    editor_style: fn(usize) -> (f32, u16, ui::TextStyle),
    background_image: Option<ImageSpec>,
    image: Option<ImageSpec>,
}
impl Template {
    fn editor_ink(&self, variant: usize, _inline: &[Inline]) -> ui::Ink {
        assert_eq!(variant, 0);
        ui::Ink::Rgba(0x000000ff)
    }
}
struct Mounted {
    inline: Vec<Inline>,
    handle: Handle,
    generation: Option<String>,
    text: Option<String>,
    label: Option<String>,
    variant: usize,
}

include!("../../crates/ruvue-backend-ruvis/src/emit/images.inc");

static SPECS: [Template; 1] = [Template {
    fonts: &[],
    font_masks: &[],
    interaction: [((), (), (), (), (), (), (), (), (), None)],
    editor_style: |_| (16., 400, Default::default()),
    background_image: None,
    image: Some(ImageSpec {
        src: None,
        lookup: |_| None,
        styles: &[(ui::ImageFit::Contain, [0.5; 2], 0., false, None)],
    }),
}];

struct Barrier(mpsc::Sender<String>, Mutex<mpsc::Receiver<()>>);
impl ImageLoader for Barrier {
    fn load(&self, _: &str) -> Result<Vec<u8>, String> {
        unreachable!()
    }
    fn load_cancellable(&self, source: &str, cancelled: &AtomicBool) -> Result<Vec<u8>, String> {
        self.0.send(source.to_owned()).unwrap();
        self.1
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        if source.ends_with("abort") {
            cancelled.store(true, Ordering::Release);
        }
        self.0
            .send(format!("cancelled={}", cancelled.load(Ordering::Acquire)))
            .unwrap();
        if source.ends_with("bad") {
            return Err("unavailable".into());
        }
        Ok(include_bytes!("shape.svg").to_vec())
    }
}

#[test]
fn only_current_subscribers_receive_completions() {
    let (tx, rx) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    set_image_loader(Barrier(tx, Mutex::new(gate))).unwrap();
    let next = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let mut scene = Scene::new(200, 100, 1.).unwrap();
    let mut add = || {
        scene
            .append(scene.root(), Default::default(), Visual::Empty)
            .unwrap()
    };
    let a = add();
    let b = add();
    let mut images = Images::default();
    let (notify, ready) = mpsc::channel();
    images.wake(move || notify.send(()).unwrap());
    let finish = |cancelled: bool| {
        release.send(()).unwrap();
        assert_eq!(next(), format!("cancelled={cancelled}"));
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
    };
    let row = |handle| Mounted {
        handle,
        generation: None,
        text: Some("demo://shared".into()),
        label: None,
        inline: Vec::new(),
        variant: 0,
    };
    let ka = Key(0, Some("a".into()));
    let kb = Key(0, Some("b".into()));
    let mut rows = MountTable::default();
    rows.insert(ka.clone(), row(a));
    rows.insert(kb.clone(), row(b));
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    assert_eq!(next(), "demo://shared");
    assert_eq!(images.serial, 1);
    assert_eq!(drag_image_uri(&SPECS[0], &rows[&ka]), Some("demo://shared"));
    rows.get_mut(&ka).unwrap().text = Some("demo://bad".into());
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    finish(false);
    assert_eq!(next(), "demo://bad");
    assert_eq!(images.pump(&mut scene, false).unwrap(), [(b, Kind::Load)]);
    assert!(matches!(scene.properties(a).unwrap().0, Visual::Empty));
    // A recycled handle with the same URL but a new generation owns a new ticket.
    rows.get_mut(&ka).unwrap().generation = Some("second".into());
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    finish(true);
    assert_eq!(next(), "demo://bad");
    assert!(images.pump(&mut scene, false).unwrap().is_empty());
    assert_eq!(images.failure(&ka), None);
    finish(false);
    assert_eq!(images.pump(&mut scene, true).unwrap(), [(a, Kind::Error)]);
    assert!(images.failure(&ka).is_some());
    rows.get_mut(&ka).unwrap().text = Some("demo://gone".into());
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    assert_eq!(next(), "demo://gone");
    rows.remove(&ka);
    scene.remove(a).unwrap();
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    finish(true);
    assert!(!images.pending());
    rows.get_mut(&kb).unwrap().text = Some("demo://latest".into());
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    assert_eq!(next(), "demo://latest");
    finish(false);
    assert_eq!(images.pump(&mut scene, true).unwrap(), [(b, Kind::Load)]);
    assert!(images.pump(&mut scene, false).unwrap().is_empty());
    assert!(matches!(scene.properties(b).unwrap().0, Visual::Picture(_)));
    let new_key = Key(0, Some("replacement".into()));
    rows.insert(new_key.clone(), row(b));
    rows.remove(&kb);
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    assert_eq!(next(), "demo://shared");
    assert!(matches!(scene.properties(b).unwrap().0, Visual::Empty));
    finish(false);
    assert_eq!(images.pump(&mut scene, true).unwrap(), [(b, Kind::Load)]);
    let reused = rows.get_mut(&new_key).unwrap();
    reused.generation = Some("new item".into());
    reused.text = Some("demo://bad".into());
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    assert_eq!(next(), "demo://bad");
    finish(false);
    assert_eq!(images.pump(&mut scene, true).unwrap(), [(b, Kind::Error)]);
    assert!(matches!(scene.properties(b).unwrap().0, Visual::Empty));
    rows.get_mut(&new_key).unwrap().text = Some("demo://abort".into());
    images.sync(&mut scene, &rows, &SPECS).unwrap();
    assert_eq!(next(), "demo://abort");
    finish(true);
    let events = images.pump(&mut scene, true).unwrap();
    assert_eq!(events, [(b, Kind::Abort)]);
    let tree = crate::input::InputTree::default();
    let root = tree.mount(scene.root(), None).unwrap();
    let target = tree.mount(b, Some(root)).unwrap();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    for (at, capture) in [(root, true), (target, false), (root, false)] {
        let seen = seen.clone();
        tree.router
            .listen(
                at,
                Kind::Abort,
                ruvue_runtime::events::Options {
                    capture,
                    ..Default::default()
                },
                move |_, ctx| {
                    assert_eq!(ctx.target(), target);
                    assert!(!ctx.event.cancelable());
                    seen.borrow_mut().push(at);
                },
            )
            .unwrap();
    }
    tree.image_events(&events);
    assert_eq!(*seen.borrow(), [root, target]);
    assert!(images.pump(&mut scene, false).unwrap().is_empty());
    assert!(!images.pending());
    assert_eq!(images.failure(&new_key), None);
}

#[test]
fn css_face_retires_on_unmount_and_stale_jobs_cannot_register() {
    static FONTS: [Template; 1] = [Template {
        fonts: &[FontSpec {
            family: "Brand",
            alias: "Brand",
            files: &[("@assets/brand.ttf", false, |_| {
                Ok(std::borrow::Cow::Borrowed(include_bytes!(
                    "../../vendor/ruvis/tools/settings/InterVariable.ttf"
                )))
            })],
        }],
        font_masks: &[1],
        interaction: [((), (), (), (), (), (), (), (), (), None)],
        editor_style: |_| (16., 400, Default::default()),
        background_image: None,
        image: None,
    }];
    let mut scene = Scene::new(100, 100, 1.).unwrap();
    let key = Key(0, None);
    let mut rows = MountTable::default();
    rows.insert(
        key.clone(),
        Mounted {
            inline: Vec::new(),
            handle: scene.root(),
            generation: None,
            text: None,
            label: None,
            variant: 0,
        },
    );
    let mut jobs = Images::default();
    assert!(css_font_declared(&FONTS, "bRaNd"));
    jobs.sync(&mut scene, &rows, &FONTS).unwrap();
    let old = jobs.fonts["Brand"]
        .request
        .ticket
        .as_ref()
        .unwrap()
        .cancelled
        .clone();
    let row = rows.remove(&key).unwrap();
    jobs.sync(&mut scene, &rows, &FONTS).unwrap();
    assert!(old.is_cancelled());
    assert!(!jobs.pending());
    rows.insert(key.clone(), row);
    jobs.sync(&mut scene, &rows, &FONTS).unwrap();
    assert!(jobs.pump(&mut scene, true).unwrap().is_empty());
    let face = jobs.fonts["Brand"].face.clone().unwrap();
    // Keep the same descriptor, change the ordered source list.
    // Old completions must not survive the source list change.
    static REVISED: [Template; 1] = [Template {
        fonts: &[FontSpec {
            family: "Brand",
            alias: "Brand",
            files: &[
                ("demo://broken", true, |_| Err("failed".into())),
                ("@assets/brand.ttf", false, |_| {
                    Ok(std::borrow::Cow::Borrowed(include_bytes!(
                        "../../vendor/ruvis/tools/settings/InterVariable.ttf"
                    )))
                }),
            ],
        }],
        font_masks: &[1],
        interaction: [((), (), (), (), (), (), (), (), (), None)],
        editor_style: |_| (16., 400, Default::default()),
        background_image: None,
        image: None,
    }];
    jobs.sync(&mut scene, &rows, &REVISED).unwrap();
    assert!(!scene.unregister_font("Brand", &face).unwrap());
    jobs.pump(&mut scene, true).unwrap();
    assert_eq!(jobs.fonts["Brand"].index, 1);
    let face = jobs.fonts["Brand"].face.clone().unwrap();
    jobs.sync(&mut scene, &rows, &REVISED).unwrap();
    assert!(!jobs.pending());
    rows.remove(&key);
    jobs.sync(&mut scene, &rows, &FONTS).unwrap();
    assert!(jobs.fonts.is_empty());
    assert!(!scene.unregister_font("Brand", &face).unwrap());
}

#[test]
fn font_associations_are_independent_and_reversible() {
    let bytes = &include_bytes!("../../vendor/ruvis/tools/settings/InterVariable.ttf")[..];
    let face = ui::Typeface::from_bytes(bytes).unwrap();
    let other = ui::Typeface::from_bytes(bytes.to_vec()).unwrap();
    let mut scene = Scene::new(100, 100, 1.).unwrap();
    scene.register_font("Probe", &face).unwrap();
    scene.register_font("Probe", &other).unwrap();
    assert!(scene.unregister_font("Probe", &face).unwrap());
    assert!(!scene.unregister_font("Probe", &face).unwrap());
    assert!(scene.unregister_font("Probe", &other).unwrap());
}
