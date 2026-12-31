use ruvue_backend_ruvis::compile_program;
use ruvue_view::binary::{self, View};

use std::path::Path;

fn example() -> Vec<u8> {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rust-tasks/App.rv");
    let program = compile_program(&entry).unwrap();
    program.binary_view("software", "desktop").unwrap()
}

#[test]
fn typed_tables_and_plan_round_trip_without_json() {
    let bytes = example();
    assert!(bytes.starts_with(b"RVUI"));
    let mut marks = Vec::new();
    let view: View = binary::decode_measured(&bytes, |phase| marks.push(phase)).unwrap();
    assert_eq!(marks, ["plan_begin", "plan_end"]);
    view.validate_tables().unwrap();
    let plan = view.bridge.as_ref().unwrap().plan.as_ref().unwrap();
    assert!(!plan.events.is_empty());
    assert!(plan.sites.len() > 1);
    assert_eq!(binary::encode(view).unwrap(), bytes);
    assert_eq!(example(), bytes);
}

#[test]
fn reject_corruption_and_invalid_table_references() {
    let bytes = example();
    for end in [0, 4, 19, 20, bytes.len() - 1] {
        assert!(binary::decode(&bytes[..end]).is_err());
    }
    for index in [0, 4, 6, 8, 12, 16, 20, bytes.len() - 1] {
        let mut broken = bytes.clone();
        broken[index] ^= 1;
        assert!(binary::decode(&broken).is_err());
    }
    let mut view: View = binary::decode(&bytes).unwrap();
    view.nodes[1].parent = Some(1);
    assert!(view.validate_tables().is_err());
    view.nodes[1].parent = Some(0);
    view.nodes[0].styles[0] = view.styles.len();
    assert!(view.validate_tables().is_err());
}

#[test]
fn placeholder_visibility_uses_a_checked_relation_flag() {
    let mut view: View = binary::decode(&example()).unwrap();
    view.nodes[1].relations = vec![[1 << 21, 0, 256 | 128, 0]];
    view.validate_tables().unwrap();
    let mut restored: View = binary::decode(&binary::encode(view).unwrap()).unwrap();
    assert_eq!(restored.nodes[1].relations, [[1 << 21, 0, 384, 0]]);
    let row = [1 << 21, 15, 1 | (256 << 9) | (1 << 19), (1 << 13) | 128];
    restored.nodes[1].relations[0] = row;
    let mut restored: View = binary::decode(&binary::encode(restored).unwrap()).unwrap();
    assert_eq!(restored.nodes[1].relations[0], row);
    restored.nodes[1].relations[0][3] |= 1 << 8;
    assert!(restored.validate_tables().is_err());
    restored.nodes[1].relations[0] = row;
    restored.nodes[1].relations[0][2] = 1 << 20;
    assert!(restored.validate_tables().is_err());
}

#[test]
fn scalar_programs_round_trip_and_reject_invalid_references() {
    use binary::scalar::{CssScalar::*, CssStep::*};
    let mut view: View = binary::decode(&example()).unwrap();
    let style = view.nodes[0].styles[0];
    let slot = view.nodes[0].bindings.inline.len();
    view.nodes[0]
        .bindings
        .inline
        .push(("--level".into(), "level".into()));
    let code = vec![
        Read(0, slot),
        Literal(Number(2.)),
        Fallback,
        Literal(Px(12.)),
        Mul,
    ];
    view.styles[style]
        .measures
        .push(("padding-left".into(), code.clone()));
    let mut view: View = binary::decode(&binary::encode(view).unwrap()).unwrap();
    assert_eq!(view.styles[style].measures[0].1, code);
    for bad in [
        vec![Read(1, slot)],
        vec![Read(0, slot + 1)],
        vec![Mul],
        vec![Literal(Number(1.)); 2],
        vec![Literal(Px(f32::NAN))],
    ] {
        view.styles[style].measures[0].1 = bad;
        assert!(view.validate_tables().is_err());
    }
    view.styles[style].measures[0] = ("color".into(), code);
    assert!(view.validate_tables().is_err());
}

