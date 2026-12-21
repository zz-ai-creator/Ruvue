use super::*;
use ruvue_backend_ruvis::Program;
use sha2::{Digest, Sha256};
use std::fmt::Write;

const COMMANDS: &[&str] = &[
    "new",
    "context",
    "editor",
    "capabilities",
    "api",
    "list",
    "inspect",
    "themes",
    "ir",
    "check",
    "emit",
    "prepare",
    "build",
    "run",
    "preview",
    "tree",
    "render",
    "test",
];
pub(super) use crate::elements::TAGS;

fn view_format(header: &[u8]) -> Result<String> {
    match header.get(..8) {
        Some([b'R', b'V', b'U', b'I', v @ 5, 0, 0, 0]) => Ok(format!("rvui-binary-v{v}")),
        _ => Err("Expected RVUI v5. Rebuild with ruvue prepare".into()),
    }
}
pub(super) fn capabilities() -> Value {
    let protocol: Value =
        serde_json::from_str(include_str!("ruvis_protocol.json")).expect("valid protocol");
    let actions = protocol["examples"]
        .as_object()
        .unwrap()
        .keys()
        .collect::<Vec<_>>();

    let renderers: &[&str] = if cfg!(windows) {
        &["software", "gles"]
    } else {
        &["software"]
    };
    let mut rust_view = json!({
        "lang": "rust",
        "lifecycle":{"hooks":["mounted","props_changed","unmounted"],"mountOrder":"childrenFirst","commitLimit":64},
        "state": ["alias", "struct", "enum"],
        "scalars": ["i32", "bool", "String", "f32", "f64"],
        "componentContracts":{"version":1,"optionalInputs":"Option<T>","finiteFloats":true,"names":"lowerCamelCase","templateAliases":["kebab-case","lowerCamelCase"]},
        "directives": ["v-if", "v-else-if", "v-else", "v-show", "v-text", "v-bind", "v-on", "v-model", "v-for", "v-slot"],
        "viewDocument": true,
        "model": true,
        "controlledModels": {
            "bindings": ["v-model", "v-model:name", ":model-value + @update:modelValue", ":name + @update:name"],
            "actions": ["Emit", "Vec<Emit>"],
            "values": ["String", "bool", "i32", "f32", "f64"],
            "seedOnly":true,
            "directBindingObserver":"afterWrite",
            "editorHistory": "reconcile",
        },
        "loop": true,
        "eventArguments": true,
        "dragSource":{"attribute":"draggable","binding":":draggable","auto":["a[href]","img[src]"],"events":["dragstart","drag","dragend"],"requires":"drag-events 1","multiFormat":"drag-effects 1","forwardedSourceModifiers":"drag-source-modifiers 1","operations":["copy","move","link","none"],"inlineWrites":["setData","clearData","effectAllowed","dropEffect"],"writes":"literal operands during dispatch","queuedRead":"DataTransfer snapshot, no native paths"},
        "graphics":{"canvas":"CanvasSource","drawing":"DrawingSource","canvas2d":2,"drawingApi":2,"pathSubmission":1,"drawingHit":"Action::Pick"},
        "tasks": {"parameter":"&mut Tasks<State>", "methods":["debounce","throttle","after","every","ordered","latest","cancel","pending","on_notify","after_frame"],"checkpoint":"awaitTasks"},
        "watch": true,
        "uiCheck":{"command":"check --ui --json","compare":"--expect-host","field":"hostFingerprint","nativeChecked":false},
        "scriptWatch":{"entry":["ts","js"],"engines":["quickjs","v8"],"optIn":"--watch","scriptState":"remount"},
        "mixedWatch":{"languages":["ts","js"],"engines":["quickjs","v8"],"preserveRustState":true,"changedScriptState":"remount","requiresStableNativeHost":true},
        "components": ["Props", "Models", "Emit", "slot"],
        "scriptAdapter": {
            "engines": ["quickjs", "v8"],
            "languages": ["ts", "js"],
            "pureRustRequiresVm": false,
            "directions": ["rustToScript", "scriptToRust"],
            "componentRefs": "scalarSnapshots",
            "scriptRefCollections": false,
            "nativeExports": true,
            "synchronousActions": ["directEmit", "declaredAlias", "modelWrite", "localHelper"],
            "mixedPrepare": true,
        },
        "listSources": ["Vec<scalar>", "Vec<record>", "row.vector", "i32 range"],
        "nestedLoops": true,
        "loopSeparators": ["in", "of"],
        "stableKeysRequired": true,
        "rangeRowLimit": 65536,
        "fragments": ["v-if", "v-else-if", "v-else", "v-for"],
        "slotPresence": true,
        "bindingShorthand": true,
        "staticObjectBindings": ["v-bind", "v-on"],
        "templateLiterals": true,
        "componentRoot": {
            "class": true,
            "style": true,
            "attributes": ["id", "lang", "dir", "role", "tabindex", "for", "accessible-label", "aria-*", "disabled", "readonly", "required", "placeholder"],
            "listeners": ["click", "focus", "blur", "pointerenter", "pointerleave", "keydown.*", "keyup.*"],
            "declaredPropsAndEventsFirst": true,
            "duplicateRootListeners": false,
            "vShow": true,
        },
        "radio": {
            "literal": "String",
            "binding": ["String", "i32"],
            "groupBy": "model owner",
        },
        "classBindings": {
            "scopedStringTokens": true,
            "localConditionLimit": 8,
            "forms": ["string", "object", "array", "conditional"],
        },
        "limits": {
            "componentRefs": true,
            "automaticUpdateEvents": true,
            "modelModifiers": {"lazy":["text","search","url","tel","email","textarea"]},
            "dynamicSlotNames": false,
            "slotProps": false,
            "crossPackageRust": true,
            "mixedScripts": true,
        },
        "viewEdits": {
            "requiresSameBuildConfiguration": true,
            "requiresRegisteredBehavior": true,
            "rustCompilation": false,
            "linking": false,
        },
    });
    rust_view["externalRows"] =
        json!({"macro":"view_columns!","readOnly":true,"aliases":true,"types":"scalar"});
    rust_view["check"] = json!({"strict":"--strict","warningCodes":["RV9101","RV9102"],"modes":["full","fast","ui","mount","scenario"]});
    rust_view["release"] = json!({"viewFormat":"rvui-binary-v5","debugView":"emit --json","native":"static","dynamic":"--dynamic-view","console":"--console","size":"--size","staticCrt":"--static-crt"});
    rust_view["release"]["viewFormats"] = json!(["rvui-binary-v5"]);
    let mut capabilities = json!({"backend":"ruvis","contract":1,"developmentHost":{"irVersion":Program::DEVELOPMENT_IR_VERSION,"selection":["auto","required","off"]},"desktopRenderers":renderers,"networkImages":{"default":false,"flag":"--network-images","schemes":["http","https"],"maxBytes":33554432},"texturePresentation":{"protocol":1,"optional":true,"d3d11":cfg!(windows),"requiresRenderer":"gles","offlinePixels":false},"commands":COMMANDS,"starter":{"defaultLanguage":"rust","languages":{"rust":["native"],"ts":["quickjs","v8"],"js":["quickjs","v8"]}},"elements":TAGS,"elementContracts":elements::contracts(),"engines":["native","quickjs","v8"],"rustView":rust_view,"cssLite":{"parser":"cssparser","selectorLists":true,"selectors":["element","class","compound","descendant",":root"],"stylesheets":{"blocks":["global","scoped"],"multiple":true,"src":true,"imports":["relative","package"],"exports":"package.metadata.ruvue.styles","priority":["specificity","source-order","inline"],"important":true,"layers":true,"scopeEscapes":[":deep()",":global()"]},"bindings":{"class":["string","object","array"],"style":["literal","string","object","array","null"]},"pseudoClasses":["hover","active","focus","focus-visible","focus-within","disabled"],"media":["min-width","max-width","prefers-reduced-motion"],"animations":["translateX(%)","opacity"],"units":["px","%","rem","vw","vh"],"transitions":["color","background-color","opacity","transform","height","width"]},"actions":actions,"scenario":protocol,"themes":["system","light","dark"],"motion":["system","reduce","no-preference"],"advanceMs":{"commands":["tree","render"],"max":3600000},"resolution":{"prefixes":["./","../","@/","@assets/"],"component":[".rv",".vue",".ruvue"],"script":[".ts",".js"],"native":[".rs"],"style":[".css"],"image":[".png",".jpg",".jpeg",".webp",".svg"],"public":["exports","components","modules","scripts","styles","images"],"aliases":"package.metadata.ruvue.alias"},"modules":{"ruvue/bridge":["on"],"ruvue/timers":["setInterval","clearInterval","setTimeout","clearTimeout"]},"components":["defineProps","withDefaults","defineModel","defineEmits","defineExpose","slot","$slots","onUnmounted","useTemplateRef","useId","provide","inject"],"directives":["v-bind","v-on","v-model","v-if","v-for","v-show"],"accessibility":["aria-label","accessible-label","role","aria-modal","aria-pressed","aria-expanded","aria-selected","aria-checked","aria-controls","aria-haspopup","aria-disabled","aria-valuetext","aria-invalid","id","for","required","aria-required","aria-labelledby","aria-describedby","aria-orientation","aria-valuemin","aria-valuemax","aria-valuenow","tabindex"],"keyboard":{"events":["keydown","keyup"],"modifiers":["prevent"],"keys":["arrow-down","arrow-up","arrow-left","arrow-right","escape","home","end","page-down","page-up","enter","space","tab","backspace","delete"]},"dynamicStyles":{"keys":["camelCase","kebab-case"],"arrays":true,"paint":["color","background","background-color"],"lengthUnits":["px","%"],"numericLength":"logical-px"}});
    capabilities["cssLite"]["documentCascade"] = json!({
        "order":["html", "body", "window"], "remRoot":"html", "independentLayout":true
    });
    capabilities["cssLite"]["fixedLengths"] = json!(["px", "in", "cm", "mm", "q", "pt", "pc"]);
    capabilities["cssLite"]["angles"] = json!(["deg", "grad", "rad", "turn"]);
    capabilities["cssLite"]["staticMath"] = json!(ruvue_backend_ruvis::STATIC_MATH_FUNCTIONS);
    capabilities["cssLite"]["layoutShorthands"] = json!([
        "place-items",
        "place-content",
        "place-self",
        "flex-flow",
        "gap"
    ]);
    capabilities["cssLite"]["gridGapAliases"] =
        json!(["grid-gap", "grid-row-gap", "grid-column-gap"]);
    capabilities["cssLite"]["individualTransforms"] =
        json!({"order":["translate","rotate","scale","transform"],"dimensions":2,"shear":false});
    capabilities["cssLite"]["interaction"] = json!({
        "cursor":["auto","default","pointer","text","grab","grabbing","crosshair","move","col-resize","row-resize","ew-resize","ns-resize","not-allowed","no-drop","none"],
        "userSelect":{"target":"scene-text","values":["auto","text","none"]},
        "overscrollBehavior":{"scope":"wheel-chain-both-axes","values":["auto","contain","none"]},
        "appearance":["button","checkbox","radio","progress","select-indicator"]
    });
    capabilities["cssLite"]["fontRelativeLengths"] = json!(["em", "rem"]);
    capabilities["cssLite"]["displayContents"] = json!({
        "scope":"fixed display on non-root containers",
        "verified":["nested flex children","grid children","inheritance","source selectors","v-show"],
        "limitations":["no dynamic switching between contents and a box","no replaced controls","no inline formatting context"]
    });
    capabilities["cssLite"]["detailsContent"] = json!({
        "selector":"details::details-content",
        "layout":"generated box for body children after summary",
        "selectors":"source tree",
        "verifiedInheritance":["font-size","color","custom properties"],
        "limitations":["no discrete collapse transition","no dynamic display:contents switching","inactive rules can retain an unstyled box"]
    });
    capabilities["cssLite"]["startingStyle"] = json!({
        "syntax":["top-level","nested"],"entry":["mount","own or ancestor display:none to visible"],
        "registry":["opacity","scale","rotate","translate","transform"],
        "legacy":["opacity","independent scale, rotate and absolute translate with common timing"],
        "tracks":["opacity","scale","rotate","translate","transform"],
        "limitations":["hosts without motion-tracks 1 require zero delay and no combined transform list","no discrete display transitions"]
    });
    capabilities["cssLite"]["fontShorthand"] = json!({
        "prefix":["normal","italic","small-caps","bold","integer weight 1-1000"],
        "size":"positive supported length or percentage",
        "lineHeight":"normal, positive number, length or percentage",
        "family":"quoted names or identifier lists",
        "limitations":["system font keywords","relative weights","font stretch"]
    });
    capabilities["cssLite"]["fontPercentages"] = json!(["font-size", "line-height"]);
    capabilities["cssLite"]["logicalSelectorAtoms"] = json!([
        "type",
        "class",
        "static-attribute",
        ":root",
        "universal",
        "compound"
    ]);
    capabilities["cssLite"]["staticAttributes"] = json!({"operators":["=","~=","|=","^=","$=","*="],"flags":["i","s"],"values":"ASCII word, hyphen, underscore or empty"});
    capabilities["cssLite"]["selectorFunctions"] =
        json!({"compound":[":is",":where",":not"],"depth":16});
    capabilities["cssLite"]["liveRelations"] = json!({
        "operators":[":checked",":has(compound)",":has(> compound)","+", "~"],
        "sources":["type","class","static-attribute","input:checked"],
        "maxPredicates":10,"projectedRows":true
    });
    capabilities["cssLite"]["elementPredicates"] = json!({
        "editors":[":read-only",":read-write","[readonly]"],
        "dialogs":[":modal",":open",":popover-open"],
        "controls":[":enabled"],"links":[":any-link"],"language":"inherited literal :lang with subtag prefix"
    });
    capabilities["cssLite"]["popover"] = json!({
        "status":"partial","modes":["auto","hint","manual"],"emptyMode":"auto",
        "invoker":"button[popovertarget]","actions":["toggle","show","hide"],
        "state":":popover-open","scope":"literal attributes on independent div, text and button layout boxes",
        "lightDismiss":["auto","hint"],"events":["beforetoggle","toggle"],
        "cancelable":"opening beforetoggle only",
        "requiresStandardInput":["auto","hint","beforetoggle","toggle"],
        "standardInput":["raw-input","edit-preview","activation-preview","motion-events"],
        "focusClearRequires":"element-blur=1",
        "limitations":["one literal ID in the same view","viewport projection","no modal behavior"]
    });
    capabilities["cssLite"]["atomicLines"] = json!({
        "children":["inline-block","inline-flex","inline-grid"],
        "scope":"homogeneous in-flow children of blocks","parentFontStrut":false,"autoMargins":"zero","flexSizing":false
    });
    capabilities["cssLite"]["textBackground"] = json!({
        "renderer":"software","target":"rectangular clipped text boxes",
        "values":"solid colors including alpha","inlineRuns":false,"visibleOverflow":false
    });
    capabilities["cssLite"]["boxAlignment"] = json!({
        "families":["align","justify","place"],"axes":["items","self","content"],
        "positionModifiers":["safe","unsafe"],"independentAxes":true,
        "keywords":["initial","inherit","unset"],"featureQueries":true,
        "limits":["no legacy alignment","no first or last baseline pair","no left or right positions"]
    });
    capabilities["cssLite"]["spacingKeywords"] = json!({
        "families":["margin","padding","inset","gap"],"logicalAliases":true,
        "values":["initial","inherit","unset"],
        "scope":"supported physical and logical edges, row and column gaps on panels"
    });
    capabilities["cssLite"]["dimensionKeywords"] = json!({
        "properties":["width","height","min-width","min-height","max-width","max-height"],
        "logicalAliases":true,"values":["initial","inherit","unset"],
        "scope":"non-root boxes with supported size declarations"
    });
    capabilities["cssLite"]["intrinsicSizes"] = json!({
        "widthAndFlexBasis":["min-content","max-content","fit-content","fit-content(px or %)","stretch"],
        "height":"stretch or intrinsic on flex and grid items",
        "gridTracks":["min-content","max-content","fit-content(px or %)"],
        "minMaxBounds":false
    });
    capabilities["cssLite"]["pseudoClassAliases"] = json!({":-moz-focusring":":focus-visible",":-moz-placeholder":":placeholder-shown",":-ms-input-placeholder":":placeholder-shown"});
    capabilities["cssLite"]["selectIndicator"] = json!({
        "selectors":["::picker-icon","::-ms-expand"],
        "display":["none","block","inline","initial","unset"],
        "limits":["single select indicator visibility only","appearance:none suppresses the indicator","no picker panel styling"]
    });
    capabilities["cssLite"]["pointerEvents"] = json!({
        "requires":"pointer-events=1","values":["auto","none","initial","inherit","unset"],
        "inherited":true,"keyboardFocusUnaffected":true
    });
    capabilities["cssLite"]["scrollbarParts"] = json!({
        "selector":"::-webkit-scrollbar",
        "display":["none","block","initial","unset"],
        "limits":["only suppress or restore host overlay bars on scrollable panels","no track or thumb styling"]
    });
    capabilities["cssLite"]["progressParts"] = json!({
        "track":"::-webkit-progress-bar","value":["::-webkit-progress-value","::-moz-progress-bar","::-ms-fill"],
        "appearance":"none","range":"HTML value/max, including bindings",
        "limits":["horizontal","no indeterminate fill animation","no inline-size transition"]
    });
    capabilities["cssLite"]["gridKeywords"] = json!({
        "values":["initial","inherit","unset"],
        "families":["grid","grid-template","grid-auto-*","grid-area","grid-row","grid-column"],
        "placement":"explicit lines, including equal and reversed lines, remain separate from spans",
        "namedLinesAndAreas":["shared","compiled","rust-view","static-rust"]
    });
    capabilities["cssLite"]["gridShorthands"] = json!({
        "grid-template":"explicit rows / columns","grid":"explicit or one auto-flow axis"
    });
    capabilities["cssLite"]["conditions"] = json!({
        "orientation":["portrait","landscape"],
        "viewportRanges":{"features":["width","height","aspect-ratio","resolution"],"resolutionUnits":["dpi","dpcm","dppx","x"],"maxBreakpointsPerAxis":32,"maxCombinedBands":512},
        "width":{"fractional":true,"chained":true,"operators":["<","<=","=",">=",">"],"screen":true,"and":true,"nested":true,"maxBreakpoints":32},
        "supports":{"operators":["not","and","or"],"partial":true,"families":["gap","margin","padding","inset","color","background-color","appearance","display","overflow","box-sizing","flex-direction","flex-wrap","flex-flow","font","font-variant","text-wrap","text-wrap-mode"]}
    });
    capabilities["cssLite"]["cascade"] = json!({"rollback":["revert","revert-layer"],"exactProperty":true,"emptyCustomProperties":true});
    capabilities["cssLite"]["textTransform"] =
        json!(["none", "uppercase", "lowercase", "capitalize"]);
    capabilities["cssLite"]["itemBlockification"] =
        json!(["inline-block", "inline-grid", "inline-flex"]);
    capabilities["cssLite"]["edgeBorders"] = json!({
        "edges":["top","right","bottom","left","block","inline","block-start","block-end","inline-start","inline-end"],
        "style":["solid","none","hidden"],"parts":["width","style","color"],"writingMode":"horizontal-tb"
    });
    capabilities["cssLite"]["softwareComposite"] = json!({
        "tag":"div", "clipped":true,"maxGradientImages":15,"emptyImageSlots":true,"finalBackgroundColor":true,"doublePositionStops":"strictly increasing","gradientImages":["axis-aligned linear","corner keyword linear","radial","square conic"],"singleAlphaMask":["axis-aligned linear","corner keyword linear","radial","square conic"],"maxFilters":16, "maxBlurPx":128,
        "filter":["blur","brightness","contrast","invert","opacity","saturate","grayscale","sepia","hue-rotate","drop-shadow"],
        "backdropFilter":["blur"], "mixBlendMode":"normal through luminosity"
    });
    capabilities["cssLite"]["textWrapMode"] = json!(["wrap", "nowrap"]);
    capabilities["cssLite"]["logicalOverflow"] = json!({"inline":"x","block":"y"});
    capabilities["cssLite"]["outline"] = json!({"styles":["none","solid","auto (native focus)"],"width":["px","thin","medium","thick"],"defaultColor":"currentColor","textBox":true,"shorthandOrder":"any solid components"});
    capabilities["cssLite"]["mediaLogic"] =
        json!({"operators":["not","and","or"],"nested":true,"maxBranches":128,"maxDepth":32});
    capabilities["cssLite"]["outlineOffset"] = json!("signed-px");
    capabilities["cssLite"]["sceneTypography"] = json!([
        "letter-spacing",
        "font-feature-settings",
        "font-variation-settings",
        "font-kerning",
        "font-variant",
        "font-variant-alternates",
        "font-variant-east-asian",
        "font-variant-numeric",
        "font-variant-ligatures",
        "font-variant-caps"
    ]);
    let motion = json!([
        "opacity",
        "translate",
        "rotate",
        "scale",
        "transform",
        "transform-origin",
        "color",
        "background-color",
        "background-image",
        "border-color",
        "box-shadow",
        "border-radius",
        "width",
        "height",
        "left",
        "right",
        "top",
        "bottom",
        "margin",
        "padding",
        "column-gap",
        "row-gap",
        "d",
        "offset-distance"
    ]);
    capabilities["cssLite"]["animations"] = motion.clone();
    capabilities["cssLite"]["transitions"] = motion;
    capabilities["cssLite"]["motionTracks"] = json!({"revision":1,"requires":"Ruvis motion-tracks 1","registryDefault":true,"keyframes":"per-property","clock":"nanoseconds","multiple":true,"playState":true});
    capabilities["modules"]["ruvue/host"] = json!(ruvue_compiler::HOST_EXPORTS);
    capabilities["modules"]["ruvue/timers"] = json!([
        "setInterval",
        "clearInterval",
        "setTimeout",
        "clearTimeout",
        "debounce",
        "throttle",
        "watchHost",
        "cancel"
    ]);
    capabilities["scriptHost"] = json!({
        "revision":10,"rust":"Tasks::host","rendererVersion":"0.2.3",
        "document":{
            "level":"partial","source":"UI thread Live / Scene","aliases":false,
            "queries":["getElementById","querySelector","querySelectorAll","activeElement","defaultView","hasFocus","hidden","visibilityState"],
            "window":{"properties":["innerWidth","innerHeight","devicePixelRatio","performance.timeOrigin"],"events":["resize","focus","blur"],"documentEvents":["visibilitychange"],"mediaEvents":["change"],"methods":["performance.now","performance.mark","performance.measure","performance.clearMarks","performance.clearMeasures","performance.getEntries","performance.getEntriesByName","performance.getEntriesByType","requestAnimationFrame","cancelAnimationFrame","matchMedia"],"frames":"Scene before layout, asynchronous worker delivery, 256 pending","media":"single width/height in px, orientation, prefers-color-scheme, prefers-reduced-motion; change on presented transitions"},
            "elementQueries":["querySelector","querySelectorAll","matches","closest","parentElement","isConnected","children","childElementCount","firstElementChild","lastElementChild","previousElementSibling","nextElementSibling","ownerDocument","isSameNode","contains","nodeType","localName","tagName","nodeName","getAttribute","hasAttribute"],
            "properties":["scrollTop","scrollLeft","readOnly","selectionStart","selectionEnd","selectedText","id","className","disabled","placeholder","value","textLength","selectionDirection","offsetWidth","offsetHeight","checked","indeterminate","required"],
            "selectors":"ASCII tag, *, #id, .class, [id], space, >, comma. 4096 UTF-8 bytes max",
            "selectorError":"Rust UnsupportedSelector / JS RangeError RUVUE-DOM-0012",
            "geometry":{"getBoundingClientRect":"logical viewport, pre-transform, nullable"},
            "style":["classList","getComputedStyle"],
            "timers":{"rust":["Tasks::after","Tasks::every","Tasks::cancel","Tasks::after_frame","Tasks::on_web_ready"],"jsTs":"ruvue/timers"},
            "compatibility":{"query":"partial","eventTarget":"partial","layout":"native","style":"native","animation":"partial","observer":"partial"},
            "animate":"2-128 equally spaced linear opacity keyframes, unsigned duration ms, active currentTime/playState/pause/play/cancel",
            "attributes":["id","class","placeholder"],
            "cancellation":{"AbortController":"listener group","AbortSignal":[],"rust":"Subscription drop or remove_event_listener"},
            "observers":{"PerformanceObserver":format!("mark and measure, supportedEntryTypes, JSON mark detail up to {} bytes, 512 pending",ruvue_compiler::web::WebChanges::MAX_DETAIL),"ResizeObserver":"presented border box","IntersectionObserver":"rectangular clip, takeRecords, time, rootBounds, inward rootMargin in px or %, up to 128 thresholds","delivery":"coalesced worker"},
            "canvas":{"api":"getContext(2d)","state":["textAlign","textBaseline","font","globalAlpha","strokeStyle","lineWidth","fillStyle","lineDashOffset","lineCap","lineJoin","globalCompositeOperation","imageSmoothingEnabled","miterLimit","shadowBlur","shadowOffsetX","shadowOffsetY","shadowColor"],"methods":["createLinearGradient","createRadialGradient","createConicGradient","save","restore","beginPath","closePath","fill","stroke","clip","fillRect","strokeRect","clearRect","rect","moveTo","lineTo","translate","scale","rotate","arc","quadraticCurveTo","bezierCurveTo","reset","resetTransform","setTransform","transform","setLineDash","arcTo","ellipse","roundRect","getLineDash","getTransform","measureText","isPointInPath","isPointInStroke","getImageData","createImageData","putImageData","drawImage","fillText","strokeText"],"maxPixels":ruvue_compiler::web::WebChanges::MAX_PIXELS,"maxDash":ruvue_compiler::web::WebChanges::MAX_DASH,"scope":"initial logical size, exclusive, straight RGBA8, mounted 2D drawImage source, 2D DOMMatrix"},
            "canvasExport":["toDataURL","toBlob"],"commands":["setPointerCapture","hasPointerCapture","releasePointerCapture","focus","scrollTo","scrollBy","scrollIntoView","setSelectionRange","select","insertText","undo"],
            "returns":"synchronous boolean","selection":"UTF-16 offsets, explicit direction retained while endpoints match",
            "transport":{"error":"takeWebError","errors":["callbackException","queueFull","expired","disconnected","unsupportedEvent","listenerLimit","unsupportedMedia","resourceLimit","frameLimit"],"queueCapacity":256,"acceptanceDeadlineMs":1000,"afterAcceptance":"wait for UI result"},
            "identity":"window + mount id; scope-owned wrappers","delivery":"window readiness notification, batched frames and observations by owner, no periodic Web timer",
            "events":{"rust":"WebElement::add_event_listener / Subscription::drain","requires":["raw-input","edit-preview","motion-events","activation-preview"],"registryAvailable":false,"methods":["addEventListener","removeEventListener"],"nativeInput":"Router, passive worker delivery, 256 notices, shared worker delivery"},
            "unsupported":["dataset","getAttributeNames","MutationObserver","innerHTML","blur","dispatchEvent","clientWidth","clientHeight","scrollWidth","scrollHeight","createElement","appendChild","removeChild","setAttribute","removeAttribute","elementFromPoint"],
            "limitations":["live CSSOM","synchronous worker cancellation"],
            "collections":"live read-only children with id-only namedItem, static NodeList.item, NodeList.forEach, NodeList.entries, NodeList.keys, NodeList.values, iteration snapshots membership",
            "eventFields":["type","currentTarget","targetId","eventPhase","bubbles","cancelable","timeStamp","isTrusted"]
        },
        "desktop":{"eventsRequires":"desktop-events 1","registryEvents":true,"instances":"same entry, independent workers","watch":false,"maxWindows":64,"eventCapacity":128,"messageBytes":65536,"ownership":"opener or direct child","close":"guard request then resolve, close bypasses guard","coordinates":"physical","observation":"windowState"},
        "input":{"listeners":["shortcut","clearShortcuts","gesture","contact","touch","dragSource","drop","events","unlisten"],"unlistenRequires":"listener-lifecycle 1","eventCapacity":128,"testActions":["contact","dragOverText","dropText"],"scope":"mounted node"},
        "graphics":{"batchLimit":4096,"canvas":"full frame","drawing":"retained","export":"png up to 512x512","units":"logical px"},
        "motion":{"layer":2147483648u32,"tracks":["opacity","translate","rotate","scale"],"rotate":"radians","time":"ms","controls":["play","update","pause","resume","sample","presented","cancel","freeze"],"requires":"motion-tracks 1"},"runtime":["native","quickjs","v8"],
        "rustTasks":["after","every","debounce","throttle","cancel","pending","after_frame","on_notify"],
        "window":{"desktopOnly":true,"returns":"queued","commands":["title","minimize","maximize","restore","visible","focus","close","fullscreen","decorations","resizable","resize","limits","monitor","drag","redraw","updateInterval"]},
        "clipboard":{"methods":["readText","writeText"],"desktopOnly":true,"format":"text/plain","maxBytes":1048576,"explicit":true},
        "collection":{"target":"empty div","key":"u32","range":"zero-based half-open","maxRows":100000,"maxCells":65536},
        "diagnostics":{"scope":"window","samples":"latest","unit":"ns","default":false},
        "native":{"collection":"Collection","profile":"boolean","listen":"Listener","canvas":"Paint[]","drawing":"Draw[]","motion":"Motion","pick":"Pair","announce":"[string,boolean]","measure":"number | null","report":null,"nextFrame":null,"cut":null,"copy":null,"paste":null},
        "results":["pick","data","applied","unchanged","rejected","cancelled","unsupported","point","metrics","text"],
        "snapshots":["viewport"],"snapshotClock":"last presented frame"
    });
    web_api::register(&mut capabilities["scriptHost"]["document"]);
    capabilities["rustView"]["pointerCoordinates"] = json!({
        "unit":"logical client px",
        "contextmenu":["$event.clientX","$event.clientY"], "dblclick":["$event.clientX","$event.clientY"],
        "drag":["$event.clientX","$event.clientY"], "dragend":["$event.clientX","$event.clientY"],
        "pointPopover":{"bindings":[":anchor-x",":anchor-y"],"requires":"overlay-point 1"}
    });
    capabilities["rustView"]["clickModifiers"] = json!({
        "requires":"activation-modifiers 1",
        "fields":["$event.shiftKey","$event.ctrlKey","$event.altKey","$event.metaKey"],
        "scenario":{"click":{"label":"Second","ctrl":true}}
    });
    capabilities["keyboard"]["arguments"] =
        json!(["key", "code", "shift", "ctrl", "alt", "meta", "repeat"]);
    capabilities["keyboard"]["code"] = json!({"requires":"physical-key-listener 1","fallback":""});
    capabilities["scriptHost"]["document"]["clipboard"] =
        capabilities["scriptHost"]["clipboard"].clone();
    capabilities["scriptHost"]["collection"]["navigation"] = json!({
        "rust":["scroll_to","scroll_to_index","scroll_to_key"],
        "directRequires":"list-navigation 1","fallback":"logical offset"
    });
    capabilities["scriptHost"]["diagnostics"]["frameTrace"] = json!({
        "enable":"RUVUE_FRAME_TRACE=1","desktop":true,"output":"stderr"
    });
    capabilities["complexScripts"] = json!({"flag":"--complex-scripts","default":false,"requires":"ruvis/complex-scripts","evidence":"toolchain.host.complexScripts"});
    capabilities["tabBoundary"] = json!("exit");
    capabilities["tabBoundaries"] = json!(["exit", "stop", "cycle"]);
    let events = ruvue_compiler::events::ALL
        .iter()
        .map(|spec| {
            let mut entry = json!(spec);
            entry["fields"] = json!(spec.fields());
            let name = spec.name;
            let overrides = spec
                .fields()
                .into_iter()
                .filter_map(|field| spec.field_override(field).map(|contract| (field, contract)))
                .collect::<std::collections::BTreeMap<_, _>>();
            if !overrides.is_empty() {
                entry["fieldOverrides"] = json!(overrides);
            }
            let projection = ruvue_compiler::event_binding::native_fields(name);
            entry["candidateBinding"] = json!(spec.candidate_binding());
            if matches!(name, "input" | "click" | "change") {
                entry["choiceFields"] = json!(
                    ruvue_compiler::event_binding::CHOICE_FIELDS
                        .iter()
                        .map(|(name, _)| name)
                        .collect::<Vec<_>>()
                );
            }
            if name == "input" {
                entry["editorModelFields"] = json!(
                    ruvue_compiler::event_binding::EDITOR_INPUT
                        .iter()
                        .map(|(name, _)| name)
                        .collect::<Vec<_>>()
                );
            }
            entry["projectedFields"] = if matches!(name, "input" | "change") {
                json!(["target.value"])
            } else {
                json!(
                    projection
                        .unwrap_or_default()
                        .iter()
                        .map(|(k, _)| *k)
                        .chain(
                            projection
                                .filter(|fields| fields
                                    .first()
                                    .is_some_and(|(k, _)| *k == "clientX"))
                                .into_iter()
                                .flat_map(|_| ["x", "y"])
                        )
                        .collect::<Vec<_>>()
                )
            };
            entry["requires"] = json!(match spec.stage {
                "E1" => "native-input",
                "E2" => "editing-form",
                "E3" => "activation",
                "E4" => "render-resource",
                _ => unreachable!(),
            });
            entry["coordinates"] = json!("CSS px where applicable");
            entry["corePayloads"] = json!(spec.core_payloads());
            entry
        })
        .collect::<Vec<_>>();
    let mut field_contracts = std::collections::BTreeMap::new();
    for spec in ruvue_compiler::events::ALL {
        for name in spec.fields() {
            field_contracts.entry(name).or_insert_with(|| {
                ruvue_compiler::events::field_contract(name).expect("registered event field")
            });
        }
    }
    capabilities["eventContract"] = json!({
        "fieldContracts":field_contracts,
        "standardListenerSnapshot": {
            "fields":ruvue_compiler::event_binding::COMMON.iter().map(|(name,_)|name).collect::<Vec<_>>(),
            "isTrusted":false,
            "dispatch":"queued",
            "rust":{"parameter":"EventSnapshot","methodReference":true,"explicitArgument":"$event","cancellation":false},
            "synchronousTemplateControls":["preventDefault","stopPropagation","stopImmediatePropagation"]
        },
        "version": 1, "status": "partial",
        "candidateRequires":{"raw-input":1,"edit-preview":1,"motion-events":1,"activation-preview":1},
        "engines": {"rust":"partial","quickjs":"partial","v8":"partial"},
        "nativeRouting": false, "templateReady": false, "events": events
    });
    capabilities["cssContract"] = crate::css_contract::index();
    capabilities
}

