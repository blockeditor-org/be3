use super::*;

/// The settings open their storage page so: the same block, in another of its editors.
#[test]
fn a_page_a_block_opens_of_itself_is_a_document_of_its_own() {
    let (mut fixture, block) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    let editor = Uuid::from_u128(0x9a6e);
    let page = |fixture: &mut Fixture, from: Option<Uuid>, editor: Option<Uuid>| {
        fixture.host.show_block(be_sdk_beui::ShowRequest {
            block_id: block,
            block_type: SHOWN_TYPE,
            via: None,
            editor,
            from,
        });
        fixture.settle();
        fixture.test.settle();
        (fixture.open_tabs(), fixture.host.focused_block().editor)
    };
    show(&mut fixture, block, None);
    let alone = fixture.open_tabs();
    let (tabs, shown) = page(&mut fixture, Some(block), Some(editor));
    assert!(tabs > alone, "the page opens beside the block's own");
    assert_eq!(shown, Some(editor));
    assert_eq!(page(&mut fixture, None, None), (tabs, None), "gone back to");
    assert_eq!(
        page(&mut fixture, Some(block), Some(editor)),
        (tabs, Some(editor)),
        "and the page shows again rather than opening twice"
    );
}
