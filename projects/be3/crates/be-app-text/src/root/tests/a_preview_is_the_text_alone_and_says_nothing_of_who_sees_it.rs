use super::*;

/// Where a text is embedded or in a tile it is a picture of it: its words, with no bars, no caret
/// for its peers and nothing kept of where it is.
#[test]
fn a_preview_is_the_text_alone_and_says_nothing_of_who_sees_it() {
    let (block, view) = (Uuid::new_v4(), Uuid::new_v4());
    let host = Host::default();
    host.set_editable(true);
    host.set_view_block(Some(view));
    let mut editor =
        BeuiTest::<TextRoot>::preview(open(&host, block)).with_size(Vec2::new(360.0, 240.0));
    editor.hold(
        None,
        TextBlock::of(
            "# Groceries\n\n- [x] Bread\n- [ ] Milk, **two** bottles\n\nThe shop closes at *six*.",
        ),
    );
    editor.hold(Some(view), EditorViewContent::default());
    editor.presence_visible(true);
    editor.run();

    editor.snapshot("a_text_as_a_preview");
    assert_eq!(shown_cursor(&mut editor), None, "nobody is in a picture");
    assert!(
        editor
            .kept_view(Some(view))
            .root()
            .view_state::<crate::root::position::Position>(Some(block))
            .is_none(),
        "where a picture stands is not where its reader was"
    );
}