fn reject_vm(o: &Options, chain: Vec<PathBuf>, mixed: bool) -> Result<Value> {
    let file = chain.last().unwrap_or(&o.entry);
    let source = fs::read_to_string(file)?;
    let offset = ruvue_parser::parse(&source)
        .ok()
        .and_then(|s| s.script)
        .map_or(0, |s| s.body.as_ptr() as usize - source.as_ptr() as usize);
    let prefix = &source[..offset];
    let line = prefix.matches('\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    let path = chain
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(" -> ");
    let message = if mixed {
        format!(
            "Mixed component {} requires quickjs or v8: {path}",
            file.display()
        )
    } else {
        format!("A Ruvis script requires quickjs or v8: {path}")
    };
    let suggestion = "Migrate the reachable script components to Rust or select --engine quickjs or --engine v8.";
    let rendered = format!(
        "{}:{line}:{column}: RV9003 {message}\n{suggestion}",
        file.display()
    );
    if !o.json {
        return Err(rendered.into());
    }
    let pos = editor::position(prefix);
    Ok(json!({"ok":false,"backend":"ruvis","diagnostics":[{
        "code":"RV9003","severity":"error","file":file,"byte":offset,
        "line":line,"column":column,"range":{"start":pos,"end":pos},
        "chain":chain,"message":message,"suggestion":suggestion,"rendered":rendered
    }]}))
}

pub fn execute(o: &Options) -> Result<Value> {
    if o.mount {
        let mut run = o.clone();
        run.mount = false;
        let scenario = !o.preview["scenario"].is_null();
        run.command = if scenario { "test" } else { "tree" }.to_owned();
        run.preview["command"] = json!(run.command);
        let mut data = execute(&run)?;
        data["checkMode"] = json!(if scenario { "scenario" } else { "mount" });
        return Ok(data);
    }
    let cmd = o.command.as_str();
    if cmd == "test" && o.preview["scenario"].is_null() {
        return Err("Pass --scenario FILE.json".into());
    }
    if !COMMANDS.contains(&cmd) {
        return Err(USAGE.into());
    }
    match cmd {
        "editor" => return editor::module(o),
        "capabilities" => {
            let mut data = capabilities();
            data["cssContract"] = crate::css_contract::contract();
            return Ok(data);
        }
        "api" => {
            return web_api::lookup(o.tag.as_deref(), &capabilities()["scriptHost"]["document"]);
        }
        "list" => {
            return Ok(if o.json {
                json!({"backend":"ruvis","registered":TAGS,"cssContract":crate::css_contract::index()})
            } else {
                TAGS.join("\n").into()
            });
        }
        "themes" => {
            return Ok(
                json!({"backend":"ruvis","themes":["light","dark"],"requires":"dark switch"}),
            );
        }
        "inspect" => {
            let tag = o.tag.as_deref().ok_or("Expected a component name")?;
            return elements::inspect(tag)
                .ok_or_else(|| format!("Unknown Ruvue tag {tag}. Run ruvue list --json.").into());
        }
        _ => {}
    }
    let selection = env::var("RUVUE_DEV_HOST").unwrap_or_else(|_| "auto".into());
    if !matches!(selection.as_str(), "auto" | "required" | "off") {
        return Err("Expected RUVUE_DEV_HOST=auto, required or off".into());
    }
    if o.texture && selection == "required" {
        return Err("Textures require a compiled host".into());
    }
    let eligible = !o.texture
        && matches!(cmd, "run" | "preview" | "tree" | "render" | "test")
        && !o.release
        && env::var_os("RUVUE_OUTPUT_DIR").is_none()
        && selection != "off";
    if o.watch && !eligible {
        return Err("--watch requires the development host".into());
    }
    let watching = o.watch || o.ui;
    let compiled = ruvue_backend_ruvis::compile_for_renderer(
        &o.entry,
        cmd == "test" && !watching,
        o.project.as_ref().map(|p| p.resolver()),
        eligible || watching,
        watching,
        renderer_features(o)?,
    );
    let program = match compiled {
        Ok(p) => p,
        Err(e) if o.json => {
            let mut diagnostic = json!({
                "code":"RV9001","severity":"error","file":e.file,"byte":e.byte,
                "line":e.line,"column":e.column,"message":e.message,"rendered":e.to_string()
            });
            if e.message
                .starts_with("Unavailable Ruvis primitive or component ")
            {
                diagnostic["suggestion"] = "Check ruvue list --json for built-in tags or import a component. Run ruvue inspect TAG --json for content rules.".into();
            }
            let mut result = json!({"ok":false,"backend":"ruvis","diagnostics":[diagnostic]});
            if cmd == "context" {
                result["capabilities"] = capabilities();
                result["registered"] = json!(TAGS);
            }
            return Ok(result);
        }
        Err(e) => return Err(e.to_string().into()),
    };
    let rust = program.behavior.is_some();

    let has_rs = !program.native.is_empty();
    if has_rs && eligible && selection == "required" {
        return Err("Rust modules require a compiled host".into());
    }
    let eligible = eligible && !has_rs;
    let script_component = program.behavior.as_ref().and_then(|root| {
        root.declarations()
            .position(|d| d.adapter.is_some())
            .map(|id| (root, id))
    });
    let mixed = script_component.is_some();
    let engine = if let Some((root, module)) = script_component {
        if !matches!(o.engine.as_str(), "quickjs" | "v8") {
            let declarations = root.declarations().collect::<Vec<_>>();
            let sites = &root.plan.sites;
            let mut chain = Vec::new();
            if let Some(mut i) = sites.iter().position(|s| s.module == module) {
                while i != 0 {
                    chain.push(declarations[sites[i].module].path.clone());
                    i = sites[i].parent;
                }
            } else if module != 0 {
                chain.push(declarations[module].path.clone());
            }
            chain.push(o.entry.clone());
            chain.reverse();
            return reject_vm(o, chain, true);
        }
        &o.engine[..]
    } else if let Some(js) = &program.script {
        if o.engine == "native" {
            let path = if program.script_chain.is_empty() {
                vec![o.entry.clone()]
            } else {
                program.script_chain.clone()
            };
            return reject_vm(o, path, false);
        }
        if !eligible
            && !o.fast
            && !has_rs
            && matches!(
                cmd,
                "check" | "build" | "run" | "preview" | "render" | "tree" | "test"
            )
        {
            dynamic::check(&o.entry, js, &o.engine)?
        }
        &o.engine[..]
    } else {
        "native"
    };
    if o.texture && engine == "native" {
        return Err("Texture sources require a script and a Rust adapter".into());
    }
    let mut result = json!({"backend":"ruvis","engine":engine,"entry":o.entry,"diagnostics":[]});
    if o.json
        && matches!(
            cmd,
            "context" | "check" | "run" | "preview" | "render" | "test" | "tree" | "build"
        )
    {
        result["toolchain"] = toolchain::application(o);
    }
    if rust {
        result["behavior"] = json!(if mixed { "mixed" } else { "rust" });
        result["catalog"] = json!(program.behavior.as_ref().unwrap().catalog());
    }
    result["requiresVm"] = json!(engine != "native");
    result["vmSources"] = if let Some(root) = &program.behavior {
        json!(
            root.declarations()
                .filter(|m| m.adapter.is_some())
                .map(|m| if m.path.as_os_str().is_empty() {
                    &o.entry
                } else {
                    &m.path
                })
                .collect::<Vec<_>>()
        )
    } else if program.script.is_some() {
        if program.script_chain.is_empty() {
            json!([o.entry])
        } else {
            json!(program.script_chain)
        }
    } else {
        json!([])
    };
    if !rust {
        result["behavior"] = json!(if program.script.is_some() {
            "script"
        } else {
            "static"
        });
    }
    for warning in &program.layout_warnings {
        let mut d = json!(warning);
        d["severity"] = json!("warning");
        d["code"] = json!("RV9101");
        d["suggestion"] =
            json!("Set display: flex on the container or remove the flex container declaration.");
        result["diagnostics"].as_array_mut().unwrap().push(d);
        if !o.json && cmd == "check" {
            eprintln!("warning RV9101: {warning}. Set display: flex or remove the declaration.");
        }
    }
    if let Some(request) = &o.host_features {
        ruvue_build::host_features::check_program(&program, request)?;
        if cmd == "render" && !request.iter().any(|f| f == "png") {
            return Err("PNG output requires host feature png".into());
        }
    }
    let offline = matches!(cmd, "tree" | "render" | "test");
    let assets = if matches!(
        cmd,
        "emit" | "build" | "tree" | "test" | "render" | "run" | "preview"
    ) {
        o.project
            .as_ref()
            .map(|p| p.assets())
            .transpose()?
            .unwrap_or_default()
    } else {
        vec![]
    };
    let compiled = rust && o.release && !o.dynamic_view;
    let generate = |probe: bool| -> Result<String> {
        let mut code = source(
            &program,
            offline,
            probe,
            &o.renderer,
            engine,
            o.release || (o.dynamic_view && !o.watch),
            compiled,
        );
        if o.release && !offline && !o.console {
            code.insert_str(0, "#![cfg_attr(windows, windows_subsystem=\"windows\")]\n");
        }
        ruvue_build::bindings::install(o.project.as_ref(), &program.native, &mut code, true)?;
        if rust {
            return Ok(code);
        }
        if let Some(project) = &o.project {
            project.decorate(&mut code, &assets, !offline)?;
        }
        Ok(code)
    };
    match cmd {
        "context" => {
            result["files"] = json!(program.sources);
            result["components"] = json!(program.contracts);
            result["capabilities"] = capabilities();
            result["manifest"] = json!(o.manifest);
            result["registered"] = json!(TAGS);
        }
        "check" if o.ui => {
            if has_rs
                || o.project
                    .as_ref()
                    .map(|p| p.native())
                    .transpose()?
                    .flatten()
                    .is_some()
            {
                return Err("Native extensions require a compiled host".into());
            }
            let view =
                serde_json::to_vec(&program.development_ir(engine, &o.renderer, "desktop")?)?;
            if view.len() > 128 << 20 {
                return Err("Development document exceeds 128 MiB".into());
            }
            let host = if rust {
                generate(false)?
            } else {
                desktop_script_host(&program, engine, &o.renderer)
            };
            let mut hash = Sha256::new();
            if let Some(request) = &o.host_features {
                hash.update(serde_json::to_vec(&ruvue_build::host_features::resolve(
                    request, false,
                )?)?);
            }
            for field in [engine, &o.renderer, &host] {
                hash.update(field.as_bytes());
                hash.update([0]);
            }
            let fingerprint = format!("{:x}", hash.finalize());
            result["hostFingerprint"] = json!(fingerprint);
            result["viewFingerprint"] = json!(format!("{:x}", Sha256::digest(&view)));
            result["checkMode"] = json!("ui");
            result["nativeChecked"] = json!(false);
            if let Some(before) = &o.expect_host {
                if before.len() != 64 || !before.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err("Expected a SHA256 hostFingerprint".into());
                }
                let same = before.eq_ignore_ascii_case(&fingerprint);
                result["hostMatches"] = json!(same);
                if !same {
                    result["ok"] = json!(false);
                    let error = json!({
                        "code": "RV9017",
                        "severity": "error",
                        "message": "Development host changed. Review Rust, bindings and engine before restarting."
                    });
                    result["diagnostics"].as_array_mut().unwrap().push(error);
                }
            }
        }
        "check" => {
            if rust {
                program.development_ir(engine, "software", "inspect")?;
            }
            result["checkMode"] = json!(if o.fast { "contracts" } else { "full" });
            result["nativeChecked"] = json!(false);
            if !o.fast && (rust || has_rs || o.complex_scripts || o.host_features.is_some()) {
                let mut code = source(&program, true, false, "software", engine, o.release, false);
                ruvue_build::bindings::install(
                    o.project.as_ref(),
                    &program.native,
                    &mut code,
                    true,
                )?;
                let (_, report) = build(o, engine, &code, true, false, &[], Some(&program))?;
                result["toolchain"]["host"] = report;
                result["nativeChecked"] = json!(true);
            }
            if !o.json && !o.strict {
                return Ok(Value::Null);
            }
        }
        "ir" => {
            result["irVersion"] = 1.into();
            result["sources"] = json!(program.sources);
            result["program"] = json!(program);
        }
        "prepare" => {
            let root = &o
                .project
                .as_ref()
                .ok_or("prepare requires a Cargo project")?
                .package()
                .root;
            if compiled {
                result["source"] = json!(ruvue_build::prepare_release(
                    root,
                    &o.entry,
                    &program,
                    &o.renderer,
                    engine
                )?);
                result["execution"] = json!("static-rust");
            } else {
                let path = ruvue_build::prepare_with_engine(
                    root,
                    &o.entry,
                    &program,
                    &o.renderer,
                    engine,
                )?;
                result["source"] = json!(path);
                result["view"] = json!(path.with_extension("rvui"));
                let mut header = [0; 8];
                std::io::Read::read_exact(
                    &mut std::fs::File::open(path.with_extension("rvui"))?,
                    &mut header,
                )?;
                result["viewFormat"] = json!(view_format(&header)?);
            }
        }
        "emit" => {
            let code = generate(false)?;
            let manifest = crate_dir(o)?.map(|p| p.join("Cargo.toml"));
            let code = ruvue_build::renderer_host(&code, manifest.as_deref())?;
            let mut inputs = program.sources.clone();
            if let Some(project) = &o.project {
                inputs.extend(project.inputs());
            }
            result["inputs"] = json!(inputs);
            result["assets"] = json!(assets);
            if !o.json {
                return Ok(code.into());
            }
            result["rust"] = code.into();
            if rust && !compiled {
                result["view"] = program.development_ir(engine, &o.renderer, "desktop")?;
            }
            result["javascript"] = json!(program.script);
        }
        _ => {
            let probe = !offline
                && cmd == "build"
                && match env::var("RUVUE_DESKTOP_PROBE").as_deref() {
                    Ok("motion" | "timeline") => program.behavior.is_some(),
                    Ok("counter") => program.behavior.is_some() || program.script.is_some(),
                    Ok("1") => program.script.is_some() && program.behavior.is_none(),
                    _ => false,
                };
            let mode = if offline { "inspect" } else { "desktop" };
            let mut document = None;
            if rust && !compiled {
                let renderer = if offline { "software" } else { &o.renderer };
                // Watch uses line-framed JSON. Packaged views never pass through UTF-8.
                let bytes = if !o.watch && o.dynamic_view {
                    let bytes = program.binary_view(engine, renderer, mode)?;
                    result["viewFormat"] = json!(view_format(&bytes)?);
                    bytes
                } else {
                    serde_json::to_vec(&program.development_ir(engine, renderer, mode)?)?
                };
                if bytes.len() > 128 << 20 {
                    return Err("Rust view exceeds 128 MiB".into());
                }
                document = Some(bytes);
            } else if eligible {
                let native = o
                    .project
                    .as_ref()
                    .map(|p| p.native())
                    .transpose()?
                    .flatten();
                let ir = if native.is_some() {
                    Err("Native extensions require a compiled host".to_owned())
                } else {
                    program.development_ir(engine, &o.renderer, mode)
                };
                match ir {
                    Ok(value) => {
                        let bytes = serde_json::to_vec(&value)?;
                        if bytes.len() <= 128 << 20 {
                            document = Some(bytes)
                        } else if selection == "required" {
                            return Err("Development document exceeds 128 MiB".into());
                        } else {
                            result["fallbackReason"] = json!("Document exceeds 128 MiB")
                        }
                    }
                    Err(reason) if selection == "required" => return Err(reason.into()),
                    Err(reason) => result["fallbackReason"] = json!(reason),
                }
            }
            let shared = document.is_some();
            if eligible
                && !shared
                && let Some(js) = &program.script
            {
                dynamic::check(&o.entry, js, engine)?;
            }
            let code = if rust {
                generate(probe)?
            } else if shared && !offline {
                desktop_script_host(&program, engine, &o.renderer)
            } else if shared {
                let tail = host_tail(&program, offline, false, true);
                format!(
                    "#![allow(dead_code, unused_imports)]\n{}",
                    program.development_host(engine, &o.renderer, mode, &tail)
                )
            } else {
                generate(probe)?
            };
            let (artifact, report) = build(
                o,
                engine,
                &code,
                offline,
                probe,
                if shared { &[] } else { &assets },
                (rust || !shared).then_some(&program),
            )?;
            result["toolchain"]["host"] = report;
            let Built {
                binary,
                cached,
                cache_info,
                rebuilt,
                _lease,
                _lock,
            } = artifact.ok_or("Missing build artifact")?;
            if rust && !compiled && cmd == "build" {
                let view = binary.with_extension("rvui");
                builder::update_bytes(&view, document.as_deref().unwrap())?;
                result["view"] = json!(view);
            }
            result["execution"] = json!(if compiled {
                "static-rust"
            } else if rust {
                "rust-view"
            } else if shared {
                "shared"
            } else {
                "compiled"
            });
            if shared {
                result["irBytes"] = json!(document.as_ref().unwrap().len());
            }
            if probe {
                result["desktopProbe"] = true.into();
            }
            result["executable"] = json!(binary);
            if o.texture {
                result["textureTransport"] =
                    json!({"protocol":1,"backend":"d3d11","offline":offline});
            }
            result["cached"] = cached.into();
            result["hostCache"] = cache_info;
            if rust {
                result["rebuilt"] = json!(rebuilt);
            }
            if !offline {
                result["requestedRenderer"] = json!(o.renderer);
            }
            if offline {
                let mut command = Command::new(&binary);
                command.arg(o.preview.to_string());
                let output = execute_host(&mut command, document.as_deref(), true)?;
                if !output.status.success() {
                    return Err(String::from_utf8_lossy(&output.stderr)
                        .trim()
                        .to_string()
                        .into());
                }
                let data: Value = serde_json::from_slice(&output.stdout)?;
                for (key, v) in data.as_object().ok_or("Invalid Ruvis response")? {
                    result[key] = v.clone()
                }
                if cmd == "tree" {
                    result["structure"] = json!(
                        program
                            .ui
                            .nodes()
                            .iter()
                            .map(|n| json!({"id":n.id,"parent":n.parent,"type":n.primitive}))
                            .collect::<Vec<_>>()
                    )
                }
            } else {
                if matches!(cmd, "run" | "preview") {
                    let mut child = Command::new(&binary);
                    if o.preview["smoke"] == true {
                        child.arg("--smoke");
                    }
                    for key in ["width", "height"] {
                        if let Some(n) = o.preview[key].as_f64() {
                            child
                                .arg(format!("--{key}"))
                                .arg((n.round() as u32).to_string());
                        }
                    }
                    let status = if o.watch {
                        watch(
                            o,
                            &mut child,
                            &program,
                            &code,
                            engine,
                            document.as_ref().unwrap(),
                        )?
                    } else {
                        execute_host(&mut child, document.as_deref(), false)?.status
                    };
                    if !status.success() {
                        return Err("Ruvis window failed".into());
                    }
                }
                if !o.json {
                    return Ok(binary.display().to_string().into());
                }
            }
        }
    }
    Ok(result)
}

