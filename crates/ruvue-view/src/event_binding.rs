//! E0 listener lowering. The result is independent of the script engine.
use ruvue_web::events::Kind;
#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub byte: usize,
    pub reason: &'static str,
}
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Binding {
    pub capture: bool,
    pub passive: bool,
    pub once: bool,
    pub guards: Vec<Guard>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guard {
    Stop,
    Prevent,
    SelfOnly,
    Ctrl,
    Shift,
    Alt,
    Meta,
    Exact,
    Button(i16),
    Key(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handler {
    Any,
    Typed(&'static str),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Native {
    pub custom_name: Option<Box<str>>,
    pub kind: Kind,
    pub binding: Binding,
}
/// Normalize a simple keyboard filter before composing component roots.
pub fn keyboard_filter(event: &str) -> Option<(&'static str, bool, bool)> {
    let (phase, rest) = event.split_once('.').unwrap_or((event, ""));
    let pressed = match phase {
        "keydown" => true,
        "keyup" => false,
        _ => return None,
    };
    let prevent = rest == "prevent" || rest.ends_with(".prevent");
    let key = match rest.strip_suffix(".prevent").unwrap_or(rest) {
        "" | "prevent"
            if matches!(
                event,
                "keydown" | "keyup" | "keydown.prevent" | "keyup.prevent"
            ) =>
        {
            "*"
        }
        "arrow-down" | "down" => "ArrowDown",
        "arrow-up" | "up" => "ArrowUp",
        "arrow-left" | "left" => "ArrowLeft",
        "arrow-right" | "right" => "ArrowRight",
        "escape" | "esc" => "Escape",
        "home" => "Home",
        "end" => "End",
        "enter" => "Enter",
        "space" => "Space",
        "page-down" => "PageDown",
        "page-up" => "PageUp",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "delete" => "Delete",
        _ => return None,
    };
    Some((key, pressed, prevent))
}

/// Ordered suffix on choice click, input and change, before the common fields.
pub const CHOICE_FIELDS: &[(&str, crate::Type)] = &[
    ("target.checked", crate::Type::Bool),
    ("target.indeterminate", crate::Type::Bool),
    ("target.value", crate::Type::String),
];
/// Text editor input payload. The model setter consumes the leading value.
pub const EDITOR_INPUT: &[(&str, crate::Type)] = &[
    ("target.value", crate::Type::String),
    ("inputType", crate::Type::String),
    ("isComposing", crate::Type::Bool),
    ("data", crate::Type::String),
];
/// Listener options do not change the editor event type.
pub fn editor_input_listener(name: &str) -> bool {
    name.split('.').next() == Some("input")
}
/// Checkbox input and change are plain Events, unlike editor InputEvents.
pub fn choice_notification(name: &str) -> bool {
    matches!(name.split('.').next(), Some("input" | "change"))
}
/// Generated names carry the source byte inside the bracket, separate from
/// the reactive field. Only the compiler can add this metadata.
pub fn dynamic_parts(name: &str) -> Option<(&str, usize, &str)> {
    let (key, mods) = name.strip_prefix('[')?.split_once(']')?;
    let (field, byte) = if let Some((field, offset)) = key.split_once(':') {
        if !offset.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        (field, offset.parse().ok()?)
    } else {
        (key, 0)
    };
    Some((field, byte, mods))
}
/// Validate a dynamic listener before its concrete event name is available.
/// The resolved name must still pass lower() at registration time.
pub fn dynamic_path(name: &str) -> Option<&str> {
    let (path, _, suffix) = dynamic_parts(name)?;
    let field = path.strip_prefix('.').unwrap_or(path);
    if field.is_empty()
        || !field
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    if suffix.is_empty()
        || suffix.starts_with('.')
            && ruvue_web::events::ALL
                .iter()
                .any(|spec| lower(&format!("@{}{suffix}", spec.name), Handler::Any, 0).is_ok())
    {
        Some(path)
    } else {
        None
    }
}
/// Host operations execute while the router still owns the dispatch context.
pub fn control_steps(handler: &str) -> Option<&str> {
    let steps = handler.strip_prefix("@control/")?;
    let mut bytes = steps.bytes();
    while let Some(mut op) = bytes.next() {
        if matches!(op, b'?' | b'!') {
            if !b"bcdotsamkr".contains(&bytes.next()?) {
                return None;
            }
            op = bytes.next()?;
        }
        if !matches!(op, b'p' | b's' | b'i') {
            return None;
        }
    }
    (!steps.is_empty()).then_some(steps)
}
/// None denotes a different action. A guarded click reads cancellation after modifiers.
pub fn template_click(handler: &str, canceled: bool) -> Option<bool> {
    match handler {
        "@clickCurrent" => Some(true),
        "@clickUnlessCanceled" => Some(!canceled),
        _ => None,
    }
}
pub fn host_action(handler: &str) -> bool {
    control_steps(handler).is_some()
        || handler.starts_with("@drag/")
        || template_click(handler, false).is_some()
        || matches!(handler, "@setPointerCapture" | "@releasePointerCapture")
}
/// Common tail after interface-specific fields in a queued native listener.
pub const COMMON: &[(&str, crate::Type)] = &[
    ("type", crate::Type::String),
    ("target.id", crate::Type::String),
    ("currentTarget.id", crate::Type::String),
    ("eventPhase", crate::Type::F64),
    ("timeStamp", crate::Type::F64),
    ("bubbles", crate::Type::Bool),
    ("cancelable", crate::Type::Bool),
    ("defaultPrevented", crate::Type::Bool),
    ("isTrusted", crate::Type::Bool),
    ("composed", crate::Type::Bool),
    ("composedPath()", crate::Type::String),
];
fn listener_kind(name: &str) -> Option<Kind> {
    let mut parts = name.split('.');
    let ty = parts.next()?;
    if ty
        .strip_prefix("$custom:")
        .is_some_and(|n| !n.is_empty() && Kind::parse(n).is_none())
    {
        return Some(Kind::Custom);
    }
    if ty == "click" && parts.clone().any(|m| m == "right") {
        return Some(Kind::Contextmenu);
    }
    if ty == "click" && parts.any(|m| m == "middle") {
        return Some(Kind::Mouseup);
    }
    Kind::parse(ty)
}
/// Scalar projections carried by generated action plans.
pub fn native_fields(name: &str) -> Option<&'static [(&'static str, crate::Type)]> {
    use crate::Type::{Bool, F64, String as Text};
    let kind = listener_kind(name)?;
    Some(match kind {
        Kind::Custom => &[],
        Kind::Focus | Kind::Blur | Kind::Focusin | Kind::Focusout => &[("relatedTarget.id", Text)],
        Kind::Keydown | Kind::Keyup => &[
            ("key", Text),
            ("code", Text),
            ("repeat", Bool),
            ("isComposing", Bool),
            ("shiftKey", Bool),
            ("ctrlKey", Bool),
            ("altKey", Bool),
            ("metaKey", Bool),
            ("location", F64),
        ],
        Kind::Dblclick
        | Kind::Mouseover
        | Kind::Mouseout
        | Kind::Mouseenter
        | Kind::Mouseleave
        | Kind::Mousedown
        | Kind::Mouseup
        | Kind::Mousemove => &[
            ("clientX", F64),
            ("clientY", F64),
            ("button", F64),
            ("buttons", F64),
            ("shiftKey", Bool),
            ("ctrlKey", Bool),
            ("altKey", Bool),
            ("metaKey", Bool),
            ("detail", F64),
            ("relatedTarget.id", Text),
            ("movementX", F64),
            ("movementY", F64),
        ],
        Kind::Animationstart
        | Kind::Animationend
        | Kind::Animationcancel
        | Kind::Animationiteration => &[
            ("animationName", Text),
            ("elapsedTime", F64),
            ("pseudoElement", Text),
        ],
        Kind::Transitionrun
        | Kind::Transitionstart
        | Kind::Transitionend
        | Kind::Transitioncancel => &[
            ("propertyName", Text),
            ("elapsedTime", F64),
            ("pseudoElement", Text),
        ],
        Kind::Click
        | Kind::Auxclick
        | Kind::Contextmenu
        | Kind::Pointerenter
        | Kind::Pointerleave
        | Kind::Pointerover
        | Kind::Pointerout
        | Kind::Pointerdown
        | Kind::Pointerup
        | Kind::Pointermove
        | Kind::Pointercancel
        | Kind::Gotpointercapture
        | Kind::Lostpointercapture => &[
            ("clientX", F64),
            ("clientY", F64),
            ("pointerId", F64),
            ("button", F64),
            ("buttons", F64),
            ("shiftKey", Bool),
            ("ctrlKey", Bool),
            ("altKey", Bool),
            ("metaKey", Bool),
            ("pointerType", Text),
            ("isPrimary", Bool),
            ("pressure", F64),
            ("detail", F64),
            ("relatedTarget.id", Text),
            ("movementX", F64),
            ("movementY", F64),
        ],
        Kind::Wheel => &[
            ("clientX", F64),
            ("clientY", F64),
            ("deltaX", F64),
            ("deltaY", F64),
            ("deltaMode", F64),
            ("deltaZ", F64),
            ("shiftKey", Bool),
            ("ctrlKey", Bool),
            ("altKey", Bool),
            ("metaKey", Bool),
        ],
        Kind::Scroll | Kind::Scrollend => &[
            ("target.scrollLeft", F64),
            ("target.scrollTop", F64),
            ("target.id", Text),
            ("currentTarget.scrollLeft", F64),
            ("currentTarget.scrollTop", F64),
            ("currentTarget.id", Text),
        ],
        Kind::Touchstart | Kind::Touchmove | Kind::Touchend | Kind::Touchcancel => &[
            ("shiftKey", Bool),
            ("ctrlKey", Bool),
            ("altKey", Bool),
            ("metaKey", Bool),
            ("touches.length", F64),
            ("targetTouches.length", F64),
            ("changedTouches.length", F64),
        ],
        Kind::Selectstart
        | Kind::Select
        | Kind::Selectionchange
        | Kind::Copy
        | Kind::Cut
        | Kind::Paste => &[],
        Kind::Formdata => &[("formData", Text)],
        Kind::Fullscreenchange | Kind::Fullscreenerror | Kind::Resize => &[],
        Kind::Submit => &[("submitter.id", Text)],
        Kind::Invalid | Kind::Load | Kind::Error | Kind::Abort => &[("target.id", Text)],
        Kind::Reset | Kind::Cancel | Kind::Close => &[],
        Kind::Beforetoggle | Kind::Toggle => {
            &[("oldState", Text), ("newState", Text), ("source.id", Text)]
        }
        Kind::Beforeinput => EDITOR_INPUT,
        Kind::Compositionstart | Kind::Compositionupdate | Kind::Compositionend => {
            &[("data", Text)]
        }
        Kind::Dragstart
        | Kind::Drag
        | Kind::Dragend
        | Kind::Dragover
        | Kind::Dragenter
        | Kind::Dragleave
        | Kind::Drop => &[
            ("clientX", F64),
            ("clientY", F64),
            ("dataTransfer", Text),
            ("dataTransfer.effectAllowed", Text),
            ("dataTransfer.dropEffect", Text),
            ("shiftKey", Bool),
            ("ctrlKey", Bool),
            ("altKey", Bool),
            ("metaKey", Bool),
            ("button", F64),
            ("buttons", F64),
            ("detail", F64),
        ],
        _ => return None,
    })
}
pub fn lower(name: &str, handler: Handler, byte: usize) -> Result<Native, Diagnostic> {
    let error = |reason| Diagnostic { byte, reason };
    let name = name
        .strip_prefix('@')
        .or_else(|| name.strip_prefix("v-on:"))
        .ok_or(error("Expected @ or v-on:"))?;
    let mut parts = name.split('.');
    parts.next();
    let kind = listener_kind(name).ok_or(error("Unknown native event"))?;
    let interface = kind.spec().interface;
    if let Handler::Typed(t) = handler
        && !ruvue_web::events::listener_accepts(interface, t)
    {
        return Err(error("Handler does not accept this event interface"));
    }
    let mut binding = Binding::default();
    for m in parts {
        let keyboard = interface == "KeyboardEvent";
        let guard = match m {
            "once" => {
                binding.once = true;
                continue;
            }
            "capture" => {
                binding.capture = true;
                continue;
            }
            "passive" => {
                binding.passive = true;
                continue;
            }
            "stop" => Guard::Stop,
            "prevent" => Guard::Prevent,
            "self" => Guard::SelfOnly,
            "ctrl" => Guard::Ctrl,
            "shift" => Guard::Shift,
            "alt" => Guard::Alt,
            "meta" => Guard::Meta,
            "exact" => Guard::Exact,
            "" => return Err(error("Empty event modifier")),
            k if keyboard
                && (k.chars().count() == 1
                    || matches!(
                        k,
                        "enter"
                            | "tab"
                            | "delete"
                            | "backspace"
                            | "esc"
                            | "escape"
                            | "space"
                            | "up"
                            | "down"
                            | "left"
                            | "right"
                            | "arrow-up"
                            | "arrow-down"
                            | "arrow-left"
                            | "arrow-right"
                            | "home"
                            | "end"
                            | "page-up"
                            | "page-down"
                            | "insert"
                            | "context-menu"
                            | "pause"
                            | "caps-lock"
                            | "num-lock"
                            | "scroll-lock"
                            | "print-screen"
                            | "clear"
                            | "process"
                            | "dead"
                            | "unidentified"
                    )
                    || k.strip_prefix('f')
                        .and_then(|n| n.parse::<u8>().ok())
                        .is_some_and(|n| (1..=24).contains(&n))) =>
            {
                Guard::Key(k.to_owned())
            }
            "left" | "middle" | "right"
                if matches!(
                    interface,
                    "MouseEvent" | "PointerEvent" | "DragEvent" | "WheelEvent"
                ) =>
            {
                Guard::Button(match m {
                    "left" => 0,
                    "middle" => 1,
                    _ => 2,
                })
            }
            _ => return Err(error("Invalid event modifier")),
        };
        binding.guards.push(guard);
    }
    if binding.passive && binding.guards.contains(&Guard::Prevent) {
        return Err(error("Passive listeners cannot prevent defaults"));
    }
    let custom_name = name
        .split('.')
        .next()
        .and_then(|n| n.strip_prefix("$custom:"))
        .map(Into::into);
    Ok(Native {
        kind,
        binding,
        custom_name,
    })
}
/// Evaluated component arguments stay business values, never native events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Method,
    ExplicitEmpty,
    ExplicitEvent,
    Projections,
}
impl Call {
    /// For Projections pass the evaluated argument list, not the emit payload.
    pub fn arguments<T>(self, values: &[T]) -> &[T] {
        match self {
            Self::Method | Self::Projections => values,
            Self::ExplicitEmpty => &[],
            Self::ExplicitEvent => &values[..values.len().min(1)],
        }
    }
}
/// Host capability groups are independent of the Web event vocabulary.
pub fn required_host(kind: Kind) -> &'static str {
    use Kind::*;
    match kind {
        Click | Auxclick | Contextmenu | Pointerdown | Pointermove | Pointerup | Pointerover
        | Pointerout | Pointercancel | Gotpointercapture | Lostpointercapture | Pointerenter
        | Pointerleave | Dblclick | Mousedown | Mouseup | Mousemove | Mouseover | Mouseout
        | Mouseenter | Mouseleave | Wheel | Keydown | Keyup | Focus | Blur | Focusin | Focusout
        | Scroll | Scrollend | Touchstart | Touchmove | Touchend | Touchcancel => "native-input",
        Beforeinput | Input | Change | Search | Select | Selectstart | Selectionchange
        | Compositionstart | Compositionupdate | Compositionend | Copy | Cut | Paste | Submit
        | Reset | Invalid | Formdata => "editing-form",
        Beforetoggle | Toggle | Cancel | Close | Dragstart | Drag | Dragend | Dragenter
        | Dragover | Drop | Dragleave => "activation",
        Load | Error | Abort | Fullscreenchange | Fullscreenerror | Resize | Transitionrun
        | Transitionstart | Transitionend | Transitioncancel | Animationstart
        | Animationiteration | Animationend | Animationcancel => "render-resource",
        Custom => "dispatch",
    }
}

