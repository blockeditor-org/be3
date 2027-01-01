use be_sdk_beui::be_block::{Home, HomeContent, Settings, SettingsContent};
use be_sdk_beui::be_block_content::be_block_model::BlockRef;
use be_sdk_beui::be_block_content::{BlockContent, EditorView, SETTINGS};
use be_sdk_beui::{BlockInfo, BlockQuery};
use be_type_workspace::WorkspaceContent;

use super::*;

const TEAM: Uuid = Uuid::from_u128(4);
const PLANS: Uuid = Uuid::from_u128(6);
const BUDGET: Uuid = Uuid::from_u128(7);

/// Two workspaces, which pin Plans both and the other Budget too.
fn pinned(view: EditorViewContent) -> Fixture {
    let mut fixture = viewed(view);
    let plans = named_block(6, PLAIN, MY_FILES, "Plans");
    let budget = named_block(7, PLAIN, TEAM, "Budget");
    let mut files = files_workspace(&fixture.host, std::slice::from_ref(&plans));
    let mut team = named_block(4, WorkspaceContent::CONTENT_TYPE, MY_FILES, "Team");
    team.parent = Some(BlockParent::Root);
    team.references = vec![BUDGET];
    files
        .metadata
        .insert(&SETTINGS, &BlockRef(Uuid::from_u128(20)));
    team.metadata
        .insert(&SETTINGS, &BlockRef(Uuid::from_u128(30)));
    let roots: Vec<BlockInfo> = vec![files, team];
    fixture.host.set_blocks(BlockQuery::Roots, roots);
    fixture.settle();
    for (workspace, inside) in [(MY_FILES, &plans), (TEAM, &budget)] {
        let inside = vec![inside.clone()];
        fixture
            .host
            .set_blocks(BlockQuery::References(workspace), inside);
    }
    for info in [plans, budget] {
        fixture
            .host
            .set_blocks(BlockQuery::Block(info.id), vec![info]);
    }
    for (settings, pins) in [(20, vec![PLANS]), (30, vec![PLANS, BUDGET])] {
        let home = Uuid::from_u128(settings + 1);
        let mut kinds = SettingsContent::default();
        kinds.apply(&Settings::set_kind(HomeContent::CONTENT_TYPE, home));
        fixture.test.hold(Some(Uuid::from_u128(settings)), kinds);
        let mut kept = HomeContent::default();
        for pin in pins {
            kept.apply(&Home::pin(pin, true));
        }
        fixture.test.hold(Some(home), kept);
    }
    fixture.settle();
    fixture
}

#[test]
fn what_is_pinned_in_any_workspace_is_listed_once_until_it_is_folded() {
    let listed = |fixture: &Fixture| {
        let row = |id: Uuid| format!("file-tree.pinned.{id}.row");
        [PLANS, BUDGET].map(|id| fixture.test.shown(&row(id)))
    };
    let mut fixture = pinned(EditorView::document(None));
    assert_eq!(listed(&fixture), [true; 2]);
    // Plans, Budget and Places follow the heading, a row each.
    let top = |id: &str| fixture.test.rect_of(&format!("file-tree.{id}.row")).top();
    let plans = top(&format!("pinned.{PLANS}"));
    let budget = top(&format!("pinned.{BUDGET}"));
    let height = plans - top("pinned");
    assert!(height > 0.0);
    assert_eq!([budget - plans, top("places") - budget], [height; 2]);
    fixture
        .test
        .snapshot("what_is_pinned_in_any_workspace_is_listed_once_until_it_is_folded");

    fixture.test.click("file-tree.pinned.row");
    fixture.settle();
    assert_eq!(listed(&fixture), [false; 2]);

    let reopened = pinned(fixture.test.kept_view(None));
    assert_eq!(listed(&reopened), [false; 2], "it is folded as it was left");
}
