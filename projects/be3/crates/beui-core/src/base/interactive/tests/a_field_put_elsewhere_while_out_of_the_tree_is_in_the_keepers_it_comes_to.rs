use super::*;

#[test]
fn a_field_put_elsewhere_while_out_of_the_tree_is_in_the_keepers_it_comes_to() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    let list = document.create_list(Direction::Vertical, 0.0);
    document.set_root(list.id());
    let [bar, other] = [(); 2].map(|()| {
        let bar = keeper(&mut document);
        document.append_child(list, bar.id(), ItemSize::Intrinsic);
        bar
    });
    let inner = keeper(&mut document);
    let field = field(&mut document);
    document.set_interactive_child(inner, field.id());
    let carried = document.create_frame();
    document.set_frame_child(carried, Some(inner.id()));
    document.set_interactive_child(bar, carried.id());
    assert_eq!(asked(&document, field.id()), vec![inner.id(), bar.id()]);

    let blank = document.create_frame();
    document.set_interactive_child(bar, blank.id());
    document.press_keeps_focus(WindowId::MAIN);
    document.set_interactive_child(other, carried.id());
    assert_eq!(asked(&document, field.id()), vec![inner.id(), other.id()]);
}
