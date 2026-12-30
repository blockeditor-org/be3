use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{AccessLevel, OpenRequest, ShellRequest, ShowBlock, ShowRequest};

use super::*;

/// As any document's tab does, over the files: it opens again once it is shared again, and Back
/// leaves it.
#[test]
fn a_folder_gone_into_that_may_no_longer_be_read_stays_and_says_so() {
    let (mut fixture, _) = profiled_sized(Some(Vec2::new(1100.0, 720.0)), None);
    fixture.test.catalog(catalog());
    let folder = places(&mut fixture).q4;
    fixture
        .host
        .request(ShellRequest::Show(ShowRequest::Block(ShowBlock {
            open: OpenRequest::of(folder, FolderContent::CONTENT_TYPE),
            from: None,
        })));
    fixture.settle();
    fixture.test.settle();
    let open = |fixture: &Fixture| {
        let children = fixture.test.children();
        children.iter().any(|placed| {
            matches!(placed.content, ChildContent::Block { block_id, .. } if block_id == folder)
        })
    };
    assert!(open(&fixture));

    let info = fixture
        .test
        .editor()
        .info(folder)
        .current()
        .expect("listed");
    for access in [AccessLevel::None, info.access] {
        let changed = be_sdk_beui::BlockInfo {
            access,
            ..info.clone()
        };
        fixture.test.store().add_block(changed);
        fixture.settle();
        fixture.test.settle();
        assert_eq!(open(&fixture), access.can_view());
        assert_eq!(fixture.says("No access"), !access.can_view());
        assert!(fixture.test.shown("dock.files.back"), "it lies there still");
    }
}
