//! Native event vocabulary. Flags describe UA events, not arbitrary synthetic events.
use serde::Serialize;

mod exception;
pub use exception::DomException;

/// Monotone effects of an Event control operation during one dispatch.
/// The same rules are projected into the VM for events without a host frame.
#[derive(Clone, Copy)]
pub enum Control {
    PreventDefault,
    StopPropagation,
    StopImmediatePropagation,
}

impl Control {
    pub const CANCELED: u8 = 1;
    pub const STOPPED: u8 = 2;
    pub const IMMEDIATE: u8 = 4;

    pub const fn effects(self, cancelable: bool, passive: bool) -> u8 {
        match self {
            Self::PreventDefault if cancelable && !passive => Self::CANCELED,
            Self::PreventDefault => 0,
            Self::StopPropagation => Self::STOPPED,
            Self::StopImmediatePropagation => Self::STOPPED | Self::IMMEDIATE,
        }
    }
}

/// A dispatch phase. Outside a dispatch the DOM exposes the number zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Capture,
    Target,
    Bubble,
}

impl Phase {
    pub const fn number(self) -> u8 {
        match self {
            Self::Capture => 1,
            Self::Target => 2,
            Self::Bubble => 3,
        }
    }
}

/// DOM default passive types for Document and Window. Element listeners
/// stay active unless the caller explicitly supplies the passive option.
pub const DEFAULT_PASSIVE_TYPES: [&str; 4] = ["wheel", "mousewheel", "touchstart", "touchmove"];

/// DOM Document's get-the-parent algorithm stops at Document for this event.
pub const DOCUMENT_ONLY_EVENT: &str = "load";

/// A connected element reaches Document, whose parent is Window except for load.
pub fn environment_len(connected: bool, event_type: &str) -> usize {
    if connected {
        1 + usize::from(event_type != DOCUMENT_ONLY_EVENT)
    } else {
        0
    }
}

/// Target-first path indices, shared with worker-side synthetic dispatch.
pub fn propagation(len: usize, bubbles: bool) -> impl Iterator<Item = (usize, bool, Phase)> {
    (0..len)
        .rev()
        .map(|i| {
            (
                i,
                true,
                if i == 0 {
                    Phase::Target
                } else {
                    Phase::Capture
                },
            )
        })
        .chain(
            (0..if bubbles { len } else { len.min(1) })
                .map(|i| (i, false, if i == 0 { Phase::Target } else { Phase::Bubble })),
        )
}

/// Script listeners receive indices into a target-first snapshot.
pub fn script_steps(len: usize, bubbles: bool) -> Vec<(usize, bool, u8)> {
    propagation(len, bubbles)
        .map(|(index, capture, phase)| (index, capture, phase.number()))
        .collect()
}

/// Precompute the only paths without mounted elements. Neither an isolated
/// target nor a document with a window parent needs a synchronous host call.
pub fn local_steps() -> [Vec<(usize, bool, u8)>; 3] {
    [
        script_steps(1, false),
        script_steps(2, false),
        script_steps(2, true),
    ]
}

