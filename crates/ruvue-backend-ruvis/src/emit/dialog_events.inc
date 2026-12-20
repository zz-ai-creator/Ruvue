// Only the renderer knows whether Escape survived IME, key listeners,
// an active drag and hints. Never synthesize cancel from raw keydown.
let dialogs=state.dialogs.clone();
let weak=std::rc::Rc::downgrade(tree);
scene.on_popup_cancel_request(move|_,h|{
    if !dialogs.borrow().contains(&h){return false}
    let Some(tree)=weak.upgrade() else{return false};
    let Some(el)=tree.element(h) else{return false};
    let event=ruvue_runtime::events::Event::new(Kind::Cancel,Data::Base,false,true).unwrap();
    tree.router.dispatch(el,&event).is_ok_and(|outcome|outcome.default_prevented)
});
let dialogs=state.dialogs.clone();
let weak=std::rc::Rc::downgrade(tree);
scene.on_popup_closed(move|h,reason|{
    if !dialogs.borrow_mut().remove(&h) || reason==ui::PopupCloseReason::OwnerRemoved{return}
    let Some(tree)=weak.upgrade() else{return};
    let Some(el)=tree.element(h) else{return};
    // The native root is gone. Its logical event path survives until sync.
    let event=ruvue_runtime::events::Event::new(Kind::Close,Data::Base,false,false).unwrap();
    let _=tree.router.dispatch(el,&event);
});
