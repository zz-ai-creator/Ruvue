# Lite API and event index

Generated from the CLI. [AI contract](lite.json) · [Capabilities](capabilities.json)

Discovery grants no access. Validate the complete call on the target platform. Driver prerequisites alone do not prove runtime support.

```sh
ruvue api lite --json
ruvue api web.Document.querySelector --platform windows --arguments '[".item"]' --json
ruvue api event.input --json
```

| Member | Module | Rust binding | WebRef relation |
|---|---|---|---|
| `electron.BrowserWindow.center` | electron/base-window | `BrowserWindow::center` | — |
| `electron.BrowserWindow.close` | electron/base-window | `BrowserWindow::close` | — |
| `electron.BrowserWindow.constructor` | electron/browser-window | `BrowserWindow::new` | — |
| `electron.BrowserWindow.destroy` | electron/base-window | `BrowserWindow::destroy` | — |
| `electron.BrowserWindow.focus` | electron/base-window | `BrowserWindow::focus` | — |
| `electron.BrowserWindow.fromId` | electron/browser-window | `App::from_id` | — |
| `electron.BrowserWindow.getAllWindows` | electron/browser-window | `App::get_all_windows` | — |
| `electron.BrowserWindow.getBounds` | electron/base-window | `BrowserWindow::get_bounds` | — |
| `electron.BrowserWindow.getChildWindows` | electron/base-window | `BrowserWindow::get_child_windows` | — |
| `electron.BrowserWindow.getContentBounds` | electron/base-window | `BrowserWindow::get_content_bounds` | — |
| `electron.BrowserWindow.getContentSize` | electron/base-window | `BrowserWindow::get_content_size` | — |
| `electron.BrowserWindow.getParentWindow` | electron/base-window | `BrowserWindow::get_parent_window` | — |
| `electron.BrowserWindow.getPosition` | electron/base-window | `BrowserWindow::get_position` | — |
| `electron.BrowserWindow.getSize` | electron/base-window | `BrowserWindow::get_size` | — |
| `electron.BrowserWindow.getTitle` | electron/base-window | `BrowserWindow::get_title` | — |
| `electron.BrowserWindow.hide` | electron/base-window | `BrowserWindow::hide` | — |
| `electron.BrowserWindow.id` | electron/browser-window | `BrowserWindow::id` | — |
| `electron.BrowserWindow.isAlwaysOnTop` | electron/base-window | `BrowserWindow::is_always_on_top` | — |
| `electron.BrowserWindow.isDestroyed` | electron/base-window | `BrowserWindow::is_destroyed` | — |
| `electron.BrowserWindow.isFocused` | electron/base-window | `BrowserWindow::is_focused` | — |
| `electron.BrowserWindow.isFullScreen` | electron/base-window | `BrowserWindow::is_full_screen` | — |
| `electron.BrowserWindow.isMaximized` | electron/base-window | `BrowserWindow::is_maximized` | — |
| `electron.BrowserWindow.isMinimized` | electron/base-window | `BrowserWindow::is_minimized` | — |
| `electron.BrowserWindow.isResizable` | electron/base-window | `BrowserWindow::is_resizable` | — |
| `electron.BrowserWindow.isVisible` | electron/base-window | `BrowserWindow::is_visible` | — |
| `electron.BrowserWindow.maximize` | electron/base-window | `BrowserWindow::maximize` | — |
| `electron.BrowserWindow.minimize` | electron/base-window | `BrowserWindow::minimize` | — |
| `electron.BrowserWindow.off` | electron/base-window | `BrowserWindow::off` | — |
| `electron.BrowserWindow.on` | electron/base-window | `BrowserWindow::on` | — |
| `electron.BrowserWindow.once` | electron/base-window | `BrowserWindow::once` | — |
| `electron.BrowserWindow.restore` | electron/base-window | `BrowserWindow::restore` | — |
| `electron.BrowserWindow.setAlwaysOnTop` | electron/base-window | `BrowserWindow::set_always_on_top` | — |
| `electron.BrowserWindow.setBounds` | electron/base-window | `BrowserWindow::set_bounds` | — |
| `electron.BrowserWindow.setContentSize` | electron/base-window | `BrowserWindow::set_content_size` | — |
| `electron.BrowserWindow.setFullScreen` | electron/base-window | `BrowserWindow::set_full_screen` | — |
| `electron.BrowserWindow.setIcon` | electron/base-window | `BrowserWindow::set_icon` | — |
| `electron.BrowserWindow.setMaximumSize` | electron/base-window | `BrowserWindow::set_maximum_size` | — |
| `electron.BrowserWindow.setMinimumSize` | electron/base-window | `BrowserWindow::set_minimum_size` | — |
| `electron.BrowserWindow.setPosition` | electron/base-window | `BrowserWindow::set_position` | — |
| `electron.BrowserWindow.setResizable` | electron/base-window | `BrowserWindow::set_resizable` | — |
| `electron.BrowserWindow.setSize` | electron/base-window | `BrowserWindow::set_size` | — |
| `electron.BrowserWindow.setSkipTaskbar` | electron/base-window | `BrowserWindow::set_skip_taskbar` | — |
| `electron.BrowserWindow.setTitle` | electron/base-window | `BrowserWindow::set_title` | — |
| `electron.BrowserWindow.show` | electron/base-window | `BrowserWindow::show` | — |
| `electron.BrowserWindow.unmaximize` | electron/base-window | `BrowserWindow::unmaximize` | — |
| `electron.Display.bounds` | electron/structures/display | `Display::bounds` | — |
| `electron.Display.id` | electron/structures/display | `Display::id` | — |
| `electron.Display.scaleFactor` | electron/structures/display | `Display::scale_factor` | — |
| `electron.Display.workArea` | electron/structures/display | `Display::work_area` | — |
| `electron.Event.defaultPrevented` | electron/event | `LifecycleEvent::default_prevented` | — |
| `electron.Event.preventDefault` | electron/event | `LifecycleEvent::prevent_default` | — |
| `electron.Menu.buildFromTemplate` | electron/menu | `Menu::build_from_template` | — |
| `electron.Menu.popup` | electron/menu | `Menu::popup` | — |
| `electron.Tray.constructor` | electron/tray | `Tray::new` | — |
| `electron.Tray.destroy` | electron/tray | `Tray::destroy` | — |
| `electron.Tray.isDestroyed` | electron/tray | `Tray::is_destroyed` | — |
| `electron.Tray.setContextMenu` | electron/tray | `Tray::set_context_menu` | — |
| `electron.Tray.setToolTip` | electron/tray | `Tray::set_tool_tip` | — |
| `electron.app.isReady` | electron/app | `App::is_ready` | — |
| `electron.app.off` | electron/app | `App::off` | — |
| `electron.app.on` | electron/app | `App::on` | — |
| `electron.app.once` | electron/app | `App::once` | — |
| `electron.app.quit` | electron/app | `App::quit` | — |
| `electron.app.whenReady` | electron/app | `App::when_ready` | — |
| `electron.nativeTheme.shouldUseDarkColors` | electron/native-theme | `NativeTheme::should_use_dark_colors` | — |
| `electron.screen.getAllDisplays` | electron/screen | `Screen::get_all_displays` | — |
| `electron.screen.getCursorScreenPoint` | electron/screen | `Screen::get_cursor_screen_point` | — |
| `electron.screen.getDisplayMatching` | electron/screen | `Screen::get_display_matching` | — |
| `electron.screen.getDisplayNearestPoint` | electron/screen | `Screen::get_display_nearest_point` | — |
| `electron.screen.getPrimaryDisplay` | electron/screen | `Screen::get_primary_display` | — |
| `web.CSSStyleDeclaration.getPropertyPriority` | cssom | `CssStyleDeclaration::get_property_priority` | direct |
| `web.CSSStyleDeclaration.getPropertyValue` | cssom | `CssStyleDeclaration::get_property_value` | direct |
| `web.CSSStyleDeclaration.removeProperty` | cssom | `CssStyleDeclaration::remove_property` | direct |
| `web.CSSStyleDeclaration.setProperty` | cssom | `CssStyleDeclaration::set_property` | direct |
| `web.DOMTokenList.add` | dom | `DomTokenList::add` | direct |
| `web.DOMTokenList.contains` | dom | `DomTokenList::contains` | direct |
| `web.DOMTokenList.item` | dom | `DomTokenList::item` | direct |
| `web.DOMTokenList.remove` | dom | `DomTokenList::remove` | direct |
| `web.DOMTokenList.toggle` | dom | `DomTokenList::toggle` | direct |
| `web.DOMTokenList.value` | dom | `DomTokenList::value` | direct |
| `web.Document.fonts` | css-font-loading | `Document::fonts` | direct |
| `web.Document.getElementById` | dom | `tasks.host().document().get_element_by_id` | direct |
| `web.Document.querySelector` | dom | `tasks.host().document().query_selector` | direct |
| `web.Document.querySelectorAll` | dom | `tasks.host().document().query_selector_all` | direct |
| `web.Element.classList` | dom | `Element.class_list` | direct |
| `web.Element.closest` | dom | `Element.closest` | direct |
| `web.Element.getBoundingClientRect` | cssom-view | `Element.get_bounding_client_rect` | direct |
| `web.Element.matches` | dom | `Element.matches` | direct |
| `web.Element.querySelector` | dom | `Element.query_selector` | direct |
| `web.Element.querySelectorAll` | dom | `Element.query_selector_all` | direct |
| `web.Element.scrollBy` | cssom-view | `Element.scroll_by` | direct |
| `web.Element.scrollIntoView` | cssom-view | `Element.scroll_into_view` | direct |
| `web.Element.scrollTo` | cssom-view | `Element.scroll_to` | direct |
| `web.Element.setSelectionRange` | html | `Element.set_selection_range` | receiver-specific |
| `web.Element.style` | cssom | `Element::style` | receiver-specific |
| `web.FontFace` | css-font-loading | `FontFace::new` | direct |
| `web.FontFace.family` | css-font-loading | `FontFace::family` | direct |
| `web.FontFaceSet.add` | css-font-loading | `FontFaceSet::add` | direct |
| `web.FontFaceSet.delete` | css-font-loading | `FontFaceSet::delete` | direct |
| `web.FontFaceSet.has` | css-font-loading | `FontFaceSet::has` | direct |
| `web.URL` | url | `Url::new` | direct |
| `web.URL.canParse` | url | `Url::can_parse` | direct |
| `web.URL.hash` | url | `Url::hash`, `Url::set_hash` | direct |
| `web.URL.host` | url | `Url::host`, `Url::set_host` | direct |
| `web.URL.hostname` | url | `Url::hostname`, `Url::set_hostname` | direct |
| `web.URL.href` | url | `Url::href`, `Url::set_href` | direct |
| `web.URL.origin` | url | `Url::origin` | direct |
| `web.URL.parse` | url | `Url::parse` | direct |
| `web.URL.password` | url | `Url::password`, `Url::set_password` | direct |
| `web.URL.pathname` | url | `Url::pathname`, `Url::set_pathname` | direct |
| `web.URL.port` | url | `Url::port`, `Url::set_port` | direct |
| `web.URL.protocol` | url | `Url::protocol`, `Url::set_protocol` | direct |
| `web.URL.search` | url | `Url::search`, `Url::set_search` | direct |
| `web.URL.searchParams` | url | `Url::search_params` | direct |
| `web.URL.toJSON` | url | `Url::to_json` | direct |
| `web.URL.username` | url | `Url::username`, `Url::set_username` | direct |
| `web.URLSearchParams` | url | `UrlSearchParams::new` | direct |
| `web.URLSearchParams.append` | url | `UrlSearchParams::append` | direct |
| `web.URLSearchParams.delete` | url | `UrlSearchParams::delete` | direct |
| `web.URLSearchParams.get` | url | `UrlSearchParams::get` | direct |
| `web.URLSearchParams.getAll` | url | `UrlSearchParams::get_all` | direct |
| `web.URLSearchParams.has` | url | `UrlSearchParams::has` | direct |
| `web.URLSearchParams.set` | url | `UrlSearchParams::set` | direct |
| `web.URLSearchParams.size` | url | `UrlSearchParams::size` | direct |
| `web.URLSearchParams.sort` | url | `UrlSearchParams::sort` | direct |