/// DOM interface names accepted by typed template listeners.
pub const DOM_EVENT_TYPES: &[&str] = &[
    "Event",
    "InputEvent",
    "MouseEvent",
    "PointerEvent",
    "TouchEvent",
    "KeyboardEvent",
    "WheelEvent",
    "CompositionEvent",
    "FocusEvent",
    "SubmitEvent",
    "ToggleEvent",
    "AnimationEvent",
    "TransitionEvent",
    "ClipboardEvent",
    "DragEvent",
    "FormDataEvent",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Flag {
    Yes,
    No,
    Conditional,
}
use Flag::*;
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Spec {
    pub name: &'static str,
    pub interface: &'static str,
    pub target: &'static str,
    pub bubbles: Flag,
    pub cancelable: Flag,
    pub composed: bool,
}
// Declaration order is part of the native view protocol.
macro_rules! events {
    ($($id:ident => { name: $name:literal, interface: $interface:literal, target: $target:literal,
        bubbles: $b:ident, cancelable: $c:ident, composed: $composed:literal }),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(usize)]
        pub enum Kind { $($id),*, Custom }
        pub static ALL: &[Spec] = &[$(Spec {
            name: $name, interface: $interface, target: $target,
            bubbles: $b, cancelable: $c, composed: $composed,
        }),*];
        impl Kind {
            pub fn parse(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$id),)* _ => None }
            }
            pub fn spec(self) -> &'static Spec {
                if self == Self::Custom {
                    &Spec { name: "", interface: "CustomEvent", target: "EventTarget",
                        bubbles: Conditional, cancelable: Conditional, composed: false }
                } else {
                    &ALL[self as usize]
                }
            }
        }
    }
}
events! {
    Click => { name: "click", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Auxclick => { name: "auxclick", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Contextmenu => { name: "contextmenu", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Pointerdown => { name: "pointerdown", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Pointermove => { name: "pointermove", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Pointerup => { name: "pointerup", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Pointerover => { name: "pointerover", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Pointerout => { name: "pointerout", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Pointercancel => { name: "pointercancel", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: true },
    Gotpointercapture => { name: "gotpointercapture", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: true },
    Lostpointercapture => { name: "lostpointercapture", interface: "PointerEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: true },
    Pointerenter => { name: "pointerenter", interface: "PointerEvent", target: "element",
        bubbles: No, cancelable: No, composed: false },
    Pointerleave => { name: "pointerleave", interface: "PointerEvent", target: "element",
        bubbles: No, cancelable: No, composed: false },
    Dblclick => { name: "dblclick", interface: "MouseEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Mousedown => { name: "mousedown", interface: "MouseEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Mouseup => { name: "mouseup", interface: "MouseEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Mousemove => { name: "mousemove", interface: "MouseEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Mouseover => { name: "mouseover", interface: "MouseEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Mouseout => { name: "mouseout", interface: "MouseEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Mouseenter => { name: "mouseenter", interface: "MouseEvent", target: "element",
        bubbles: No, cancelable: No, composed: false },
    Mouseleave => { name: "mouseleave", interface: "MouseEvent", target: "element",
        bubbles: No, cancelable: No, composed: false },
    Wheel => { name: "wheel", interface: "WheelEvent", target: "element",
        bubbles: Yes, cancelable: Conditional, composed: true },
    Keydown => { name: "keydown", interface: "KeyboardEvent", target: "focus",
        bubbles: Yes, cancelable: Yes, composed: true },
    Keyup => { name: "keyup", interface: "KeyboardEvent", target: "focus",
        bubbles: Yes, cancelable: Yes, composed: true },
    Focus => { name: "focus", interface: "FocusEvent", target: "focus",
        bubbles: No, cancelable: No, composed: true },
    Blur => { name: "blur", interface: "FocusEvent", target: "focus",
        bubbles: No, cancelable: No, composed: true },
    Focusin => { name: "focusin", interface: "FocusEvent", target: "focus",
        bubbles: Yes, cancelable: No, composed: true },
    Focusout => { name: "focusout", interface: "FocusEvent", target: "focus",
        bubbles: Yes, cancelable: No, composed: true },
    Scroll => { name: "scroll", interface: "Event", target: "scroll",
        bubbles: No, cancelable: No, composed: false },
    Scrollend => { name: "scrollend", interface: "Event", target: "scroll",
        bubbles: No, cancelable: No, composed: false },
    Beforeinput => { name: "beforeinput", interface: "InputEvent", target: "editing",
        bubbles: Yes, cancelable: Conditional, composed: true },
    Input => { name: "input", interface: "InputEvent|Event", target: "editing",
        bubbles: Yes, cancelable: No, composed: true },
    Change => { name: "change", interface: "Event", target: "control",
        bubbles: Yes, cancelable: No, composed: false },
    Select => { name: "select", interface: "Event", target: "control",
        bubbles: Yes, cancelable: No, composed: false },
    Selectionchange => { name: "selectionchange", interface: "Event", target: "selection",
        bubbles: Conditional, cancelable: No, composed: false },
    Compositionstart => { name: "compositionstart", interface: "CompositionEvent", target: "editing",
        bubbles: Yes, cancelable: Yes, composed: true },
    Compositionupdate => { name: "compositionupdate", interface: "CompositionEvent", target: "editing",
        bubbles: Yes, cancelable: No, composed: true },
    Compositionend => { name: "compositionend", interface: "CompositionEvent", target: "editing",
        bubbles: Yes, cancelable: No, composed: true },
    Copy => { name: "copy", interface: "ClipboardEvent", target: "editing",
        bubbles: Yes, cancelable: Yes, composed: true },
    Cut => { name: "cut", interface: "ClipboardEvent", target: "editing",
        bubbles: Yes, cancelable: Yes, composed: true },
    Paste => { name: "paste", interface: "ClipboardEvent", target: "editing",
        bubbles: Yes, cancelable: Yes, composed: true },
    Submit => { name: "submit", interface: "SubmitEvent", target: "form",
        bubbles: Yes, cancelable: Yes, composed: false },
    Reset => { name: "reset", interface: "Event", target: "form",
        bubbles: Yes, cancelable: Yes, composed: false },
    Invalid => { name: "invalid", interface: "Event", target: "control",
        bubbles: No, cancelable: Yes, composed: false },
    Formdata => { name: "formdata", interface: "FormDataEvent", target: "form",
        bubbles: Yes, cancelable: No, composed: false },
    Beforetoggle => { name: "beforetoggle", interface: "ToggleEvent", target: "overlay",
        bubbles: No, cancelable: Conditional, composed: false },
    Toggle => { name: "toggle", interface: "ToggleEvent", target: "disclosure",
        bubbles: No, cancelable: No, composed: false },
    Cancel => { name: "cancel", interface: "Event", target: "dialog",
        bubbles: No, cancelable: Conditional, composed: false },
    Close => { name: "close", interface: "Event", target: "dialog",
        bubbles: No, cancelable: No, composed: false },
    Dragstart => { name: "dragstart", interface: "DragEvent", target: "drag-source",
        bubbles: Yes, cancelable: Yes, composed: true },
    Drag => { name: "drag", interface: "DragEvent", target: "drag-source",
        bubbles: Yes, cancelable: Yes, composed: true },
    Dragend => { name: "dragend", interface: "DragEvent", target: "drag-source",
        bubbles: Yes, cancelable: No, composed: true },
    Dragenter => { name: "dragenter", interface: "DragEvent", target: "drop-target",
        bubbles: Yes, cancelable: Yes, composed: true },
    Dragover => { name: "dragover", interface: "DragEvent", target: "drop-target",
        bubbles: Yes, cancelable: Yes, composed: true },
    Drop => { name: "drop", interface: "DragEvent", target: "drop-target",
        bubbles: Yes, cancelable: Yes, composed: true },
    Dragleave => { name: "dragleave", interface: "DragEvent", target: "drop-target",
        bubbles: Yes, cancelable: No, composed: true },
    Load => { name: "load", interface: "Event", target: "resource",
        bubbles: No, cancelable: No, composed: false },
    Error => { name: "error", interface: "Event", target: "resource",
        bubbles: No, cancelable: No, composed: false },
    Abort => { name: "abort", interface: "Event", target: "resource",
        bubbles: No, cancelable: No, composed: false },
    Resize => { name: "resize", interface: "Event", target: "window",
        bubbles: No, cancelable: No, composed: false },
    Transitionrun => { name: "transitionrun", interface: "TransitionEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    Transitionstart => { name: "transitionstart", interface: "TransitionEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    Transitionend => { name: "transitionend", interface: "TransitionEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    Transitioncancel => { name: "transitioncancel", interface: "TransitionEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    Animationstart => { name: "animationstart", interface: "AnimationEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    Animationiteration => { name: "animationiteration", interface: "AnimationEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    Animationend => { name: "animationend", interface: "AnimationEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    Animationcancel => { name: "animationcancel", interface: "AnimationEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: false },
    // Chromium search control extension. Not an InputEvent.
    Search => { name: "search", interface: "Event", target: "editing",
        bubbles: Yes, cancelable: No, composed: false },
    Selectstart => { name: "selectstart", interface: "Event", target: "selection",
        bubbles: Yes, cancelable: Yes, composed: false },
    Touchstart => { name: "touchstart", interface: "TouchEvent", target: "element",
        bubbles: Yes, cancelable: Conditional, composed: true },
    Touchmove => { name: "touchmove", interface: "TouchEvent", target: "element",
        bubbles: Yes, cancelable: Conditional, composed: true },
    Touchend => { name: "touchend", interface: "TouchEvent", target: "element",
        bubbles: Yes, cancelable: Yes, composed: true },
    Touchcancel => { name: "touchcancel", interface: "TouchEvent", target: "element",
        bubbles: Yes, cancelable: No, composed: true },
    Fullscreenchange => { name: "fullscreenchange", interface: "Event", target: "window",
        bubbles: Yes, cancelable: No, composed: true },
    Fullscreenerror => { name: "fullscreenerror", interface: "Event", target: "window",
        bubbles: Yes, cancelable: No, composed: true },
}
#[test]
fn units_and_field_scope() {
    for spec in ALL {
        for field in spec.fields() {
            assert!(spec.field_contract(field).is_some(), "{field}");
        }
    }
    assert_eq!(
        Kind::Click.spec().field_contract("clientX").unwrap().unit,
        Some("CSS px")
    );
    assert_eq!(
        Kind::Wheel.spec().field_contract("deltaY").unwrap().unit,
        Some("deltaMode")
    );
    assert_eq!(
        Kind::Animationend
            .spec()
            .field_contract("elapsedTime")
            .unwrap()
            .unit,
        Some("s")
    );
    assert_eq!(
        Kind::Animationend
            .spec()
            .field_contract("timeStamp")
            .unwrap()
            .unit,
        Some("ms")
    );
    assert_eq!(
        Kind::Compositionend
            .spec()
            .field_contract("data")
            .unwrap()
            .ty,
        "string"
    );
    assert_eq!(
        Kind::Beforeinput.spec().field_contract("data").unwrap().ty,
        "string | null"
    );
    assert!(Kind::Resize.spec().field_contract("detail").is_none());
}

#[test]
fn registry() {
    assert_eq!(ALL.len(), 76);
    assert_eq!(Kind::Input.spec().core_payloads(), &["InputEvent", "Event"]);
    assert_eq!(Kind::Search.spec().core_payloads(), &["Event"]);
    for s in ALL {
        assert!(std::ptr::eq(Kind::parse(s.name).unwrap().spec(), s));
    }
    for n in ["dragcancel", "viewport", "layout", "mousewheel", "Click"] {
        assert!(Kind::parse(n).is_none())
    }
}

/// DOM contract independently of whether the host can currently project a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FieldContract {
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub unit: Option<&'static str>,
}

/// Only fields declared on a particular interface in Spec::fields apply to it.
pub fn field_contract(name: &str) -> Option<FieldContract> {
    let (ty, unit) = match name {
        "type" | "key" | "code" | "pointerType" | "propertyName" | "animationName"
        | "pseudoElement" | "inputType" | "oldState" | "newState" => ("string", None),
        "bubbles" | "cancelable" | "defaultPrevented" | "composed" | "isTrusted" | "shiftKey"
        | "ctrlKey" | "altKey" | "metaKey" | "repeat" | "isComposing" | "isPrimary" => {
            ("boolean", None)
        }
        "target" | "currentTarget" | "relatedTarget" => ("EventTarget | null", None),
        "submitter" => ("HTMLElement | null", None),
        "source" => ("Element | null", None),
        "dataTransfer" | "clipboardData" => ("DataTransfer | null", None),
        "touches" | "targetTouches" | "changedTouches" => ("TouchList", None),
        "formData" => ("FormData", None),
        // CompositionEvent.data is non-null. InputEvent.data may be null.
        "data" => ("string | null", None),
        "eventPhase" | "button" | "buttons" | "detail" | "location" | "pointerId" | "deltaMode"
        | "pressure" => ("number", None),
        "timeStamp" => ("number", Some("ms")),
        "elapsedTime" => ("number", Some("s")),
        "clientX" | "clientY" | "screenX" | "screenY" | "pageX" | "pageY" | "x" | "y"
        | "offsetX" | "offsetY" | "movementX" | "movementY" | "width" | "height" => {
            ("number", Some("CSS px"))
        }
        "deltaX" | "deltaY" | "deltaZ" => ("number", Some("deltaMode")),
        _ => return None,
    };
    Some(FieldContract { ty, unit })
}

/// Whether a listener can receive an event of a known concrete interface.
/// A union such as input's InputEvent|Event must first be narrowed by its source
/// before a listener can require a specific subtype.
pub fn listener_accepts(actual: &str, expected: &str) -> bool {
    expected == "Event"
        || actual == expected
        || expected == "MouseEvent" && matches!(actual, "PointerEvent" | "WheelEvent" | "DragEvent")
}

#[test]
fn listeners_accept_base_interfaces_without_narrowing() {
    for ty in ["PointerEvent", "WheelEvent", "DragEvent"] {
        assert!(listener_accepts(ty, "MouseEvent"));
        assert!(!listener_accepts("MouseEvent", ty));
    }
    assert!(listener_accepts("InputEvent|Event", "Event"));
    assert!(!listener_accepts("InputEvent|Event", "InputEvent"));
    assert!(!listener_accepts("KeyboardEvent", "MouseEvent"));
}

impl Spec {
    pub fn field_contract(&self, name: &str) -> Option<FieldContract> {
        if !self.fields().contains(&name) {
            return None;
        }
        self.field_override(name).or_else(|| field_contract(name))
    }

    pub fn field_override(&self, name: &str) -> Option<FieldContract> {
        (name == "data" && self.interface == "CompositionEvent").then_some(FieldContract {
            ty: "string",
            unit: None,
        })
    }

    /// Typed payload constructors implemented by the synchronous core.
    pub fn core_payloads(&self) -> &'static [&'static str] {
        match self.interface {
            "Event" => &["Event"],
            "PointerEvent" => &["PointerEvent"],
            "TouchEvent" => &["TouchEvent"],
            "InputEvent|Event" => &["InputEvent", "Event"],
            "InputEvent" => &["InputEvent"],
            "KeyboardEvent" => &["KeyboardEvent"],
            "FocusEvent" => &["FocusEvent"],
            "MouseEvent" => &["MouseEvent"],
            "WheelEvent" => &["WheelEvent"],
            "CompositionEvent" => &["CompositionEvent"],
            "ClipboardEvent" => &["ClipboardEvent"],
            "SubmitEvent" => &["SubmitEvent"],
            "FormDataEvent" => &["FormDataEvent"],
            "ToggleEvent" => &["ToggleEvent"],
            "DragEvent" => &["DragEvent"],
            "TransitionEvent" => &["TransitionEvent"],
            "AnimationEvent" => &["AnimationEvent"],
            _ => &[],
        }
    }
    pub fn fields(&self) -> Vec<&'static str> {
        let mut v = vec![
            "type",
            "target",
            "currentTarget",
            "eventPhase",
            "timeStamp",
            "bubbles",
            "cancelable",
            "defaultPrevented",
            "composed",
            "isTrusted",
        ];
        if matches!(
            self.interface,
            "PointerEvent"
                | "MouseEvent"
                | "KeyboardEvent"
                | "WheelEvent"
                | "DragEvent"
                | "TouchEvent"
        ) {
            v.extend(["shiftKey", "ctrlKey", "altKey", "metaKey"]);
        }
        if matches!(
            self.interface,
            "PointerEvent" | "MouseEvent" | "WheelEvent" | "DragEvent"
        ) {
            v.extend([
                "clientX",
                "clientY",
                "screenX",
                "screenY",
                "pageX",
                "pageY",
                "offsetX",
                "offsetY",
                "x",
                "y",
                "movementX",
                "movementY",
                "button",
                "buttons",
                "relatedTarget",
                "detail",
            ]);
        }
        match self.interface {
            "TouchEvent" => v.extend(["touches", "targetTouches", "changedTouches"]),
            "PointerEvent" => v.extend([
                "pointerId",
                "pointerType",
                "isPrimary",
                "pressure",
                "width",
                "height",
            ]),
            "KeyboardEvent" => v.extend(["key", "code", "location", "repeat", "isComposing"]),
            "WheelEvent" => v.extend(["deltaX", "deltaY", "deltaZ", "deltaMode"]),
            "DragEvent" => v.push("dataTransfer"),
            "FocusEvent" => v.push("relatedTarget"),
            "ClipboardEvent" => v.push("clipboardData"),
            "InputEvent" => v.extend(["data", "inputType", "isComposing", "dataTransfer"]),
            "CompositionEvent" => v.push("data"),
            "SubmitEvent" => v.push("submitter"),
            "FormDataEvent" => v.push("formData"),
            "ToggleEvent" => v.extend(["oldState", "newState", "source"]),
            "TransitionEvent" => v.extend(["propertyName", "elapsedTime", "pseudoElement"]),
            "AnimationEvent" => v.extend(["animationName", "elapsedTime", "pseudoElement"]),
            _ => {}
        }
        v
    }
    pub fn has_field(&self, f: &str) -> bool {
        self.fields().contains(&f)
            || (f == "source.id" && self.fields().contains(&"source"))
            || (f == "relatedTarget.id" && self.fields().contains(&"relatedTarget"))
            || matches!(
                f,
                "target.value"
                    | "target.checked"
                    | "target.files"
                    | "target.selectedOptions"
                    | "currentTarget.value"
                    | "currentTarget.checked"
                    | "currentTarget.files"
                    | "currentTarget.selectedOptions"
            ) && matches!(self.target, "editing" | "control")
            || matches!(
                f,
                "target.id"
                    | "currentTarget.id"
                    | "target.scrollTop"
                    | "target.scrollLeft"
                    | "currentTarget.scrollTop"
                    | "currentTarget.scrollLeft"
            )
    }
}

#[test]
fn standard_registry_has_unique_names_and_exact_interface_coverage() {
    use std::collections::BTreeSet;
    let mut names = BTreeSet::new();
    let mut interfaces = BTreeSet::new();
    for spec in ALL {
        assert!(names.insert(spec.name));
        let kind = Kind::parse(spec.name).unwrap();
        assert_eq!(kind.spec().name, spec.name);
        assert_ne!(kind, Kind::Custom);
        assert!(!spec.core_payloads().is_empty());
        for &ty in spec.core_payloads() {
            assert!(spec.interface.split('|').any(|name| name == ty));
            interfaces.insert(ty);
        }
    }
    assert_eq!(interfaces, DOM_EVENT_TYPES.iter().copied().collect());
    for name in [
        "onClick",
        "Click",
        "@click",
        "v-on:click",
        "click.stop",
        "update:modelValue",
    ] {
        assert_eq!(Kind::parse(name), None);
    }
}
