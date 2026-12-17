use i_slint_backend_testing as testing;
use serde_json::{Value, json};
use slint::{ComponentHandle, platform::WindowEvent};
use std::{fs, path::Path, time::Duration};
slint::include_modules!();

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn advance(ms: u64) {
    testing::mock_elapsed_time(Duration::from_millis(ms));
}
fn snapshot(app: &App, path: &str) -> Result<Value> {
    if !Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err("Screenshot paths must end in .png".into());
    }
    let pixels = app.window().take_snapshot()?;
    let file = fs::File::create(Path::new(path))?;
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(file),
        pixels.width(),
        pixels.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels.as_bytes())?;
    writer.finish()?;
    Ok(json!({"path":path,"width":pixels.width(),"height":pixels.height()}))
}
fn elements(app: &App) -> Vec<testing::ElementHandle> {
    testing::ElementQuery::from_root(app).find_all()
}
fn describe(e: &testing::ElementHandle) -> Value {
    let pos = e.absolute_position();
    let size = e.size();
    let props = e
        .testable_properties()
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k.to_string(), Value::String(v.to_string())))
        .collect::<serde_json::Map<_, _>>();
    json!({"type":e.type_name().map(|x|x.to_string()),"id":e.id().map(|x|x.to_string()),
    "label":e.accessible_label().map(|x|x.to_string()),"role":e.accessible_role().map(|v|format!("{v:?}")),
    "value":e.accessible_value().map(|x|x.to_string()),"checked":e.accessible_checked(),"enabled":e.accessible_enabled(),
    "bounds":{"x":pos.x,"y":pos.y,"width":size.width,"height":size.height},"opacity":e.computed_opacity(),"properties":props})
}
fn step(app: &App, step: &Value) -> Result<Value> {
    let obj = step
        .as_object()
        .filter(|o| o.len() == 1)
        .ok_or("Each step needs exactly one action")?;
    let (op, arg) = obj.iter().next().unwrap();
    if op == "advanceMs" {
        advance(
            arg.as_u64()
                .filter(|x| *x <= 3600000)
                .ok_or("Expected 0..3600000 ms")?,
        );
    } else {
        let text = arg
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("Expected nonempty text")?;
        match op.as_str() {
            "screenshot" => return snapshot(app, text),
            "key" => {
                use slint::platform::Key;
                let key = match text {
                    "Tab" => Key::Tab.into(),
                    "Enter" => Key::Return.into(),
                    "Escape" => Key::Escape.into(),
                    "Space" => " ".into(),
                    "ArrowDown" => Key::DownArrow.into(),
                    "ArrowUp" => Key::UpArrow.into(),
                    s if s.chars().count() == 1 => slint::SharedString::from(s),
                    _ => return Err("Unsupported key".into()),
                };
                app.window()
                    .dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
                app.window()
                    .dispatch_event(WindowEvent::KeyReleased { text: key });
            }
            "click" | "assertVisible" | "assertHidden" => {
                let matches = elements(app)
                    .into_iter()
                    .filter(|e| {
                        let size = e.size();
                        let pos = e.absolute_position();
                        let window = app.window().size().to_logical(app.window().scale_factor());
                        size.width > 0.
                            && size.height > 0.
                            && pos.x < window.width
                            && pos.y < window.height
                            && pos.x + size.width > 0.
                            && pos.y + size.height > 0.
                            && e.computed_opacity() > 0.
                            && e.accessible_label().is_some_and(|x| x == text)
                    })
                    .collect::<Vec<_>>();
                if op == "assertHidden" {
                    if !matches.is_empty() {
                        return Err(format!("Still visible: {text}").into());
                    }
                } else {
                    let item = matches
                        .first()
                        .ok_or_else(|| format!("No visible element labelled {text}"))?;
                    if op == "click" {
                        if matches
                            .iter()
                            .any(|e| e.absolute_position() != item.absolute_position())
                        {
                            return Err(format!("Ambiguous label: {text}").into());
                        }
                        if item.accessible_enabled() == Some(false) {
                            return Err(format!("Disabled: {text}").into());
                        }
                        item.mock_single_click(slint::platform::PointerEventButton::Left);
                    }
                }
            }
            _ => return Err(format!("Unknown action {op}").into()),
        }
        advance(1);
    }
    Ok(json!({"action":op,"ok":true}))
}
fn run() -> Result<Value> {
    let opts: Value = serde_json::from_str(&std::env::args().nth(1).ok_or("Missing options")?)?;
    let started = std::time::Instant::now();
    slint::platform::set_platform(Box::new(testing::TestingBackend::new(
        testing::TestingBackendOptions {
            mock_time: true,
            renderer_name: Some("software".into()),
            ..Default::default()
        },
    )))?;
    let app = App::new()?;
    // @mount
    app.show()?;
    let scale = opts["scale"].as_f64().unwrap_or(1.) as f32;
    let initial = app.window().size().to_logical(app.window().scale_factor());
    let size = slint::LogicalSize::new(
        opts["width"].as_f64().map_or(initial.width, |n| n as f32),
        opts["height"].as_f64().map_or(initial.height, |n| n as f32),
    );
    let physical = size.to_physical(scale);
    if physical.width == 0
        || physical.height == 0
        || u64::from(physical.width) * u64::from(physical.height) > 32000000
    {
        return Err("Invalid render size".into());
    }
    app.window()
        .dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
    app.window().set_size(physical);
    app.window().dispatch_event(WindowEvent::Resized { size });
    advance(1);
    // @check
    match opts["command"].as_str() {
        Some("render") => snapshot(&app, opts["output"].as_str().ok_or("Expected PNG path")?),
        Some("tree") => Ok(
            json!({"width":size.width,"height":size.height,"scale":scale,"elements":elements(&app).iter().map(describe).collect::<Vec<_>>()}),
        ),
        Some("test") => {
            let profile = opts["profile"] == true;
            if profile {
                app.window().take_snapshot()?;
            }
            let first_us = started.elapsed().as_micros();
            let steps: Value = serde_json::from_slice(&fs::read(
                opts["scenario"].as_str().ok_or("Expected scenario")?,
            )?)?;
            let steps = steps
                .as_array()
                .filter(|s| !s.is_empty())
                .ok_or("Expected a nonempty scenario array")?;
            let timer = std::time::Instant::now();
            let mut results = vec![];
            for (i, s) in steps.iter().enumerate() {
                results.push(step(&app, s).map_err(|e| format!("Step {}: {e}", i + 1))?);
                // @check
            }
            if profile {
                use std::io::Write;
                let elapsed_us = timer.elapsed().as_micros();
                println!(
                    "{}",
                    json!({"first_us":first_us,"elapsed_us":elapsed_us,"steps":results.len()})
                );
                std::io::stdout().flush()?;
                std::io::stdin().read_line(&mut String::new())?;
            }
            Ok(json!({"steps":results}))
        }
        _ => Err("Unknown command".into()),
    }
}
fn main() {
    match run() {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
