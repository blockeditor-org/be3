use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{OpenRequest, PagePlace, PickedBlock, ShellRequest, ShowRequest};

use super::*;

/// As what the folder's page itself opens does.
#[test]
fn what_is_picked_by_its_name_to_add_to_a_folders_tab_gets_a_tab_too() {
    let (mut fixture, _) = profiled_sized(Some(Vec2::new(390.0, 800.0)), None);
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let page = ShowRequest::Block(OpenRequest {
        editor: Some(FILES_EDITOR),
        page: Some(PagePlace::Tab),
        ..OpenRequest::of(places.q4, FolderContent::CONTENT_TYPE)
    });
    fixture.host.request(ShellRequest::Show(page));
    fixture.settle();
    fixture.test.settle();
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    fixture.test.click("dock.switcher.add");
    fixture.settle();
    fixture.test.answer_picker(Ok(Some(PickedBlock {
        block_id: places.minutes,
        block_type: SHOWN_TYPE,
        linked: true,
        name: Some("Minutes".to_owned()),
        placed: None,
        at: None,
    })));
    fixture.settle();
    fixture.test.settle();
    assert_eq!(fixture.focused(), Some(places.minutes));
    let open = kept_recent(&mut fixture).open;
    let documents: Vec<usize> = open.iter().map(|tab| tab.documents.len()).collect();
    assert_eq!(documents, [1, 1]);
}