#[test]
fn extended_paint_round_trip_and_invalid_stops() {
    use binary::{LayerField, LayerFill};
    let mut view: View = binary::decode(&example()).unwrap();
    let fill = LayerFill {
        field: LayerField::Conic([0.5; 2], -0.25),
        stops: vec![(0., 0xff0000ff), (1., 0x0000ffff)],
    };
    let mask = LayerFill {
        field: LayerField::Radial([0.5; 2], [0.25, 0.5]),
        stops: vec![(0., 255), (1., 0)],
    };
    let fx = &mut view.styles[0].effects;
    fx.layer_background = Some(fill.clone());
    fx.layer_mask = Some(mask.clone());
    let mut decoded: View = binary::decode(&binary::encode(view).unwrap()).unwrap();
    assert_eq!(decoded.styles[0].effects.layer_background, Some(fill));
    assert_eq!(decoded.styles[0].effects.layer_mask, Some(mask));
    decoded.styles[0].effects.layer_mask.as_mut().unwrap().stops[1].0 = 0.;
    assert!(
        binary::encode(decoded)
            .and_then(|bytes| binary::decode(&bytes))
            .is_err()
    );
}

#[test]
fn constraint_flags_preserve_both_polarities_and_reject_stray_metadata() {
    let mut view: View = binary::decode(&example()).unwrap();
    let row = [1 << 21, 0, (1 << 21) | (1 << 24) | (1 << 27) | (1 << 29), 0];
    view.nodes[1].relations = vec![row];
    let mut restored: View = binary::decode(&binary::encode(view).unwrap()).unwrap();
    assert_eq!(restored.nodes[1].relations, [row]);
    for invalid in [1 << 20, 1 << 29, 1 << 30, (1 << 30) | (1 << 23)] {
        restored.nodes[1].relations[0][2] = invalid;
        assert!(restored.validate_tables().is_err());
    }
}

#[test]
fn relative_paths_only_depend_on_lower_slots() {
    let mut view: View = binary::decode(&example()).unwrap();
    let row = [1 << 23, 30, 1 << 21, 0];
    view.nodes[1].relations = vec![row];
    let mut restored: View = binary::decode(&binary::encode(view).unwrap()).unwrap();
    assert_eq!(restored.nodes[1].relations, [row]);
    for invalid in [0, 1 << 20, 3 << 21, 1 << 23, 1 << 24] {
        restored.nodes[1].relations[0][2] = invalid;
        assert!(restored.validate_tables().is_err());
    }
}

#[test]
fn compact_and_debug_tables_agree() {
    for path in [
        "examples/rust-counter/Counter.rv",
        "examples/motion/App.rv",
        "examples/rust-tasks/App.rv",
        "examples/people/Rust.rv",
    ] {
        let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path);
        let p = compile_program(&entry).unwrap();
        let json = p.development_ir("software", "desktop").unwrap();
        let bytes = p.binary_view("software", "desktop").unwrap();
        assert!(bytes.len() < serde_json::to_vec(&json).unwrap().len());
        let decoded: View = binary::decode(&bytes).unwrap();
        let mut foreign = json.clone();
        foreign["engine"] = serde_json::json!("unknown");
        assert!(
            serde_json::from_value::<View>(foreign)
                .unwrap()
                .validate_tables()
                .is_err()
        );
        let expected: View = serde_json::from_value(json).unwrap();
        assert_eq!(
            serde_json::to_value(decoded).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
        let source = p.release_host("software", "desktop", "");
        assert!(source.contains("rvui::decode_shared_measured"));
        assert!(source.contains("type Wire = rvui::SharedView;"));
        assert!(source.contains("OnceLock<ViewTable<Template>>"));
        assert!(!source.contains("document().nodes"));
        for marker in [
            "publish_focus",
            "listener_eligible",
            "can_cancel_composition",
        ] {
            assert!(!source.contains(&format!("/* @{marker} */")));
        }
        assert!(source.contains("struct TemplateOptions {"));
        assert!(!source.contains("serde_json::from_slice(&bytes)"));
        assert!(!source.contains("type Wire = serde_json::Value"));
    }
}

