#![forbid(unsafe_code)]
use ruvue_compiler::UiNode;
use ruvue_css::StyleRule;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, collections::BTreeMap, hint::black_box, rc::Rc, time::Instant};
#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;
use std::cell::Cell;
thread_local! {
 static DEEP:Cell<usize>=const{Cell::new(0)};
 static KEYS:Cell<usize>=const{Cell::new(0)};
 static REFS:Cell<usize>=const{Cell::new(0)};
}
#[derive(Debug)]
struct Tree(UiNode);
impl Clone for Tree {
    fn clone(&self) -> Self {
        DEEP.set(DEEP.get() + 1);
        Self(self.0.clone())
    }
}
fn share<T>(p: &Rc<T>) -> Rc<T> {
    REFS.set(REFS.get() + 1);
    Rc::clone(p)
}
impl Clone for Key {
    fn clone(&self) -> Self {
        KEYS.set(KEYS.get() + 1);
        Self(self.0, self.1.as_ref().map(share))
    }
}
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(usize, Option<Rc<(String, u64)>>);
include!("../../../../crates/ruvue-backend-ruvis/src/emit/mount_table.inc");

const N: usize = 1000;
const CSS: &str = ".card{min-width:96px}.card:hover{color:#123456}";
const NEW: &str = ".card{min-width:99px}.card:hover{color:#123456}";
const BODY: &str = r#"<div class="card"><span>Alpha</span></div>"#;
fn compile(body: &str, css: &str) -> (UiNode, Vec<StyleRule>) {
    let src = format!(
        r#"<template><window>{body}</window></template><script lang="rust">type State=i32;</script><style>{css}</style>"#
    );
    let c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
    (c.root, c.styles)
}
struct Module {
    tree: Rc<Tree>,
    sheet: Rc<Vec<StyleRule>>,
}
struct Instance {
    owner: usize,
    version: u64,
    module: Rc<Module>,
}
type Table = MountTable<Instance>;
fn apply(t: &mut Table, keys: &[Key], version: u64, next: &Rc<Module>) -> bool {
    if keys.is_empty()
        || keys.windows(2).any(|w| w[0] >= w[1])
        || !keys.iter().all(|k| {
            t.get(k)
                .is_some_and(|m| m.owner == 1 && m.version == version)
        })
    {
        return false;
    }
    for k in keys {
        let m = t.get_mut(k).unwrap();
        m.module = share(next);
        m.version += 1;
    }
    true
}
fn measure<T>(name: &str, mut f: impl FnMut() -> T) {
    for _ in 0..3 {
        black_box(f());
    }
    let mut data = Vec::with_capacity(51);
    for _ in 0..51 {
        DEEP.set(0);
        KEYS.set(0);
        REFS.set(0);
        let r = Region::new(ALLOC);
        let start = Instant::now();
        let result = black_box(f());
        let ns = start.elapsed().as_nanos();
        let a = r.change();
        data.push((
            ns,
            a.bytes_allocated,
            a.allocations,
            DEEP.get(),
            KEYS.get(),
            REFS.get(),
        ));
        drop(result);
    }
    data.sort_unstable();
    let ns = data[25].0;
    let p95 = data[48].0;
    data.sort_by_key(|x| x.1);
    println!(
        "{name},{ns},{p95},{},{},{},{},{}",
        data[25].1, data[25].2, data[25].3, data[25].4, data[25].5
    );
}
fn main() {
    println!(
        "case,median_ns,p95_ns,requested_bytes,allocations,tree_clones,key_clones,shared_refs"
    );
    let (root, _) = compile(BODY, CSS);
    let base = Rc::new(Module {
        tree: Rc::new(Tree(root)),
        sheet: Rc::new(ruvue_css::parse(CSS, 0).unwrap()),
    });
    for both in [true, false] {
        let mut input = (0..54)
            .map(|i| {
                CSS.replace(
                    "96px",
                    &format!("{}px", if both { 200 + i } else { 400 + i }),
                )
            })
            .collect::<Vec<_>>()
            .into_iter();
        if both {
            measure("style-unique-both", || {
                compile(BODY, &input.next().unwrap())
            });
        } else {
            measure("style-unique-isolated", || {
                ruvue_css::parse(&input.next().unwrap(), 0).unwrap()
            });
        }
    }
    for (keyed, count) in [(false, 60), (true, 60), (false, 1000)] {
        let keys: Vec<_> = (0..N)
            .map(|i| {
                Key(
                    if keyed { 0 } else { i },
                    keyed.then(|| Rc::new(("row".into(), i as u64))),
                )
            })
            .collect();
        let mut table = Table::for_order(keys.iter());
        for (i, k) in keys.iter().enumerate() {
            table.insert(
                k.clone(),
                Instance {
                    owner: usize::from(i < count),
                    version: 0,
                    module: base.clone(),
                },
            );
        }
        let label = format!("{}-{count}", if keyed { "keyed" } else { "dense" });
        let locate = || {
            table
                .iter()
                .filter(|(_, m)| m.owner == 1)
                .map(|(k, _)| k.clone())
                .collect::<Vec<_>>()
        };
        let index = locate();
        assert_eq!(index, keys[..count]);
        measure(&format!("{label}-scan"), locate);
        measure(&format!("{label}-index"), || {
            index
                .iter()
                .filter(|k| table.get(k).unwrap().owner == 1)
                .count()
        });
        let mut v = 0;
        for (name, body, css) in [
            ("template", BODY.replace("Alpha", "<span>Alpha</span>"), CSS),
            ("style", BODY.to_owned(), NEW),
            ("text", BODY.replace("Alpha", "Bravo"), CSS),
            ("attribute", BODY.replace("card", "tile"), CSS),
        ] {
            let build = || {
                let mut tree = share(&base.tree);
                let mut sheet = share(&base.sheet);
                match name {
                    "style" => sheet = Rc::new(ruvue_css::parse(css, 0).unwrap()),
                    "template" => tree = Rc::new(Tree(compile(&body, "").0)),
                    _ => {
                        let n = &mut Rc::make_mut(&mut tree).0.children[0];
                        if name == "attribute" {
                            n.attributes
                                .iter_mut()
                                .find(|a| a.name == "class")
                                .unwrap()
                                .value = "tile".into();
                        } else {
                            let leaf = &mut n.children[0].children[0];
                            leaf.raw_text = Some("Bravo".into());
                            leaf.content = Some(ruvue_compiler::Content::Literal("Bravo".into()));
                        }
                    }
                }
                Rc::new(Module { tree, sheet })
            };
            let next = build();
            if name == "template" {
                measure(&format!("{label}-scan-pair"), || {
                    for candidate in [&next, &base] {
                        let targets: Vec<_> = table
                            .iter()
                            .filter(|(_, m)| m.owner == 1)
                            .map(|(k, _)| k.clone())
                            .collect();
                        assert!(apply(&mut table, &targets, v, candidate));
                        v += 1;
                    }
                });
            }

            let (cold, linked) = compile(&body, css);
            assert_eq!(linked.len(), next.sheet.len());
            for (a, b) in linked.iter().zip(next.sheet.iter()) {
                assert!(
                    a.values
                        .iter()
                        .map(|d| &d.source)
                        .eq(b.values.iter().map(|d| &d.source))
                );
            }
            assert!(apply(&mut table, &index, v, &next));
            assert!(
                table
                    .iter()
                    .all(|(_, m)| Rc::ptr_eq(&m.module, if m.owner == 1 { &next } else { &base }))
            );
            assert!(apply(&mut table, &index, v + 1, &base));
            v += 2;
            assert_eq!(format!("{:?}", next.tree.0), format!("{cold:?}"), "{name}");
            assert_eq!(
                format!("{:?}", next.sheet),
                format!("{:?}", ruvue_css::parse(css, 0).unwrap())
            );
            if count < N {
                assert!(!apply(
                    &mut table,
                    &[keys[0].clone(), keys[count].clone()],
                    v,
                    &next
                ));
                assert_eq!(table.get(&keys[0]).unwrap().version, v);
            }
            if !keyed && count == 60 {
                measure(&format!("{name}-both"), || compile(&body, css));
                measure(&format!("{name}-isolated"), build);
            }
            measure(&format!("{label}-{name}-pair"), || {
                assert!(apply(&mut table, &index, v, &next));
                assert!(apply(&mut table, &index, v + 1, &base));
                v += 2;
            });
            assert!(!apply(&mut table, &index, v - 1, &next));
            assert!(table.iter().all(|(_, m)| Rc::ptr_eq(&m.module, &base)
                && m.version == if m.owner == 1 { v } else { 0 }));
        }
    }
}
