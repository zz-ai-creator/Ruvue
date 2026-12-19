"""Create a disposable timing-only Ruvis 0.2.1 copy. Never edit Cargo's registry."""
from pathlib import Path
import shutil
import sys

src, dest = map(Path, sys.argv[1:])
assert src.name == "ruvis-0.2.1"
shutil.copytree(src, dest)
desktop = dest / "src/desktop.rs"
code = desktop.read_text(encoding="utf8")
for call, name in [
    ("scene.warm_fonts();", "font_warm"),
    ("let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);", "window_create"),
]:
    assert code.count(call) == 1
    code = code.replace(call, f"""let start = std::time::Instant::now();
    {call}
    let duration = start.elapsed().as_nanos();
    if std::env::var_os("RUVUE_STARTUP_TRACE").is_some() {{
        eprintln!("{name}_ns={{duration}}");
    }}""")
desktop.write_text(code, encoding="utf8")

# warm_fonts can be a no-op before the first worker publication. Measure the
# actual constructor wherever it runs, including lazy initialization in layout.
text = dest / "src/ui/text.rs"
code = text.read_text(encoding="utf8")
constructor = """let mut fonts = Self::default();
        fonts.configure_generics();"""
assert code.count(constructor) == 1
code = code.replace(constructor, """let start = std::time::Instant::now();
        let mut fonts = Self::default();
        fonts.configure_generics();
        let duration = start.elapsed().as_nanos();
        if std::env::var_os("RUVUE_STARTUP_TRACE").is_some() {
            eprintln!("font_init_ns={duration}");
        }""")
text.write_text(code, encoding="utf8")