#[test]
fn reject_stale_ir_and_short_or_foreign_prefixes() {
    let bytes = example();
    assert!(binary::check_prefix(&bytes[..7]).is_err());
    assert!(binary::check_prefix(&bytes[..8]).is_ok());
    assert!(binary::check_prefix(b"RVUI\x05\0\0\0").is_err());
    assert!(binary::check_prefix(b"RVUI\x06\0\0\0").is_err());
    assert!(binary::check_prefix(b"RVUI\x07\0\0\0").is_err());
    assert!(binary::check_prefix(b"RVUI\x08\0\0\0").is_err());
    assert!(binary::check_prefix(b"RVUI\x09\0\0\0").is_err());
    assert!(binary::check_prefix(b"RVUI\x0a\0\0\0").is_err());
    assert!(binary::check_prefix(b"RVUI\x0b\0\0\0").is_err());
    let mut view = binary::decode(&bytes).unwrap();
    view.version -= 1;
    assert!(binary::encode(view).unwrap_err().contains("rebuild"));
}

#[test]
fn indexed_rows_borrow_a_single_utf8_pool() {
    let bytes = example();
    assert_eq!(&bytes[..8], b"RVUI\x0c\0\0\0");
    let a = binary::Archive::open(&bytes).unwrap();
    let view = binary::decode(&bytes).unwrap();
    let unique: std::collections::BTreeSet<_> = (0..a.string_count())
        .map(|i| a.string(i as u32).unwrap())
        .collect();
    assert_eq!(unique.len(), a.string_count());
    assert!(a.string(u32::MAX).is_none());
    assert!(a.node(usize::MAX).is_none());
    assert!(a.style(a.style_count()).is_none());
    assert_eq!(a.node_count(), view.nodes.len());
    assert_eq!(a.style_count(), view.styles.len());
    for i in (0..a.node_count()).rev() {
        let row = a.node(i).unwrap();
        assert!(bytes.as_ptr_range().contains(&row.tag.as_ptr()));
        assert_eq!(row.parent, view.nodes[i].parent);
        assert_eq!(
            serde_json::to_value(a.read_node(i).unwrap()).unwrap(),
            serde_json::to_value(&view.nodes[i]).unwrap()
        );
    }
    for i in (0..a.style_count()).rev() {
        assert_eq!(a.style(i).unwrap().transition, view.styles[i].transition);
        assert_eq!(
            serde_json::to_value(a.read_style(i).unwrap()).unwrap(),
            serde_json::to_value(&view.styles[i]).unwrap()
        );
    }
}

#[test]
fn reject_invalid_query_bindings() {
    for (global, local) in [(1, 8192), (3, 0), (0, 1), (0, 16384), (0, 24576), (16, 0)] {
        let mut view = binary::decode(&example()).unwrap();
        view.nodes[1].classes = vec![".active".into()];
        view.nodes[1].query_classes = vec![("active".into(), global, local)];
        assert!(binary::encode(view).is_err());
    }
}

#[test]
fn query_classes_round_trip_with_fractional_viewports() {
    let mut view = binary::decode(&example()).unwrap();
    view.breakpoints = vec![575.98];
    view.switches = view.switches.max(1);
    view.nodes[1].classes = vec![".active".into()];
    view.nodes[1].query_classes = vec![
        ("literal".into(), 0, 0),
        ("switch".into(), 1, 0),
        ("local".into(), 0, 8192),
    ];
    let bytes = binary::encode(view).unwrap();
    assert_eq!(bytes[4..8], (binary::FORMAT as u32).to_le_bytes());
    let decoded = binary::decode(&bytes).unwrap();
    assert_eq!(decoded.nodes[1].query_classes[2], ("local".into(), 0, 8192));
    assert_eq!(decoded.breakpoints, [575.98]);
    assert_eq!(binary::encode(decoded).unwrap(), bytes);
}

