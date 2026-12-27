use be_sdk_beui::{BlockTypeDescriptor, Catalog, ChildOperations, Press};

use super::*;

/// The workspace shell reveals a folder in its files; the desktop has no files tab, so a folder
/// shown there (quick open, a card, a link) still opens, in a window of its own.
#[test]
fn a_folder_shown_on_the_desktop_opens_in_a_window_of_its_own() {
    let mut fixture = Fixture::new();
    fixture.test.catalog(Catalog {
        types: vec![BlockTypeDescriptor {
            block_type: SHOWN_TYPE,
            display_name: "Folder".to_owned(),
            // A container, as a folder is: it has no editor of its own.
            color: None,
            icon_codepoint: String::new(),
            children: ChildOperations::default(),
            press: Press::Zoom,
            plain_file: false,
            frozen: true,
        }],
        templates: Vec::new(),
        editors: Vec::new(),
    });
    fixture.settle();
    let folder = Uuid::new_v4();

    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                block_id: folder,
                block_type: SHOWN_TYPE,
                via: None,
                editor: None,
                at: None,
                keyboard: false,
            },
            from: None,
        }),
    ));
    fixture.settle();

    assert!(
        fixture
            .placed_blocks()
            .iter()
            .any(|(block, _, _)| *block == folder),
        "the folder is placed in a window: {:?}",
        fixture.placed_blocks()
    );
}
