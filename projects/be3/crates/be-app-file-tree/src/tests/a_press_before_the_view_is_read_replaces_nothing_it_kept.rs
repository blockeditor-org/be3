use be_sdk_beui::be_block_content::{BlockContent, EditorView};
use be_sdk_beui::shell::Shell;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockQuery, Focus};
use be_type_workspace::FolderContent;

use super::*;
use crate::root::rows::{Folded, Opened};

/// What is shown until then is not what was kept, so a press on it chooses nothing. A folder asked
/// for meanwhile opens once it is read.
#[test]
fn a_press_before_the_view_is_read_replaces_nothing_it_kept() {
    let folder = |id: u128, kind: Uuid, name: &str| {
        let mut folder = named_block(id, kind, MY_FILES, name);
        folder.references = vec![Uuid::from_u128(id + 1)];
        (named_block(id + 1, PLAIN, folder.id, "June"), folder)
    };
    let (in_plans, plans) = folder(5, PLAIN, "Plans");
    let (in_notes, notes) = folder(7, PLAIN, "Notes");
    let (in_drafts, drafts) = folder(9, FolderContent::CONTENT_TYPE, "Drafts");
    let mut late = editor();
    let view = Uuid::from_u128(0xf);
    let host = Host::default();
    host.set_view_block(Some(view));
    late.test = BeuiTest::new(open(&host, Uuid::from_u128(0xe)));
    late.test.hold(None, EditorView::document(None));
    late.host = host;
    containers_hold_blocks(&mut late);
    let mine = files_workspace(&late.host, &[plans.clone(), notes.clone(), drafts.clone()]);
    let inside = [&in_plans, &in_notes, &in_drafts];
    for block in [&mine, &plans, &notes, &drafts].into_iter().chain(inside) {
        late.test.store().add_block(block.clone());
    }
    let shown_by = BlockParent::Block(Uuid::from_u128(0xe));
    let viewing = BlockInfo::new(view, EditorViewContent::CONTENT_TYPE, shown_by);
    late.test.store().add_block(viewing);
    late.settle();
    let deleted = |fixture: &Fixture| {
        let watched = fixture.host.watched_blocks();
        watched.contains(&BlockQuery::Detached)
    };
    for at in [plans.id.to_string(), "orphans".to_owned()] {
        late.test.click(format!("file-tree.{at}.chevron"));
        late.settle();
    }
    Shell::of(late.test.editor()).report_focus(Focus {
        block_id: Some(drafts.id),
        block_type: FolderContent::CONTENT_TYPE,
        editor: None,
        via: vec![MY_FILES],
    });
    late.settle();
    let rows = |fixture: &mut Fixture| inside.map(|block| fixture.places(block.id).len());
    assert_eq!(rows(&mut late), [0, 0, 0]);
    assert!(!deleted(&late));

    let mut kept = EditorView::document(None);
    let mut folded = Folded::default();
    folded.orphans_open = true;
    let edits = [
        (kept.root()).set_view_state(Some(notes.id), Some(&Opened(true)), 1, Uuid::nil()),
        (kept.root()).set_view_state(None, Some(&folded), 1, Uuid::nil()),
    ];
    for edit in edits {
        let edit = edit.expect("it is written");
        kept.apply(&edit.expect("it is new"));
    }
    late.test.hold(Some(view), kept);
    late.settle();
    assert_eq!(
        rows(&mut late),
        [0, 1, 1],
        "what was kept, and what was asked for"
    );
    assert!(deleted(&late), "as it was kept");
}