#[test]
fn only_current_format_with_or_without_query_classes() {
    for version in (0..binary::FORMAT as u32).chain([binary::FORMAT as u32 + 1, u32::MAX]) {
        let mut bytes = example();
        bytes[4..8].copy_from_slice(&version.to_le_bytes());
        assert!(binary::Archive::open(&bytes).is_err());
        assert!(binary::decode(&bytes).is_err());
    }
    for widths in [vec![], vec![480., 576.], vec![575.98, 576.]] {
        let mut view = binary::decode(&example()).unwrap();
        for node in &mut view.nodes {
            node.query_classes.clear();
        }
        view.breakpoints = widths.clone();
        let bytes = binary::encode(view).unwrap();
        assert_eq!(bytes[4..8], (binary::FORMAT as u32).to_le_bytes());
        assert_eq!(binary::decode(&bytes).unwrap().breakpoints, widths);
    }
    for invalid in [vec![f32::NAN], vec![-1.], vec![576., 575.98]] {
        let mut view = binary::decode(&example()).unwrap();
        view.breakpoints = invalid;
        assert!(binary::encode(view).is_err());
    }
}

#[test]
fn fixed_windowing_is_independent_from_scrollbar_visibility() {
    let mut view: View = binary::decode(&example()).unwrap();
    for (fixed, thumbs) in [(true, false), (true, true), (false, true), (false, false)] {
        view.nodes[0].bindings.windowed = fixed;
        view.nodes[0].bindings.scrollbars = thumbs;
        let bytes = binary::encode(view).unwrap();
        view = binary::decode(&bytes).unwrap();
        assert_eq!(view.nodes[0].bindings.windowed, fixed);
        assert_eq!(view.nodes[0].bindings.scrollbars, thumbs);
    }
}

#[test]
fn cargo_renderer_selects_gpu_diagnostics_without_application_feature_flags() {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rust-tasks/App.rv");
    let program = compile_program(&entry).unwrap();
    let desktop = ruvue_backend_ruvis::desktop_host(true);
    for renderer in ["software", "gpu"] {
        for host in [
            program.static_cargo_host(renderer, desktop),
            program.prepared_host(renderer, desktop),
        ] {
            let gpu = host.split_once("let gpu=payload!").unwrap().0.trim_end();
            let expected = if renderer == "gpu" { "all()" } else { "any()" };
            assert!(gpu.ends_with(&format!("#[cfg({expected})]")));
            let before = host
                .split_once("scene.prefer_gpu(true)")
                .unwrap()
                .0
                .trim_end();
            assert!(before.ends_with(&format!("#[cfg({expected})]")));
        }
    }
}

#[test]
fn dimension_comparison_tables() {
    use binary::{LayoutValue, Length};
    let mut view: View = binary::decode(&example()).unwrap();
    for (op, n, percent, valid) in [
        (2, 3, 0., true),
        (0, 1, 0., true),
        (3, 1, 0., false),
        (2, 2, 0., false),
        (0, 0, 0., false),
        (1, 1, 1., false),
    ] {
        let terms = (0..n)
            .map(|_| Length {
                px: 1.,
                vw: 0.,
                vh: 0.,
                percent,
            })
            .collect();
        view.styles[0]
            .layout
            .insert("size.width".into(), LayoutValue::Comparison(op, terms));
        assert_eq!(view.validate_tables().is_ok(), valid);
        if valid {
            view = binary::decode(&binary::encode(view).unwrap()).unwrap();
        }
    }
}

