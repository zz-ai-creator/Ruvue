impl Preview {
    fn assert_image(&mut self, arg: &Json) -> Check<Json> {
        use std::io::{Read, Write};
        use tiny_skia::Pixmap;
        let options = arg.as_object().ok_or("Expected assertImage options")?;
        for key in options.keys() {
            if !matches!(
                key.as_str(),
                "baseline" | "diff" | "tolerance" | "maxDiffPixels"
            ) {
                return Err(format!("Unknown assertImage option {key}"));
            }
        }
        let path = |key: &str| {
            arg[key]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| format!("Expected a {key} path"))
        };
        let baseline = path("baseline")?;
        let diff = options
            .contains_key("diff")
            .then(|| path("diff"))
            .transpose()?;
        let number = |key: &str| {
            options.get(key).map_or(Ok(0), |v| {
                v.as_u64()
                    .ok_or_else(|| format!("Expected a nonnegative integer for {key}"))
            })
        };
        let tolerance =
            u8::try_from(number("tolerance")?).map_err(|_| "Expected tolerance in 0..255")?;
        let limit = number("maxDiffPixels")?;
        let [width, height] = self.scene.snapshot().ok_or("Cannot inspect surface")?.size;
        let pixels = self.scene.pixels();
        // Bound both the encoded file and the decoder's allocation before decoding.
        const MAX_BYTES: u64 = 192 * 1024 * 1024;
        let mut bytes = Vec::new();
        std::fs::File::open(baseline)
            .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| format!("Cannot read baseline {baseline}: {e}"))?;
        if bytes.len() as u64 > MAX_BYTES
            || bytes.len() < 24
            || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR")
        {
            return Err(format!(
                "Expected a valid PNG baseline up to 192 MiB: {baseline}"
            ));
        }
        let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        if (w, h) != (width, height) {
            return Err(format!(
                "Image size mismatch: baseline {w}x{h}, actual {width}x{height}"
            ));
        }
        let mut image = Pixmap::decode_png(&bytes)
            .map_err(|e| format!("Cannot decode baseline {baseline}: {e}"))?;
        drop(bytes);
        if image.width() != width
            || image.height() != height
            || image.pixels().len() != pixels.len()
        {
            return Err("Inconsistent image dimensions".into());
        }
        let mut changed = 0u64;
        let mut max_delta = 0u8;
        for (expected, &rgb) in image.pixels_mut().iter_mut().zip(pixels) {
            let c = expected.demultiply();
            let delta = c
                .red()
                .abs_diff((rgb >> 16) as u8)
                .max(c.green().abs_diff((rgb >> 8) as u8))
                .max(c.blue().abs_diff(rgb as u8))
                .max(255 - c.alpha());
            max_delta = max_delta.max(delta);
            if delta > tolerance {
                changed += 1;
                *expected = tiny_skia::ColorU8::from_rgba(255, 0, 255, 255).premultiply();
            } else {
                *expected = tiny_skia::ColorU8::from_rgba(0, 0, 0, 255).premultiply();
            }
        }
        if let Some(output) = diff {
            let png = image
                .encode_png()
                .map_err(|e| format!("Cannot encode image diff: {e}"))?;
            // Exclusive creation protects existing baselines even through links and aliases.
            std::fs::File::create_new(output)
                .and_then(|mut f| f.write_all(&png))
                .map_err(|e| format!("Cannot create new diff {output}: {e}"))?;
        }
        let ok = changed <= limit;
        let report = json!({"action":"assertImage","ok":ok,"width":width,"height":height,"diffPixels":changed,"maxDelta":max_delta,"tolerance":tolerance,"maxDiffPixels":limit,"diff":diff});
        if !ok {
            return Err(format!("Image mismatch: {report}"));
        }
        Ok(report)
    }
}
