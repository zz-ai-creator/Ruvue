//! Native event vocabulary. Flags describe UA events, not arbitrary synthetic events.
use serde::Serialize;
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
    pub stage: &'static str,
    pub interface: &'static str,
    pub target: &'static str,
    pub bubbles: Flag,
    pub cancelable: Flag,
    pub test: &'static str,
}
macro_rules! events {
 ($($id:ident => ($name:literal,$stage:literal,$interface:literal,$target:literal,$b:ident,$c:ident)),*) => {
 #[derive(Debug,Clone,Copy,PartialEq,Eq,Hash)]
 #[repr(usize)]
 pub enum Kind { $($id),* }
 pub static ALL:&[Spec]=&[$(Spec{name:$name, stage:$stage,interface:$interface,target:$target,bubbles:$b,cancelable:$c,test:concat!("E0.registry.",$name)}),*];
 impl Kind {
 pub fn parse(name:&str)->Option<Self>{match name {$($name=>Some(Self::$id),)* _=>None}}
 pub fn spec(self)-> &'static Spec { &ALL[self as usize] }
 }
 }
}
events! {
Click => ("click","E1","PointerEvent","element",Yes,Yes),
Auxclick => ("auxclick","E1","PointerEvent","element",Yes,Yes),
Contextmenu => ("contextmenu","E1","PointerEvent","element",Yes,Yes),
Pointerdown => ("pointerdown","E1","PointerEvent","element",Yes,Yes),
Pointermove => ("pointermove","E1","PointerEvent","element",Yes,Yes),
Pointerup => ("pointerup","E1","PointerEvent","element",Yes,Yes),
Pointerover => ("pointerover","E1","PointerEvent","element",Yes,Yes),
Pointerout => ("pointerout","E1","PointerEvent","element",Yes,Yes),
Pointercancel => ("pointercancel","E1","PointerEvent","element",Yes,No),
Gotpointercapture => ("gotpointercapture","E1","PointerEvent","element",Yes,No),
Lostpointercapture => ("lostpointercapture","E1","PointerEvent","element",Yes,No),
Pointerenter => ("pointerenter","E1","PointerEvent","element",No,No),
Pointerleave => ("pointerleave","E1","PointerEvent","element",No,No),
Dblclick => ("dblclick","E1","MouseEvent","element",Yes,Yes),
Mousedown => ("mousedown","E1","MouseEvent","element",Yes,Yes),
Mouseup => ("mouseup","E1","MouseEvent","element",Yes,Yes),
Mousemove => ("mousemove","E1","MouseEvent","element",Yes,Yes),
Mouseover => ("mouseover","E1","MouseEvent","element",Yes,Yes),
Mouseout => ("mouseout","E1","MouseEvent","element",Yes,Yes),
Mouseenter => ("mouseenter","E1","MouseEvent","element",No,No),
Mouseleave => ("mouseleave","E1","MouseEvent","element",No,No),
Wheel => ("wheel","E1","WheelEvent","element",Yes,Conditional),
Keydown => ("keydown","E1","KeyboardEvent","focus",Yes,Yes),
Keyup => ("keyup","E1","KeyboardEvent","focus",Yes,Yes),
Focus => ("focus","E1","FocusEvent","focus",No,No),
Blur => ("blur","E1","FocusEvent","focus",No,No),
Focusin => ("focusin","E1","FocusEvent","focus",Yes,No),
Focusout => ("focusout","E1","FocusEvent","focus",Yes,No),
Scroll => ("scroll","E1","Event","scroll",No,No),
Scrollend => ("scrollend","E1","Event","scroll",No,No),
Beforeinput => ("beforeinput","E2","InputEvent","editing",Yes,Conditional),
Input => ("input","E2","InputEvent|Event","editing",Yes,No),
Change => ("change","E2","Event","control",Yes,No),
Select => ("select","E2","Event","control",Yes,No),
Selectionchange => ("selectionchange","E2","Event","selection",Conditional,No),
Compositionstart => ("compositionstart","E2","CompositionEvent","editing",Yes,Yes),
Compositionupdate => ("compositionupdate","E2","CompositionEvent","editing",Yes,No),
Compositionend => ("compositionend","E2","CompositionEvent","editing",Yes,No),
Copy => ("copy","E2","ClipboardEvent","editing",Yes,Yes),
Cut => ("cut","E2","ClipboardEvent","editing",Yes,Yes),
Paste => ("paste","E2","ClipboardEvent","editing",Yes,Yes),
Submit => ("submit","E2","SubmitEvent","form",Yes,Yes),
Reset => ("reset","E2","Event","form",Yes,Yes),
Invalid => ("invalid","E2","Event","control",No,Yes),
Formdata => ("formdata","E2","FormDataEvent","form",Yes,No),
Beforetoggle => ("beforetoggle","E3","ToggleEvent","overlay",No,Conditional),
Toggle => ("toggle","E3","ToggleEvent","disclosure",No,No),
Cancel => ("cancel","E3","Event","dialog",No,Conditional),
Close => ("close","E3","Event","dialog",No,No),
Dragstart => ("dragstart","E3","DragEvent","drag-source",Yes,Yes),
Drag => ("drag","E3","DragEvent","drag-source",Yes,Yes),
Dragend => ("dragend","E3","DragEvent","drag-source",Yes,No),
Dragenter => ("dragenter","E3","DragEvent","drop-target",Yes,Yes),
Dragover => ("dragover","E3","DragEvent","drop-target",Yes,Yes),
Drop => ("drop","E3","DragEvent","drop-target",Yes,Yes),
Dragleave => ("dragleave","E3","DragEvent","drop-target",Yes,No),
Load => ("load","E4","Event","resource",No,No),
Error => ("error","E4","Event","resource",No,No),
Abort => ("abort","E4","Event","resource",No,No),
Resize => ("resize","E4","Event","window",No,No),
Transitionrun => ("transitionrun","E4","TransitionEvent","element",Yes,No),
Transitionstart => ("transitionstart","E4","TransitionEvent","element",Yes,No),
Transitionend => ("transitionend","E4","TransitionEvent","element",Yes,No),
Transitioncancel => ("transitioncancel","E4","TransitionEvent","element",Yes,No),
Animationstart => ("animationstart","E4","AnimationEvent","element",Yes,No),
Animationiteration => ("animationiteration","E4","AnimationEvent","element",Yes,No),
Animationend => ("animationend","E4","AnimationEvent","element",Yes,No),
Animationcancel => ("animationcancel","E4","AnimationEvent","element",Yes,No)
}
#[test]
fn registry() {
    assert_eq!(ALL.len(), 68);
    for s in ALL {
        assert!(std::ptr::eq(Kind::parse(s.name).unwrap().spec(), s));
    }
    for n in ["dragcancel", "viewport", "layout", "mousewheel", "Click"] {
        assert!(Kind::parse(n).is_none())
    }
}

