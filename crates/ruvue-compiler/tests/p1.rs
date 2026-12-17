use ruvue_compiler::{Registry, compile_mapped, compile_with};
use std::path::Path;

#[test]
fn nested_slots_aliases_and_models() {
    let reg = Registry::new().unwrap();
    let source = include_str!("../../../examples/people/People.ruvue");
    let g = compile_mapped(
        source,
        &reg,
        Path::new("../../examples/people/People.ruvue"),
    )
    .unwrap();
    assert_eq!(g.slint.matches("@children").count(), 2);
    assert!(g.slint.contains("rv-loop-user.name"));
    assert!(g.slint.contains("rv-loop-user.online"));
    let (failed, log) = g.check();
    assert!(!failed, "{log:?}");
    for bad in [
        source.replace("user.name", "user.unknown"),
        source.replace("online: false", "online: 1"),
        source.replace("online: false", "name: 'duplicate'"),
        source.replace("users.value = []", "users.value = [{ other: 1 }]"),
        source.replace("users.value = []", "users.value[0].name = 'a'"),
        source.replace(">People</Text>", ">{{ user.name }}</Text>"),
    ] {
        assert!(
            compile_mapped(&bad, &reg, Path::new("../../examples/people/People.ruvue")).is_err()
        );
    }
}

#[test]
fn literal_rows_keep_separators_and_field_order() {
    let reg = Registry::new().unwrap();
    let source = r#"<script setup>
const rows = ref([{name: 'a,};b', n: 1}, {n: 2, name: 'c'}])
function reset() {
 rows.value = [
 { n: 3, name: 'd' }
 ]
}
</script><template><Window><VerticalLayout><Button @click="reset">Reset</Button><Text v-for="row in rows">{{ row.n }}</Text></VerticalLayout></Window></template>"#;
    let g = compile_mapped(source, &reg, Path::new("Example.ruvue")).unwrap();
    assert!(g.slint.contains("a,};b"));
    let (failed, log) = g.check();
    assert!(!failed, "{log:?}");
}

#[test]
fn cascade_types_and_units() {
    let reg = Registry::new().unwrap();
    let source = r##"<script setup>
const on = ref(true)
const size = ref(22)
</script><template><Window>
<Rectangle class="base" :style="{opacity: on ? 0.7 : 1, clip: on, width: size + 'px'}" :class="{ hot: on }" :visible="on"/>
<Text :horizontal-alignment="on ? 'left' : 'center'" :font-weight="on ? 400 : 700" :color="on ? '#123' : '#fff'">{{ size }}</Text>
</Window></template><style scoped>
.base { background: #fff; opacity: 0.8; }
.hot { background: #000; opacity: 0.2; }
</style>"##;
    let g = compile_mapped(source, &reg, Path::new("Example.ruvue")).unwrap();
    let (failed, log) = g.check();
    assert!(!failed, "{log:?}");
    assert!(g.slint.contains("background: (root.rv-on ? #000 : #fff)"));
    assert!(g.slint.contains("opacity: (root.rv-on ? 0.7 : 1)"));
    for (a, b) in [
        ("size + 'px'", "size + 'ms'"),
        ("0.7", "1.1"),
        ("clip: on", "clip: size"),
        ("clip: on", "clip: on, clip: on"),
        ("class=\"base\"", ""),
        ("'center'", "'missing'"),
        ("#123", "bad"),
        ("400", "4.2"),
    ] {
        assert!(compile_with(&source.replace(a, b), &reg).is_err(), "{a}");
    }
}
#[test]
fn paths_are_checked_in_both_branches() {
    let reg = Registry::new().unwrap();
    let src = r#"<script setup>const on = ref(true)</script><template><Window><Image :source="on ? 'tests/mark.svg' : 'tests/mark.svg'"/></Window></template>"#;
    let code = compile_with(src, &reg).unwrap();
    assert_eq!(code.matches("@image-url").count(), 2);
    assert!(compile_with(&src.replacen("mark.svg", "missing.svg", 1), &reg).is_err());
}