#[test]
fn compositing_roundtrip_and_bounds() {
    use binary::{Composite, LayerFilter};
    let mut view: View = binary::decode(&example()).unwrap();
    let value = Composite {
        filters: vec![
            LayerFilter::Blur(2.),
            LayerFilter::Matrix([0.5; 20]),
            LayerFilter::Shadow([-2., 4.], 3., 0x12345678),
        ],
        backdrop: 8.,
        blend: 1,
    };
    view.styles[0].effects.composite = value.clone();
    let mut view: View = binary::decode(&binary::encode(view).unwrap()).unwrap();
    assert_eq!(view.styles[0].effects.composite, value);
    view.styles[0].effects.composite.blend = 16;
    assert!(view.validate_tables().is_err());
}

#[test]
fn viewport_orientation_and_motion_round_trip_independently() {
    let bytes = example();
    for orientation in [false, true] {
        for motion in [false, true] {
            let mut view = binary::decode(&bytes).unwrap();
            view.orientation_media = orientation;
            view.motion_media = motion;
            let encoded = binary::encode(view).unwrap();
            if !orientation && !motion {
                assert_eq!(encoded, bytes);
            }
            let restored = binary::decode(&encoded).unwrap();
            assert_eq!(restored.orientation_media, orientation);
            assert_eq!(restored.motion_media, motion);
        }
    }
}

#[test]
fn extra_viewport_axes_round_trip_and_validate() {
    let mut view = binary::decode(&example()).unwrap();
    view.extra_axes = [vec![120.5, 240.], vec![1., 4. / 3.]];
    view.resolution = vec![1.25, 2.];
    view.orientation_media = true;
    view.motion_media = true;
    let expected = view.extra_axes.clone();
    let mut restored = binary::decode(&binary::encode(view).unwrap()).unwrap();
    assert_eq!(restored.extra_axes, expected);
    assert_eq!(restored.resolution, vec![1.25, 2.]);
    assert!(restored.orientation_media && restored.motion_media);
    for invalid in [
        vec![1., 1.],
        vec![-1.],
        vec![f32::NAN],
        vec![f32::INFINITY],
        vec![2., 1.],
    ] {
        restored.extra_axes[1] = invalid;
        assert!(restored.validate_tables().is_err());
    }
}

#[test]
fn starting_values_roundtrip_and_reject_mismatched_tracks() {
    use binary::motion::{CssPlan, CssValue};
    let mut view = binary::decode(&example()).unwrap();
    let mut plan = CssPlan::default();
    plan.starting
        .push(("opacity".into(), CssValue::Scalar(0.2)));
    view.styles[0].effects.motion = Some(plan.clone());
    let encoded = binary::encode(view).unwrap();
    let mut restored = binary::decode(&encoded).unwrap();
    assert_eq!(restored.styles[0].effects.motion.as_ref(), Some(&plan));
    plan.starting[0].0 = "translate".into();
    restored.styles[0].effects.motion = Some(plan);
    assert!(
        binary::encode(restored)
            .and_then(|b| binary::decode(&b))
            .is_err()
    );
}

#[test]
fn background_layers_round_trip_in_order_and_validate_together() {
    use binary::{LayerField, LayerFill};
    let mut view = binary::decode(&example()).unwrap();
    let fill = LayerFill {
        field: LayerField::Linear([0., 0.], [0., 1.]),
        stops: vec![(0., 0x11223344), (1., 0xff0000ff)],
    };
    let fx = &mut view.styles[0].effects;
    fx.layer_background = Some(fill.clone());
    fx.underlays = vec![fill.clone(); 14];
    let mut decoded = binary::decode(&binary::encode(view).unwrap()).unwrap();
    let fx = &mut decoded.styles[0].effects;
    assert_eq!(fx.underlays, vec![fill.clone(); 14]);
    fx.underlays.push(fill);
    assert!(decoded.validate_tables().is_err());
    decoded.styles[0].effects.underlays.truncate(1);
    decoded.styles[0].effects.layer_background = None;
    assert!(decoded.validate_tables().is_err());
}

