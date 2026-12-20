use crate::input::InputTree;
use ruvis::ui::{self, Clipboard, ClipboardCommand::*, Transfer};
use ruvue_runtime::events::*;
use std::{cell::Cell, rc::Rc};

struct Denied;
impl Clipboard for Denied {
    fn read(&mut self, _: &str) -> Result<Transfer, String> {
        Err("read denied".into())
    }
    fn write(&mut self, _: Transfer) -> Result<(), String> {
        Err("write denied".into())
    }
}
#[test]
fn private_clipboard_access_and_veto() {
    let mut scene = ui::Scene::new(200, 100, 1.).unwrap();
    use ui::taffy::prelude::*;
    let field = scene
        .append(
            scene.root(),
            Style {
                size: Size {
                    width: length(160.),
                    height: length(32.),
                },
                ..Default::default()
            },
            ui::Visual::Empty,
        )
        .unwrap();
    scene.text_field(field, "Name", "Ada").unwrap();
    scene.render().unwrap();
    scene.focus_preserving_modality(field).unwrap();
    scene.edit(ui::Edit::All);
    let tree = Rc::new(InputTree::default());
    let el = tree.mount(field, None).unwrap();
    tree.install_clipboard(&mut scene);
    let mut clip = ui::MemoryClipboard::default();
    assert_eq!(
        scene.dispatch_clipboard(Cut, &mut Denied),
        Err("write denied".into())
    );
    assert_eq!(scene.editor(field).unwrap().selected(), "Ada");
    let pastes = Rc::new(Cell::new(0));
    let seen = pastes.clone();
    tree.router
        .listen(el, Kind::Paste, Options::default(), move |_, c| {
            seen.set(seen.get() + 1);
            assert_eq!(c.paste_text(), Some("replacement"));
            assert!(!c.set_clipboard_text("should never write"));
            c.prevent_default();
        })
        .unwrap();
    tree.router
        .listen(el, Kind::Cut, Options::default(), |_, c| {
            assert!(c.set_clipboard_text("replacement"));
            c.prevent_default();
        })
        .unwrap();
    assert_eq!(scene.dispatch_clipboard(Cut, &mut clip), Ok(true));
    assert!(matches!(clip.read("text/plain"),Ok(Transfer::Text(t)) if t=="replacement"));
    assert_eq!(scene.editor(field).unwrap().selected(), "Ada");
    assert_eq!(
        scene.dispatch_clipboard(Paste, &mut Denied),
        Err("read denied".into())
    );
    assert_eq!(pastes.get(), 0);
    assert_eq!(scene.dispatch_clipboard(Paste, &mut clip), Ok(true));
    assert_eq!(pastes.get(), 1);
    assert_eq!(scene.editor(field).unwrap().text(), "Ada");
    scene.set_editor_read_only(field, true).unwrap();
    assert_eq!(scene.dispatch_clipboard(Paste, &mut Denied), Ok(false));
    assert_eq!(scene.dispatch_clipboard(Cut, &mut Denied), Ok(false));
    scene.set_editor_read_only(field, false).unwrap();
    scene.set_password(field, true).unwrap();
    assert_eq!(scene.dispatch_clipboard(Copy, &mut Denied), Ok(false));
    assert_eq!(scene.dispatch_clipboard(Cut, &mut Denied), Ok(false));
}
