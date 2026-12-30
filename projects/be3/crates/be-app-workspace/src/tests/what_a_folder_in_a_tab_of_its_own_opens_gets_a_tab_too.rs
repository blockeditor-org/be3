use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{OpenRequest, PagePlace, ShellRequest, ShowBlock, ShowRequest};

use super::*;

/// As what the files open does, whose editor it is shown in too.
#[test]
fn what_a_folder_in_a_tab_of_its_own_opens_gets_a_tab_too() {
    let (mut fixture, file) = profiled_sized(Some(Vec2::new(1100.0, 720.0)), None);
    fixture.test.catalog(catalog());
    let folder = places(&mut fixture).q4;
    let ask = |fixture: &mut Fixture, open: OpenRequest, from| {
        let show = ShowRequest::Block(ShowBlock { open, from });
        fixture.host.request(ShellRequest::Show(show));
        fixture.settle();
        fixture.test.settle();
    };
    let page = OpenRequest {
        editor: Some(FILES_EDITOR),
        page: Some(PagePlace::Tab),
        ..OpenRequest::of(folder, FolderContent::CONTENT_TYPE)
    };
    ask(&mut fixture, page, None);
    let from = child_of(&fixture, folder);
    ask(&mut fixture, OpenRequest::of(file, SHOWN_TYPE), Some(from));
    assert_eq!(fixture.focused(), Some(file));
    let open = kept_recent(&mut fixture).open;
    let documents: Vec<usize> = open.iter().map(|tab| tab.documents.len()).collect();
    assert_eq!(
        documents,
        [1, 1],
        "beside the folder's, not after it in that"
    );
}