/// Candidate delivery path. Field projection alone does not imply a producer.
pub fn candidate_binding(spec: &ruvue_web::events::Spec) -> &'static str {
    match spec.name {
        "copy" | "cut" | "paste" => "clipboard-preview=1",
        "selectionchange" | "select" => {
            "editor-commands; selection-events=1 for pointer and document"
        }
        "cancel" | "close" => "dialog popup-events=1",
        "dragstart" | "drag" | "dragend" => "drag-events=1",
        "formdata" => "ordered-mutable-strings",
        "beforetoggle" => "html-popover",
        "toggle" => "details-anchored-popup-and-html-popover",
        "click" => "native-click",
        "input" => "controlled-value",
        "change" => "checkbox-radio-editor-single-select",
        "search" => "search-box=1; search-clear=1 for Escape",
        "load" | "error" => "img-request",
        "abort" => "img-request-cancellation",
        "selectstart" => "selectable-text-preview",
        "touchstart" | "touchmove" | "touchend" | "touchcancel" => "touch-contacts",
        "resize" => "window-size",
        "fullscreenchange" | "fullscreenerror" => "window-fullscreen",
        _ if matches!(spec.interface, "TransitionEvent" | "AnimationEvent") => "css-motion",
        _ if crate::event_binding::native_fields(spec.name).is_some() => "projected",
        _ => "unverified",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dynamic_arguments() {
        assert_eq!(dynamic_path("[name].once.capture"), Some("name"));
        assert_eq!(
            dynamic_parts("[name:119].once"),
            Some(("name", 119, ".once"))
        );
        assert_eq!(dynamic_path("[.key:70].self"), Some(".key"));
        assert_eq!(dynamic_path("[name:-1].once"), None);
        assert_eq!(dynamic_path("[.kind].enter"), Some(".kind"));
        for name in [
            "[]",
            "[x]extra",
            "[x].prevent.passive",
            "[a+b]",
            "[x].unknown",
        ] {
            assert_eq!(dynamic_path(name), None, "{name}");
        }
    }
    #[test]
    fn remapped_click_fields_follow_dispatch() {
        for (name, actual) in [
            ("click.prevent.middle", "mouseup"),
            ("click.right.once", "contextmenu"),
        ] {
            let plan = lower(&format!("@{name}"), Handler::Any, 0).unwrap();
            assert_eq!(plan.kind.spec().name, actual);
            assert_eq!(native_fields(name), native_fields(actual));
        }
    }
    #[test]
    fn contracts() {
        let a = lower("@click.self.prevent.once", Handler::Any, 5).unwrap();
        assert_eq!(
            a,
            lower("v-on:click.self.prevent.once", Handler::Any, 5).unwrap()
        );
        assert_eq!(a.binding.guards, [Guard::SelfOnly, Guard::Prevent]);
        assert!(a.binding.once);
        for bad in [
            "@click.passive.prevent",
            "@viewport",
            "@dragcancel",
            "@keydown",
        ] {
            assert_eq!(
                lower(bad, Handler::Typed("PointerEvent"), 7)
                    .unwrap_err()
                    .byte,
                7
            )
        }
        let values = [42, 1];
        assert_eq!(Call::Method.arguments(&values), values);
        assert_eq!(Call::ExplicitEvent.arguments(&values), [42]);
        assert!(Call::ExplicitEmpty.arguments(&values).is_empty());
    }
}
