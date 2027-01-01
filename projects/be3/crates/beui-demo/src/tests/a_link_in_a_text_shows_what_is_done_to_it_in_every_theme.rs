use super::*;

/// A link in a text is underlined at rest; the one the keyboard is on is filled, and the one
/// pointed at takes its hover shade.
#[test]
fn a_link_in_a_text_shows_what_is_done_to_it_in_every_theme() {
    for (theme, name) in [
        (beui::ThemeKind::Dark, "dark"),
        (beui::ThemeKind::OledDark, "oled"),
        (beui::ThemeKind::Light, "light"),
        (beui::ThemeKind::EPaper, "epaper"),
    ] {
        let mut test = demo_in(WIDE, theme);
        open(&mut test, Page::Text);
        reveal(&mut test, "links.text");
        let text = before(&test, "A link");
        test.click(text);
        test.key(beui::Key::Tab, beui::Modifiers::NONE);
        let pointed = before(&test, "notes");
        test.frame(vec![Input::PointerMoved(pointed)]);
        test.settle();
        test.snapshot(&format!("a_link_in_a_text_{name}"));
    }
}

/// Where `words` of the text with links start, a little to their right.
fn before(test: &DocumentTest, words: &str) -> Pos2 {
    let document = test.document();
    let region = document.find_test_id("links.text").expect("the sample");
    let mut inside = vec![region];
    while let Some(id) = inside.pop() {
        let Some(text) = document.arena.kind_of(id) else {
            inside.extend(document.children(id));
            continue;
        };
        let index = document.text(text).find(words).expect("the words");
        let geometry = document.text_geometry(text).expect("it is laid out");
        let caret = geometry.caret_rect(index, 0.0).expect("it is on a line");
        return Pos2::new(caret.left() + 2.0, caret.center().y);
    }
    panic!("the sample has a text");
}