## Events

Flags come from Rust dispatch. WebRef lists candidate UI targets only. Payload matches do not establish behavior. Compare flags per target using the AI contract.

| Event | Target | Payload | Bubbles | Cancelable | Composed | WebRef |
|---|---|---|---|---|---|---|
| `click` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `auxclick` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `contextmenu` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `pointerdown` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `pointermove` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `pointerup` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `pointerover` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `pointerout` | element | PointerEvent | Yes | Yes | True | payload-listed |
| `pointercancel` | element | PointerEvent | Yes | No | True | payload-listed |
| `gotpointercapture` | element | PointerEvent | Yes | No | True | payload-listed |
| `lostpointercapture` | element | PointerEvent | Yes | No | True | payload-listed |
| `pointerenter` | element | PointerEvent | No | No | False | payload-listed |
| `pointerleave` | element | PointerEvent | No | No | False | payload-listed |
| `dblclick` | element | MouseEvent | Yes | Yes | True | payload-listed |
| `mousedown` | element | MouseEvent | Yes | Yes | True | payload-listed |
| `mouseup` | element | MouseEvent | Yes | Yes | True | payload-listed |
| `mousemove` | element | MouseEvent | Yes | Yes | True | payload-listed |
| `mouseover` | element | MouseEvent | Yes | Yes | True | payload-listed |
| `mouseout` | element | MouseEvent | Yes | Yes | True | payload-listed |
| `mouseenter` | element | MouseEvent | No | No | False | payload-listed |
| `mouseleave` | element | MouseEvent | No | No | False | payload-listed |
| `wheel` | element | WheelEvent | Yes | Conditional | True | payload-listed |
| `keydown` | focus | KeyboardEvent | Yes | Yes | True | payload-listed |
| `keyup` | focus | KeyboardEvent | Yes | Yes | True | payload-listed |
| `focus` | focus | FocusEvent | No | No | True | payload-listed |
| `blur` | focus | FocusEvent | No | No | True | payload-listed |
| `focusin` | focus | FocusEvent | Yes | No | True | payload-listed |
| `focusout` | focus | FocusEvent | Yes | No | True | payload-listed |
| `scroll` | scroll | Event | No | No | False | payload-listed |
| `scrollend` | scroll | Event | No | No | False | payload-listed |
| `beforeinput` | editing | InputEvent | Yes | Conditional | True | payload-listed |
| `input` | editing | InputEvent, Event | Yes | No | True | payload-gap |
| `change` | control | Event | Yes | No | False | payload-listed |
| `select` | control | Event | Yes | No | False | payload-listed |
| `selectionchange` | selection | Event | Conditional | No | False | payload-listed |
| `compositionstart` | editing | CompositionEvent | Yes | Yes | True | payload-listed |
| `compositionupdate` | editing | CompositionEvent | Yes | No | True | payload-listed |
| `compositionend` | editing | CompositionEvent | Yes | No | True | payload-listed |
| `copy` | editing | ClipboardEvent | Yes | Yes | True | payload-listed |
| `cut` | editing | ClipboardEvent | Yes | Yes | True | payload-listed |
| `paste` | editing | ClipboardEvent | Yes | Yes | True | payload-listed |
| `submit` | form | SubmitEvent | Yes | Yes | False | payload-listed |
| `reset` | form | Event | Yes | Yes | False | payload-listed |
| `invalid` | control | Event | No | Yes | False | payload-listed |
| `formdata` | form | FormDataEvent | Yes | No | False | payload-listed |
| `beforetoggle` | overlay | ToggleEvent | No | Conditional | False | payload-listed |
| `toggle` | disclosure | ToggleEvent | No | No | False | payload-listed |
| `cancel` | dialog | Event | No | Conditional | False | payload-listed |
| `close` | dialog | Event | No | No | False | payload-listed |
| `dragstart` | drag-source | DragEvent | Yes | Yes | True | payload-listed |
| `drag` | drag-source | DragEvent | Yes | Yes | True | payload-listed |
| `dragend` | drag-source | DragEvent | Yes | No | True | payload-listed |
| `dragenter` | drop-target | DragEvent | Yes | Yes | True | payload-listed |
| `dragover` | drop-target | DragEvent | Yes | Yes | True | payload-listed |
| `drop` | drop-target | DragEvent | Yes | Yes | True | payload-listed |
| `dragleave` | drop-target | DragEvent | Yes | No | True | payload-listed |
| `load` | resource | Event | No | No | False | payload-listed |
| `error` | resource | Event | No | No | False | payload-listed |
| `abort` | resource | Event | No | No | False | payload-listed |
| `resize` | window | Event | No | No | False | payload-listed |
| `transitionrun` | element | TransitionEvent | Yes | No | False | payload-listed |
| `transitionstart` | element | TransitionEvent | Yes | No | False | payload-listed |
| `transitionend` | element | TransitionEvent | Yes | No | False | payload-listed |
| `transitioncancel` | element | TransitionEvent | Yes | No | False | payload-listed |
| `animationstart` | element | AnimationEvent | Yes | No | False | payload-listed |
| `animationiteration` | element | AnimationEvent | Yes | No | False | payload-listed |
| `animationend` | element | AnimationEvent | Yes | No | False | payload-listed |
| `animationcancel` | element | AnimationEvent | Yes | No | False | payload-listed |
| `search` | editing | Event | Yes | No | False | unlisted |
| `selectstart` | selection | Event | Yes | Yes | False | payload-listed |
| `touchstart` | element | TouchEvent | Yes | Conditional | True | payload-listed |
| `touchmove` | element | TouchEvent | Yes | Conditional | True | payload-listed |
| `touchend` | element | TouchEvent | Yes | Yes | True | payload-listed |
| `touchcancel` | element | TouchEvent | Yes | No | True | payload-listed |
| `fullscreenchange` | window | Event | Yes | No | True | payload-listed |
| `fullscreenerror` | window | Event | Yes | No | True | payload-listed |
