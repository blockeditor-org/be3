use super::*;

/// What is asked of a tab not declared yet waits for it, all of it: here to open it and to give it
/// the keyboard.
#[test]
fn a_tab_given_the_keyboard_takes_it_whether_the_dock_has_it_yet() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, true);
    pages.harness.settle();
    let typed = |pages: &mut Stack, text: &str| {
        pages.harness.settle();
        pages.harness.type_text(text);
        pages.harness.settle();
        pages.typed.get_untracked()
    };
    assert!(typed(&mut pages, "a").is_empty(), "opened, no more");
    let layout = pages.layout;
    let within = |pages: &mut Stack, act: &dyn Fn()| {
        crate::native::with_reactive_scope(pages.harness.document_mut(), act);
        pages.harness.frame(Vec::new());
    };
    within(&mut pages, &|| layout.give_keyboard(&2));
    assert_eq!(
        typed(&mut pages, "b"),
        HashMap::from_iter([(2, "b".into())])
    );

    within(&mut pages, &|| set_focus(None));
    pages.whole.update(|whole| whole.push(3));
    within(&mut pages, &|| {
        layout.open(&3);
        layout.give_keyboard(&3);
    });
    pages.change(|pages| pages.open.update(|open| open.push(3)));
    assert_eq!(typed(&mut pages, "c").get(&3), Some(&"c".into()));
    assert_eq!(pages.shown(), [3]);
}