#[test]
fn named_grid_metadata_roundtrips_and_rejects_invalid_geometry() {
    use binary::{GridValue as G, LayoutValue};
    let mut view: View = binary::decode(&example()).unwrap();
    let areas = "grid_template_areas";
    let names = "grid_template_row_names";
    let line = "grid_column.start";
    for (key, value, ok) in [
        (names, G::Names(vec![vec!["列".into()], vec![]]), true),
        (names, G::Names(vec![vec![]; 258]), false),
        (names, G::Names(vec![vec![String::new()], vec![]]), false),
        (line, G::Line("a".into(), -2), true),
        (line, G::Span("a".into(), 2), true),
        (line, G::Line("a".into(), 32768), false),
        (line, G::Span("b".into(), 65535), false),
        (names, G::Line("a".into(), 1), false),
        (
            areas,
            G::Areas(1, 2, vec![("a".into(), [1, 1, 2, 3])]),
            true,
        ),
        (
            areas,
            G::Areas(1, 2, vec![("a".into(), [1, 1, 2, 4])]),
            false,
        ),
        (
            areas,
            G::Areas(1, 2, vec![("a".into(), [0, 1, 2, 3])]),
            false,
        ),
        (
            areas,
            G::Areas(
                1,
                2,
                vec![("a".into(), [1, 1, 2, 3]), ("b".into(), [1, 2, 2, 3])],
            ),
            false,
        ),
        (
            areas,
            G::Areas(
                1,
                2,
                vec![("a".into(), [1, 1, 2, 2]), ("a".into(), [1, 2, 2, 3])],
            ),
            false,
        ),
    ] {
        let expected = serde_json::to_value(&value).unwrap();
        view.styles[0]
            .layout
            .insert(key.into(), LayoutValue::Grid(value));
        assert_eq!(view.validate_tables().is_ok(), ok, "{expected}");
        if ok {
            view = binary::decode(&binary::encode(view).unwrap()).unwrap();
            assert_eq!(
                serde_json::to_value(&view.styles[0].layout[key]).unwrap(),
                expected
            );
        }
        view.styles[0].layout.remove(key);
    }
}

// Use a real document so the complete encoder, lazy row reader and eager
// decoder see the same source tag, bindings and string pool.
fn binding_fixture(tag: &str, role: Option<&str>) -> View {
    let mut view = binary::decode(&example()).unwrap();
    let node = &mut view.nodes[0];
    node.source_tag = tag.into();
    node.tag = match tag {
        "ul" | "li" => "div",
        _ => tag,
    }
    .into();
    node.bindings.role = role.map(String::from);
    node.bindings.authored_role = None;
    view
}

fn verify_binding_row(view: View) {
    let bytes = binary::encode(view).unwrap();
    let row = binary::Archive::open(&bytes).unwrap().read_node(0).unwrap();
    let decoded = binary::decode(&bytes).unwrap();
    assert_eq!(
        serde_json::to_value(row).unwrap(),
        serde_json::to_value(&decoded.nodes[0]).unwrap()
    );
    assert_eq!(binary::encode(decoded).unwrap(), bytes);
}

#[test]
fn dynamic_roles_require_the_source_elements_fallback() {
    for (tag, role) in [
        ("button", "menuitem"),
        ("div", "dialog"),
        ("div", "listbox"),
        ("div", "option"),
        ("ul", "list"),
        ("li", "listitem"),
    ] {
        let mut v = binding_fixture(tag, Some(role));
        v.nodes[0].bindings.role_field = Some("rvView11".into());
        verify_binding_row(v);
    }
    for (tag, role) in [
        ("button", "dialog"),
        ("div", "menuitem"),
        ("ul", "listitem"),
        ("li", "list"),
        ("span", "option"),
    ] {
        let mut v = binding_fixture(tag, Some(role));
        v.nodes[0].bindings.role_field = Some("rvView11".into());
        assert!(binary::encode(v).is_err());
    }
    for field in ["", " ", "rvView11"] {
        let mut v = binding_fixture("div", Some("dialog"));
        let b = &mut v.nodes[0].bindings;
        b.role_field = Some(field.into());
        if field == "rvView11" {
            b.authored_role = Some("dialog".into());
        }
        assert!(binary::encode(v).is_err());
    }
}

