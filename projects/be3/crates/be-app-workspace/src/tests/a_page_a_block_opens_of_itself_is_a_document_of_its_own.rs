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
    let page = |fixture: &mut Fixture, from: Option<Uuid>, editor: Option<Uuid>| {
        fixture.host.request(be_sdk_beui::ShellRequest::Show(
            be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
                open: be_sdk_beui::OpenRequest {
                    block_id: block,
                    block_type: SHOWN_TYPE,
                    via: None,
                    editor,
                    at: None,
                    keyboard: false,
                },
                from,
            }),
        ));
        fixture.settle();
        fixture.test.settle();
        (
            fixture.open_tabs(),
            fixture.test.editor().focused().current().editor,
        )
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
    assert!(fixture.says("Storage"), "the page goes by its own name");

    // A link in the page opens after the page, not after the block's own tab.
    let linked = Uuid::new_v4();
    let mut info = be_sdk_beui::BlockInfo::new(linked, SHOWN_TYPE, BlockParent::Root);
    info.set_name("Profile");
    fixture.test.store().add_block(info);
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                block_id: linked,
                block_type: SHOWN_TYPE,
                via: None,
                editor: None,
                at: None,
                keyboard: false,
            },
            from: Some(block),
        }),
    ));
    fixture.settle();
    fixture.test.settle();
    // Shown again, the block names the tab, so its row alone says the others' names.
    page(&mut fixture, None, None);
    let left = |tab: &str| fixture.text_rect(tab).left();
    assert!(left("Storage") < left("Profile"));
}
