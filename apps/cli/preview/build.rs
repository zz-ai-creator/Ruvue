fn main() {
    slint_build::compile_with_config(
        "App.slint",
        slint_build::CompilerConfiguration::new()
            .with_debug_info(true)
            .with_edition((1, 19)),
    )
    .expect("Slint compilation failed");
}
