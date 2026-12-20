# E0 event contract

Partial integration. projected lists compiler projections, modified-click requires modifiers, controlled-value covers controlled editors. Native routing requires revision 1 of raw-input, activation-preview, edit-preview and motion-events, unavailable in registry 0.2.3. Conditional flags depend on the producer.

| Name | Interface | Target | Bubbles | Cancelable | Stage | Candidate | Projected fields |
|---|---|---|---|---|---|---|---|
| click | PointerEvent | element | Yes | Yes | E1 | modified-click | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| auxclick | PointerEvent | element | Yes | Yes | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| contextmenu | PointerEvent | element | Yes | Yes | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointerdown | PointerEvent | element | Yes | Yes | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointermove | PointerEvent | element | Yes | Yes | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointerup | PointerEvent | element | Yes | Yes | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointerover | PointerEvent | element | Yes | Yes | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointerout | PointerEvent | element | Yes | Yes | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointercancel | PointerEvent | element | Yes | No | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| gotpointercapture | PointerEvent | element | Yes | No | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| lostpointercapture | PointerEvent | element | Yes | No | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointerenter | PointerEvent | element | No | No | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| pointerleave | PointerEvent | element | No | No | E1 | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure |
| dblclick | MouseEvent | element | Yes | Yes | E1 | unverified |  |
| mousedown | MouseEvent | element | Yes | Yes | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey |
| mouseup | MouseEvent | element | Yes | Yes | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey |
| mousemove | MouseEvent | element | Yes | Yes | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey |
| mouseover | MouseEvent | element | Yes | Yes | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey |
| mouseout | MouseEvent | element | Yes | Yes | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey |
| mouseenter | MouseEvent | element | No | No | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey |
| mouseleave | MouseEvent | element | No | No | E1 | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey |
| wheel | WheelEvent | element | Yes | Conditional | E1 | projected | clientX, clientY, deltaX, deltaY, deltaMode |
| keydown | KeyboardEvent | focus | Yes | Yes | E1 | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey |
| keyup | KeyboardEvent | focus | Yes | Yes | E1 | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey |
| focus | FocusEvent | focus | No | No | E1 | projected |  |
| blur | FocusEvent | focus | No | No | E1 | projected |  |
| focusin | FocusEvent | focus | Yes | No | E1 | projected |  |
| focusout | FocusEvent | focus | Yes | No | E1 | projected |  |
| scroll | Event | scroll | No | No | E1 | projected |  |
| scrollend | Event | scroll | No | No | E1 | projected |  |
| beforeinput | InputEvent | editing | Yes | Conditional | E2 | projected | inputType, isComposing |
| input | InputEvent or Event | editing | Yes | No | E2 | controlled-value | target.value |
| change | Event | control | Yes | No | E2 | unverified |  |
| select | Event | control | Yes | No | E2 | editor-commands; selection-events=1 for pointer and document |  |
| selectionchange | Event | selection | Conditional | No | E2 | editor-commands; selection-events=1 for pointer and document |  |
| compositionstart | CompositionEvent | editing | Yes | Yes | E2 | projected | data |
| compositionupdate | CompositionEvent | editing | Yes | No | E2 | projected | data |
| compositionend | CompositionEvent | editing | Yes | No | E2 | projected | data |
| copy | ClipboardEvent | editing | Yes | Yes | E2 | clipboard-preview=1 |  |
| cut | ClipboardEvent | editing | Yes | Yes | E2 | clipboard-preview=1 |  |
| paste | ClipboardEvent | editing | Yes | Yes | E2 | clipboard-preview=1 |  |
| submit | SubmitEvent | form | Yes | Yes | E2 | unverified |  |
| reset | Event | form | Yes | Yes | E2 | unverified |  |
| invalid | Event | control | No | Yes | E2 | unverified |  |
| formdata | FormDataEvent | form | Yes | No | E2 | unverified |  |
| beforetoggle | ToggleEvent | overlay | No | Conditional | E3 | unverified |  |
| toggle | ToggleEvent | disclosure | No | No | E3 | unverified |  |
| cancel | Event | dialog | No | Conditional | E3 | unverified |  |
| close | Event | dialog | No | No | E3 | unverified |  |
| dragstart | DragEvent | drag-source | Yes | Yes | E3 | unverified |  |
| drag | DragEvent | drag-source | Yes | Yes | E3 | unverified |  |
| dragend | DragEvent | drag-source | Yes | No | E3 | unverified |  |
| dragenter | DragEvent | drop-target | Yes | Yes | E3 | projected | clientX, clientY |
| dragover | DragEvent | drop-target | Yes | Yes | E3 | projected | clientX, clientY |
| drop | DragEvent | drop-target | Yes | Yes | E3 | projected | clientX, clientY |
| dragleave | DragEvent | drop-target | Yes | No | E3 | projected | clientX, clientY |
| load | Event | resource | No | No | E4 | unverified |  |
| error | Event | resource | No | No | E4 | unverified |  |
| abort | Event | resource | No | No | E4 | unverified |  |
| resize | UIEvent | window | No | No | E4 | unverified |  |
| transitionrun | TransitionEvent | element | Yes | No | E4 | projected | propertyName, elapsedTime, pseudoElement |
| transitionstart | TransitionEvent | element | Yes | No | E4 | projected | propertyName, elapsedTime, pseudoElement |
| transitionend | TransitionEvent | element | Yes | No | E4 | projected | propertyName, elapsedTime, pseudoElement |
| transitioncancel | TransitionEvent | element | Yes | No | E4 | projected | propertyName, elapsedTime, pseudoElement |
| animationstart | AnimationEvent | element | Yes | No | E4 | projected | animationName, elapsedTime, pseudoElement |
| animationiteration | AnimationEvent | element | Yes | No | E4 | projected | animationName, elapsedTime, pseudoElement |
| animationend | AnimationEvent | element | Yes | No | E4 | projected | animationName, elapsedTime, pseudoElement |
| animationcancel | AnimationEvent | element | Yes | No | E4 | projected | animationName, elapsedTime, pseudoElement |
