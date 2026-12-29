type Wire = rvui::SharedView;

// Binary hosts install one immutable document per process. Project only once,
// then release the input rows. Each window still owns its own Live, bindings
// and Scene. No mounted handles or interaction state enter this table.
struct TemplateTree {
    rows: std::sync::Mutex<Vec<rvui::SharedNode>>,
    specs: std::sync::OnceLock<ViewTable<Template>>,
    password: bool,
    windowed: bool,
    mount_capacity: usize,
}
impl TemplateTree {
    fn new(rows: Vec<rvui::SharedNode>) -> Self {
        Self {
            // Use a hint only for immutable trees with a known expansion.
            // Repeats, conditional branches and windows use normal growth.
            // Larger scenes still grow normally beyond the renderer hint limit.
            mount_capacity: if rows.len() > 32_768 || rows.iter().any(|n| {
                let b = &n.bindings;
                b.list.is_some() || b.condition.is_some() || b.windowed
            }) { 0 } else { rows.len() },
            password: rows.iter().any(|n| n.bindings.password),
            windowed: rows.iter().any(|n| n.bindings.windowed),
            rows: std::sync::Mutex::new(rows),
            specs: std::sync::OnceLock::new(),
        }
    }
}
// Older pinned renderers expose only Scene::new. Rust resolves an inherent
// constructor first when the renderer supports layout preallocation.
#[allow(dead_code)]
trait SceneCapacity: Sized {
    fn with_capacity(width: u32, height: u32, scale: f32, nodes: usize) -> Result<Self, ui::Error>;
}
impl SceneCapacity for Scene {
    fn with_capacity(width: u32, height: u32, scale: f32, _: usize) -> Result<Self, ui::Error> {
        Self::new(width, height, scale)
    }
}
fn scene_for_template(size: (u32, u32)) -> Scene {
    Scene::with_capacity(size.0, size.1, 1., document().tree.mount_capacity).unwrap()
}
fn templates() -> ViewTable<Template> {
    let tree = &document().tree;
    tree.specs
        .get_or_init(|| {
            let mut rows = tree.rows.lock().unwrap();
            let result = project_templates(&rows);
            // Drop the backing allocation as well as the individual records.
            *rows = Vec::new();
            result
        })
        .clone()
}

// Taffy's compact lengths can carry thread-local pointers. Only IDs and
// viewport sensitivity cross threads, never a decoded Style or a Scene.
type LocalPaint = (Style, Visual, Extras, Effects);
type LayoutBase = (usize, std::rc::Rc<Style>);
fn with_paint<T>(id: usize, literal: bool, read: impl FnOnce(&LocalPaint, &LayoutBase) -> T) -> T {
    thread_local! {
        static BASES: Vec<LayoutBase> = layout_bases(&document().styles);
        static PAINTS: std::cell::RefCell<HashMap<(usize,bool),LocalPaint>> = Default::default();
    }
    BASES.with(|bases| {
        PAINTS.with(|paints| {
            let mut paints = paints.borrow_mut();
            let base = &bases[id];
            let value = paints.entry((id, literal)).or_insert_with(|| {
                let source = &document().styles[id];
                decode_style(
                    source,
                    literal,
                    decode_layout(&source.layout, [0., 0.], base),
                )
            });
            read(value, base)
        })
    })
}
