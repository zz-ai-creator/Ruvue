//! Assemble the CLI surface. Domain modules own the declarations.
use crate::{css_contract, elements, event_contract, web_api};
use ruvue_backend_ruvis::{Program, binary};
use ruvue_compiler::elements::TAGS;
use serde_json::{Value, json};

pub(crate) const COMMANDS: &[&str] = &[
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

pub(crate) fn capabilities() -> Value {
    let protocol: Value =
        serde_json::from_str(include_str!("ruvis_protocol.json")).expect("valid protocol");
    let actions = protocol["examples"]
        .as_object()
        .unwrap()
        .keys()
        .collect::<Vec<_>>();

    let renderers: &[&str] = if cfg!(windows) && ruvue_build::supports_hardware_reporting() {
        &["software", "gpu"]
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
        "customPropertyBindings": {
            "form": "style object",
            "values": ["number", "px", "percent"],
            "targets": binary::scalar::CSS_MEASURES,
            "math": ["calc", "min", "max", "clamp"],
        },
        "staticObjectBindings": ["v-bind", "v-on"],
        "templateLiterals": true,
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
        "viewEdits": {
            "requiresSameBuildConfiguration": true,
            "requiresRegisteredBehavior": true,
            "rustCompilation": false,
            "linking": false,
        },
    });
    rust_view["componentRoot"] = json!({
        "class": true,
        "style": true,
        "attributes": ["id", "lang", "dir", "role", "tabindex", "for", "accessible-label", "aria-*", "disabled", "readonly", "required", "placeholder", "title", "data-*"],
        "listeners": ["click", "focus", "blur", "pointerenter", "pointerleave", "keydown.*", "keyup.*", "beforeinput", "input", "change", "search"],
        "declaredPropsAndEventsFirst": true,
        "duplicateRootListeners": false,
        "independentNativeListeners": true,
        "synchronousModifiers": ["prevent", "stop", "once"],
        "vShow": true,
    });
    rust_view["slotData"] = json!({
        "patterns": ["flat", "alias"],
        "values": ["literal", "row", "rowField", "index", "suppliedScalarProp"],
        "readOnly": true,
        "privateProviderState": false,
    });
    rust_view["limits"] = json!({
        "componentRefs": true,
        "automaticUpdateEvents": true,
        "modelModifiers": {"lazy":["text","search","url","tel","email","textarea"]},
        "dynamicSlotNames": false,
        "slotProps": true,
        "crossPackageRust": true,
        "mixedScripts": true,
    });
    rust_view["externalRows"] =
        json!({"macro":"view_columns!","readOnly":true,"aliases":true,"types":"scalar"});
    rust_view["check"] = json!({"strict":"--strict","warningCodes":["RV9101","RV9102"],"modes":["full","fast","ui","mount","scenario"]});
    rust_view["release"] = json!({"viewFormat":binary::format_name(),"debugView":"emit --json","native":"static","dynamic":"--dynamic-view","console":"--console","size":"--size","staticCrt":"--static-crt"});
    rust_view["release"]["viewFormats"] = json!([binary::format_name()]);
    let mut capabilities = json!({
        "backend":"ruvis",
        "contract":1,
        "developmentHost":{"irVersion":Program::DEVELOPMENT_IR_VERSION,
            "selection":["auto","required","off"]},
        "desktopRenderers":renderers,
        "networkImages":{"default":false,
            "flag":"--network-images",
            "schemes":["http","https"],
            "maxBytes":33554432},
        "commands":COMMANDS,
        "starter":{"defaultLanguage":"rust",
            "languages":{"rust":["native"],
                "ts":["quickjs","v8"],
                "js":["quickjs","v8"]}},
        "elements":TAGS,
        "elementContracts":elements::contracts(),
        "engines":["native","quickjs","v8"],
        "rustView":rust_view,
        "checkEmitRust":{"command":"check --emit-rust --json","field":"rust","checkMode":"full"},
        "batchEmission":{"command":"check --emit-rust --batch --json","request":"ndjson","firstId":0,"reply":"check","payload":"rustBytes","reuse":"rustSha256","end":"completed"},
        "batchDiagnostics":{"commands":["context --batch --json","check --fast --batch --json"],"protocol":"ndjson","firstId":0,"reply":"diagnostics","end":"completed"},
        "cssReference":{"command":"check --css-reference --json","executable":"RUVUE_CSS_REFERENCE","optional":true},
        "cssLite":css_contract::summary(),
        "actions":actions,
        "scenario":protocol,
        "testMatrix":{"option":"--matrix","exclusiveWith":["--scenario","--watch","--ui"],
            "required":["id","scenario"],"optional":["theme","motion","width","height","scale"],
            "isolation":"process","results":["id","exitCode","result"]},
        "themes":["system","light","dark"],
        "motion":["system","reduce","no-preference"],
        "advanceMs":{"commands":["tree","render"],
            "max":3600000},
        "resolution":{"prefixes":["./","../","@/","@assets/"],
            "component":[".rv",".vue",".ruvue"],
            "script":[".ts",".js"],
            "native":[".rs"],
            "style":[".css"],
            "image":[".png",".jpg",".jpeg",".webp",".svg"],
            "public":["exports","components","modules","scripts","styles","images"],
            "aliases":"package.metadata.ruvue.alias"},
        "modules":{"ruvue/bridge":["on"]},
        "components":["defineProps","withDefaults","defineModel","defineEmits","defineExpose","slot","$slots","onUnmounted","useTemplateRef","useId","provide","inject"],
        "directives":["v-bind","v-on","v-model","v-if","v-for","v-show"],
        "accessibility":["aria-label","accessible-label","role","aria-modal","aria-sort","aria-busy","aria-pressed","aria-expanded","aria-selected","aria-multiselectable","aria-activedescendant","aria-checked","aria-controls","aria-owns","aria-haspopup","aria-disabled","aria-valuetext","aria-invalid","id","for","required","aria-required","aria-labelledby","aria-describedby","aria-orientation","aria-valuemin","aria-valuemax","aria-valuenow","tabindex"],
        "keyboard":{"events":["keydown","keyup"],
            "modifiers":["once","capture","passive","stop","prevent","self","ctrl","shift","alt","meta","exact"],
            "keys":["arrow-down","arrow-up","arrow-left","arrow-right","escape","home","end","page-down","page-up","enter","space","tab","backspace","delete","insert","context-menu","pause","caps-lock","num-lock","scroll-lock","print-screen","clear","process","dead","unidentified"],
            "aliases":["up","down","left","right","esc"],"functionKeys":[1,24],"singleCharacter":true},
        "dynamicStyles":{"keys":["camelCase","kebab-case"],
            "arrays":true,
            "paint":["color","background","background-color"],
            "lengthUnits":["px","%"],
            "numericLength":"logical-px"}
    });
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
    let view_events = ruvue_compiler::events::ALL
        .iter()
        .flat_map(|spec| spec.interface.split('|'))
        .chain(["Event", "UIEvent", "CustomEvent", "MediaQueryListEvent"])
        .collect::<std::collections::BTreeSet<_>>();
    capabilities["scriptHost"] = json!({
        "revision":10,"rust":"Tasks::host","rendererVersion":"0.2.6",
        "document":web_api::document(),
        "scriptDispatch":{"constructors":["Event","CustomEvent"],"defaultViewConstructors":view_events,"target":"WebElement","method":"dispatchEvent","activationMethod":"click","route":"logical ancestors","synchronous":true,"trusted":false,"platformDefaultActions":false,"activation":{"event":"click","interfaces":["MouseEvent","PointerEvent"],"choice":true,"form":true},"listeners":"worker addEventListener","platformListeners":"synchronous","rustSubscription":"deferred notice"},
        "desktop":{"eventsRequires":"desktop-events 1","registryEvents":true,"instances":"same entry, independent workers","watch":false,"maxWindows":64,"eventCapacity":128,"messageBytes":65536,"ownership":"opener or direct child","close":"guard request then resolve, close bypasses guard","coordinates":"physical","observation":"windowState"},
        "input":{"listeners":["shortcut","clearShortcuts","gesture","contact","touch","dragSource","drop","events","unlisten"],"unlistenRequires":"listener-lifecycle 1","eventCapacity":128,"testActions":["contact","dragOverText","dropText"],"scope":"mounted node"},
        "graphics":{"contextBatch":{"method":"native.submitCanvas","limit":128,"result":"boolean","commands":"CanvasStep"},"batchLimit":4096,"canvas":"full frame","drawing":"retained","export":"png up to 512x512","units":"logical px"},
        "motion":{"layer":2147483648u32,"tracks":["opacity","translate","rotate","scale"],"rotate":"radians","time":"ms","controls":["play","update","pause","resume","sample","presented","cancel","freeze"],"requires":"motion-tracks 1"},"runtime":["native","quickjs","v8"],
        "rustTasks":["after","every","debounce","throttle","cancel","pending","after_frame","on_notify","after_action","set_timeout_action","watch_host","on_web_ready","listen_document","click","dispatch_event","latest","ordered"],
        "window":{"desktopOnly":true,"returns":"queued","commands":["title","minimize","maximize","restore","visible","focus","close","fullscreen","decorations","resizable","resize","limits","monitor","drag","redraw","updateInterval"]},
        "clipboard":{"methods":["readText","writeText"],"desktopOnly":true,"format":"text/plain","maxBytes":1048576,"explicit":true},
        "collection":{"target":"empty div","key":"u32","range":"zero-based half-open","maxRows":100000,"maxCells":65536},
        "diagnostics":{"scope":"window","samples":"latest","unit":"ns","default":false},
        "native":{"collection":"Collection","profile":"boolean","listen":"Listener","canvas":"Paint[]","drawing":"Draw[]","motion":"Motion","pick":"Pair","announce":"[string,boolean]","measure":"number | null","report":null,"nextFrame":null,"cut":null,"copy":null,"paste":null},
        "results":["pick","data","applied","unchanged","rejected","cancelled","unsupported","point","metrics","text"],
        "snapshots":["viewport"],"snapshotClock":"last presented frame"
    });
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
    capabilities["keyboard"]["interface"] =
        json!(ruvue_compiler::events::Kind::Keydown.spec().interface);
    capabilities["keyboard"]["code"] = json!({"requires":"physical-key-listener 1","fallback":""});
    capabilities["keyboard"]["location"] =
        json!({"source":"physical code","fallback":0,"left":1,"right":2,"numpad":3});
    capabilities["scriptHost"]["webGlobals"] = json!(ruvue_compiler::web_globals());
    capabilities["scriptHost"]["document"]["clipboard"] =
        capabilities["scriptHost"]["clipboard"].clone();
    capabilities["scriptHost"]["collection"]["navigation"] = json!({
        "rust":["scroll_to","scroll_to_index","scroll_to_key"],
        "directRequires":"list-navigation 1","fallback":"logical offset"
    });
    capabilities["scriptHost"]["diagnostics"]["frameTrace"] = json!({
        "enable":"RUVUE_FRAME_TRACE=1","desktop":true,"output":"stderr"
    });
    capabilities["complexScripts"] = json!({"flag":"--complex-scripts","default":true,"requires":"Ruvis skia-paragraph and skia-icu-data, Skia textlayout, matching icudtl.dat on Windows","evidence":"toolchain.host.complexScripts"});
    capabilities["tabBoundary"] = json!("exit");
    capabilities["tabBoundaries"] = json!(["exit", "stop", "cycle"]);
    capabilities["eventContract"] = event_contract::contract();
    capabilities["cssContract"] = crate::css_contract::index();
    capabilities
}
