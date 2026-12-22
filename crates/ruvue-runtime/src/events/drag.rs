use super::*;

/// A single native drag operation. The backing data never travels through a protected event.
#[derive(Default)]
pub struct DragSession {
    data: RefCell<Transfer>,
    allowed: Cell<Allowed>,
    operation: Cell<Effect>,
    dirty: Cell<bool>,
    suggestion: Option<Effect>,
    files_present: bool,
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Effect {
    #[default]
    None,
    Copy,
    Link,
    Move,
}
impl Effect {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "none" => Self::None,
            "copy" => Self::Copy,
            "link" => Self::Link,
            "move" => Self::Move,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Copy => "copy",
            Self::Link => "link",
            Self::Move => "move",
        }
    }
}
#[derive(Clone, Copy, Default)]
enum Allowed {
    #[default]
    Uninitialized,
    Mask(u8),
}
impl Allowed {
    const NAMES: [&'static str; 8] = [
        "none", "copy", "link", "copyLink", "move", "copyMove", "linkMove", "all",
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Uninitialized => "uninitialized",
            Self::Mask(n) => Self::NAMES[n as usize],
        }
    }
    fn permits(self, e: Effect) -> bool {
        let bits = match self {
            Self::Uninitialized => 7,
            Self::Mask(m) => m,
        };
        bits & match e {
            Effect::None => 0,
            Effect::Copy => 1,
            Effect::Link => 2,
            Effect::Move => 4,
        } != 0
    }
    fn preferred(self) -> Effect {
        [Effect::Copy, Effect::Link, Effect::Move]
            .into_iter()
            .find(|e| self.permits(*e))
            .unwrap_or_default()
    }
}
pub(super) struct DragAccess<'a> {
    session: &'a DragSession,
    effect: Cell<Effect>,
}
/// A dispatch-scoped DataTransfer. Only dragstart can change the store.
pub struct ScopedTransfer<'a> {
    access: &'a DragAccess<'a>,
    kind: Kind,
}
fn normalize(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "text" => "text/plain".into(),
        "url" => "text/uri-list".into(),
        s => s.into(),
    }
}
/// Owned snapshot for queued handlers. Never contains native file paths.
pub struct DataTransfer {
    pub effect_allowed: String,
    pub drop_effect: String,
    entries: Vec<(String, String)>,
}
impl DataTransfer {
    #[doc(hidden)]
    pub fn from_event_json(json: &str) -> crate::Result<Self> {
        let (effect_allowed, drop_effect, entries) = serde_json::from_str(json)
            .map_err(|_| crate::Error::Type("Invalid drag data".into()))?;
        Ok(Self {
            effect_allowed,
            drop_effect,
            entries,
        })
    }
    pub fn types(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(ty, _)| ty.as_str())
    }
    pub fn get_data(&self, name: &str) -> String {
        lookup(&self.entries, name)
    }
}
pub(super) fn lookup(entries: &[(String, String)], name: &str) -> String {
    let ty = normalize(name);
    let Some((_, s)) = entries.iter().find(|(k, _)| *k == ty) else {
        return String::new();
    };
    if name.eq_ignore_ascii_case("url") {
        return s
            .lines()
            .find(|line| !line.is_empty() && !line.starts_with('#'))
            .unwrap_or_default()
            .to_owned();
    }
    s.clone()
}
impl ScopedTransfer<'_> {
    #[doc(hidden)]
    pub fn event_json(&self) -> String {
        let entries: Vec<_> = self
            .types()
            .into_iter()
            .map(|ty| {
                let value = self.get_data(&ty);
                (ty, value)
            })
            .collect();
        serde_json::to_string(&(self.effect_allowed(), self.drop_effect(), entries))
            .expect("string pairs serialize")
    }

    pub fn types(&self) -> Vec<String> {
        let data = self.access.session.data.borrow();
        let mut types: Vec<_> = data.strings.iter().map(|(k, _)| k.clone()).collect();
        if self.access.session.files_present || !data.files.is_empty() {
            types.push("Files".into())
        }
        types
    }
    pub fn get_data(&self, name: &str) -> String {
        if !matches!(self.kind, Kind::Dragstart | Kind::Drop) {
            return String::new();
        }
        lookup(&self.access.session.data.borrow().strings, name)
    }
    pub fn set_data(&self, name: &str, value: impl Into<String>) -> bool {
        if self.kind != Kind::Dragstart {
            return false;
        }
        let ty = normalize(name);
        let value = value.into();
        let session = self.access.session;
        let mut data = session.data.borrow_mut();
        if let Some((_, s)) = data.strings.iter_mut().find(|(k, _)| *k == ty) {
            *s = value
        } else {
            data.strings.push((ty, value))
        }
        session.dirty.set(true);
        true
    }
    pub fn clear_data(&self, name: Option<&str>) -> bool {
        if self.kind != Kind::Dragstart {
            return false;
        }
        let session = self.access.session;
        let mut data = session.data.borrow_mut();
        if let Some(name) = name {
            let ty = normalize(name);
            data.strings.retain(|(k, _)| *k != ty);
        } else {
            data.strings.clear()
        }
        session.dirty.set(true);
        true
    }
    pub fn effect_allowed(&self) -> &'static str {
        self.access.session.allowed.get().name()
    }
    pub fn set_effect_allowed(&self, name: &str) -> bool {
        if self.kind != Kind::Dragstart {
            return false;
        }
        let Some(bits) = Allowed::NAMES.iter().position(|n| *n == name) else {
            return false;
        };
        self.access.session.allowed.set(Allowed::Mask(bits as u8));
        true
    }
    pub fn drop_effect(&self) -> &'static str {
        self.access.effect.get().name()
    }
    pub fn set_drop_effect(&self, name: &str) -> bool {
        let Some(effect) = Effect::parse(name) else {
            return false;
        };
        self.access.effect.set(effect);
        true
    }
}
/// A listener-local transfer store. Only the dispatching thread owns native
/// file handles. Protected phases copy format names without their contents.
pub(super) struct DragFrame {
    session: DragSession,
    kind: Kind,
}
pub(super) struct DragChanges {
    strings: Option<Vec<(String, String)>>,
    allowed: Allowed,
    effect: Effect,
}
impl ScopedTransfer<'_> {
    pub(super) fn frame(&self) -> DragFrame {
        let source = self.access.session;
        let data = source.data.borrow();
        let strings = if matches!(self.kind, Kind::Dragstart | Kind::Drop) {
            data.strings.clone()
        } else {
            data.strings
                .iter()
                .map(|(name, _)| (name.clone(), String::new()))
                .collect()
        };
        DragFrame {
            kind: self.kind,
            session: DragSession {
                data: RefCell::new(Transfer {
                    strings,
                    ..Transfer::default()
                }),
                files_present: source.files_present || !data.files.is_empty(),
                allowed: source.allowed.clone(),
                operation: self.access.effect.clone(),
                ..Default::default()
            },
        }
    }
    pub(super) fn apply(&self, changes: &DragChanges) {
        if self.kind == Kind::Dragstart {
            let session = self.access.session;
            if let Some(strings) = &changes.strings {
                session.data.borrow_mut().strings.clone_from(strings);
                session.dirty.set(true);
            }
            session.allowed.set(changes.allowed);
        }
        self.access.effect.set(changes.effect);
    }
}
impl DragFrame {
    pub(super) fn with<T>(&self, f: impl FnOnce(ScopedTransfer<'_>) -> T) -> T {
        let access = DragAccess {
            session: &self.session,
            effect: self.session.operation.clone(),
        };
        let result = f(ScopedTransfer {
            access: &access,
            kind: self.kind,
        });
        self.session.operation.set(access.effect.get());
        result
    }
    pub(super) fn finish(&self) -> DragChanges {
        DragChanges {
            strings: self
                .session
                .dirty
                .get()
                .then(|| std::mem::take(&mut self.session.data.borrow_mut().strings)),
            allowed: self.session.allowed.get(),
            effect: self.session.operation.get(),
        }
    }
}
impl Context<'_> {
    pub fn data_transfer(&self) -> Option<ScopedTransfer<'_>> {
        Some(ScopedTransfer {
            access: self.drag_access?,
            kind: self.event.kind(),
        })
    }
}
impl DragSession {
    pub fn new(data: Transfer) -> Self {
        Self {
            data: RefCell::new(data),
            ..Self::default()
        }
    }
    /// Source allowance in copy, link, move order.
    pub fn explicit_effects(&self) -> bool {
        !matches!(self.allowed.get(), Allowed::Uninitialized)
    }
    pub fn allowed_effects(&self) -> [bool; 3] {
        [Effect::Copy, Effect::Link, Effect::Move].map(|effect| self.allowed.get().permits(effect))
    }
    pub fn payload(&self) -> Transfer {
        self.data.borrow().clone()
    }
    pub fn operation(&self) -> &'static str {
        self.operation.get().name()
    }
    pub fn set_operation(&self, name: &str) {
        self.operation.set(
            Effect::parse(name)
                .filter(|&e| self.allowed.get().permits(e))
                .unwrap_or_default(),
        );
    }
    /// Recreate a receiver from an individual native sample. Protected samples
    /// contain format names only, including for offers from a different window.
    pub fn receiver(
        data: Transfer,
        files_present: bool,
        [copy, link, mov]: [bool; 3],
        explicit: bool,
        suggested: &str,
    ) -> Self {
        let mask = u8::from(copy) | (u8::from(link) << 1) | (u8::from(mov) << 2);
        let session = Self {
            files_present,
            suggestion: Some(Effect::parse(suggested).unwrap_or_default()),
            allowed: Cell::new(if explicit || mask != 7 {
                Allowed::Mask(mask)
            } else {
                Allowed::Uninitialized
            }),
            ..Self::new(data)
        };
        session.set_operation(suggested);
        session
    }
    /// Replacement native plain-text transport. Other formats stay within the source host.
    pub fn replacement_text(&self) -> Option<String> {
        self.dirty.get().then(|| {
            self.data
                .borrow()
                .strings
                .iter()
                .find(|(k, _)| k == "text/plain")
                .map(|(_, s)| s.clone())
                .unwrap_or_default()
        })
    }
    /// The caller owns the native source and terminates its session after dragend.
    pub fn dispatch(
        &self,
        router: &Router,
        target: Element,
        kind: Kind,
        mouse: Pointer,
    ) -> Result<bool, Error> {
        use Kind::*;
        let allowed = self.allowed.get();
        let initial = match kind {
            Dragenter | Dragover => self.suggestion.unwrap_or_else(|| allowed.preferred()),
            Drop | Dragend => self.operation.get(),
            Dragstart | Drag | Dragleave => Effect::None,
            _ => return Err(super::Error::WrongInterface),
        };
        let transfer = if matches!(kind, Dragstart | Drop) {
            self.data.borrow().clone()
        } else {
            Transfer {
                strings: self
                    .data
                    .borrow()
                    .strings
                    .iter()
                    .map(|(k, _)| (k.clone(), String::new()))
                    .collect(),
                dropped: kind == Dragend && initial != Effect::None,
                ..Default::default()
            }
        };
        let event = Event::new(
            kind,
            Data::Drag { mouse, transfer },
            true,
            !matches!(kind, Dragend | Dragleave),
        )?;
        let access = DragAccess {
            session: self,
            effect: Cell::new(initial),
        };
        let result = router.dispatch_scoped(target, &event, None, Some(&access))?;
        let effect = access.effect.get();
        match kind {
            Dragover | Drop => {
                let accept =
                    result.target_alive && result.default_prevented && allowed.permits(effect);
                self.operation
                    .set(if accept { effect } else { Effect::None });
                Ok(accept)
            }
            Dragleave => {
                self.cancel();
                Ok(false)
            }
            _ => Ok(result.target_alive && !result.default_prevented),
        }
    }
    pub fn cancel(&self) {
        self.operation.set(Effect::None)
    }
}
