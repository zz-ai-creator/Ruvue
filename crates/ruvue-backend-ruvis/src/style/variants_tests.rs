use super::*;
use std::path::Path;

#[test]
fn bound_direction_shares_default_layout_but_preserves_selector_and_inheritance() {
    let source = r#"<template><window><div class="box" :dir="side"><div class="inner"/></div></window></template>
        <script lang="rust">#[derive(Default)] struct State {side:String}</script>
        <style>
            .box:hover { direction: rtl }
            .box[dir="ltr"] .inner { color: #123456 }
        </style>"#;
    let mut c = ruvue_compiler::compile(source, Path::new(".")).unwrap();
    prepare(&mut c.styles);
    let rules = c.styles.iter().collect::<Vec<_>>();
    let node = &c.root.children[0];
    let child = &node.children[0];
    let lower = |parent: Option<&Style>, selected: &[&str], flags| {
        Style::lower(node, &rules, parent, selected, flags, 320.).unwrap()
    };
    let ltr = &["@[dir=ltr]"];
    let rtl = &["@[dir=rtl]"];
    let plain = lower(None, &[], 0);
    let left = lower(None, ltr, 0);
    let right = lower(None, rtl, 0);
    assert_eq!(plain.layout, left.layout);
    assert_ne!(left.layout, right.layout);
    let inherited = lower(Some(&right), &[], 0);
    assert!(inherited.html_rtl);
    assert_eq!(inherited.layout, right.layout);
    assert_eq!(lower(Some(&right), ltr, 0).layout, left.layout);
    let overridden = lower(None, ltr, 1);
    assert!(!overridden.html_rtl);
    assert_eq!(overridden.layout, right.layout);

    let parents = [plain, left, right];
    assert_eq!(inherited_ids(child, &[], &parents, None), [0, 0, 2]);
    assert_eq!(inherited_ids(child, &c.styles, &parents, None), [0, 1, 2]);
    let ink = |parent| {
        Style::lower(child, &rules, Some(parent), &[], 0, 320.)
            .unwrap()
            .svg_color()
    };
    assert_eq!(ink(&parents[1]), "#123456");
    assert_ne!(ink(&parents[0]), ink(&parents[1]));
}

#[test]
fn cached_direction_keeps_explicit_selectors_and_css_overrides() {
    let src = r#"<template><window><div class="box" :dir="side"><div class="inner"/></div></window></template>
        <script lang="rust">#[derive(Default)] struct State {side:String}</script>
        <style>
            .box[dir="ltr"] .inner { color: #123456 }
            .box[dir="rtl"] { padding: 3px }
        </style>"#;
    let mut c = ruvue_compiler::compile(src, Path::new(".")).unwrap();
    prepare(&mut c.styles);
    let rules = c.styles.iter().collect::<Vec<_>>();
    let node = &c.root.children[0];
    for html in [false, true] {
        for css in ["ltr", "rtl"] {
            let mut parent = Style {
                html_rtl: html,
                ..Style::default()
            };
            parent
                .layout
                .insert("direction".into(), direction(css).unwrap());
            let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
            for (bits, selected) in [vec![], vec!["@[dir=ltr]"], vec!["@[dir=rtl]"]]
                .into_iter()
                .enumerate()
            {
                let expected =
                    Style::lower(node, &rules, Some(&parent), &selected, 0, 320.).unwrap();
                let result = Style::lower_variant(
                    node,
                    &rules,
                    Some(&parent),
                    &selected,
                    0,
                    320.0.into(),
                    Some((&mut memo, 0, bits)),
                )
                .unwrap();
                assert_eq!(result, expected);
            }
            assert_eq!(memo.hits, usize::from(!html && css == "ltr"));
        }
    }
}

#[test]
fn cached_cascade_keeps_current_selector_paths_and_local_inputs() {
    let src = r#"<template><window><div class="outer"><text class="inner">A</text></div></window></template>
        <style>
            .outer { color: #112233; --gap: 3px }
            .outer:hover .inner { color: #abcdef }
            .outer:active { padding: var(--gap) }
            .outer.selected { color: #123456 }
            @media (min-width: 480px) { .outer { color: #445566 } }
            @media (prefers-color-scheme: dark) { .outer { color: #778899 } }
        </style>"#;
    let mut c = ruvue_compiler::compile(src, Path::new(".")).unwrap();
    prepare(&mut c.styles);
    let rules = c.styles.iter().collect::<Vec<_>>();
    let node = &c.root.children[0];
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    let mut paths = Vec::new();
    for flags in [0, 1, 0] {
        let current = Style::lower_variant(
            node,
            &rules,
            None,
            &[],
            flags,
            320f32.into(),
            Some((&mut memo, 0, 0)),
        )
        .unwrap();
        paths.push(current.paths.clone());
        let child = Style::lower(&node.children[0], &rules, Some(&current), &[], 0, 320.).unwrap();
        assert_eq!(
            child.svg_color(),
            if flags == 1 { "#abcdef" } else { "#112233" }
        );
    }
    assert_eq!(memo.entries.len(), 1);
    assert_ne!(paths[0], paths[1]);
    assert_eq!(paths[0], paths[2]);
    for width in [479., 480., 481., 320.] {
        for flags in [1, 0, 2, 3, 8192, 8193, 16384] {
            for (id, selected) in [vec![], vec!["selected"], vec!["@[dir=rtl]"]]
                .iter()
                .enumerate()
            {
                let expected = Style::lower(node, &rules, None, selected, flags, width).unwrap();
                let actual = Style::lower_variant(
                    node,
                    &rules,
                    None,
                    selected,
                    flags,
                    width.into(),
                    Some((&mut memo, 0, id)),
                )
                .unwrap();
                assert_eq!(actual, expected);
            }
        }
    }
}

#[test]
fn projected_cascades_restore_passive_values_and_guard_parent_reads() {
    let source = r#"<template><window><div class="x"><div/></div></window></template>
        <style>.x { line-height: 1; text-align: center; }
               .x:hover { color: #123456; }
        </style>"#;
    let mut c = ruvue_compiler::compile(source, Path::new(".")).unwrap();
    prepare(&mut c.styles);
    let node = &c.root.children[0];
    let parents = [false, true].map(|on| Style {
        line: Some(if on { 22. } else { 18. }),
        align: Some(if on { "Left" } else { "Right" }.into()),
        color: Some(if on { 0x222222 } else { 0xee0000 }),
        pointer_excluded: on,
        ..Default::default()
    });
    let rules = c.styles.iter().collect::<Vec<_>>();
    let inputs = project_parents(node, &c.styles, &parents, None, &rules);
    assert_eq!(inputs.ids, [0, 1]);
    assert_eq!(inputs.values, [0, 0]);
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    memo.passive = inputs.passive;
    for id in [0, 1, 0] {
        memo.resolved_parent = Some(inputs.values[id]);
        for flags in [0, 1] {
            let parent = Some(&parents[id]);
            let expected = Style::lower(node, &rules, parent, &[], flags, 320.).unwrap();
            let actual = Style::lower_variant(
                node,
                &rules,
                parent,
                &[],
                flags,
                320f32.into(),
                Some((&mut memo, id, 0)),
            )
            .unwrap();
            assert_eq!(actual, expected);
        }
    }
    assert_eq!(memo.hits, 4);
    for extra in [
        ".x:hover { text-align: inherit; }",
        ".x { line-height: var(--lh, inherit); }",
        ".x { outline: 1px solid; }",
        ".x { background-color: currentColor; }",
        ".x { pointer-events: auto; }",
    ] {
        let src = source.replace("</style>", &format!("{extra}</style>"));
        let mut c = ruvue_compiler::compile(&src, Path::new(".")).unwrap();
        prepare(&mut c.styles);
        let rules = c.styles.iter().collect::<Vec<_>>();
        let guarded = project_parents(node, &c.styles, &parents, None, &rules);
        assert_eq!(guarded.values, [0, 1], "{extra}");
    }
}

#[test]
fn parent_and_disabled_defaults_survive_saturation() {
    let c = ruvue_compiler::compile(
        r#"<template><window><button>OK</button></window></template>"#,
        Path::new("."),
    )
    .unwrap();
    let node = &c.root.children[0];
    let mut memo = CascadeMemo::for_node(node, &[]).unwrap();
    for id in (0..530).chain([0, 512, 1]) {
        let parent = Style {
            language: Some(format!("lang-{id}")),
            ..Style::default()
        };
        for flags in [0, 8, 1] {
            let expected = Style::lower(node, &[], Some(&parent), &[], flags, 640.).unwrap();
            let actual = Style::lower_variant(
                node,
                &[],
                Some(&parent),
                &[],
                flags,
                640f32.into(),
                Some((&mut memo, id, 0)),
            )
            .unwrap();
            assert_eq!(actual, expected);
        }
    }
    assert_eq!(memo.entries.len(), 512);
}

#[test]
fn starting_rules_and_keyframes_keep_the_full_cascade() {
    let mut c = ruvue_compiler::compile(
        r#"<template><window><div class="box"/></window></template>
        <style>.box { opacity: 0.5 }</style>"#,
        Path::new("."),
    )
    .unwrap();
    let node = &c.root.children[0];
    let rule = &mut c.styles[0];
    assert!(CascadeMemo::for_node(node, &[rule]).is_some());
    rule.starting = true;
    assert!(CascadeMemo::for_node(node, &[rule]).is_none());
    rule.starting = false;
    rule.values[0].keyframes = Some(Default::default());
    assert!(CascadeMemo::for_node(node, &[rule]).is_none());
}

#[test]
fn projected_matches_follow_nested_states_paths_and_parent_changes() {
    let mut c = ruvue_compiler::compile(
        r#"<template><window><div class="outer"><button class="inner">OK</button></div></window></template>
        <style>
            .outer:hover > .inner { color: red }
            .inner:not(:disabled):hover { background-color: blue }
            .inner:is(:active, :focus) { padding: 4px }
            .inner:hover > .leaf { font-weight: 600 }
            .inner:disabled { color: green }
            .inner.alt { margin: 2px }
            @media (min-width: 480px) { .inner { width: 40px } }
        </style>"#,
        Path::new("."),
    ).unwrap();
    prepare(&mut c.styles);
    let rules = c.styles.iter().collect::<Vec<_>>();
    let outer = &c.root.children[0];
    let node = &outer.children[0];
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    for pid in [0, 1, 0] {
        let parent = Style::lower(outer, &rules, None, &[], pid, 320.).unwrap();
        for (local, active) in [vec![], vec!["alt"]].iter().enumerate() {
            for width in [320., 480., 320.] {
                for flags in [0, 1, 3, 8, 32, 33, 0, 8] {
                    let expected =
                        Style::lower(node, &rules, Some(&parent), active, flags, width).unwrap();
                    let actual = Style::lower_variant(
                        node,
                        &rules,
                        Some(&parent),
                        active,
                        flags,
                        width.into(),
                        Some((&mut memo, pid, local)),
                    )
                    .unwrap();
                    assert_eq!(actual, expected);
                }
            }
        }
    }
}

#[test]
fn external_rollback_replays_once_then_protects_the_failing_declaration() {
    let mut c = ruvue_compiler::compile(
        r#"<template><div class="box"/></template>
        <style>
            .box { gap: 4px 8px; gap: 12px bogus; padding: 1px 2px 3px 4px; padding: 8px 9px -1px 6px }
            .box:hover { color: red }
        </style>"#, Path::new(".")
    ).unwrap();
    for rule in &mut c.styles {
        rule.origin = Some("external.css".into());
        rule.css_warnings = Some(Default::default());
    }
    let rules = c.styles.iter().collect::<Vec<_>>();
    let node = &c.root;
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    for flags in [0, 1, 8, 1, 0] {
        let actual = Style::lower_variant(
            node,
            &rules,
            None,
            &[],
            flags,
            640f32.into(),
            Some((&mut memo, 0, 0)),
        )
        .unwrap();
        let expected = Style::lower(node, &rules, None, &[], flags, 640.).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.layout["gap.height"], "length(4.0)");
        assert_eq!(actual.layout["padding.left"], "length(4.0)");
    }
    assert_eq!(memo.failures.len(), 2);
    assert_eq!(
        rules[0]
            .css_warnings
            .as_ref()
            .unwrap()
            .lock()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn overwritten_outlines_share_only_the_cascade_and_preserve_selector_paths() {
    for (css, reusable) in [
        (
            ".a:hover {outline: 1px solid red} .a:focus {outline:none; color:blue}",
            true,
        ),
        (
            ".a:focus:input-modality(keyboard) {outline:none} .a:hover {outline: auto}",
            true,
        ),
        (
            "@layer low,high; @layer high {.a:focus {outline:none}} @layer low {.a:hover {outline:solid red}}",
            true,
        ),
        (".a:focus {outline:none} .a:hover {outline: auto}", false),
        (
            ".a:focus {outline:none} .a:hover {outline:solid red!important}",
            false,
        ),
        (
            ".a:hover {outline:auto; color:red} .a:focus {outline: none}",
            false,
        ),
        (
            ".a:hover {outline:auto} .a:focus {outline:var(--ring, none)}",
            false,
        ),
        (
            ".a:hover {outline:auto} .a:focus {outline:revert-layer}",
            false,
        ),
        (
            ".a:hover {outline:auto} .a:focus {outline-width: 2px}",
            false,
        ),
        (".a:hover {outline:broken} .a:focus {outline:none}", false),
    ] {
        let src = format!(
            r#"<template><window><button class="a"><span class="b">X</span></button></window></template>
            <style>{css} .a:hover .b {{color:blue}}</style>"#
        );
        let mut c = ruvue_compiler::compile(&src, Path::new(".")).unwrap();
        prepare(&mut c.styles);
        let rules: Vec<_> = c.styles.iter().collect();
        let node = &c.root.children[0];
        for order in [[96, 97], [97, 96]] {
            let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
            for flags in order {
                let expected = Style::lower(node, &rules, None, &[], flags, 640.);
                let actual = Style::lower_variant(
                    node,
                    &rules,
                    None,
                    &[],
                    flags,
                    640f32.into(),
                    Some((&mut memo, 0, 0)),
                );
                assert_eq!(actual, expected, "{css} {flags}");
            }
            assert_eq!(
                memo.hits,
                usize::from(reusable && !track_sources()),
                "{css}"
            );
        }
    }
}

#[test]
fn dormant_token_reads_preserve_descendant_values_and_active_fallbacks() {
    let mut component = ruvue_compiler::compile(
        r#"<template><window><button class="item">Label</button></window></template>
        <style>
          .item { padding: var(--gap, 1px) }
          .item:hover { opacity: .8 }
          .item:focus-visible { color: var(--missing, var(--ring, red)) }
        </style>"#,
        Path::new("."),
    )
    .unwrap();
    prepare(&mut component.styles);
    let rules: Vec<_> = component.styles.iter().collect();
    let node = &component.root.children[0];
    let (keys, conditional) = CascadeMemo::base_reads(&rules, None).unwrap();
    assert_eq!(keys, ["--gap"]);
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    memo.conditional_reads = conditional;
    let mut parents = Vec::new();
    for (ring, gap) in [("#123456", "3px"), ("#654321", "3px"), ("#123456", "4px")] {
        let mut parent = Style::default();
        let tokens = Arc::make_mut(&mut parent.tokens);
        tokens.insert("--ring".into(), ring.into());
        tokens.insert("--gap".into(), gap.into());
        parent.hash_tokens();
        parents.push(parent);
    }
    let base = project_parents(node, &component.styles, &parents, Some(&keys), &rules);
    assert_eq!(base.ids, [0, 0, 2]);
    for (pid, parent) in parents.iter().enumerate() {
        memo.base_parent = Some(base.ids[pid]);
        for flags in [0, 1, 4, 5, 8] {
            let expected = Style::lower(node, &rules, Some(parent), &[], flags, 640.).unwrap();
            let actual = Style::lower_variant(
                node,
                &rules,
                Some(parent),
                &[],
                flags,
                640f32.into(),
                Some((&mut memo, pid, 0)),
            )
            .unwrap();
            assert_eq!(actual, expected);
            assert_eq!(actual.tokens["--ring"], parent.tokens["--ring"]);
        }
    }
    assert_eq!(memo.hits, 3);
}

#[test]
fn token_reuse_tracks_inheritance_layers_and_new_variable_rules() {
    let mut c = ruvue_compiler::compile(
        r#"<template><window><div class="box"/></window></template><style>
        @layer base { .box { --w: var(--parent); width: var(--w) } }
        @layer later { .box { --w: 42px } .box:hover { --w: revert-layer } }
        .box:focus { color: blue }
        .box:active { --w: 28px }
        </style>"#,
        Path::new("."),
    )
    .unwrap();
    prepare(&mut c.styles);
    let rules = c.styles.iter().collect::<Vec<_>>();
    let node = &c.root.children[0];
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    assert!(CascadeMemo::base_reads(&rules, None).is_none());
    for (pid, v) in ["4px", "5px"].iter().enumerate() {
        let mut parent = Style::default();
        Arc::make_mut(&mut parent.tokens).insert("--parent".into(), v.to_string());
        parent.hash_tokens();
        for flags in [0, 32, 1, 33, 2, 34, 0] {
            let expected = Style::lower(node, &rules, Some(&parent), &[], flags, 640.)
                .unwrap_or_else(|err| panic!("reference flags={flags} parent={pid} {err:?}"));
            let width = if flags & 2 != 0 {
                "28px"
            } else if flags & 1 != 0 {
                *v
            } else {
                "42px"
            };
            assert_eq!(expected.tokens["--w"].trim(), width);
            let result = Style::lower_variant(
                node,
                &rules,
                Some(&parent),
                &[],
                flags,
                640f32.into(),
                Some((&mut memo, pid, 0)),
            )
            .unwrap();
            assert_eq!(result, expected);
        }
    }
    assert!(memo.tokens.is_some());
}

#[test]
fn descendant_token_writers_do_not_split_the_parent_cascade() {
    let mut component = ruvue_compiler::compile(
        r#"<template><window><div class="box"><div class="inner"/></div></window></template>
        <style>
          .box { padding: var(--gap) }
          .box:active { color: var(--missing, var(--text, red)) }
          .box .inner { --local: var(--space); padding: var(--local) }
          .box:hover .inner { --local: var(--hover) }
        </style>"#,
        Path::new("."),
    )
    .unwrap();
    prepare(&mut component.styles);
    let rules = component.styles.iter().collect::<Vec<_>>();
    let node = &component.root.children[0];
    let (keys, conditional) = CascadeMemo::base_reads(&rules, Some(node)).unwrap();
    assert_eq!(keys, ["--gap", "--missing", "--text"]);
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    memo.conditional_reads = conditional;
    let mut parents = Vec::new();
    for (space, gap, text) in [
        ("4px", "3px", "red"),
        ("7px", "3px", "red"),
        ("7px", "5px", "red"),
        ("7px", "3px", "blue"),
    ] {
        let mut parent = Style::default();
        let tokens = Arc::make_mut(&mut parent.tokens);
        tokens.insert("--gap".into(), gap.into());
        tokens.insert("--space".into(), space.into());
        tokens.insert("--text".into(), text.into());
        tokens.insert("--hover".into(), "11px".into());
        parent.hash_tokens();
        parents.push(parent);
    }
    let base = project_parents(node, &component.styles, &parents, Some(&keys), &rules);
    assert_eq!(base.ids, [0, 0, 2, 3]);
    let child = &node.children[0];
    assert!(CascadeMemo::base_reads(&rules, Some(child)).is_none());
    for (pid, parent) in parents.iter().enumerate() {
        memo.base_parent = Some(base.ids[pid]);
        for flags in [0, 1, 2] {
            let expected = Style::lower(node, &rules, Some(parent), &[], flags, 640.).unwrap();
            let actual = Style::lower_variant(
                node,
                &rules,
                Some(parent),
                &[],
                flags,
                640f32.into(),
                Some((&mut memo, pid, 0)),
            )
            .unwrap();
            assert_eq!(actual, expected);
            let inner = Style::lower(child, &rules, Some(&actual), &[], 0, 640.).unwrap();
            assert_eq!(
                inner.tokens["--local"],
                if flags == 1 {
                    "11px"
                } else {
                    &parent.tokens["--space"]
                }
            );
        }
    }
    assert_eq!(memo.hits, 6);
}

#[test]
fn direct_token_writers_share_only_with_identical_inputs() {
    let mut c = ruvue_compiler::compile(
        r#"<template><window><div class="row"><div class="label"/></div></window></template>
        <style>
        @layer base { .row { --pad: var(--gap, var(--fallback)); padding: var(--pad, 0px) } }
        @layer later { .row { --pad: 4px } .row:hover { --pad: revert-layer } }
        .row { --reset: initial; --keep: inherit }
        .row:active { --gap: var(--pad); --pad: var(--gap) }
        .row .label { --out: var(--desc); margin: var(--out) }
        </style>"#,
        Path::new("."),
    )
    .unwrap();
    prepare(&mut c.styles);
    let rules = c.styles.iter().collect::<Vec<_>>();
    let node = &c.root.children[0];
    let (keys, conditional) = CascadeMemo::base_reads(&rules, Some(node)).unwrap();
    assert_eq!(keys, ["--fallback", "--gap", "--keep", "--pad", "--reset"]);
    let mut memo = CascadeMemo::for_node(node, &rules).unwrap();
    memo.conditional_reads = conditional;
    let parents = [
        ("1px", "5px", "8px"),
        ("2px", "5px", "8px"),
        ("3px", "6px", "8px"),
        ("4px", "6px", "9px"),
    ]
    .map(|(desc, fallback, keep)| {
        let mut p = Style::default();
        for (name, value) in [
            ("--desc", desc),
            ("--fallback", fallback),
            ("--keep", keep),
            ("--reset", "3px"),
            ("--pad", "12px"),
        ] {
            Arc::make_mut(&mut p.tokens).insert(name.into(), value.into());
        }
        p.hash_tokens();
        p
    });
    let base = project_parents(node, &c.styles, &parents, Some(&keys), &rules);
    assert_eq!(base.ids, [0, 0, 2, 3]);
    for (pid, p) in parents.iter().enumerate() {
        memo.base_parent = Some(base.ids[pid]);
        for flags in 0..4 {
            let expected = Style::lower(node, &rules, Some(p), &[], flags, 640.).unwrap();
            let actual = Style::lower_variant(
                node,
                &rules,
                Some(p),
                &[],
                flags,
                640f32.into(),
                Some((&mut memo, pid, 0)),
            )
            .unwrap();
            assert_eq!(actual, expected);
            assert_eq!(actual.tokens["--keep"], p.tokens["--keep"]);
            assert!(!actual.tokens.contains_key("--reset"));
            let label =
                Style::lower(&node.children[0], &rules, Some(&actual), &[], 0, 640.).unwrap();
            assert_eq!(label.tokens["--out"], p.tokens["--desc"]);
        }
    }
    assert_eq!(memo.hits, 4);
}

#[test]
fn parent_column_stretch_only_distinguishes_editor_and_inherited_layout() {
    let src = r#"<template><window><div class="outer"><button>B</button><div/><input/><textarea/><div class="uses"/></div></window></template>
        <style>
            .outer {display:flex;flex-direction:row}
            .outer:hover {flex-direction:column}
            .uses {flex-direction:inherit}
        </style>"#;
    let mut c = ruvue_compiler::compile(src, Path::new(".")).unwrap();
    prepare(&mut c.styles);
    let rules = c.styles.iter().collect::<Vec<_>>();
    let outer = &c.root.children[0];
    let parents = [0, 1].map(|flags| Style::lower(outer, &rules, None, &[], flags, 320.).unwrap());
    assert_ne!(parents[0].column_alignment(), parents[1].column_alignment());
    for (i, child) in outer.children.iter().enumerate() {
        let ids = inherited_ids(child, &c.styles, &parents, None);
        let [row, column] = parents
            .each_ref()
            .map(|p| Style::lower(child, &rules, Some(p), &[], 0, 320.).unwrap());
        assert_eq!(row == column, i < 2, "child {i}");
        assert_eq!(ids[0] == ids[1], i < 2, "child {i}");
    }
}

#[test]
fn variable_layout_reads_only_reachable_inheritance() {
    let project = |css: &str, token: Option<&str>| {
        let src = format!(
            r#"<template><window><div class="outer"><button class="inner">X</button></div></window></template>
        <style>.outer {{gap:4px}}.outer:hover {{gap:12px}} .inner {{{css}}}</style>"#
        );
        let mut c = ruvue_compiler::compile(&src, Path::new(".")).unwrap();
        prepare(&mut c.styles);
        let rules = c.styles.iter().collect::<Vec<_>>();
        let node = &c.root.children[0];
        let child = &node.children[0];
        let parents = [0, 1].map(|flag| {
            let mut p = Style::lower(node, &rules, None, &[], flag, 320.).unwrap();
            if let Some(value) = token {
                Arc::make_mut(&mut p.tokens).insert("--distance".into(), value.into());
                p.hash_tokens();
            }
            p
        });
        assert_ne!(parents[0].layout, parents[1].layout);
        let ids = inherited_ids(child, &c.styles, &parents, None);
        let lower = |p| Style::lower(child, &rules, Some(p), &[], 0, 320.).unwrap();
        if ids[0] == ids[1] {
            assert!(lower(&parents[0]) == lower(&parents[1]));
        }
        ids
    };
    assert_eq!(project("gap:inherit", None), [0, 1]);
    assert_eq!(project("gap:var(--distance, inherit)", None), [0, 1]);
    assert_eq!(project("gap:var(--distance,4px)", Some("inherit")), [0, 1]);
    assert_eq!(
        project("--distance:var(--none,inherit);gap:var(--distance)", None),
        [0, 1]
    );
    assert_eq!(project("gap:var(--distance,4px)", None), [0, 0]);
    assert_eq!(project("gap:var(--distance,inherit)", Some("12px")), [0, 0]);
    assert_eq!(
        project("padding:calc(var(--distance,6px) - 1px) 2px", None),
        [0, 0]
    );
}