fn source(
    p: &Program,
    offline: bool,
    probe: bool,
    renderer: &str,
    engine: &str,
    release: bool,
    compiled: bool,
) -> String {
    let mut out = String::from("#![allow(dead_code, unused_imports)]\n");
    if let Some(module) = &p.behavior {
        let tail = host_tail(p, offline, probe, !compiled);
        out.push_str("use ::ruvue_runtime;\n");
        out.push_str(&module.marker(&p.sources[0]));
        let host = if compiled {
            Program::static_host
        } else if release {
            Program::release_host
        } else {
            Program::development_host
        };
        out.push_str(&host(
            p,
            engine,
            if offline { "software" } else { renderer },
            if offline { "inspect" } else { "desktop" },
            &tail,
        ));
        return out;
    }
    out.push_str(&p.native_source());
    out.push_str(&host_tail(p, offline, probe, false));
    out
}
fn watch(
    o: &Options,
    cmd: &mut Command,
    program: &Program,
    code: &str,
    engine: &str,
    initial: &[u8],
) -> Result<std::process::ExitStatus> {
    use std::{io::Write, process::Stdio, time::Duration};
    let snapshot = |paths: &[PathBuf]| {
        paths
            .iter()
            .map(|p| fs::read(p).ok().map(Sha256::digest))
            .collect::<Vec<_>>()
    };
    let indexes = o
        .project
        .as_ref()
        .map(|p| p.watch_indexes())
        .unwrap_or_default();
    let mut project = o.project.clone();
    let mut index_state = Vec::new();
    let mut paths = program.sources.clone();
    // Check once after the initial build too. A save during a cold Cargo
    // build might otherwise be missed until the next edit.
    let mut previous = Vec::new();
    let mut accepted = initial.to_vec();
    let session = format!(
        "{}-{:x}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos(),
        ruvue_backend_ruvis::watch_wire::checksum(code.as_bytes())
    );
    let mut revision = 0;
    let mut invalidated = false;
    let mut invalid = String::new();
    let child = std::sync::Arc::new(shared_child::SharedChild::spawn(
        cmd.env("RUVUE_VIEW_WATCH", "1")
            .env("RUVUE_WATCH_SESSION", &session)
            .stdout(Stdio::piped())
            .stdin(Stdio::piped()),
    )?);
    let result = (|| {
        use std::io::{BufRead, BufReader};
        let output = child.take_stdout().unwrap();
        let prefix = format!("@ruvue-watch {session} ");
        use notify::{RecursiveMode, Watcher};
        let (wake, changed) = std::sync::mpsc::sync_channel(1);
        let eof = wake.clone();
        let ended = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let exited = ended.clone();
        let (send, acks) = std::sync::mpsc::channel();
        let tracked_indexes = indexes.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                // Retain creation/rename events for unresolved imports. Ignore unrelated
                // build output and log writes even when the previous compile failed.
                if let Ok(e) = &event
                    && !e.need_rescan()
                    && (e.kind.is_access()
                        || (!e.paths.is_empty()
                            && e.paths.iter().all(|path| {
                                use ruvue_compiler::ResourceKind::*;
                                !tracked_indexes.contains(path)
                                    && !path.is_dir()
                                    && ![Component, Script, Native, Style, Image]
                                        .iter()
                                        .any(|kind| kind.accepts(path))
                            })))
                {
                    return;
                }
                if let Err(err) = event {
                    eprintln!("Watch error {err}");
                }
                let _ = wake.try_send(());
            })?;
        // Subscribe before the initial snapshot. The resolver's package boundary
        // includes imports that are currently missing or in a sibling directory.
        let mut roots = std::collections::BTreeSet::new();
        if let Some(p) = &o.project {
            for id in p.reachable() {
                roots.insert(p.packages[id].root.clone());
            }
        } else {
            let dir = o.entry.parent().unwrap_or(Path::new("."));
            let resolver = ruvue_compiler::Resolver::standalone(dir);
            roots.insert(resolver.package(dir)?.root.clone());
        }
        for root in roots
            .iter()
            .filter(|r| !r.ancestors().skip(1).any(|p| roots.contains(p)))
        {
            watcher.watch(root, RecursiveMode::Recursive)?;
        }
        let process = child.clone();
        let exit_tx = send.clone();
        std::thread::spawn(move || {
            let _ = process.wait();
            exited.store(true, std::sync::atomic::Ordering::Release);
            let _ = exit_tx.send(None);
            let _ = eof.try_send(());
        });
        std::thread::spawn(move || {
            for row in BufReader::new(output)
                .split(b'\n')
                .map_while(std::result::Result::ok)
            {
                if let Some(status) = row.strip_prefix(prefix.as_bytes()) {
                    if send
                        .send(Some(String::from_utf8_lossy(status).trim().to_string()))
                        .is_err()
                    {
                        break;
                    }
                } else {
                    let mut out = std::io::stdout().lock();
                    let _ = out.write_all(&row);
                    let _ = out.write_all(b"\n");
                }
            }
        });
        let mut input = child.take_stdin().unwrap();
        input.write_all(initial)?;
        input.write_all(b"\n")?;
        loop {
            if !previous.is_empty() && !ended.load(std::sync::atomic::Ordering::Acquire) {
                changed.recv()?;
            }
            if ended.load(std::sync::atomic::Ordering::Acquire) {
                return Ok(child.wait()?);
            }
            let mut now = snapshot(&paths);
            let index = snapshot(&indexes);
            now.extend_from_slice(&index);
            if previous == now && !invalidated {
                continue;
            }
            previous = now;
            invalidated = false;
            if index != index_state
                && let Some(base) = &o.project
            {
                match base.refresh_indexes() {
                    Ok(next) => {
                        project = Some(next);
                        index_state = index;
                    }
                    Err(error) => {
                        if invalid != error.to_string() {
                            invalid = error.to_string();
                            eprintln!("{error}");
                        }
                        invalidated = true;
                        continue;
                    }
                }
            }
            let p = match ruvue_backend_ruvis::compile_for_renderer(
                &o.entry,
                false,
                project.as_ref().map(|p| p.resolver()),
                true,
                true,
                renderer_features(o)?,
            ) {
                Ok(program) => program,
                Err(e) => {
                    // A missing import may be created without another edit to its importer.
                    if invalid != e.to_string() {
                        invalid = e.to_string();
                        eprintln!("{e}");
                    }
                    invalidated = true;
                    continue;
                }
            };
            invalid.clear();
            if paths != p.sources {
                paths = p.sources.clone();
                previous.clear();
            }
            let mut candidate = source(&p, false, false, &o.renderer, engine, false, false);
            if let Err(e) =
                ruvue_build::bindings::install(o.project.as_ref(), &p.native, &mut candidate, true)
            {
                eprintln!("{e}");
                continue;
            }
            if p.behavior.is_none() || candidate != code {
                eprintln!(
                    "Rust declarations or implementation changed. Restart to rebuild the application."
                );
                continue;
            }
            let data = match p.development_ir(engine, &o.renderer, "desktop") {
                Ok(view) => serde_json::to_vec(&view)?,
                Err(e) => {
                    eprintln!("{e}");
                    continue;
                }
            };
            if data.len() > 128 << 20 {
                eprintln!("Rust view exceeds 128 MiB");
                continue;
            }
            if data != accepted {
                let frame = ruvue_backend_ruvis::watch_wire::header(
                    &session,
                    revision,
                    revision + 1,
                    &data,
                );
                let mut transmit = || -> std::io::Result<()> {
                    write!(input, "{frame} ")?;
                    input.write_all(&data)?;
                    input.write_all(b"\n")?;
                    input.flush()
                };
                transmit()?;
                let mut sent = std::time::Instant::now();
                // One outstanding complete snapshot. A save during processing is
                // picked up by the next source scan, including a revert.
                loop {
                    match acks.recv_timeout(Duration::from_secs(3).saturating_sub(sent.elapsed())) {
                        Ok(Some(reply)) if reply == format!("{frame} ok") => {
                            revision += 1;
                            accepted = data;
                            break;
                        }
                        Ok(Some(reply)) if reply == format!("{frame} reject") => break,
                        Ok(None) => return Ok(child.wait()?),
                        Ok(Some(reply)) => {
                            eprintln!("Unexpected view reply {reply}");
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            transmit()?;
                            sent = std::time::Instant::now();
                        }
                        Err(_) => return Ok(child.wait()?),
                    }
                }
            }
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
fn execute_host(
    cmd: &mut Command,
    data: Option<&[u8]>,
    capture: bool,
) -> Result<std::process::Output> {
    use std::{io::Write, process::Stdio};
    if capture {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    if data.is_some() {
        cmd.env("RUVUE_VIEW_STDIN", "1").stdin(Stdio::piped());
    }
    let mut child = cmd.spawn()?;
    if let Some(bytes) = data
        && let Err(err) = child.stdin.take().unwrap().write_all(bytes)
    {
        let _ = child.wait_with_output();
        return Err(err.into());
    }
    Ok(child.wait_with_output()?)
}
fn desktop_script_host(program: &Program, engine: &str, renderer: &str) -> String {
    let tail = host_tail(program, false, false, true);
    format!(
        "#![allow(dead_code, unused_imports)]\n{}",
        program.development_host(engine, renderer, "desktop", &tail)
    )
}

fn host_tail(p: &Program, offline: bool, probe: bool, shared: bool) -> String {
    let mut out = String::new();
    out.push_str("fn external_image(_: &str) -> Result<std::borrow::Cow<'static,[u8]>,String>{Err(String::from(\"No external image loader\"))}\n");
    if offline {
        if !shared {
            let tags: Vec<_> = p.ui.nodes().iter().map(|n| n.primitive.as_str()).collect();
            writeln!(out, "const TAGS:&[&str]=&{tags:?};").unwrap();
        }
        if !shared && p.ui.nodes().iter().any(|node| node.primitive == "surface") {
            out.push_str(&include_str!("ruvis_preview.inc").replace("// @surface_geometry",r#"
            if key.is_some_and(|(k,_)|self.live.texture_keys.contains(k)){
                result["texture"]=json!({"version":1,"pixelsAvailable":false,"reason":"offline"});
            }
            if let Some(l)=self.scene.surface_layout(h) {
                if let Some(d)=self.scene.surface_diagnostics(h) {
                    result["surfaceDiagnostics"]=json!({"visible":d.visible,"clipped":d.clipped,"occluded":d.occluded,"overlap":d.overlap,"transformed":d.transformed,"translucent":d.translucent,"rounded":d.rounded});
                }
                result["surface"]=json!({"content":l.content,"fitted":l.fitted,"clip":l.clip,"scale":l.scale,"visible":l.visible,"intrinsic":l.intrinsic,"pixels":l.pixels(),"localClip":l.local_clip()});
            }"#));
        } else {
            out.push_str(include_str!("ruvis_preview.inc"));
        }
        out.push_str(include_str!("ruvis_events.inc"));
        out.push_str(include_str!("ruvis_inspect.inc"));
        out.push_str(include_str!("ruvis_visual.inc"));
        out.push_str(include_str!("ruvis_input.inc"));
    } else {
        out.push_str(&ruvue_build::desktop(
            p.script.is_some() || p.behavior.is_some(),
            probe.then_some((
                if env::var("RUVUE_DESKTOP_PROBE").as_deref() == Ok("motion") {
                    include_str!("ruvis_motion.inc")
                } else if env::var("RUVUE_DESKTOP_PROBE").as_deref() == Ok("counter") {
                    include_str!("ruvis_counter.inc")
                } else if p.behavior.is_some() {
                    include_str!("ruvis_timeline.inc")
                } else {
                    include_str!("ruvis_probe.inc")
                },
                include_str!("ruvis_probe_main.inc"),
            )),
        ));
    }
    out
}

fn renderer_features(o: &Options) -> Result<ruvue_backend_ruvis::RendererFeatures> {
    ruvue_build::renderer_features(crate_dir(o)?.map(|p| p.join("Cargo.toml")).as_deref())
}
fn crate_dir(o: &Options) -> Result<Option<PathBuf>> {
    let configured = o
        .ruvis_path
        .clone()
        .or_else(|| env::var_os("RUVIS_PATH").map(PathBuf::from));
    configured.map(resolve_crate_dir).transpose()
}
fn resolve_crate_dir(root: PathBuf) -> Result<PathBuf> {
    for path in [root.clone(), root.join("crates/ruvis")] {
        if path.join("Cargo.toml").is_file() && path.join("src/lib.rs").is_file() {
            return Ok(path.canonicalize()?);
        }
    }
    Err(format!(
        "Ruvis development crate missing at {}. Set --ruvis-path or RUVIS_PATH",
        root.display()
    )
    .into())
}
fn toml_path(path: &Path) -> Result<String> {
    Ok(serde_json::to_string(
        path.to_str().ok_or("Expected a UTF-8 crate path")?,
    )?)
}

// Use only an explicitly supplied pair, never ambient PATH DLLs.
fn stage_angle(dir: &Path, host: &Path) -> Result<()> {
    if dir.as_os_str().is_empty() {
        return Err("RUVUE_ANGLE_DIR must name a trusted ANGLE directory".into());
    }
    let mut pair = Vec::new();
    for name in ["libEGL.dll", "libGLESv2.dll"] {
        let source = dir.join(name);
        let bytes = fs::read(&source)
            .map_err(|e| format!("Cannot stage ANGLE from {}: {e}", source.display()))?;
        if bytes.is_empty() {
            return Err(format!("Empty ANGLE library {}", source.display()).into());
        }
        pair.push((host.join(name), bytes));
    }
    for (dest, bytes) in pair {
        if fs::read(&dest).as_deref().ok() != Some(&bytes) {
            fs::write(dest, bytes)?;
        }
    }
    Ok(())
}

struct Built {
    binary: PathBuf,
    cached: bool,
    cache_info: Value,
    rebuilt: Vec<String>,
    _lease: fs::File,
    _lock: Option<fs::File>,
}

#[derive(Debug)]
pub(crate) struct RustFailure {
    pub diagnostics: Vec<Value>,
}
impl std::fmt::Display for RustFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for diagnostic in &self.diagnostics {
            writeln!(f, "{}", diagnostic["rendered"].as_str().unwrap_or_default())?;
            if let Some(raw) = diagnostic["rustc"]["rendered"].as_str() {
                write!(f, "{raw}")?;
            }
        }
        Ok(())
    }
}
impl std::error::Error for RustFailure {}

fn rust_diagnostic(
    o: &Options,
    module: &ruvue_compiler::rust::Module,
    host: &str,
    span: &Value,
) -> Option<Value> {
    if span["file_name"] != "main.rs" {
        return None;
    }
    let start = span["byte_start"].as_u64()? as usize;
    let length = (span["byte_end"].as_u64()? as usize).checked_sub(start)?;
    let (module, relative, end) = module.declarations().enumerate().find_map(|(i, m)| {
        let suffix = if i == 0 {
            String::new()
        } else {
            format!("_{i}")
        };
        let prefix = format!("\nmod rv_component{suffix} {{\n");
        let body = host.find(&prefix)? + prefix.len();
        // The generated host uses LF so changing an editor's line endings
        // doesn't rebuild the script. Diagnostics still use original bytes.
        let normalized = m.source.replace("\r\n", "\n");
        // emit_factory places an optional view_columns macro and a newline
        // before the user source. Neither belongs to the editor buffer.
        let generated = host.get(body..)?;
        let source_offset = generated.find(&format!("\n{normalized}\n"))? + 1;
        let relative = start.checked_sub(body + source_offset)?;
        let before = normalized.get(..relative)?;
        let lines = before.bytes().filter(|b| *b == b'\n').count();
        let extra = m
            .source
            .split_inclusive('\n')
            .take(lines)
            .filter(|line| line.ends_with("\r\n"))
            .count();
        let selected = normalized.get(relative..relative.checked_add(length)?)?;
        let begin = relative + extra;
        let mut end = begin;
        for c in selected.chars() {
            if c == '\n' && m.source.as_bytes().get(end) == Some(&b'\r') {
                end += 1;
            }
            end += c.len_utf8();
        }
        Some((m, begin, end))
    })?;
    let (path, byte) = match &module.external {
        Some(path) => (path, relative),
        None => (
            if module.path.as_os_str().is_empty() {
                &o.entry
            } else {
                &module.path
            },
            module.offset + relative,
        ),
    };
    let input = fs::read_to_string(path).ok()?;
    let before = input.get(..byte)?;
    let end_byte = byte + (end - relative);
    use editor::position;
    Some(json!({"file":path,"byte":byte,"endByte":end_byte,
        "line":before.bytes().filter(|&c|c==b'\n').count()+1,
        "column":before.rsplit('\n').next()?.chars().count()+1,
        "range":{"start":position(before),"end":position(input.get(..end_byte)?)},
        "label":span["label"],"primary":span["is_primary"]}))
}

fn build(
    o: &Options,
    engine: &str,
    source: &str,
    offline: bool,
    probe: bool,
    assets: &[packages::Asset],
    program: Option<&Program>,
) -> Result<(Option<Built>, Value)> {
    let checking = o.command == "check";
    let rust = program.and_then(|p| p.behavior.as_ref());
    let shared = program.is_none() || rust.is_some();
    let imports = program.map(|p| &p.native);
    let runtime = rust.is_some()
        || engine != "native"
        || program.is_none_or(|p| p.ui.nodes().iter().any(|n| n.primitive == "img"));
    let policy = cache::Cache::load()?;
    let stem = o.entry.file_stem().and_then(|s| s.to_str()).ok_or(USAGE)?;
    let mode = if offline {
        "preview"
    } else if probe {
        "probe"
    } else {
        "app"
    };
    let ruvis = crate_dir(o)?;
    let manifest = ruvis.as_ref().map(|p| p.join("Cargo.toml"));
    let generated = ruvue_build::renderer_host(source, manifest.as_deref())?;
    let source = generated.as_ref();
    let native = if !offline {
        o.project
            .as_ref()
            .map(|p| p.native())
            .transpose()?
            .flatten()
    } else {
        None
    };
    let ui_only = offline && imports.is_none_or(|i| i.is_empty());
    let mut api = if ui_only {
        vec!["ui".to_string()]
    } else {
        vec!["desktop".to_string()]
    };
    let explicit = o.host_features.is_some();
    let specialized;
    let source = if let Some(request) = &o.host_features {
        if o.renderer == "gles" || o.texture || o.complex_scripts {
            return Err(
                "Explicit --host-features currently requires software without --complex-scripts"
                    .into(),
            );
        }
        api = ruvue_build::host_features::resolve(request, ui_only)?;
        if let Some(root) = &ruvis {
            let table = fs::read_to_string(root.join("Cargo.toml"))?.parse::<toml::Table>()?;
            for f in &api {
                if table.get("features").and_then(|v| v.get(f)).is_none() {
                    return Err(format!(
                        "Selected Ruvis lacks feature {f}. Use a modular --ruvis-path"
                    )
                    .into());
                }
            }
        }
        specialized = ruvue_build::host_features::specialize(source, &api);
        specialized.as_str()
    } else {
        source
    };
    let mut target = policy.target(engine);
    if o.static_crt {
        target.push("static-crt");
    }
    // Identical generated programs share a Cargo unit regardless of their source directory.
    let mut digest = Sha256::new();
    digest.update(serde_json::to_vec(&(
        if engine == "quickjs" && !o.release {
            "host-v2-qjs"
        } else {
            "host-v1"
        },
        o.network_images,
        o.texture,
        o.texture && o.command == "tree",
        engine,
        mode,
        &o.renderer,
        o.release,
        &ruvis,
        &native,
        (dynamic::root(), dynamic::VERSION),
        &target,
        &policy.root,
    ))?);
    if ruvis.is_none() {
        digest.update(b"ruvis-registry-0.2.3");
    }
    if explicit {
        digest.update(b"host-features-v1");
        digest.update(serde_json::to_vec(&api)?);
    }
    if o.complex_scripts {
        digest.update(b"complex-scripts");
    }
    for a in assets {
        digest.update(serde_json::to_vec(&(&a.key, &a.mode, &a.sha256))?);
    }
    let extra = if rust.is_some() {
        packages::direct_dependencies(o, None)?
    } else if let Some(bindings) = imports.filter(|v| !v.is_empty()) {
        packages::native_dependencies(o, bindings)?
    } else {
        toml::Table::new()
    };
    if !extra.is_empty() {
        digest.update(serde_json::to_vec(&extra)?);
    }
    if rust.is_some() {
        digest.update(b"rust-view-v1");
        digest.update(o.entry.canonicalize()?.to_string_lossy().as_bytes());
    } else {
        digest.update(source.as_bytes());
    }
    digest.update([o.dynamic_view as u8, o.console as u8, o.size as u8]);
    let hash = format!("{:x}", digest.finalize())[..32].to_owned();
    let name = format!("ruvue-{hash}");
    let lease = policy.lease(&hash)?;
    let host = policy.host(&hash);
    let lock = policy.open(&hash)?;
    let export = env::var_os("RUVUE_OUTPUT_DIR")
        .map(|d| PathBuf::from(d).join(format!("ruvis-{mode}-{stem}-{engine}-{hash}")));
    let mut features = vec![];
    if o.renderer == "gles" {
        features.push("gles");
    }
    if o.texture {
        features.push("texture-d3d11");
        if o.command == "tree" {
            features.push("texture-tree");
        }
    }
    if o.network_images && runtime {
        features.push("network-images");
    }
    if o.complex_scripts {
        features.push("ruvis/complex-scripts");
    }
    let defaults = if explicit {
        "default-features=false,"
    } else {
        ""
    };
    let feature_list = serde_json::to_string(&api)?;
    let mut manifest = format!(
        r#"[workspace]
[package]
name="{name}"
version="0.0.0"
edition="2024"
publish=false
[[bin]]
name="{name}"
path="main.rs"
[profile.dev]
debug=0
incremental=false
[dependencies]
ruvis={{{},{defaults}features={feature_list}}}
"#,
        match &ruvis {
            Some(path) => format!("path={}", toml_path(path)?),
            None => "version=\"=0.2.3\"".to_string(),
        }
    );

    if let Some((package, path)) = native {
        writeln!(
            manifest,
            "ruvue-host={{package={package:?},path={}}}",
            toml_path(&path)?
        )?;
    }
    if offline {
        manifest.push_str("tiny-skia=\"0.12\"\n");
    }
    if shared {
        manifest.push_str("serde={version=\"1\", features=[\"derive\"]}\n");
    }
    if shared || offline || engine != "native" {
        manifest.push_str("serde_json=\"1\"\n")
    }
    if engine == "native" && runtime {
        let (key, value) = dynamic::dependency("ruvue-runtime")?;
        writeln!(
            manifest,
            "ruvue-runtime={{{key}={}}}",
            toml::Value::String(value)
        )?;
    }
    if rust.is_some() && engine == "native" {
        features.push("script");
        manifest = manifest.replace("incremental=false", "incremental=true");
    }
    if engine != "native" {
        features.push("script");
        if engine == "v8" {
            features.push("v8")
        }
        for name in ["runtime", engine] {
            let (key, value) = dynamic::dependency(&format!("ruvue-{name}"))?;
            writeln!(
                manifest,
                "ruvue-{name}={{{key}={}}}",
                toml::Value::String(value)
            )?;
        }
    }
    writeln!(
        manifest,
        "[features]\nscript=[]\nv8=[]\ndefault={features:?}"
    )?;
    if !offline {
        writeln!(manifest, "gles=[\"ruvis/gles\"]")?;
    } else {
        writeln!(manifest, "gles=[]")?;
    }
    if o.texture {
        writeln!(
            manifest,
            "texture-d3d11=[\"ruvis/texture-d3d11\",\"ruvue-runtime/texture\"]\ntexture-tree=[]"
        )?;
    } else {
        writeln!(manifest, "texture-d3d11=[]\ntexture-tree=[]")?;
    }
    if o.network_images && runtime {
        writeln!(
            manifest,
            "network-images=[\"ruvue-runtime/network-images\"]"
        )?;
    }
    let aliases = packages::merge_native(&mut manifest, extra)?;
    if o.size {
        manifest.push_str(include_str!("../size-profile.toml"));
    }
    // Give debug QuickJS the same interpreter budget as a release host.
    if engine == "quickjs" && !o.release {
        writeln!(manifest, "[profile.dev.package.rquickjs-sys]\nopt-level=2")?;
    }
    builder::notices(&host)?;
    let notice = if let Some(path) = &ruvis {
        let license = path.join("LICENSE");
        fs::read_to_string(&license)
            .map_err(|e| format!("Cannot read Ruvis license {}: {e}", license.display()))?
    } else {
        include_str!("../LICENSE-Ruvis.txt").to_owned()
    };
    builder::update(&host.join("LICENSE-Ruvis.txt"), &notice)?;
    let path = host.join("Cargo.toml");
    let manifest_changed = builder::update_changed(&path, &manifest)?;
    let source_changed =
        builder::update_changed(&host.join("main.rs"), &format!("{source}{aliases}"))?;
    let mut cmd = Command::new("cargo");
    cmd.args([if checking { "check" } else { "rustc" }, "--manifest-path"])
        .arg(path)
        .arg("--target-dir")
        .arg(&target)
        .arg(if rust.is_some() {
            "--message-format=json"
        } else {
            "--message-format=json-render-diagnostics"
        })
        .arg("--bin")
        .arg(&name)
        .env(
            "CARGO_INCREMENTAL",
            if rust.is_some() && !o.release {
                "1"
            } else {
                "0"
            },
        );
    if o.release {
        cmd.arg("--release");
    }
    if o.static_crt {
        let triple = crate::project::crt_target()?;
        cmd.args(["--target", triple])
            .env("RUVUE_INTERNAL_CRT_TARGET", triple)
            .env("RUSTC_WRAPPER", env::current_exe()?);
        if let Some(wrapper) = env::var_os("RUSTC_WRAPPER").filter(|v| !v.is_empty()) {
            cmd.env("RUVUE_INTERNAL_CRT_NEXT", wrapper);
        }
    }
    if !checking && cfg!(target_env = "msvc") && !o.release {
        cmd.args([
            "--",
            "-C",
            "link-arg=/DEBUG:NONE",
            "-C",
            "link-arg=/INCREMENTAL:NO",
        ]);
    }
    // Keep failed hosts discoverable so they can be pruned after an interrupted build.
    if !host.join(".ruvue-host-v1.json").is_file() {
        policy.record(&hash, engine, o.release, o.static_crt, mode, 0)?;
    }
    let out = cmd.output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let messages = || {
        stdout
            .lines()
            .filter_map(|s| serde_json::from_str::<Value>(s).ok())
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        if o.complex_scripts && err.contains("complex-scripts") && err.contains("feature") {
            return Err(format!("The selected renderer must provide ruvis/complex-scripts. Use --ruvis-path with a compatible Ruvis checkout or omit --complex-scripts.\n{err}").into());
        }
        if let Some(m) = rust {
            let mut diagnostics = vec![];
            for diag in messages().filter(|v| v["message"]["level"] == "error") {
                let msg = &diag["message"];
                let mut spans = msg["spans"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|_| diag["target"]["name"] == name)
                    .filter_map(|s| rust_diagnostic(o, m, source, s))
                    .collect::<Vec<_>>();
                let code = msg["code"]["code"].as_str().unwrap_or("rustc");
                let text = format!("{code} {}", msg["message"].as_str().unwrap_or_default());
                let mut d = if let Some(i) = spans.iter().position(|s| s["primary"] == true) {
                    let mut d = spans.remove(i);
                    d["rendered"] = json!(format!(
                        "{}:{}:{} {text}",
                        d["file"].as_str().unwrap_or_default(),
                        d["line"],
                        d["column"]
                    ));
                    d
                } else {
                    json!({"rendered":text})
                };
                d["code"] = json!("RV9002");
                d["severity"] = json!("error");
                d["rustcCode"] = json!(code);
                d["message"] = json!(text);
                d["related"] = json!(spans);
                d["rustc"] = msg.clone();
                diagnostics.push(d);
            }
            if !diagnostics.is_empty() {
                diagnostics.sort_by_key(|d| d["file"].is_null());
                return Err(RustFailure { diagnostics }.into());
            }
        }
        return Err(err.trim().to_owned().into());
    }
    if explicit {
        let mut artifacts = messages()
            .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"] == "ruvis");
        let first = artifacts.next().ok_or("Missing Ruvis feature report")?;
        if artifacts.next().is_some() {
            return Err("Multiple Ruvis artifacts. Check application dependencies with cargo tree -e features".into());
        }
        let actual: Vec<String> = serde_json::from_value(first["features"].clone())?;
        ruvue_build::host_features::verify(&api, &actual)?;
    }
    let report = if o.json {
        let mut report = toolchain::host(messages());
        if explicit {
            report["hostFeatures"] = json!(api);
        }
        report
    } else {
        Value::Null
    };
    if checking {
        return Ok((None, report));
    }
    let rebuilt: Vec<String> = messages()
        .filter(|v| v["reason"] == "compiler-artifact" && v["fresh"] == false)
        .filter_map(|v| v["target"]["name"].as_str().map(str::to_owned))
        .collect();
    let msg = messages()
        .find(|v| v["target"]["name"] == name && v["executable"].is_string())
        .ok_or("Missing Ruvis executable")?;
    let artifact = PathBuf::from(msg["executable"].as_str().unwrap());
    let binary = host.join(format!("app{}", env::consts::EXE_SUFFIX));
    let fresh = msg["fresh"] == true;
    let mut linked = host.join(".linked").is_file();
    let missing = !binary.is_file();
    if !fresh || missing {
        if binary.exists() {
            fs::remove_file(&binary)?;
        }
        linked = fs::hard_link(&artifact, &binary).is_ok();
        if linked {
            fs::write(host.join(".linked"), "")?;
        } else {
            if host.join(".linked").exists() {
                fs::remove_file(host.join(".linked"))?;
            }
            fs::copy(&artifact, &binary)?;
        }
    }
    if o.renderer == "gles"
        && let Some(dir) = env::var_os("RUVUE_ANGLE_DIR")
    {
        stage_angle(Path::new(&dir), &host)?;
    }
    let mut assets_fresh = packages::stage(&host, assets)?;
    if !shared && o.project.is_some() {
        let resources = serde_json::to_string_pretty(
            &assets
                .iter()
                .map(|a| json!({"key":a.key,"mode":a.mode,"sha256":a.sha256}))
                .collect::<Vec<_>>(),
        )?;
        let index = host.join("resources.json");
        assets_fresh &= fs::read_to_string(&index).ok().as_ref() == Some(&resources);
        builder::update(&index, &resources)?;
    }
    let extra = if linked {
        0
    } else {
        artifact.metadata()?.len()
    };
    policy.record(&hash, engine, o.release, o.static_crt, mode, extra)?;
    let binary = if let Some(dest) = export {
        fs::create_dir_all(&dest)?;
        let executable = dest.join(format!("{stem}{}", env::consts::EXE_SUFFIX));
        for file in [
            "LICENSE-Ruvue.txt",
            "LICENSE-Ruvis.txt",
            "resources.json",
            "libEGL.dll",
            "libGLESv2.dll",
        ] {
            if host.join(file).is_file() {
                builder::copy_changed(&host.join(file), &dest.join(file))?;
            }
        }
        packages::stage(&dest, assets)?;
        builder::copy_changed(&binary, &executable)?;
        executable
    } else {
        binary
    };
    let mut reasons = Vec::new();
    if manifest_changed {
        reasons.push("manifest-written");
    }
    if source_changed {
        reasons.push("host-source-written");
    }
    if missing {
        reasons.push("host-executable-absent");
    }
    if !fresh {
        reasons.push("cargo-rebuilt-host");
    }
    if rebuilt.iter().any(|target| target != &name) {
        reasons.push("cargo-rebuilt-dependencies");
    }
    if !assets_fresh {
        reasons.push("assets-staged");
    }
    Ok((
        Some(Built {
            binary,
            cached: fresh && assets_fresh && !missing,
            cache_info: json!({"key":hash,"mode":mode,"engine":engine,"renderer":o.renderer,
            "profile":if o.size {"size"}else if o.release {"release"}else{"dev"},"staticCrtRequested":o.static_crt,"cargoFresh":fresh,"changes":reasons}),
            rebuilt,
            _lease: lease,
            _lock: rust.is_some().then_some(lock),
        }),
        report,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_override_requires_a_real_crate_and_never_falls_back() {
        let absent = env::temp_dir().join(format!("ruvue-missing-renderer-{}", std::process::id()));
        assert!(!absent.exists());
        assert!(resolve_crate_dir(absent).is_err());
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/ruvue");
        assert_eq!(
            resolve_crate_dir(local.clone()).unwrap(),
            local.canonicalize().unwrap()
        );
    }

    #[test]
    fn angle_staging_requires_both_files_before_writing() {
        let tmp = env::temp_dir().join(format!("ruvue-angle-{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let host = tmp.join("app");
        fs::create_dir(&host).unwrap();
        assert!(stage_angle(Path::new(""), &host).is_err());
        fs::write(tmp.join("libEGL.dll"), b"egl").unwrap();
        assert!(stage_angle(&tmp, &host).is_err());
        assert!(!host.join("libEGL.dll").exists());
        fs::write(tmp.join("libGLESv2.dll"), b"gles").unwrap();
        stage_angle(&tmp, &host).unwrap();
        assert_eq!(fs::read(host.join("libEGL.dll")).unwrap(), b"egl");
        assert_eq!(fs::read(host.join("libGLESv2.dll")).unwrap(), b"gles");
        fs::remove_dir_all(tmp).unwrap();
    }
}