impl Spec {
    /// Candidate delivery path. Field projection alone does not imply a producer.
    pub fn candidate_binding(&self) -> &'static str {
        match self.name {
            "copy" | "cut" | "paste" => "clipboard-preview=1",
            "selectionchange" | "select" => {
                "editor-commands; selection-events=1 for pointer and document"
            }
            "cancel" | "close" => "dialog popup-events=1",
            "dragstart" | "drag" | "dragend" => "drag-events=1",
            "formdata" => "ordered-string-snapshot",
            "beforetoggle" => "router-only",
            "toggle" => "details-anchored-popup",
            "click" => "native-click",
            "input" => "controlled-value",
            "change" => "checkbox-radio-editor-single-select",
            "load" | "error" => "img-request",
            "abort" => "router-only",
            "resize" => "window-size",
            _ if matches!(self.interface, "TransitionEvent" | "AnimationEvent") => "css-motion",
            _ if crate::event_binding::native_fields(self.name).is_some() => "projected",
            _ => "unverified",
        }
    }

    /// Typed payload constructors implemented by the synchronous core.
    pub fn core_payloads(&self) -> &'static [&'static str] {
        match self.interface {
            "Event" => &["Event"],
            "PointerEvent" => &["PointerEvent"],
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
            "PointerEvent" | "MouseEvent" | "KeyboardEvent" | "WheelEvent" | "DragEvent"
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
