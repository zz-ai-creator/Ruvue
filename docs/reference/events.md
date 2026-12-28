# DOM events and component communication

On an HTML element, `@input="observe"` is shorthand for `v-on:input="observe"`. A method receives the event. In an explicit call, use `observe($event)` to pass the event or `save($event.target.value)` to pass just the value. Rust, JavaScript and TypeScript share the event names and propagation rules.

In the [text editing example](../../tools/events/BeforeValue.rv), beforeinput runs before the edit. Call `prevent_default()` in Rust or `preventDefault()` in script to cancel a cancelable default action. Stopping propagation is a separate operation. For text inputs, input reports a change to the text and change reports a commit. Use the table below to select the event interface.

A declared component event goes to the direct parent. Emitting it does not start a second DOM propagation. [Forwarding the original event](../../tools/events/LiveParent.rv) preserves its type and cancellation state. Use `v-model` or `v-model:checked` for two-way binding.

The Rust [collection example](../../tools/events/CollectionHost.rv) passes ordered pairs as `Vec<(String, String)>` and returns selected values as `Vec<String>`. Optional inputs distinguish omission from an empty list. [Forwarding an optional prop](../../tools/events/OptionalForward.rv) preserves explicit false. Collection arguments currently require Rust components on both sides.

Partial integration. projected lists compiler projections, native-click covers ordinary elements, native controls and explicit ARIA buttons. Independent focus and keyboard behavior on div requires element-behavior 1, controlled-value covers controlled editors. For focus and pointer boundary events, Rust projects `$event.relatedTarget.id` as an empty string if the node is absent or has no ID. In JS/TS methods, use `event.relatedTarget?.id` to distinguish a null target from an empty ID. For text controls change exposes target.value on commit. For checkboxes and radios, click, input and change expose target.checked, target.indeterminate and [target.value](../../tools/events/ChoiceValue.rv) via choiceFields. The default value is on and stays unchanged when unchecked. abort targets live subscribers of an aborted image load. On ordinary elements with popover, beforetoggle is cancelable only when opening. A state change queues toggle. The details element fires only toggle. Modal cancel and close require popup-events 1. Formdata handlers in templates receive ordered string snapshots. Native routing requires revision 1 of raw-input, activation-preview, edit-preview and motion-events, available in registry 0.2.6. Conditional flags depend on the producer.

A primary press on selectable text can cancel a new selection through selectstart. Touch events track touches, targetTouches and changedTouches by initial target. Ended and canceled contacts appear only in changedTouches. Coordinates use the host viewport without a separate screen origin. See [touch](../../tools/events/TouchTS.rv).

The window root emits fullscreenchange on a confirmed native state change and fullscreenerror on a rejected entry request. Both bubble and neither is cancelable. document.fullscreenElement returns the root in fullscreen and null otherwise. Only whole-window fullscreen is supported.

