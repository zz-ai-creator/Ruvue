from lab import f

for path in (f / "crates/rufluent/src").rglob("*.*"):
    data = path.read_bytes()
    if b"ruvue_runtime::app::WebElement" in data:
        print(path.name)
        path.write_bytes(
            data.replace(
                b"ruvue_runtime::app::WebElement", b"ruvue_runtime::web::Element"
            )
        )
