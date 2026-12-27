use super::*;

#[test]
fn what_is_typed_into_finds_its_keepers_again_only_when_they_may_have_changed() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    let list = document.create_list(Direction::Vertical, 0.0);
    document.set_root(list.id());
    let [bar, other] = [(); 2].map(|()| {
        let bar = keeper(&mut document);
        document.append_child(list, bar.id(), ItemSize::Intrinsic);
        bar
    });
    let [field, row] = [(); 2].map(|()| field(&mut document));
    document.press_keeps_focus(WindowId::MAIN);
    assert!(!holds(&document, field.id()), "it is in no tree yet");

    let within = document.create_frame();
    document.set_frame_child(within, Some(field.id()));
    document.set_interactive_child(bar, within.id());
    assert_eq!(asked(&document, field.id()), vec![bar.id()]);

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
