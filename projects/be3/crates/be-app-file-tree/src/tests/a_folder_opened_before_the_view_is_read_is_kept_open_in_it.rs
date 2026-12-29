use be_sdk_beui::BlockQuery;
use be_sdk_beui::be_block_content::EditorView;
use be_sdk_beui::testing::open;

use super::*;

/// So is a section.
#[test]
fn a_folder_opened_before_the_view_is_read_is_kept_open_in_it() {
    let mut folder = named_block(5, PLAIN, MY_FILES, "Plans");
    folder.references = vec![Uuid::from_u128(6)];
    let inside = named_block(6, PLAIN, folder.id, "June");
    let mut late = editor();
    let view = Uuid::from_u128(0xf);
    let host = Host::default();
    host.set_view_block(Some(view));
    late.test = BeuiTest::new(open(&host, Uuid::from_u128(0xe)));
    late.test.hold(None, EditorView::document(None));
    late.host = host;
    containers_hold_blocks(&mut late);
    let mine = files_workspace(&late.host, std::slice::from_ref(&folder));
    for block in [mine, folder.clone(), inside.clone()] {
        late.test.store().add_block(block);
    }
    late.settle();
    let press = |fixture: &mut Fixture, at: &str| {
        fixture.test.click(format!("file-tree.{at}.chevron"));
        fixture.settle();
    };
    press(&mut late, &folder.id.to_string());
    assert_eq!(late.places(inside.id).len(), 1);
    press(&mut late, "orphans");

    late.test.hold(Some(view), EditorView::document(None));
    late.settle();
    assert_eq!(late.places(inside.id).len(), 1, "it stays open");
    let kept = late.test.kept_view(Some(view));
    let held = kept.root();
    let of = held.state.keys().filter_map(|key| key.of);
    assert!(of.eq([folder.id]), "it is written once it can be");
    let deleted = late.host.watched_blocks().contains(&BlockQuery::Detached);
    assert!(deleted, "the section stays open");

    press(&mut late, &folder.id.to_string());
    assert_eq!(late.places(inside.id).len(), 0, "and closes");
}
