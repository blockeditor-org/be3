use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockQuery, ChildContent, PickPurpose, PickedBlock};
use be_type_workspace::WorkspaceContent;

use super::*;

const TEAM: Uuid = Uuid::from_u128(4);

fn home(on_phone: bool) -> Fixture {
    let mut fixture = match on_phone {
        true => phone(),
        false => editor(),
    };
    containers_hold_blocks(&mut fixture);
    my_files(&mut fixture, Vec::new());
    let mut team = named_block(4, WorkspaceContent::CONTENT_TYPE, MY_FILES, "Team");
    team.parent = Some(BlockParent::Root);
    team.author = Some(fixture.host.account_id());
    let own = files_workspace(&fixture.host, &[]);
    let places = vec![own, team];
    fixture.host.set_blocks(BlockQuery::Roots, places);
    fixture.settle();
    fixture
}

/// Each workspace and Unfiled has a plus of its own, and on a phone New makes something Unfiled. One
/// made there is not placed anywhere.
#[test]
fn home_makes_something_in_each_place_and_a_workspace_at_their_end() {
    let team = format!("file-tree.{TEAM}.add");
    let presses = [
        (false, team.as_str(), BlockParent::Block(TEAM)),
        (false, "file-tree.unfiled.add", BlockParent::Unfiled),
        (true, team.as_str(), BlockParent::Block(TEAM)),
        (true, "file-tree.unfiled.add", BlockParent::Unfiled),
        (true, "file-tree.new", BlockParent::Unfiled),
    ];
    for (on_phone, button, into) in presses {
        let mut fixture = home(on_phone);
        assert!(!fixture.test.shown("file-tree.shared.add"));
        assert!(!fixture.test.shown("file-tree.deleted.add"));
        let top = |id: &str| fixture.test.rect_of(&format!("file-tree.{id}.row")).top();
        assert!(top("deleted") < top("new-workspace"));

        fixture.test.click(button);
        fixture.settle();
        let picker = fixture.test.placed_picker().expect("it opens a picker");
        let ChildContent::Picker { filter, .. } = picker.content else {
            unreachable!("placed_picker finds a picker")
        };
        assert_eq!(filter.purpose, PickPurpose::New(into), "{button}");
        fixture.asked();
        fixture.test.answer_picker(Ok(Some(PickedBlock {
            block_id: Uuid::from_u128(11),
            block_type: PLAIN,
            linked: false,
            name: None,
            placed: None,
            at: None,
        })));
        fixture.settle();
        let asked = fixture.asked();
        let mut asked = asked.iter();
        let placed = asked.any(|(_, command)| matches!(command, BlockCommand::Place { .. }));
        assert_eq!(placed, into != BlockParent::Unfiled, "{button}");
    }
}
