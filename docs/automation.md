# Ruvis scenario protocol v1

English · [中文版](automation.zh-CN.md) · [CLI](cli.md)

Run from the repository root with a current Ruvis development checkout with key routing, accessible values, focus rings, editor fonts, editor layout padding, hovered targets and anchored popups. Replace quickjs with v8 for the second engine. The [example](../crates/ruvue-backend-ruvis/examples/Automation.rv) exercises native input, component emissions and assertions in one preview process.

```sh
ruvue capabilities --backend ruvis --json
ruvue test crates/ruvue-backend-ruvis/examples/Automation.rv --backend ruvis --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/automation.json --json
```

```json
{
  "version": 1,
  "steps": [
    {"focus":"User name"},
    {"type":"Ada"},
    {"assertValue":{"label":"User name","value":"Ada"}},
    {"assertEvents":[{"name":"update:modelValue","args":["Ada"]}]},
    {"inspect":"Save"},
    {"tree":true}
  ]
}
```

Use `{"tree":true}` to inspect the current frame without sending input or advancing the clock. The step returns `width`, `height`, `scale` and the same `elements` array as the tree command. Filter the array by type, ID or bounds for unnamed elements and repeated labels. It reflects the rendered scene, so it omits boxes with `display:none`.

## Discovery and execution

Read `scenario.examples` from capabilities or context for a sample argument per action. Each step has one action. Supply a nonempty array or the versioned object above. A successful test returns version, steps and events. The first failing action stops execution with a nonzero exit status, previous results, the failed step, and an RV9401 diagnostic with a one-based step number. Syntax and startup errors can occur before a step exists.

## Input

- Use key for a full stroke, or keyDown and keyUp with the same string. Hold Shift, Control, Meta or Alt across steps. Tab and Shift+Tab traverse focus. Use focus with a control label and blur with true. Escape cancels composition or dismisses a native popup. Directional keys route to native handlers, scrolling, editors and open popups. An unbound arrow on a closed control can leave its value unchanged. Unbound Alt chords fail.
- Use click, hover, press and release with labels. Use pointerMove, pointerDown, pointerUp, clickAt and doubleClick with logical [x,y] coordinates. Drag accepts an array of points. Wheel takes at, deltaY and optional deltaX. Use advanceMs for simulated time between steps. Timers and height transitions share a cumulative preview clock. Advance to an intermediate time to assert a moving edge, or to the end before comparing final geometry.
- Use `{"setMotion":"reduce"}` or `{"setMotion":"no-preference"}` to change the motion preference in a running test. The action refreshes affected styles at the current virtual time. Use `advanceMs` separately to sample later frames.
- Type commits a string in one edit. Select accepts [start,end] in Unicode scalar positions from 0 through 10000, respecting grapheme boundaries. Control or Meta with A/C/X/V/Z/Y selects all, copies, cuts, pastes, undoes or redoes. Shift+Control+Z also redoes. Clipboard state is private to this scenario. Use clipboard to set it and assertClipboard to compare it.
- Send ime with one of `{"preedit":"ni"}`, `{"cancel":true}` or `{"commit":"你"}`. AssertComposition compares the complete displayed string while composing, or null when inactive. Real candidate placement and system clipboard integration require desktop tests.
- With `composition-focus-transfer`, explicitly focusing a different eligible control commits a regular editor's preedit. Observe compositionend, then change if the value changed, then blur. An eager text v-model also dispatches input after compositionend. Explicit cancellation, pointer defaults and Tab keep their own behavior.

## Observations

Use `{"assertDataAttribute":{"id":"editor","name":"data-state","value":"saved"}}`
to check a listener's effect on a mounted element without drawing a log.
The id must identify exactly one mounted element. Attribute names ignore
ASCII case. The string value must match exactly, including an empty string.
Use JSON `null` to require that the attribute is absent.

- Inspect a unique label with inspect. Read bounds, style, semantics, selection and text. Prefer explicit control labels. AssertFocused accepts a label or null. Use assertVisible, assertHidden and assertDisabled with labels.
- Use a label plus expected fields with assertBounds (x, y, width, height, optional logical tolerance), assertStyle (width, height, background, color, fontSize, fontWeight, borderRadius), assertSemantics (name, role, focused, focusVisible, disabled, hover, pressed, checked, expanded, hasPopup, controls, selected, value, valueMin, valueMax, valueNow), assertValue (value) and assertSelection (text, caret, composing, display). Only applicable fields are available. Default geometry tolerance is 0.51 physical pixels. Styles describe resolved visual and layout fields, not composited pixels.
- Use assertSemantics fields readOnly, placeholder and invalid, and assertStyle field placeholderColor. See the [field scenario](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/fields.json).
- Use `tree` or `assertSemantics` to inspect field associations. `elementId` is the template's `id`. The numeric `tree.id` identifies the mounted instance. A label exposes its declared `for` as `labelFor`. The fields `labelledBy` and `describedBy` list the mounted IDs from `aria-labelledby` and `aria-describedby` in reference order, separated by spaces with duplicates removed. An empty list produces `null`. The renderer recalculates `description` from the referenced text whenever targets change or unmount. A missing description is `null`.
- An editor uses the first nonempty name from `aria-labelledby`, `aria-label`, or associated labels. If the label and its control share a name, inspection selects the control. Other duplicate visible names remain ambiguous. Bare `required` on an input, a true `:required` binding or `aria-required="true"` sets the semantic flag `required`. Application code handles validation. See the [field association scenario](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/field-refs.json).
- AssertEvents compares the entire ordered sequence since startup or clearEvents:true. Use event names or objects with name and optional args, site, key and sequence. AssertEventCount takes name and count. These observations cover component emissions and model updates, including those without listeners. They do not count raw input actions or prove a particular listener ran. Check listener side effects separately. Sequence numbers continue after clearing. The test bridge fails on gaps exceeding its 256-record publication buffer.
- If a template contains a password input, the test runner hides argument values and row keys for the entire document, including ordinary sibling controls. A forwarded event retains its type. Use synthetic inputs because the scenario and application output can still contain literal values.
- Screenshot saves a PNG. AssertImage requires a baseline PNG of identical physical dimensions. Set tolerance (0–255 per channel) and maxDiffPixels (nonnegative), both zero by default. A pixel counts once if any channel exceeds tolerance. An optional fresh diff path receives magenta mismatches on black. Read diffPixels and maxDelta from the result or the failed step's comparison. Paths resolve against the working directory. Keep baseline creation separate from acceptance.
