use super::*;

/// Grey is only behind the selected text, in secondary text and in antialiasing.
#[test]
fn on_e_paper_what_is_chosen_is_black_and_what_is_pointed_at_is_outlined() {
    let mut test = demo_in(WIDE, beui::ThemeKind::EPaper);
    open(&mut test, Page::Tree);
    reveal(&mut test, "demo.tree.2.row");
    test.click("demo.tree.2.row");
    test.hover("demo.tree.0.row");
    test.settle();
    test.snapshot("a_tree_on_e_paper_has_its_chosen_row_black");
    press_key(&mut test, beui::Key::ArrowDown);
    press_key(&mut test, beui::Key::ArrowUp);
    test.settle();
    test.snapshot("the_keyboards_ring_on_e_paper_shows_on_a_black_row");

    open(&mut test, Page::Menus);
    reveal(&mut test, "demo.slide");
    test.click("demo.slide");
    test.settle();
    press_key(&mut test, beui::Key::ArrowDown);
    test.settle();
    test.snapshot("a_menu_on_e_paper_has_the_row_of_the_keyboard_outlined");

    for (page, name) in [
        (Page::Choices, "choices_on_e_paper"),
        (Page::Pickers, "date_pickers_on_e_paper"),
        (Page::Inputs, "inputs_on_e_paper"),
    ] {
        let mut test = demo_in(WIDE, beui::ThemeKind::EPaper);
        open(&mut test, page);
        test.settle();
        test.snapshot(name);
    }

    let mut test = demo_in(WIDE, beui::ThemeKind::EPaper);
    open(&mut test, Page::Pickers);
    // The calendar's button, at the field's end.
    let day = test.rect_of("demo.day");
    test.click(pos2(day.right() - 20.0, day.center().y));
    test.settle();
    test.snapshot("a_calendar_on_e_paper_has_the_day_chosen_black");

    let mut test = demo_in(WIDE, beui::ThemeKind::EPaper);
    open(&mut test, Page::Editor);
    reveal(&mut test, "demo.markdown-editor");
    test.click("demo.markdown-editor");
    test.frame(vec![Input::Text(" :sm".to_owned())]);
    test.settle();
    test.snapshot("the_emoji_menu_on_e_paper_has_its_first_row_outlined");

    let mut test = demo_in(WIDE, beui::ThemeKind::EPaper);
    open(&mut test, Page::Rows);
    reveal(&mut test, "rows.server");
    let log = test.rect_of("rows.server");
    let first = log.top() + 18.0;
    test.drag(
        pos2(log.left() + 14.0, first),
        pos2(log.left() + 120.0, first + 60.0),
    );
    test.frame(Vec::new());
    test.snapshot("selected_text_on_e_paper_is_on_grey");
}
