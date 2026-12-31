use super::{Host, WindowCommand};

/// Borrowed current window. A true return value means dispatch was accepted,
/// not that the OS has completed the operation.
pub struct BrowserWindow<'a>(&'a Host);

impl Host {
    pub fn browser_window(&self) -> BrowserWindow<'_> {
        BrowserWindow(self)
    }
    pub fn resize_physical(&self, size: [u32; 2]) -> bool {
        self.submit_window(WindowCommand::Resize(size))
    }
    pub fn request_redraw(&self) -> bool {
        self.submit_window(WindowCommand::Redraw)
    }
    /// Native teardown, bypassing the close guard.
    pub fn force_close(&self) -> bool {
        self.submit_window(WindowCommand::Close)
    }
}

impl BrowserWindow<'_> {
    pub const MAX_TITLE_BYTES: usize = 16384;
    pub fn set_title(&self, title: String) -> bool {
        self.0.submit_window(WindowCommand::Title(title))
    }
    pub fn set_full_screen(&self, flag: bool) -> bool {
        self.0.submit_window(WindowCommand::Fullscreen(flag))
    }
}
