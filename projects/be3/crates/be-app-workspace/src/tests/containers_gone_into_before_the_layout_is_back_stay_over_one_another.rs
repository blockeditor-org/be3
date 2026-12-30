use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::testing::{Host, open};
use be_sdk_beui::{ChildMode, OpenRequest, ShellRequest, ShowBlock, ShowRequest};

use super::*;

#[test]
fn containers_gone_into_before_the_layout_is_back_stay_over_one_another() {
    let (mut first, kept) = profiled(None);
    show(&mut first, kept, None);
    let layout = profile(&mut first).stored(SavedLayout::ID).cloned();
    let layout = layout.expect("the layout is saved in the profile");

    let host = Host::default();
    host.set_editable(true);
    host.set_view_block(Some(SESSION));
    let editor = open(&host, SESSION);
    let test = BeuiTest::new(editor).with_size(Vec2::new(1100.0, 720.0));
    let mut fixture = Fixture::<WorkspaceUiRoot>::new(test, host);
    fixture.test.catalog(catalog());
    let [outer, inner] = [0x3a_0011, 0x3a_0012].map(Uuid::from_u128);
    for folder in [outer, inner] {
        let show = ShowRequest::Block(ShowBlock {
            open: OpenRequest::of(folder, FolderContent::CONTENT_TYPE),
            from: None,
        });
        fixture.host.request(ShellRequest::Show(show));
        fixture.settle();
    }
    let mut saved = EditorView::document(None);
    let edit = saved
        .root()
        .put_stored(SavedLayout::ID, Some(&layout), 1, Uuid::nil());
    saved.apply(&edit);
    fixture.test.hold(None, saved);
    fixture.settle();
    fixture.test.settle();

    // The files, or the topmost of the pages over them.
    let shown = |fixture: &Fixture| {
        let children = fixture.test.children();
        let pages = children
            .iter()
            .filter(|placed| placed.mode != ChildMode::Hidden);
        let blocks = pages.filter_map(|placed| match placed.content {
            ChildContent::Block {
                block_id,
                editor: Some(FILES_EDITOR),
                ..
            } => Some(block_id),
            _ => None,
        });
        blocks.last()
    };
    assert_eq!(shown(&fixture), Some(inner));
    fixture.test.click("dock.files.back");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(shown(&fixture), Some(outer), "beneath it, as gone into");
}
