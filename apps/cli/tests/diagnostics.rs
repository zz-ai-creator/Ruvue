use std::{fs, process::Command};

#[test]
fn errors_retain_child_source_locations() {
    let dir = std::env::temp_dir().join(format!("ruvue-child-errors-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("App.ruvue"), "<script setup>import Child from './Child.vue'</script><template><Window><Child/></Window></template>").unwrap();
    for child in [
        "<template>\n<Unknown/>\n</template>",
        "<template>\n<Text>Bad</Text>\n</template>\n<style scoped>\n.unused { bad-property: value; }\n</style>",
    ] {
        fs::write(
            dir.join("Child.vue"),
            child.replace("<Text>", "<Text class='unused'>"),
        )
        .unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_ruvue"))
            .current_dir(&dir)
            .args(["check", "--json"])
            .output()
            .unwrap();
        assert!(!result.status.success());
        let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        let error = &data["diagnostics"][0];
        assert!(
            error["file"].as_str().unwrap().ends_with("Child.vue"),
            "{data}"
        );
        assert!(error["line"].as_u64().unwrap() >= 2, "{data}");
        assert!(error["column"].as_u64().unwrap() > 0);
    }
    fs::remove_dir_all(dir).unwrap();
}
