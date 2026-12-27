use super::*;
use beui_types::ItemSize;

fn asked(document: &Document, typed_into: NodeId) -> Vec<NodeId> {
    document.press_keeps_focus(WindowId::MAIN);
    let held = document.press_focus.borrow();
    let above = held.typed_into[&typed_into].as_ref();
    above.expect("it is in the tree").keepers.clone()
}

fn holds(document: &Document, typed_into: NodeId) -> bool {
    let held = document.press_focus.borrow();
    held.moves == document.arena.moves() && held.typed_into[&typed_into].is_some()
}

#[test]
fn what_is_typed_into_finds_its_keepers_again_only_when_they_may_have_changed() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    let list = document.create_list(Direction::Vertical, 0.0);
    document.set_root(list.id());
    let [bar, other] = [(); 2].map(|()| {
        let bar = document.create_interactive(false);
        document.set_interactive_press_focus(bar, false);
        document.append_child(list, bar.id(), ItemSize::Intrinsic);
        bar
    });
    let field = document.create_interactive(true);
    document.set_interactive_on_text(field, Callback::new(|_: String| {}));
    document.press_keeps_focus(WindowId::MAIN);
    assert!(!holds(&document, field.id()), "it is in no tree yet");

    let within = document.create_frame();
    document.set_frame_child(within, Some(field.id()));
    document.set_interactive_child(bar, within.id());
    assert_eq!(asked(&document, field.id()), vec![bar.id()]);

    let row = document.create_interactive(true);
    document.set_interactive_on_text(row, Callback::new(|_: String| {}));
    document.append_child(list, row.id(), ItemSize::Intrinsic);
    assert!(holds(&document, field.id()), "a row came");
    assert_eq!(asked(&document, row.id()), Vec::new());
    document.remove_node(row.id());
    assert!(holds(&document, field.id()), "a row went");

    document.set_frame_inert(within, true);
    assert_eq!(asked(&document, field.id()), Vec::new());
    document.set_frame_inert(within, false);
    assert_eq!(asked(&document, field.id()), vec![bar.id()]);

    document.set_interactive_press_focus(bar, true);
    assert_eq!(asked(&document, field.id()), Vec::new());

    let blank = document.create_frame();
    document.set_interactive_child(bar, blank.id());
    document.set_interactive_child(other, within.id());
    assert_eq!(asked(&document, field.id()), vec![other.id()]);
}
