# E0 event contract

Partial integration. projected lists compiler projections, native-click covers ordinary elements, native controls and explicit ARIA buttons. Independent focus and keyboard behavior on div requires element-behavior 1, controlled-value covers controlled editors. For focus and pointer boundary events, Rust projects `$event.relatedTarget.id` as an empty string if the node is absent or has no ID. In JS/TS methods, use `event.relatedTarget?.id` to distinguish a null target from an empty ID. For text controls change exposes target.value on commit. For checkboxes and radios, click, input and change expose target.checked, target.indeterminate and [target.value](../../tools/events/ChoiceValue.rv) via choiceFields. The default value is on and stays unchanged when unchecked. router-only verifies dispatch alone. On ordinary elements with popover, beforetoggle is cancelable only when opening. A state change queues toggle. The details element fires only toggle. Modal cancel and close require popup-events 1. Formdata handlers in templates receive ordered string snapshots. Native routing requires revision 1 of raw-input, activation-preview, edit-preview and motion-events, unavailable in registry 0.2.3. Conditional flags depend on the producer.

img-request delivers load or error for the current image. Replacing the source or unmounting discards stale results without synthesizing abort. window-size covers the window only. css-motion covers CSS animations and transitions on elements. Generated ::before and ::after boxes target the originating element. See the [delayed cancellation discrepancy](../../tools/events/README.md#generated-boxes).

Queued standard listener snapshots include `type`, `target.id`, `currentTarget.id`, `eventPhase`, `timeStamp`, `bubbles`, `cancelable`, `defaultPrevented`, `isTrusted`, `composed`, `composedPath()`.
Standalone synchronous template calls include `$event.preventDefault()`, `$event.stopPropagation()`, `$event.stopImmediatePropagation()`.
Currently isTrusted is false. For the Chrome submit difference see [composed flag observations](../../tools/events/README.md#composed-flag).

The Rust method reference `@click="record"` passes common event fields to `fn record(&mut self, e: EventSnapshot)`. An explicit call may use `record($event)` or combine the snapshot with scalar projections. Read the dispatch path with `e.target_id()`, `e.current_target_id()` and `e.composed_path()`. A snapshot cannot cancel a default action. Use `.prevent` or synchronous control statements for cancellation. See the [Rust example](../../tools/events/Snapshot.rv) and [TypeScript equivalent](../../tools/events/CommonTS.rv).

[Beforeinput](../../tools/events/BeforeValue.rv) projects the previous committed text as `target.value`. Input projects the resulting text. Password text stays private. Preventing a cancelable beforeinput suppresses the corresponding input. [Delegated listeners](../../tools/events/EditorParent.rv) on a container read a descendant control’s `target.value` in `@input.capture`, `@input` and `@change`. A checkbox value is its submission value. Its checked state is separate. Selects and checkboxes fire plain Events. Rust projects absent inputType and data as empty strings and isComposing as false in delegated input handlers. Text editors using `@input` with `v-model` or [controlled `:value`](../../tools/events/Controlled.rv) expose `target.value`, `inputType`, `isComposing` and `data`. Deletion projects `data` as an empty Rust string or JS/TS null. For controlled inputs the handler decides whether to update the source. Edits rejected by the handler revert without a change event on blur. After a [once listener](../../tools/events/ControlledOnce.rv) runs, subsequent edits stay in the editor and can trigger change on blur. With `v-model`, the model updates after target capture and before ordinary input listeners. The `.lazy` modifier waits for change. See [Rust](../../tools/events/ModelInput.rv), [TS](../../tools/events/ModelInputTS.rv) and the [reactive capture timing difference](../../tools/events/README.md#text-input-and-model-listeners).

| Name | Interface | Target | Bubbles | Cancelable | Composed | Stage | Candidate | Projected fields |
|---|---|---|---|---|---|---|---|---|
| click | PointerEvent | element | Yes | Yes | True | E1 | native-click | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| auxclick | PointerEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| contextmenu | PointerEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerdown | PointerEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointermove | PointerEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerup | PointerEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerover | PointerEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerout | PointerEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointercancel | PointerEvent | element | Yes | No | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| gotpointercapture | PointerEvent | element | Yes | No | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| lostpointercapture | PointerEvent | element | Yes | No | True | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerenter | PointerEvent | element | No | No | False | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerleave | PointerEvent | element | No | No | False | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| dblclick | MouseEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mousedown | MouseEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseup | MouseEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mousemove | MouseEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseover | MouseEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseout | MouseEvent | element | Yes | Yes | True | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseenter | MouseEvent | element | No | No | False | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseleave | MouseEvent | element | No | No | False | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| wheel | WheelEvent | element | Yes | Conditional | True | E1 | projected | clientX, clientY, deltaX, deltaY, deltaMode, deltaZ, shiftKey, ctrlKey, altKey, metaKey, x, y |
| keydown | KeyboardEvent | focus | Yes | Yes | True | E1 | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey |
| keyup | KeyboardEvent | focus | Yes | Yes | True | E1 | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey |
| focus | FocusEvent | focus | No | No | True | E1 | projected | relatedTarget.id |
| blur | FocusEvent | focus | No | No | True | E1 | projected | relatedTarget.id |
| focusin | FocusEvent | focus | Yes | No | True | E1 | projected | relatedTarget.id |
| focusout | FocusEvent | focus | Yes | No | True | E1 | projected | relatedTarget.id |
| scroll | Event | scroll | No | No | False | E1 | projected | target.scrollLeft, target.scrollTop, target.id, currentTarget.scrollLeft, currentTarget.scrollTop, currentTarget.id |
| scrollend | Event | scroll | No | No | False | E1 | projected | target.scrollLeft, target.scrollTop, target.id, currentTarget.scrollLeft, currentTarget.scrollTop, currentTarget.id |
| beforeinput | InputEvent | editing | Yes | Conditional | True | E2 | projected | target.value, inputType, isComposing, data |
| input | InputEvent or Event | editing | Yes | No | True | E2 | controlled-value | target.value |
| change | Event | control | Yes | No | False | E2 | checkbox-radio-editor-single-select | target.value |
| select | Event | control | Yes | No | False | E2 | editor-commands; selection-events=1 for pointer and document |  |
| selectionchange | Event | selection | Conditional | No | False | E2 | editor-commands; selection-events=1 for pointer and document |  |
| compositionstart | CompositionEvent | editing | Yes | Yes | True | E2 | projected | data |
| compositionupdate | CompositionEvent | editing | Yes | No | True | E2 | projected | data |
| compositionend | CompositionEvent | editing | Yes | No | True | E2 | projected | data |
| copy | ClipboardEvent | editing | Yes | Yes | True | E2 | clipboard-preview=1 |  |
| cut | ClipboardEvent | editing | Yes | Yes | True | E2 | clipboard-preview=1 |  |
| paste | ClipboardEvent | editing | Yes | Yes | True | E2 | clipboard-preview=1 |  |
| submit | SubmitEvent | form | Yes | Yes | False | E2 | projected | submitter.id |
| reset | Event | form | Yes | Yes | False | E2 | projected |  |
| invalid | Event | control | No | Yes | False | E2 | projected | target.id |
| formdata | FormDataEvent | form | Yes | No | False | E2 | ordered-string-snapshot | formData |
| beforetoggle | ToggleEvent | overlay | No | Conditional | False | E3 | html-popover | oldState, newState, source.id |
| toggle | ToggleEvent | disclosure | No | No | False | E3 | details-anchored-popup-and-html-popover | oldState, newState, source.id |
| cancel | Event | dialog | No | Conditional | False | E3 | dialog popup-events=1 |  |
| close | Event | dialog | No | No | False | E3 | dialog popup-events=1 |  |
| dragstart | DragEvent | drag-source | Yes | Yes | True | E3 | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| drag | DragEvent | drag-source | Yes | Yes | True | E3 | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragend | DragEvent | drag-source | Yes | No | True | E3 | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragenter | DragEvent | drop-target | Yes | Yes | True | E3 | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragover | DragEvent | drop-target | Yes | Yes | True | E3 | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| drop | DragEvent | drop-target | Yes | Yes | True | E3 | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragleave | DragEvent | drop-target | Yes | No | True | E3 | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| load | Event | resource | No | No | False | E4 | img-request | target.id |
| error | Event | resource | No | No | False | E4 | img-request | target.id |
| abort | Event | resource | No | No | False | E4 | router-only | target.id |
| resize | Event | window | No | No | False | E4 | window-size |  |
| transitionrun | TransitionEvent | element | Yes | No | False | E4 | css-motion | propertyName, elapsedTime, pseudoElement |
| transitionstart | TransitionEvent | element | Yes | No | False | E4 | css-motion | propertyName, elapsedTime, pseudoElement |
| transitionend | TransitionEvent | element | Yes | No | False | E4 | css-motion | propertyName, elapsedTime, pseudoElement |
| transitioncancel | TransitionEvent | element | Yes | No | False | E4 | css-motion | propertyName, elapsedTime, pseudoElement |
| animationstart | AnimationEvent | element | Yes | No | False | E4 | css-motion | animationName, elapsedTime, pseudoElement |
| animationiteration | AnimationEvent | element | Yes | No | False | E4 | css-motion | animationName, elapsedTime, pseudoElement |
| animationend | AnimationEvent | element | Yes | No | False | E4 | css-motion | animationName, elapsedTime, pseudoElement |
| animationcancel | AnimationEvent | element | Yes | No | False | E4 | css-motion | animationName, elapsedTime, pseudoElement |

## Event field types and units

These types describe the interface. See Projected fields above for template access. A deltaMode of 0, 1 or 2 selects CSS pixels, lines or pages respectively.

| Field | Type | Unit |
|---|---|---|
| CompositionEvent.data | string | — |
| altKey | boolean | — |
| animationName | string | — |
| bubbles | boolean | — |
| button | number | — |
| buttons | number | — |
| cancelable | boolean | — |
| clientX | number | CSS px |
| clientY | number | CSS px |
| clipboardData | DataTransfer or null | — |
| code | string | — |
| composed | boolean | — |
| ctrlKey | boolean | — |
| currentTarget | EventTarget or null | — |
| data | string or null | — |
| dataTransfer | DataTransfer or null | — |
| defaultPrevented | boolean | — |
| deltaMode | number | — |
| deltaX | number | deltaMode |
| deltaY | number | deltaMode |
| deltaZ | number | deltaMode |
| detail | number | — |
| elapsedTime | number | s |
| eventPhase | number | — |
| formData | FormData | — |
| height | number | CSS px |
| inputType | string | — |
| isComposing | boolean | — |
| isPrimary | boolean | — |
| isTrusted | boolean | — |
| key | string | — |
| location | number | — |
| metaKey | boolean | — |
| movementX | number | CSS px |
| movementY | number | CSS px |
| newState | string | — |
| offsetX | number | CSS px |
| offsetY | number | CSS px |
| oldState | string | — |
| pageX | number | CSS px |
| pageY | number | CSS px |
| pointerId | number | — |
| pointerType | string | — |
| pressure | number | — |
| propertyName | string | — |
| pseudoElement | string | — |
| relatedTarget | EventTarget or null | — |
| repeat | boolean | — |
| screenX | number | CSS px |
| screenY | number | CSS px |
| shiftKey | boolean | — |
| source | Element or null | — |
| submitter | HTMLElement or null | — |
| target | EventTarget or null | — |
| timeStamp | number | ms |
| type | string | — |
| width | number | CSS px |
| x | number | CSS px |
| y | number | CSS px |
