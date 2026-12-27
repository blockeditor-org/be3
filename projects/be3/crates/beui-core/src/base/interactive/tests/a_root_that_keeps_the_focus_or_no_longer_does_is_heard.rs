use super::*;

#[test]
fn a_root_that_keeps_the_focus_or_no_longer_does_is_heard() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    let root = keeper(&mut document);
    let bar = keeper(&mut document);
    let field = field(&mut document);
    document.set_interactive_child(bar, field.id());
    document.set_interactive_child(root, bar.id());
    document.set_root(root.id());
    assert_eq!(asked(&document, field.id()), vec![bar.id(), root.id()]);

    document.set_interactive_press_focus(root, true);
    assert_eq!(asked(&document, field.id()), vec![bar.id()]);
    document.set_interactive_press_focus(root, false);
    assert_eq!(asked(&document, field.id()), vec![bar.id(), root.id()]);
}
