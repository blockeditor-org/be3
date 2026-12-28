use super::*;

/// The keyboard given to a tab that is still opening is not passed on to the next one shown: the
/// person walks on through the files.
#[test]
fn a_tab_that_opens_slowly_takes_no_keyboard_once_another_is_shown() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, true);
    pages.open(3, false);
    let layout = pages.layout;
    crate::native::with_reactive_scope(pages.harness.document_mut(), || layout.give_keyboard(&3));
    pages.harness.settle();
    pages.change(|pages| pages.layout.show(&2));
    pages.harness.settle();
    pages.change(|pages| pages.whole.update(|whole| whole.push(3)));
    pages.harness.settle();
    pages.harness.type_text("a");
    pages.harness.settle();
    assert_eq!(pages.shown(), [2]);
    assert!(
        pages.typed.get_untracked().is_empty(),
        "{:?}",
        pages.typed.get_untracked()
    );
}
