use super::*;
use beui::TouchPhase;
use beui_host::native::testing::Target;

/// By a finger on a phone, and by a mouse at usual text, large text and on e-paper: it is faint
/// where it stands, with a copy under the pointer and a line as deep as it lands.
#[test]
fn an_item_of_a_list_carried_shows_where_it_lands() {
    let item = "drag a box";
    // One in view at large text.
    let early = "press Ctrl+F";
    let grip = |test: &DocumentTest, text: &str| {
        let document = test.document();
        let editor = document.find_test_id("demo.markdown-editor");
        let shown = document.texts_within(editor.expect("the editor is shown"));
        let line = shown
            .into_iter()
            .find(|id| document.text(*id).contains(text));
        let line = document.node_rect(line.expect("the item is shown"));
        let line = line.expect("it is laid out");
        pos2(line.left() + 10.0, line.top() + 10.0)
    };

    let mut test = alone(PHONE, Page::Editor);
    settle(&mut test);
    let at = grip(&test, item);
    touch(&mut test, TouchPhase::Start, at);
    test.advance(Duration::from_millis(600));
    settle(&mut test);
    for step in 1..=8 {
        touch(
            &mut test,
            TouchPhase::Move,
            at - vec2(0.0, 9.0 * step as f32),
        );
    }
    settle(&mut test);
    test.snapshot("list_item_carried_phone");

    for (item, theme, scale, name) in [
        (item, beui::ThemeKind::Dark, 1.0, "list_item_carried"),
        (
            early,
            beui::ThemeKind::Dark,
            2.0,
            "list_item_carried_large_text",
        ),
        (
            item,
            beui::ThemeKind::EPaper,
            1.0,
            "list_item_carried_e_paper",
        ),
    ] {
        let mut test = alone_in(vec2(900.0, 700.0), Page::Editor, theme);
        test.context().preferences().set_layer(
            beui::PreferenceSource::System,
            beui::PreferenceLayer {
                system_text: Some(beui::TextScale::new(scale)),
                ..beui::PreferenceLayer::EMPTY
            },
        );
        settle(&mut test);
        let at = grip(&test, item);
        test.down(Target::point(at), beui::PointerButton::Primary);
        for step in 1..=8 {
            let step = step as f32 / 8.0;
            test.hover(Target::point(at + vec2(30.0, -40.0 * scale) * step));
        }
        settle(&mut test);
        test.snapshot(name);
    }
}