An image request delivers load on success, error on failure, or abort when its loader cancels the current transfer. Replacing the source or unmounting discards stale results without synthesizing abort. window-size covers the window only. css-motion covers CSS animations and transitions on elements. Generated ::before and ::after boxes target the originating element. See the [delayed cancellation discrepancy](../../tools/events/README.md#generated-boxes).

Synchronous standard listeners receive `type`, `target.id`, `currentTarget.id`, `eventPhase`, `timeStamp`, `bubbles`, `cancelable`, `defaultPrevented`, `isTrusted`, `composed`, `composedPath()`.
Standalone synchronous template calls include `$event.preventDefault()`, `$event.stopPropagation()`, `$event.stopImmediatePropagation()`.
Currently isTrusted is false. For the Chrome submit difference see [composed flag observations](../../tools/events/README.md#composed-flag).

Rust method listeners such as `@click="record"` call `fn record(&mut self, e: Event)` synchronously. Use `record($event)` for explicit calls. During dispatch read `e.target()`, `e.current_target()` and `e.composed_path()`. Non-passive listeners can call `e.prevent_default()` on cancelable events. See [Rust](../../tools/events/Snapshot.rv) and [component forwarding](../../tools/events/LiveParent.rv).

In a Rust listener, [CurrentClick](../../tools/events/CurrentClick.rv) finds one control through a sibling and through the parent’s children. [LookupClick](../../tools/events/LookupClick.rv) uses a single-argument `and_then` method projection and a borrowed literal index. Each click returns after cancellation or activation. If the compiler cannot trace the element to the current listener, read the outcome in a `tasks.click` callback.

Components can forward an active event synchronously. The [controlled component](../../tools/events/ControlledField.rv) uses `Emit::Change(event, value)`. The immediate subscriber receives the original event plus a separate value. The component notification does not bubble. JS and TS retain event identity across phases and clear the path after dispatch.

Scripts can dispatch events on elements, `document`, `document.defaultView`, media query lists and abort signals. Capture starts at the window and passes through the document to the element. Bubbling runs in reverse. The path for `load` ends at the document. Media query lists and abort signals dispatch at the target only. Dispatching `abort` manually leaves `signal.aborted` unchanged. Call `controller.abort()` to cancel an operation. See [script dispatch](../../tools/events/DispatchTS.rv) and [document and window](../../tools/events/LocalTargetsTS.rv). These examples cover script dispatch in one component scope. Global platform listeners across components remain unverified.

Method listeners support ordered form strings, plain-text clipboard operations and a protected drag store. Cancel the default action to replace copy or cut. Only dragstart can change the payload. Only dragstart and drop can read strings. Native file paths stay private. See [listener data](../../tools/events/LiveStores.rv) and [drag](../../tools/events/LiveDrag.rv). Script `addEventListener` and `removeEventListener` return `undefined`. Only `dispatchEvent` reports whether the event was canceled, returning false on cancellation. `WebElement.addEventListener` callbacks run during dispatch. A non-passive listener can prevent a cancelable default action. Rust `Subscription::drain` reads notifications after dispatch.

[Beforeinput](../../tools/events/BeforeValue.rv) projects the previous committed text as `target.value`. Input projects the resulting text. Password text stays private. Preventing a cancelable beforeinput suppresses the corresponding input. [Delegated listeners](../../tools/events/EditorParent.rv) on a container read a descendant control’s `target.value` in `@input.capture`, `@input` and `@change`. A checkbox value is its submission value. Its checked state is separate. Selects and checkboxes fire plain Events. Rust projects absent inputType and data as empty strings and isComposing as false in delegated input handlers. Text editors using `@input` with `v-model` or [controlled `:value`](../../tools/events/Controlled.rv) expose `target.value`, `inputType`, `isComposing` and `data`. Deletion projects `data` as an empty Rust string or JS/TS null. For controlled inputs the handler decides whether to update the source. Edits rejected by the handler revert without a change event on blur. After a [once listener](../../tools/events/ControlledOnce.rv) runs, subsequent edits stay in the editor and can trigger change on blur. With `v-model`, the model updates after target capture and before ordinary input listeners. The `.lazy` modifier waits for change. See [Rust](../../tools/events/ModelInput.rv), [TS](../../tools/events/ModelInputTS.rv) and the [reactive capture timing difference](../../tools/events/README.md#text-input-and-model-listeners).

| Name | Interface | Target | Bubbles | Cancelable | Composed | Requires | Candidate | Projected fields |
|---|---|---|---|---|---|---|---|---|
| click | PointerEvent | element | Yes | Yes | True | native-input | native-click | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| auxclick | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| contextmenu | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerdown | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointermove | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerup | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerover | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerout | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointercancel | PointerEvent | element | Yes | No | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| gotpointercapture | PointerEvent | element | Yes | No | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| lostpointercapture | PointerEvent | element | Yes | No | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerenter | PointerEvent | element | No | No | False | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerleave | PointerEvent | element | No | No | False | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| dblclick | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mousedown | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseup | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mousemove | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseover | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseout | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseenter | MouseEvent | element | No | No | False | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseleave | MouseEvent | element | No | No | False | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| wheel | WheelEvent | element | Yes | Conditional | True | native-input | projected | clientX, clientY, deltaX, deltaY, deltaMode, deltaZ, shiftKey, ctrlKey, altKey, metaKey, x, y |
| keydown | KeyboardEvent | focus | Yes | Yes | True | native-input | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey, location |
| keyup | KeyboardEvent | focus | Yes | Yes | True | native-input | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey, location |
| focus | FocusEvent | focus | No | No | True | native-input | projected | relatedTarget.id |
| blur | FocusEvent | focus | No | No | True | native-input | projected | relatedTarget.id |
| focusin | FocusEvent | focus | Yes | No | True | native-input | projected | relatedTarget.id |
| focusout | FocusEvent | focus | Yes | No | True | native-input | projected | relatedTarget.id |
| scroll | Event | scroll | No | No | False | native-input | projected | target.scrollLeft, target.scrollTop, target.id, currentTarget.scrollLeft, currentTarget.scrollTop, currentTarget.id |
| scrollend | Event | scroll | No | No | False | native-input | projected | target.scrollLeft, target.scrollTop, target.id, currentTarget.scrollLeft, currentTarget.scrollTop, currentTarget.id |
| beforeinput | InputEvent | editing | Yes | Conditional | True | editing-form | projected | target.value, inputType, isComposing, data |
| input | InputEvent or Event | editing | Yes | No | True | editing-form | controlled-value | target.value |
| change | Event | control | Yes | No | False | editing-form | checkbox-radio-editor-single-select | target.value |
| select | Event | control | Yes | No | False | editing-form | editor-commands; selection-events=1 for pointer and document |  |
| selectionchange | Event | selection | Conditional | No | False | editing-form | editor-commands; selection-events=1 for pointer and document |  |
| compositionstart | CompositionEvent | editing | Yes | Yes | True | editing-form | projected | data |
| compositionupdate | CompositionEvent | editing | Yes | No | True | editing-form | projected | data |
| compositionend | CompositionEvent | editing | Yes | No | True | editing-form | projected | data |
| copy | ClipboardEvent | editing | Yes | Yes | True | editing-form | clipboard-preview=1 |  |
| cut | ClipboardEvent | editing | Yes | Yes | True | editing-form | clipboard-preview=1 |  |
| paste | ClipboardEvent | editing | Yes | Yes | True | editing-form | clipboard-preview=1 |  |
| submit | SubmitEvent | form | Yes | Yes | False | editing-form | projected | submitter.id |
| reset | Event | form | Yes | Yes | False | editing-form | projected |  |
| invalid | Event | control | No | Yes | False | editing-form | projected | target.id |
| formdata | FormDataEvent | form | Yes | No | False | editing-form | ordered-mutable-strings | formData |
| beforetoggle | ToggleEvent | overlay | No | Conditional | False | activation | html-popover | oldState, newState, source.id |
| toggle | ToggleEvent | disclosure | No | No | False | activation | details-anchored-popup-and-html-popover | oldState, newState, source.id |
| cancel | Event | dialog | No | Conditional | False | activation | dialog popup-events=1 |  |
| close | Event | dialog | No | No | False | activation | dialog popup-events=1 |  |
| dragstart | DragEvent | drag-source | Yes | Yes | True | activation | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| drag | DragEvent | drag-source | Yes | Yes | True | activation | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragend | DragEvent | drag-source | Yes | No | True | activation | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragenter | DragEvent | drop-target | Yes | Yes | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragover | DragEvent | drop-target | Yes | Yes | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| drop | DragEvent | drop-target | Yes | Yes | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragleave | DragEvent | drop-target | Yes | No | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| load | Event | resource | No | No | False | render-resource | img-request | target.id |
| error | Event | resource | No | No | False | render-resource | img-request | target.id |
| abort | Event | resource | No | No | False | render-resource | img-request-cancellation | target.id |
| resize | Event | window | No | No | False | render-resource | window-size |  |
| transitionrun | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| transitionstart | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| transitionend | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| transitioncancel | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| animationstart | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| animationiteration | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| animationend | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| animationcancel | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| search | Event | editing | Yes | No | False | editing-form | search-box=1; search-clear=1 for Escape | target.value |
| selectstart | Event | selection | Yes | Yes | False | editing-form | selectable-text-preview |  |
| touchstart | TouchEvent | element | Yes | Conditional | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| touchmove | TouchEvent | element | Yes | Conditional | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| touchend | TouchEvent | element | Yes | Yes | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| touchcancel | TouchEvent | element | Yes | No | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| fullscreenchange | Event | window | Yes | No | True | render-resource | window-fullscreen |  |
| fullscreenerror | Event | window | Yes | No | True | render-resource | window-fullscreen |  |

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
| changedTouches | TouchList | — |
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
| targetTouches | TouchList | — |
| timeStamp | number | ms |
| touches | TouchList | — |
| type | string | — |
| width | number | CSS px |
| x | number | CSS px |
| y | number | CSS px |
