use super::*;

/// The settings open their storage page so: the same block, in another of its editors.
#[test]
fn a_page_a_block_opens_of_itself_is_a_document_of_its_own() {
    let (mut fixture, block) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    let (document, editor) = (Uuid::from_u128(0x9a6d), Uuid::from_u128(0x9a6e));
    let mut catalog = catalog();
    for (editor, name) in [(document, "Document"), (editor, "Storage")] {
        catalog.editors.push(be_sdk_beui::EditorDescriptor {
            editor,
            edits: be_sdk_beui::Edits::Type(SHOWN_TYPE),
            name: name.to_owned(),
            icon_codepoint: "\u{e0ed}".to_owned(),
            extensions: Vec::new(),
            exporters: Vec::new(),
        });
    }
    fixture.test.catalog(catalog);
    let shown = |fixture: &Fixture| {
        let children = fixture.test.children();
        let mut live = children.iter().filter(|placed| {
            placed.mode != be_sdk_beui::ChildMode::Hidden
                && placed.content.block_id() == Some(block)
        });
        let ChildContent::Block { editor, .. } = live.next().expect("it is shown").content else {
            panic!("a block is shown");
        };
        assert!(live.next().is_none(), "one document shows");
        (fixture.open_tabs(), editor)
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
    fixture.test.settle();
    assert_eq!(shown(&fixture), (tabs, Some(document)), "gone back to");
    show_page(&mut fixture, block, editor, place, Some(own));
    assert_eq!(
        shown(&fixture),
        (tabs, Some(editor)),
        "and the page shows again rather than opening twice"
    );
    assert!(fixture.says("Storage"), "the page goes by its own name");

    // A link in the page opens in the page's tab, not in the block's own.
    let linked = Uuid::new_v4();
    let mut info = be_sdk_beui::BlockInfo::new(linked, SHOWN_TYPE, BlockParent::Root);
    info.set_name("Profile");
    fixture.test.store().add_block(info);
    follow(&mut fixture, block, linked);
    show(&mut fixture, block, None);
    assert!(fixture.says("Profile +1"));
}
