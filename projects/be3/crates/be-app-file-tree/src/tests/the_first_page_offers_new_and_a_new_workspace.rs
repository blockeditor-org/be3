use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockQuery, ChildContent};
use be_type_workspace::WorkspaceContent;

use super::*;

/// New adds to My files, however many workspaces there are: each of the others has its own on its
/// row. None of this is offered in the page of a container, whose New adds into that.
#[test]
fn the_first_page_offers_new_and_a_new_workspace() {
    for mut fixture in [editor(), phone()] {
        containers_hold_blocks(&mut fixture);
        my_files(&mut fixture, Vec::new());
        let mut team = named_block(4, WorkspaceContent::CONTENT_TYPE, MY_FILES, "Team");
        team.parent = Some(BlockParent::Root);
        team.author = Some(fixture.host.account_id());
        let own = files_workspace(&fixture.host, &[]);
        fixture.host.set_blocks(BlockQuery::Roots, vec![own, team]);
        fixture.settle();
        let menu = fixture.test.menu_ids();
        let own = menu.iter().filter(|id| id.starts_with("file-tree."));
        let own: Vec<_> = own.map(String::as_str).collect();
        assert_eq!(
            own,
            [
                "file-tree.new",
                "file-tree.new-workspace",
                "file-tree.view",
                "file-tree.display.compact-tree",
                "file-tree.display.comfortable-tree"
            ]
        );

        fixture.new();
        let picker = fixture.test.placed_picker().expect("New opens a picker");
        let ChildContent::Picker { filter, .. } = picker.content else {
            unreachable!("placed_picker finds a picker")
        };
        assert_eq!(
            filter.purpose,
            be_sdk_beui::PickPurpose::New(BlockParent::Block(MY_FILES))
        );
        fixture.test.answer_picker(Ok(None));
        fixture.settle();
    }
}
