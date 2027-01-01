use super::*;

#[test]
fn a_tall_picture_in_a_text_is_low_enough_to_see_all_of_it_at_once() {
    let mut editor = editor_in(Vec2::new(412.0, 915.0), BARS);
    let seen = page(&editor);
    assert!((700.0..915.0 - 96.0).contains(&seen), "{seen}");
    let tall = place(&editor, 0);
    assert!((tall.height() - (seen - AROUND)).abs() < 2.0, "{tall:?}");
    assert!(
        (tall.width() / tall.height() - 0.375).abs() < 0.01,
        "{tall:?}"
    );
    assert_eq!(tall.min.x, 12.0, "it begins where the text does");

    // Nothing that comes and goes changes it.
    editor.tap(tall.left_top() + Vec2::new(20.0, -12.0));
    assert_eq!(place(&editor, 0), tall, "the caret");
    editor.run_action("text.find");
    let under = place(&editor, 0);
    assert!(
        under.min.y > tall.min.y + 20.0,
        "{under:?} is below the bar"
    );
    assert_eq!(under.size(), tall.size(), "the find bar");
    editor.key(Key::Escape, Modifiers::NONE);
    see_first(&mut editor);
    let (shown, tall) = (editor.rect_of("text.surface"), place(&editor, 0));
    let clear = (tall.min.y - shown.min.y, shown.max.y - tall.max.y);
    assert!(clear.0 > 22.0 && clear.1 > 22.0, "{clear:?}");
    editor.snapshot("a_tall_picture_in_a_text_on_a_phone");
    editor.cover_with_keyboard(KEYBOARD);
    assert!((page(&editor) - (seen - KEYBOARD)).abs() < 2.0);
    assert_eq!(place(&editor, 0).size(), tall.size(), "the keyboard");
    editor.snapshot("a_tall_picture_in_a_text_over_the_keyboard");
    editor.cover_with_keyboard(0.0);
    assert_eq!(place(&editor, 0).size(), tall.size(), "the keyboard gone");

    // A phone turned does, and goes on from what was at the top.
    let top = |editor: &_| {
        area(editor)
            .scrolled()
            .get_untracked()
            .map(|at| at.line_start)
    };
    let was = top(&editor);
    editor.set_size(Vec2::new(915.0, 412.0));
    editor.run();
    assert_eq!(top(&editor), was);
    see_first(&mut editor);
    let turned = place(&editor, 0);
    assert!((turned.height() - (page(&editor) - AROUND)).abs() < 2.0);
    editor.snapshot("a_tall_picture_in_a_text_on_a_phone_on_its_side");
    // It can be turned with the keyboard up, too.
    editor.cover_with_keyboard(150.0);
    editor.set_size(Vec2::new(412.0, 915.0));
    assert_eq!(place(&editor, 0).size(), tall.size());
    editor.cover_with_keyboard(0.0);
    assert_eq!(place(&editor, 0).size(), tall.size());

    // However low the page is, it is some lines high.
    editor.set_size(Vec2::new(915.0, 200.0));
    editor.run();
    assert_eq!(place(&editor, 0).height(), 120.0);
}
