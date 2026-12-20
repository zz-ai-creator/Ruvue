impl InputTree {
    pub fn install_clipboard(self: &Rc<Self>, scene: &mut ui::Scene) {
        let tree = self.clone();
        scene.on_clipboard_preview(move |h, command, text| {
            use ui::{ClipboardCommand as Command, ClipboardReply as Reply};
            let Some(el) = tree.element(h) else {
                return Reply::Default;
            };
            let action = match command {
                Command::Copy => ClipboardAction::Copy,
                Command::Cut => ClipboardAction::Cut,
                Command::Paste => {
                    let Some(value) = text else {
                        return Reply::Cancel;
                    };
                    ClipboardAction::Paste(value)
                }
            };
            match tree.router.clipboard(el, action) {
                Ok(ClipboardDecision::Default) => Reply::Default,
                Ok(ClipboardDecision::Write(text)) => Reply::Write(text),
                Ok(ClipboardDecision::Cancel) | Err(_) => Reply::Cancel,
            }
        });
    }
}