#[test]
fn editable_combobox_notifications_do_not_require_select_state() {
    for (tag, editor, password, choice) in [
        ("input", true, false, false),
        ("input", false, false, false),
        ("button", true, false, false),
        ("select", true, false, false),
        ("input", true, true, false),
        ("input", true, false, true),
    ] {
        let mut v = binding_fixture(tag, Some("combobox"));
        let b = &mut v.nodes[0].bindings;
        b.editor = editor.then(|| "rvView4".into());
        b.password = password;
        b.choice_model = choice.then(|| "rvView5".into());
        b.standard = [
            "focus",
            "beforeinput",
            "input.capture",
            "change.once",
            "click",
            "keydown",
        ]
        .into_iter()
        .map(|name| (name.into(), "onEdit".into(), None))
        .collect();
        if tag == "input" && editor && !password && !choice {
            verify_binding_row(v);
        } else {
            assert!(binary::encode(v).is_err());
        }
    }
}

#[test]
fn aria_projection_metadata_is_unique_and_bounded() {
    for name in ["aria-owns", "aria-roledescription"] {
        for bound in [false, true] {
            let mut v = binding_fixture("div", None);
            v.nodes[0].bindings.data_attrs = vec![
                (name.into(), bound, "rvView11".into()),
                ("data-free".into(), false, "".into()),
            ];
            verify_binding_row(v);
        }
        for text in ["", "two tokens", "repeat"] {
            let mut v = binding_fixture("div", None);
            let b = &mut v.nodes[0].bindings;
            b.data_attrs = vec![(name.into(), true, text.into())];
            if text == "repeat" {
                b.data_attrs.push((name.into(), false, "id".into()));
            }
            assert!(binary::encode(v).is_err());
        }
    }
    for name in ["aria-level", "aria-unknown", "aria-controls", "owns"] {
        let mut v = binding_fixture("div", None);
        v.nodes[0].bindings.data_attrs = vec![(name.into(), false, "one".into())];
        assert!(binary::encode(v).is_err());
    }
}

#[test]
fn input_type_metadata_remains_literal_and_matches_password_mode() {
    for (tag, dynamic, kind, password, valid) in [
        ("input", false, "text", false, true),
        ("input", false, "password", true, true),
        ("input", false, "password", false, false),
        ("input", false, "text", true, false),
        ("input", true, "text", false, false),
        ("input", false, "file", false, false),
        ("div", false, "text", false, false),
    ] {
        let mut v = binding_fixture(tag, None);
        let b = &mut v.nodes[0].bindings;
        b.editor = Some("rvView4".into());
        b.password = password;
        b.data_attrs = vec![("type".into(), dynamic, kind.into())];
        if valid {
            verify_binding_row(v);
        } else {
            assert!(binary::encode(v).is_err());
        }
    }
}

#[test]
fn duplicate_input_type_is_rejected_even_across_other_attributes() {
    for (first, second) in [
        ("text", "text"),
        ("text", "email"),
        ("email", "text"),
        ("password", "password"),
    ] {
        let mut v = binding_fixture("input", None);
        let b = &mut v.nodes[0].bindings;
        b.editor = Some("rvView4".into());
        b.password = first == "password";
        b.data_attrs = vec![
            ("type".into(), false, first.into()),
            ("data-label".into(), false, "sample".into()),
            ("type".into(), false, second.into()),
        ];
        assert!(binary::encode(v).is_err(), "{first} then {second}");
    }
}
