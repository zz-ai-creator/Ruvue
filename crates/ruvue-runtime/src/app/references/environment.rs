use super::*;

#[derive(Clone, Debug)]
#[must_use = "Consume or cancel the frame on its originating window"]
pub struct AnimationFrameId(u32, std::sync::Weak<std::sync::Mutex<State>>);
impl WebWindow {
    /// One Ruvis frame. Consume its timestamp once on the component worker.
    pub fn request_animation_frame(&self) -> Option<AnimationFrameId> {
        if let WebValue::Number(id) = self.host().invoke(0, WebOp::RequestFrame(0)) {
            Some(AnimationFrameId(id as u32, Arc::downgrade(&self.host().0)))
        } else {
            None
        }
    }
    pub fn cancel_animation_frame(&self, id: &AnimationFrameId) -> bool {
        if !id.1.ptr_eq(&Arc::downgrade(&self.host().0)) {
            return false;
        }
        matches!(
            self.host().invoke(0, WebOp::CancelFrame(id.0)),
            WebValue::Bool(true)
        )
    }
    pub fn take_animation_frame(&self, id: &AnimationFrameId) -> Option<f64> {
        if !id.1.ptr_eq(&Arc::downgrade(&self.host().0)) {
            return None;
        }
        if let WebValue::Number(ms) = self.host().invoke(0, WebOp::TakeFrame(id.0)) {
            Some(ms)
        } else {
            None
        }
    }
    pub fn match_media(&self, query: &str) -> Option<MediaQueryList> {
        let list = MediaQueryList {
            window: self.clone(),
            media: query.into(),
        };
        list.matches()?;
        Some(list)
    }
}
pub struct MediaQueryList {
    window: WebWindow,
    media: String,
}
impl MediaQueryList {
    pub fn media(&self) -> &str {
        &self.media
    }
    pub fn matches(&self) -> Option<bool> {
        if let WebValue::Bool(value) = self
            .window
            .host()
            .invoke(0, WebOp::Media(self.media.clone()))
        {
            Some(value)
        } else {
            None
        }
    }
}
#[doc(hidden)]
pub fn evaluate_media(
    query: &str,
    [width, height]: [f32; 2],
    dark: bool,
    reduced: bool,
) -> Option<bool> {
    let q = query.trim().to_ascii_lowercase();
    let (feature, value) = q.strip_prefix('(')?.strip_suffix(')')?.split_once(':')?;
    let value = value.trim();
    let feature = feature.trim();
    match feature {
        "prefers-reduced-motion" => match value {
            "reduce" => Some(reduced),
            "no-preference" => Some(!reduced),
            _ => None,
        },
        "orientation" => match value {
            "portrait" => Some(height >= width),
            "landscape" => Some(width > height),
            _ => None,
        },
        "prefers-color-scheme" => match value {
            "dark" => Some(dark),
            "light" => Some(!dark),
            _ => None,
        },
        _ => {
            let raw = value.strip_suffix("px")?;
            if !raw.bytes().all(|b| b.is_ascii_digit() || b == b'.') || raw.ends_with('.') {
                return None;
            }
            let n = raw.parse::<f32>().ok().filter(|n| n.is_finite())?;
            Some(match feature {
                "min-width" => width >= n,
                "max-width" => width <= n,
                "width" => width == n,
                "min-height" => height >= n,
                "max-height" => height <= n,
                "height" => height == n,
                _ => return None,
            })
        }
    }
}
#[test]
fn media_boundaries() {
    let sample = |q| evaluate_media(q, [320., 320.], true, false);
    assert_eq!(sample("(orientation: portrait)"), Some(true));
    assert_eq!(sample("(min-width: 320px)"), Some(true));
    assert_eq!(sample("(max-height:319.9px)"), Some(false));
    assert_eq!(sample("(prefers-color-scheme: LIGHT)"), Some(false));
    for q in ["(width: NaNpx)", "(width:320 px)", "print", "(height: 2em)"] {
        assert_eq!(sample(q), None)
    }
}
