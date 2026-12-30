use super::*;

/// The settings open their storage page so: the same block, in another of its editors.
#[test]
fn a_page_a_block_opens_of_itself_is_a_document_of_its_own() {
    let (mut fixture, block) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    let editor = Uuid::from_u128(0x9a6e);
    let mut catalog = catalog();
    catalog.editors.push(be_sdk_beui::EditorDescriptor {
        editor,
        edits: be_sdk_beui::Edits::Type(SHOWN_TYPE),
        name: "Storage".to_owned(),
        icon_codepoint: "\u{e0ed}".to_owned(),
        extensions: Vec::new(),
        exporters: Vec::new(),
    });
    fixture.test.catalog(catalog);
    let shown = |fixture: &Fixture| {
        let focused = fixture.test.editor().focused().current();
        (fixture.open_tabs(), focused.editor)
    };
    show(&mut fixture, block, None);
    let alone = fixture.open_tabs();
    let own = child_of(&fixture, block);
    let place = be_sdk_beui::PagePlace::Tab;
    show_page(&mut fixture, block, editor, place, Some(own));
    let (tabs, page) = shown(&fixture);
    assert!(tabs > alone, "the page opens beside the block's own");
    assert_eq!(page, Some(editor));
    show(&mut fixture, block, None);
    assert_eq!(shown(&fixture), (tabs, None), "gone back to");
    show_page(&mut fixture, block, editor, place, Some(own));
    assert_eq!(
        shown(&fixture),
        (tabs, Some(editor)),
        "and the page shows again rather than opening twice"
    );
    assert!(fixture.says("Storage"), "the page goes by its own name");

    // A link in the page opens after the page, not after the block's own tab.
    let linked = Uuid::new_v4();
    let mut info = be_sdk_beui::BlockInfo::new(linked, SHOWN_TYPE, BlockParent::Root);
    info.set_name("Profile");
    fixture.test.store().add_block(info);
    follow(&mut fixture, block, linked);
    // Shown again, the block names the tab, so its row alone says the others' names.
    show(&mut fixture, block, None);
    let left = |tab: &str| fixture.text_rect(tab).left();
    assert!(left("Storage") < left("Profile"));
}
