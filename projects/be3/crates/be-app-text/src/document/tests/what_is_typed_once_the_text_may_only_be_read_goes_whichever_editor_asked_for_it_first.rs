use super::*;
use be_sdk_beui::testing::{Host, HostContent, open};
use be_sdk_beui::toolkit::Toolkit;
use be_type_text::TextContent;

/// The editors of one instance share the content they read: a preview that asked for it first, and
/// is shown no more, takes no turns to hear in that the text may no longer be edited.
#[test]
fn what_is_typed_once_the_text_may_only_be_read_goes_whichever_editor_asked_for_it_first() {
    let host = Host::default();
    host.set_editable(true);
    host.set_block_content(HostContent::of(&TextBlock::of("hello")));
    let editor = open(&host, Uuid::new_v4());
    let preview = Toolkit::of(*editor).beside();
    let shared = preview.content::<TextContent>(preview.block_id());
    for shown in [&preview, &editor] {
        Toolkit::of(**shown).begin_frame();
    }
    let document = BlockDocument::new(TextBody);
    document.sync(&shared, true);
    assert_eq!(document.bytes(), b"hello");

    host.set_editable(false);
    Toolkit::of(*editor).begin_frame();
    document.edit(Vec::new(), &mut |edit| edit.replace(5, 0, b"!"));
    document.sync(&shared, false);

    assert_eq!(document.bytes(), b"hello");
}
