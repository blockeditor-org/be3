use be_sdk_beui::be_block_content::BlockContent;

use super::a_block_s_children_show_as_small_or_large_icons::projects;
use super::*;

/// What is shown until then is not what was kept, so a press on it chooses nothing.
#[test]
fn a_press_before_the_view_is_read_replaces_nothing_it_kept() {
    let (folder, inside) = projects();
    let mut before = page(folder.clone(), inside.clone());
    before.sort_by("name");
    let kept = before.test.kept_view(Some(PAGE_VIEW));
    let [plans, budget] = [0, 1].map(|at: usize| inside[at].id);

    let mut late = page_unread(folder, inside);
    let kind = EditorViewContent::CONTENT_TYPE;
    let view = BlockInfo::new(PAGE_VIEW, kind, BlockParent::Block(SHELL));
    late.test.store().add_block(view);
    late.settle();
    let first = late.row(plans);
    late.test.click("file-tree.display.grid");
    late.settle();
    assert_eq!(late.row(plans), first);

    late.test.hold(Some(PAGE_VIEW), kept);
    late.settle();
    assert!(
        late.row(budget).top() < late.row(plans).top(),
        "a list by name, as was kept"
    );
}
