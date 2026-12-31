use be_sdk_beui::ChildPreview;
use be_sdk_beui::beui::accesskit::Action;

use super::*;

#[test]
fn a_picture_in_a_text_opens_at_a_double_click_or_enter_and_from_the_toolbar_for_a_finger() {
    let opened = |editor: &mut BeuiTest<TextRoot>| {
        let opens = editor.take_opens();
        opens.iter().map(|open| open.block_id).collect::<Vec<_>>()
    };
    let (mut editor, _) = linking(picture([360, 240]));
    editor.run();
    editor.click("text.embed.0");
    editor.run();
    assert_eq!(
        opened(&mut editor),
        Vec::<Uuid>::new(),
        "a click selects it"
    );
    let described = |editor: &BeuiTest<TextRoot>| {
        let document = editor.document();
        let picture = document.find_test_id("text.embed.0");
        let mut around = std::iter::successors(picture, |node| document.arena.parent(*node));
        let figure = around.find_map(|node| document.accessibility.get(&node));
        let figure = figure.expect("a screen reader is told of it");
        assert_eq!(figure.label(), Some("Blue.png"));
        (
            figure.supports_action(Action::Click),
            figure.is_selected() == Some(true),
        )
    };
    assert_eq!(
        described(&editor),
        (true, true),
        "it opens, and is selected"
    );
    editor.key(Key::Enter, Modifiers::NONE);
    assert_eq!(opened(&mut editor), [LINKED]);
    let before = text(&editor);
    editor.double_click("text.embed.0");
    assert_eq!(opened(&mut editor), [LINKED]);
    assert_eq!(text(&editor), before);

    let low = linked(Uuid::from_u128(7), "Canvas");
    let shows = [
        (picture([360, 240]), "a_picture_in_a_text_tapped_on_a_phone"),
        (
            picture([160, 40]),
            "a_low_picture_in_a_text_tapped_on_a_phone",
        ),
        (low, "a_canvas_in_a_text_tapped_on_a_phone"),
    ];
    for (block, name) in shows {
        let (editor, _) = linking(block);
        let mut editor = editor.with_size(Vec2::new(360.0, 760.0)).on_phone();
        editor.run();
        if name.starts_with("a_canvas") {
            let placed = shown_block(&editor).expect("it is placed");
            editor.report_child(placed.child, |status| status.preview = ChildPreview::Label);
            editor.run();
        }
        let before = editor.rect_of("text.embed.0");
        editor.tap("text.embed.0");
        editor.run();
        assert_eq!(opened(&mut editor), Vec::<Uuid>::new());
        assert_eq!(editor.rect_of("text.embed.0"), before, "it stays as it was");
        editor.snapshot(name);
        let open = {
            let document = editor.document();
            let root = document.root().expect("the text shows");
            let open = find_text(&document, root, "Open", Match::Exact);
            let open = open.expect("its toolbar opens it");
            document.node_rect(open).expect("it is laid out").center()
        };
        editor.tap(open);
        assert_eq!(opened(&mut editor), [LINKED]);
    }
}
