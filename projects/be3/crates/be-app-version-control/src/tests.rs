use be_block_repository::{
    Checkout, CheckoutConflict, CheckoutContent, ConflictKind, Repository, RepositoryContent,
};
use be_sdk_beui::be_block_content::LiveEdit;
use be_sdk_beui::beui::Vec2;
use be_sdk_beui::{
    BeuiRoot, BlockCommand, BlockInfo, BlockParent, BlockTypeDescriptor, ChildOperations,
    ConflictSide, Press, VersionBranch, VersionChange, VersionChangeKind, VersionCommand,
    VersionCommit, VersionOperation, VersionStatus, short_id,
};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use uuid::Uuid;

use crate::checkout::CheckoutRoot;
use crate::repository::RepositoryRoot;

mod a_block_moved_both_ways_has_no_versions_to_compare;
mod a_branch_says_how_much_on_it_is_not_saved;
mod a_change_is_saved_with_its_description;
mod a_change_with_clashing_edits_can_still_be_saved;
mod a_checkout_waits_for_its_version_status;
mod a_conflict_is_resolved_by_taking_a_side;
mod a_move_not_done_says_what_stops_it_and_holds_up_no_button;
mod a_step_is_undone_from_what_was_done;
mod an_empty_repository_offers_to_version_a_block;
mod another_branch_is_combined_into_this_one;
mod checking_a_branch_out_asks_the_host;
mod saving_a_change_lays_out_only_its_row_of_the_history;

const TEXT: Uuid = Uuid::from_u128(0x7465_7874);

fn editor<
    A: BeuiRoot + be_sdk_beui::AppEditor,
    C: LiveEdit + be_sdk_beui::be_block_content::Merge + Clone + Default,
>(
    content: C,
    status: VersionStatus,
) -> BeuiTest<A> {
    let mut editor = BeuiTest::editing(Uuid::new_v4());
    editor.hold(None, content);
    editor.set_version_status(status);
    editor.run();
    editor
}

/// Has `editor` know text blocks of the names of `blocks`.
fn name_texts<A: BeuiRoot + be_sdk_beui::AppEditor>(
    editor: &mut BeuiTest<A>,
    blocks: &[(u128, &str)],
) {
    editor.block_types(vec![BlockTypeDescriptor {
        block_type: TEXT,
        display_name: "Text".to_owned(),
        color: Some([0x4f, 0x8d, 0xf5]),
        icon_codepoint: "\u{e0cc}".to_owned(),
        children: ChildOperations::default(),
        press: Press::Open,
        plain_file: true,
        early: false,
    }]);
    for (id, name) in blocks {
        let mut info = BlockInfo::new(Uuid::from_u128(*id), TEXT, BlockParent::Root);
        info.set_name(*name);
        editor.store().add_block(info);
    }
    editor.settle();
}

fn repository(repository: Repository, status: VersionStatus) -> BeuiTest<RepositoryRoot> {
    editor(RepositoryContent::new(&repository), status)
}

fn checkout(checkout: Checkout, status: VersionStatus) -> BeuiTest<CheckoutRoot> {
    editor(CheckoutContent::new(&checkout), status)
}

fn branches() -> Vec<VersionBranch> {
    vec![VersionBranch {
        name: "main".into(),
        head: Some([7; 32]),
        unsaved: 0,
    }]
}

fn own(editor: &BeuiTest<impl BeuiRoot + be_sdk_beui::AppEditor>) -> Uuid {
    editor.block_id().expect("the editor has a block")
}

fn history() -> Vec<VersionCommit> {
    vec![VersionCommit {
        id: [7; 32],
        change: Uuid::from_bytes([3; 16]),
        parents: Vec::new(),
        author: Uuid::from_bytes([1; 16]),
        time: 1_000,
        message: "Started keeping versions".into(),
        conflicted: false,
    }]
}

fn working() -> VersionCommit {
    VersionCommit {
        id: [9; 32],
        change: Uuid::from_bytes([0xab; 16]),
        parents: vec![[7; 32]],
        author: Uuid::from_bytes([1; 16]),
        time: 2_000,
        message: String::new(),
        conflicted: false,
    }
}
