use super::*;
use be_sdk_beui::PickedBlock;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_image::ImageContent;

const KIND: Uuid = Uuid::from_u128(10);

/// A picture picked at the end of a line of words gets the next line, which shows it whole, and a
/// block picked there is linked in the line.
#[test]
fn a_block_picked_from_the_format_bar_is_embedded_at_the_caret_and_typing_goes_on_behind_it() {
    for (block_type, before, after) in [
        (ImageContent::CONTENT_TYPE, "one\n![", ")\nx"),
        (KIND, "one![", ")x"),
    ] {
        let mut editor = editor("one");
        editor.run();
        editor.click("text.surface");
        editor.key(Key::End, Modifiers::NONE);
        editor.click("text.insert-block");
        assert!(editor.placed_picker().is_some());
        editor.answer_picker(Ok(Some(PickedBlock {
            block_id: Uuid::from_u128(9).into_bytes(),
            block_type: block_type.into_bytes(),
            linked: true,
            named: true,
            placed: false,
        })));
        editor.run();
        editor.type_text("x");
        let written = text(&editor);
        assert!(
            written.starts_with(before) && written.ends_with(after),
            "{written:?}"
        );
    }
}
