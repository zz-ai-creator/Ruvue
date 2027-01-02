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

    let renderers: &[&str] = if ruvue_build::supports_hardware_reporting() {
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
        "tasks": {"parameter":"&mut Tasks<State>", "methods":["debounce","throttle","after","every","ordered","latest","load_font","cancel","pending","on_notify","after_frame"],"checkpoint":"awaitTasks"},
        "watch": true,
        "uiCheck":{"command":"check --ui --json","compare":"--expect-host","field":"hostFingerprint","nativeChecked":false},
        "components": ["Props", "Models", "Emit", "slot"],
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
    rust_view["windowRuntime"] = json!({
        "identity":"opaque run and serial, never resolve display strings",
        "capacity":{"windows":64,"eventsPerWindow":128,"appEvents":128,"messageBytes":65536},
        "messages":"opener/child only, reject at 127 queued events, reserve close slot",
        "quit":"reverse creation order, cancellable per window, no rollback of closed windows",
        "termination":"last window retires services, WindowAllClosed only outside quit, then Quit",
        "unsupported":["before-quit","will-quit","independent event loops"]
    });
    rust_view["signals"] = json!({
        "rust":"app::Signal<T>","scope":"shared handle, App::provide/shared for per-run stores",
        "read":{"get":"clone value","snapshot":"Arc<T>","subscribe":"projected Rust getter only"},
        "write":{"set":"PartialEq, distinct only","update":"Clone, atomic, always publishes, no locks or signal access in callback"},
        "batch":"app::batch, outermost thread-local wake coalescing, values immediately visible",
        "delivery":"one lazy task route per view, latest value, no automatic subscriptions in actions or init",
        "lifetime":"dependencies replaced on getter evaluation and removed on unmount"
    });
    rust_view["template"] = json!({"content":["empty","text","element","component","fragment"],"requiredRoot":false,"document":["html","body"],"launch":["title","width","height"],"entryInitializer":"init(&app::Host)","fragmentFallthrough":false,"templateAttributes":"document only, excluded when imported"});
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
        "displayResources":{"register":"ruvue::resources::set_resource_provider","provider":"ruvue::resources::ResourceProvider",
            "registration":"once-before-run-exclusive-with-set_image_loader","builtInNetwork":false,"fallback":false,
            "identity":"package manifest key or canonical URL href","package":["asset:///","/assets/","@assets/"],
            "external":"authority URL without credentials, whitespace, controls or backslashes; application authorizes schemes and origins",
            "denied":["file","data","javascript","blob","about","absolute filesystem paths"],
            "Image":{"uses":["img.src","background-image:url()"],"background":"single cover no-repeat div","maxBytes":33554432,"delivery":"shared image worker"},
            "Font":{"uses":["ruvue::resources::font_face","Tasks::load_font","@font-face"],
                "maxBytes":16777216,"maxFacesPerDocument":16,
                "native":{"sync":"ruvue::resources::font_face","async":"Tasks::load_font","arguments":["key","family","source","manifest","apply"],"replacement":"latest per task key","registration":"explicit document.fonts.add"},
                "cssFontFace":{"scope":"top-level","family":"one supported non-generic ASCII identifier per face","src":"1–8 ordered url() candidates, unsupported format hints skipped, retry on load or decode failure","formats":["truetype","opentype"],"fontStyle":["normal"],"fontWeight":["normal","bold","integer 1–1000","two endpoints 1–1000"],"variation":"wght clamped to matched range unless explicitly set","fontDisplay":["swap"],"delivery":"on mounted style use, asynchronous registration, fallback while pending or failed","familyList":"ordered","reject":["local()","unicode-range","conditional rules","overlapping weight descriptors","conflicting automatic wght coordinates in one run"]}}},
        "imageLoader":{"register":"ruvue::set_image_loader","provider":"ruvue::ImageLoader",
            "scope":"process","registration":"once-before-run","builtInNetwork":false,
            "requiresProvider":["http","https","custom-url","external-package-key"],
            "withoutProvider":"image-error","fallback":false,"maxBytes":33554432},
        "commands":COMMANDS,
        "starter":{"defaultLanguage":"rust",
            "languages":{"rust":["native"]}},
        "elements":TAGS,
        "elementContracts":elements::contracts(),
        "engines":["native"],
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
            "native":[".rs"],
            "style":[".css"],
            "image":[".png",".jpg",".jpeg",".webp",".svg"],
            "public":["components","styles","images","fonts"],
            "font":[".ttf",".otf"],"displayResourcePrefixes":{"image":["asset:///","/assets/"],"font":["asset:///","/assets/"],"scope":"current package asset root, no host, no query or fragment"},
            "aliases":"package.metadata.ruvue.alias"},
        "components":["Props","Models","Emit","slot"],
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
    capabilities["nativeHost"] = json!({
        "revision":14,"driver":{"requires":"desktop-capabilities 1","source":"ruvis::desktop::capabilities","unsupported":"Unsupported","missingObservation":"Unavailable"},"rust":"Tasks::host","rendererVersion":"0.2.6",
        "document":web_api::document(),
        "desktop":{"frameRequires":"desktop-frame 1","screen":{"rust":"BrowserWindow::screen()","scope":"window observation stream","displayId":"event loop, stable across enumeration reorder","coordinates":"desktop DIP, anchored at primary display","refresh":"query_snapshot, no polling","windowsOnly":["cursor","work_area","set_bounds","set_position","set_size"]},"eventsRequires":"desktop-events 1","registryEvents":true,"instances":"compiled component factories selected at entry initialization, independent workers","shared":"App::provide/shared per run","messages":["Text","Bytes","Integer","Flag"],"watch":false,"maxWindows":64,"eventCapacity":128,"messageBytes":65536,"ownership":"opener or direct child","close":"guard request then resolve, destroy bypasses guard","coordinates":"DIP client, physical snapshot","observation":"WindowSnapshot"},
        "input":{"listeners":["shortcut","clearShortcuts","gesture","contact","touch","dragSource","drop","events","unlisten"],"unlistenRequires":"listener-lifecycle 1","eventCapacity":128,"testActions":["contact","dragOverText","dropText"],"scope":"mounted node"},
        "graphics":{"contextBatch":{"method":"Element::submit_canvas","limit":128,"result":"bool","commands":"Vec<Paint>"},"batchLimit":4096,"canvas":"full frame","drawing":"retained","export":"png up to 512x512","units":"logical px"},
        "motion":{"layer":2147483648u32,"tracks":["opacity","translate","rotate","scale"],"rotate":"radians","time":"ms","controls":["play","update","pause","resume","sample","presented","cancel","freeze"],"requires":"motion-tracks 1"},"runtime":["native"],
        "rustTasks":["after","every","debounce","throttle","cancel","pending","after_frame","on_notify","after_action","set_timeout_action","watch_host","on_web_ready","listen_document","click","dispatch_event","latest","ordered"],
        "shell":{"requires":"desktop-shell 1","platform":"Windows","menu":"flat pointer popup, no roles, scripts or submenus","tray":"window-owned, one icon, no background service","events":["menuClosed","menuFailed","trayReady","trayClick","trayFailed","trayRemoved"]},
        "nativeTheme":{"rust":"BrowserWindow::native_theme()","source":"window observation","events":["nativeThemeUpdated"],"override":false},
        "window":{"desktopOnly":true,"commandResult":"queued, not completion","observationResult":"latest native snapshot or registry, missing state is Unavailable","transitionEvents":["displayAdded","displayRemoved","displayMetricsChanged","show","hide","focus","blur","minimize","restore","maximize","unmaximize","enterFullScreen","leaveFullScreen","move","resize"],"observations":["get_bounds","get_content_bounds","get_position","get_size","get_content_size","is_destroyed","is_visible","is_focused","is_minimized","is_maximized","is_full_screen","get_parent_window","get_child_windows"],"commands":["set_bounds","set_position","set_size","show","hide","focus","minimize","restore","maximize","unmaximize","set_resizable","set_title","set_content_size","close","destroy","set_full_screen","request_redraw","query_snapshot","guard_close","resolve_close","post_message"]},
        "clipboard":{"methods":["readText","writeText"],"desktopOnly":true,"format":"text/plain","maxBytes":1048576,"explicit":true},
        "collection":{"target":"empty div","key":"u32","range":"zero-based half-open","maxRows":100000,"maxCells":65536},
        "diagnostics":{"scope":"window","samples":"latest","unit":"ns","default":false},
        "native":{"collection":"Collection","profile":"bool","listen":"Listener","paint":"Vec<Paint>","draw":"Vec<Draw>","motion":"Motion","pick":"[f32; 2]","announce":"(String, bool)","measure":"Option<f32>","report":null,"next_frame":null,"cut":null,"copy":null,"paste":null},
        "nativeResult":"Option<u64>",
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
    capabilities["nativeHost"]["document"]["clipboard"] =
        capabilities["nativeHost"]["clipboard"].clone();
    capabilities["nativeHost"]["collection"]["navigation"] = json!({
        "rust":["scroll_to","scroll_to_index","scroll_to_key"],
        "directRequires":"list-navigation 1","fallback":"logical offset"
    });
    capabilities["nativeHost"]["diagnostics"]["frameTrace"] = json!({
        "enable":"RUVUE_FRAME_TRACE=1","desktop":true,"output":"stderr"
    });
    capabilities["complexScripts"] = json!({"flag":"--complex-scripts","default":true,"requires":"Ruvis skia-paragraph and skia-icu-data, Skia textlayout, matching icudtl.dat on Windows","evidence":"toolchain.host.complexScripts"});
    capabilities["liteContract"] = crate::lite::policy().clone();
    capabilities["tabBoundary"] = json!("exit");
    capabilities["tabBoundaries"] = json!(["exit", "stop", "cycle"]);
    capabilities["eventContract"] = event_contract::contract();
    capabilities["cssContract"] = crate::css_contract::index();
    capabilities
}
