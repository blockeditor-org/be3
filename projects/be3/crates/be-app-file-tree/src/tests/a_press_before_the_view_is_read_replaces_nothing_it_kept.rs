use be_sdk_beui::be_block_content::BlockContent;

use super::*;
use crate::root::rows::Opened;

/// What is shown until then is not what was kept, so a press on it chooses nothing.
#[test]
fn a_press_before_the_view_is_read_replaces_nothing_it_kept() {
    let folder = |id: u128, name: &str| {
        let mut folder = named_block(id, PLAIN, Uuid::from_u128(4), name);
        folder.references = vec![Uuid::from_u128(id + 1)];
        (named_block(id + 1, PLAIN, folder.id, "June"), folder)
    };
    let (in_plans, plans) = folder(5, "Plans");
    let (in_notes, notes) = folder(7, "Notes");
    let mut mine = named_block(4, PLAIN, MY_FILES, "Mine");
    mine.references = vec![plans.id, notes.id];
    let mut late = page_unread(mine.clone(), Vec::new());
    let kind = EditorViewContent::CONTENT_TYPE;
    let view = BlockInfo::new(PAGE_VIEW, kind, BlockParent::Block(SHELL));
    for block in [&mine, &plans, &notes, &in_plans, &in_notes, &view] {
        late.test.store().add_block(block.clone());
    }
    late.settle();
    late.test.click(format!("file-tree.{}.chevron", plans.id));
    late.settle();
    let rows =
        |fixture: &Fixture| [&in_plans, &in_notes].map(|block| fixture.places(block.id).len());
    assert_eq!(rows(&late), [0, 0]);

    let mut kept = EditorViewContent::default();
    let opened = kept
        .root()
        .set_view_state(Some(notes.id), Some(&Opened(true)), 1, Uuid::nil())
        .expect("it is written");
    kept.apply(&opened.expect("it is new"));
    late.test.hold(Some(PAGE_VIEW), kept);
    late.settle();
    assert_eq!(rows(&late), [0, 1], "what was kept");
}
