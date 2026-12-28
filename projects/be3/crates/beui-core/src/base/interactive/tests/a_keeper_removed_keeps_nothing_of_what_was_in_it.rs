use super::*;

#[test]
fn a_keeper_removed_keeps_nothing_of_what_was_in_it() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    let list = document.create_list(Direction::Vertical, 0.0);
    document.set_root(list.id());
    let [bar, other] = [(); 2].map(|()| {
        let bar = keeper(&mut document);
        document.append_child(list, bar.id(), ItemSize::Intrinsic);
        bar
    });
    let field = field(&mut document);
    document.set_interactive_child(bar, field.id());
    assert_eq!(asked(&document, field.id()), vec![bar.id()]);

    let blank = document.create_frame();
    document.set_interactive_child(bar, blank.id());
    document.remove_node(bar.id());
    document.press_keeps_focus(WindowId::MAIN);
    let held = document.press_focus.borrow();
    assert_eq!(held.keepers.iter().collect::<Vec<_>>(), vec![&other.id()]);
    drop(held);

    document.append_child(list, field.id(), ItemSize::Intrinsic);
    assert_eq!(asked(&document, field.id()), Vec::new());
}
