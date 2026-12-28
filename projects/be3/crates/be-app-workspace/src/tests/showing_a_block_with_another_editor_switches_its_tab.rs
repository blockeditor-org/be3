use super::*;

const BUILT_IN: Uuid = Uuid::from_u128(1);
const DEBUG: Uuid = Uuid::from_u128(2);

fn shown_editors(fixture: &Fixture) -> Vec<Option<Uuid>> {
    fixture
        .test
        .children()
        .iter()
        .filter_map(|placement| match placement.content {
            ChildContent::Block { editor, .. } => Some(editor),
            _ => None,
        })
        .collect()
}

fn with_editor(fixture: &mut Fixture, id: Uuid, editor: Uuid) {
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                block_id: id,
                block_type: SHOWN_TYPE,
                via: None,
                editor: Some(editor),
                at: None,
                keyboard: false,
            },
            from: None,
        }),
    ));
    fixture.settle();
}

#[test]
fn showing_a_block_with_another_editor_switches_its_tab() {
    let (mut fixture, opened) = editor();
    let mut catalog = catalog();
    catalog.editors = vec![
        be_sdk_beui::EditorDescriptor {
            editor: BUILT_IN,
            edits: be_sdk_beui::Edits::Type(SHOWN_TYPE),
            name: "Shown".to_owned(),
            icon_codepoint: String::new(),
            extensions: Vec::new(),
            exporters: Vec::new(),
        },
        be_sdk_beui::EditorDescriptor {
            editor: DEBUG,
            edits: be_sdk_beui::Edits::Any,
            name: "Debug view".to_owned(),
            icon_codepoint: String::new(),
            extensions: Vec::new(),
            exporters: Vec::new(),
        },
    ];
    fixture.test.catalog(catalog);

    show(&mut fixture, opened, None);
    assert_eq!(
        shown_editors(&fixture),
        vec![Some(BUILT_IN)],
        "a block opens in its type's own editor"
    );

    with_editor(&mut fixture, opened, DEBUG);
    assert_eq!(fixture.open_tabs(), 1, "the block keeps its one tab");
    assert_eq!(shown_editors(&fixture), vec![Some(DEBUG)]);

    show(&mut fixture, opened, None);
    assert_eq!(
        shown_editors(&fixture),
        vec![Some(DEBUG)],
        "showing the block again keeps the editor its tab was switched to"
    );

    with_editor(&mut fixture, opened, BUILT_IN);
    assert_eq!(shown_editors(&fixture), vec![Some(BUILT_IN)]);
}
