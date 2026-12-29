type Wire = rvui::SharedView;

// Binary hosts install one immutable document per process. Project only once,
// then release the input rows. Each window still owns its own Live, bindings
// and Scene. No mounted handles or interaction state enter this table.
struct TemplateTree {
    classes: std::sync::OnceLock<QueryStore>,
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
            classes: Default::default(),
            rows: std::sync::Mutex::new(rows),
            specs: std::sync::OnceLock::new(),
        }
    }
}
// Reflected class names are used only while borrowing the installed document.
// Keep their bytes here instead of promoting them to process-wide ABI symbols.
// Drop both interning maps with the input rows. Ranges retain ordering, duplicate
// names and each occurrence's two independent predicates.
struct QueryClasses(std::ops::Range<u32>);
#[derive(Default)]
struct QueryStore {
    names: String,
    ends: Vec<u32>,
    masks: Vec<(usize,usize)>,
    entries: Vec<(u32,u32)>,
}
impl QueryClasses {
    fn iter(&self) -> impl Iterator<Item=(&'static str,usize,usize)> {
        let store=document().tree.classes.get().expect("unprojected classes");
        let range=self.0.start as usize..self.0.end as usize;
        store.entries[range].iter().map(move |&(name,id)|{
            let i=name as usize;
            let start=if i==0 {0} else {store.ends[i-1] as usize};
            let (g,l)=store.masks[id as usize];
            (&store.names[start..store.ends[i] as usize],g,l)
        })
    }
}
#[derive(Default)]
struct QueryBuilder<'a> {
    ids: HashMap<(usize,usize),u32>,
    strings: HashMap<&'a str,u32>,
    store: QueryStore,
}
impl<'a> QueryBuilder<'a> {
    fn append(&mut self, classes:&'a [(String,usize,usize)])->QueryClasses {
        let start=self.store.entries.len();
        for (name,g,l) in classes {
            let index=*self.ids.entry((*g,*l)).or_insert_with(||{
                let i=u32::try_from(self.store.masks.len()).expect("class table overflow");
                self.store.masks.push((*g,*l));
                i
            });
            let key=*self.strings.entry(name.as_str()).or_insert_with(||{
                let id=self.store.ends.len();
                let end=self.store.names.len()+name.len();
                assert!(end+64*(id+1)<=16<<20,"Class symbol budget exceeded");
                self.store.names.push_str(name);
                self.store.ends.push(end as u32);
                id as u32
            });
            self.store.entries.push((key,index));
        }
        QueryClasses(start as u32..u32::try_from(self.store.entries.len()).expect("class list overflow"))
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
