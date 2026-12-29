type Wire = rvui::SharedView;

// Binary hosts install one immutable document per process. Project only once,
// then release the input rows. Each window still owns its own Live, bindings
// and Scene. No mounted handles or interaction state enter this table.
struct TemplateTree {
    rows: std::sync::Mutex<Vec<rvui::SharedNode>>,
    specs: std::sync::OnceLock<ViewTable<Template>>,
    password: bool,
    windowed: bool,
}
impl TemplateTree {
    fn new(rows: Vec<rvui::SharedNode>) -> Self {
        Self {
            password: rows.iter().any(|n| n.bindings.password),
            windowed: rows.iter().any(|n| n.bindings.windowed),
            rows: std::sync::Mutex::new(rows),
            specs: std::sync::OnceLock::new(),
        }
    }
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
