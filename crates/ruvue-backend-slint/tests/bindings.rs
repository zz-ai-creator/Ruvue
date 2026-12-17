use ruvue_backend_slint::{Registry, compile_in, compile_with};
use std::path::Path;
#[test]
fn native_and_library_interfaces() {
    let mut reg = Registry::new().unwrap();
    reg.add("Kit", Path::new("tests/libs/other.slint")).unwrap();
    let wrap = |body: &str| {
        format!(
            r#"<script setup>
const value = ref(0.0)
const count = ref(1)
const title = ref('hello')
const flag = ref(false)
</script><template><Window>{body}</Window></template>"#
        )
    };
    let s = compile_with(
        &wrap(
            r#"
 <Text>{{ panel.total }}</Text>
 <Kit.Panel ref="panel" v-model:user_name="title" />
 <Slider v-model="value"/>
 <SpinBox v-model="count"/>
 <TextInput ref="editor" v-model="title"/>
 <Text :text="editor.text" v-if="editor.has-focus"/>
 "#,
        ),
        &reg,
    )
    .unwrap();
    for item in [
        "rv-child-panel.total",
        "user-name <=> root.rv-title",
        "value <=> root.rv-value",
        "value <=> root.rv-count",
        "text <=> root.rv-title",
        "if rv-child-editor.has-focus",
        "text: rv-child-editor.text",
    ] {
        assert!(s.contains(item), "{item}");
    }
    for body in [
        "<Kit.Panel v-model:label='title'/>",
        "<Kit.Panel v-model:total='count'/>",
        "<Kit.Panel v-model:secret='title'/>",
        "<Kit.Panel v-model:submit='title'/>",
        "<Slider v-model='count'/>",
        "<Slider v-model:minimum='value'/>",
        "<Slider v-model:value='value' value='4'/>",
        "<Kit.Panel ref='x'/><Text>{{ x.secret }}</Text>",
        "<Kit.Panel ref='x'/><Text>{{ x.label }}</Text>",
        "<Text ref='title'/>",
        "<Text ref='x'/><Text ref='x'/>",
        "<Text ref='x' v-if='flag'/>",
        "<VerticalLayout v-if='flag'><Text ref='x'/></VerticalLayout>",
    ] {
        assert!(compile_with(&wrap(body), &reg).is_err(), "{body}");
    }
}

#[test]
fn parent_can_only_read_child_output() {
    let reg = Registry::new().unwrap();
    let dir = Path::new("../../examples/bindings");
    let src = include_str!("../../../examples/bindings/Bindings.ruvue");
    let out = compile_in(src, &reg, dir).unwrap();
    assert!(out.contains("text: rv-child-snapshot.rv-result;"));
    for attr in ["result='x'", ":result='title'", "v-model:result='title'"] {
        let invalid = src.replace("<Snapshot ", &format!("<Snapshot {attr} "));
        assert!(compile_in(&invalid, &reg, dir).is_err());
    }
}
