//! Owner-bound native shell objects. All commands use the desktop event port.
use super::*;

pub struct NativeTheme(BrowserWindow);
impl BrowserWindow {
    pub fn native_theme(&self) -> NativeTheme {
        NativeTheme(self.clone())
    }
}
impl NativeTheme {
    /// Latest platform observation. A missing preference is not light mode.
    pub fn should_use_dark_colors(&self) -> Outcome<bool> {
        self.0.observed(|s| s.dark)
    }
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    /// Nonzero action ID. Zero is reserved for a disabled, empty separator.
    pub id: u32,
    pub label: String,
    pub enabled: bool,
}
type Items = Arc<[(u32, String, bool)]>;
#[derive(Clone)]
pub struct Menu(Items);
impl Menu {
    pub fn build_from_template(items: Vec<MenuItem>) -> Outcome<Self> {
        if items.is_empty() || items.len() > 128 {
            return Err(WindowError::InvalidArgument);
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut separator = true;
        for item in &items {
            if item.id == 0 {
                if separator || item.enabled || !item.label.is_empty() {
                    return Err(WindowError::InvalidArgument);
                }
                separator = true;
            } else {
                if item.id > i32::MAX as u32
                    || !ids.insert(item.id)
                    || item.label.trim().is_empty()
                    || item.label.len() > 256
                    || item.label.chars().any(char::is_control)
                {
                    return Err(WindowError::InvalidArgument);
                }
                separator = false;
            }
        }
        if separator {
            return Err(WindowError::InvalidArgument);
        }
        Ok(Self(
            items
                .into_iter()
                .map(|m| (m.id, m.label, m.enabled))
                .collect(),
        ))
    }
    /// Queue a pointer popup. MenuClosed reports selection or dismissal.
    pub fn popup(&self, window: &BrowserWindow) -> Outcome<()> {
        submit(window, ShellCommand::Popup(self.0.clone()))
    }
}

#[doc(hidden)]
pub enum ShellCommand {
    Popup(Items),
    Install(u32, Vec<u8>),
    Tip(u32, String),
    Context(u32, Option<Items>),
    Remove(u32),
}
fn submit(window: &BrowserWindow, cmd: ShellCommand) -> Outcome<()> {
    let send = window.entry(|e| {
        let driver = e.driver.ok_or(WindowError::Unsupported)?;
        if !match &cmd {
            ShellCommand::Popup(_) => driver.popup,
            ShellCommand::Context(_, Some(_)) => driver.tray && driver.popup,
            _ => driver.tray,
        } {
            return Err(WindowError::Unsupported);
        }
        let send = e.sender.clone().ok_or(WindowError::NotReady)?;
        match &cmd {
            ShellCommand::Popup(_) => {
                if e.popup {
                    return Err(WindowError::Busy);
                }
                if !e.accepts(1) {
                    return Err(WindowError::Capacity);
                }
                e.popup = true;
            }
            ShellCommand::Install(id, _) => {
                if e.tray.is_some() {
                    return Err(WindowError::Busy);
                }
                if !e.accepts(2) {
                    return Err(WindowError::Capacity);
                }
                e.tray = Some((*id, false));
            }
            ShellCommand::Tip(id, _) | ShellCommand::Context(id, _) | ShellCommand::Remove(id) => {
                if e.tray.map(|t| t.0) != Some(*id) {
                    return Err(WindowError::Destroyed);
                }
            }
        }
        Ok(send)
    })?;
    let popup = matches!(cmd, ShellCommand::Popup(_));
    let install = if let ShellCommand::Install(id, _) = &cmd {
        Some(*id)
    } else {
        None
    };
    if !send(DesktopCommand::Shell(cmd)) {
        let _ = window.entry(|e| {
            if popup {
                e.popup = false
            }
            if install.is_some() && install == e.tray.map(|t| t.0) {
                e.tray = None;
            }
            Ok(())
        });
        return Err(WindowError::Rejected);
    }
    Ok(())
}

pub struct Tray {
    owner: BrowserWindow,
    id: u32,
    retired: bool,
}
impl Tray {
    /// One 32x32 RGBA8 icon per owner. Wait for TrayReady or TrayFailed.
    pub fn new(window: &BrowserWindow, rgba: Vec<u8>) -> Outcome<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if rgba.len() != 4096 {
            return Err(WindowError::InvalidArgument);
        }
        let id = u32::try_from(NEXT.fetch_add(1, Ordering::Relaxed))
            .map_err(|_| WindowError::Capacity)?;
        submit(window, ShellCommand::Install(id, rgba))?;
        Ok(Self {
            owner: window.clone(),
            id,
            retired: false,
        })
    }
    pub fn is_destroyed(&self) -> bool {
        self.retired
            || !self
                .owner
                .entry(|e| Ok(e.tray.map(|t| t.0) == Some(self.id)))
                .unwrap_or(false)
    }
    pub fn set_tool_tip(&self, text: String) -> Outcome<()> {
        if self.retired {
            return Err(WindowError::Destroyed);
        }
        if text.contains('\0') || text.encode_utf16().count() > 127 {
            return Err(WindowError::InvalidArgument);
        }
        submit(&self.owner, ShellCommand::Tip(self.id, text))
    }
    pub fn set_context_menu(&self, menu: Option<&Menu>) -> Outcome<()> {
        if self.retired {
            return Err(WindowError::Destroyed);
        }
        submit(
            &self.owner,
            ShellCommand::Context(self.id, menu.map(|m| m.0.clone())),
        )
    }
    pub fn destroy(&mut self) -> Outcome<()> {
        if self.is_destroyed() {
            return Ok(());
        }
        submit(&self.owner, ShellCommand::Remove(self.id))?;
        self.retired = true;
        Ok(())
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        let _ = self.destroy();
    }
}

impl Host {
    #[doc(hidden)]
    pub fn observe_shell(&self, event: WindowEvent) {
        let target = self.desktop_call(|e| {
            match &event {
                WindowEvent::MenuClosed { tray: None, .. }
                | WindowEvent::MenuFailed { tray: None } => {
                    if !std::mem::take(&mut e.popup) {
                        return None;
                    }
                }
                WindowEvent::MenuClosed { tray: Some(id), .. }
                | WindowEvent::MenuFailed { tray: Some(id) }
                | WindowEvent::TrayClick { id }
                | WindowEvent::TrayReady { id }
                | WindowEvent::TrayFailed { id }
                | WindowEvent::TrayRemoved { id } => {
                    let (current, ready) = e.tray?;
                    if current != *id {
                        return None;
                    }
                    match &event {
                        WindowEvent::TrayReady { .. } => e.tray = Some((current, true)),
                        WindowEvent::TrayRemoved { .. } => e.tray = None,
                        WindowEvent::TrayFailed { .. } if !ready => e.tray = None,
                        _ => {}
                    }
                }
                _ => return None,
            }
            e.notify(event)
        });
        wake(target.flatten());
    }
}
