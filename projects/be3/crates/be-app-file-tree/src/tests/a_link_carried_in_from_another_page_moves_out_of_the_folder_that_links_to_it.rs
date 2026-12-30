use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockCommand, BlockParent};
use be_type_workspace::FolderContent;

use super::*;

/// The block a link names stays where it lives; the folder the link was carried out of lets go of it.
#[test]
fn a_link_carried_in_from_another_page_moves_out_of_the_folder_that_links_to_it() {
    let folder = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let first = named_block(5, PLAIN, folder.id, "First");
    let mut fixture = page(folder.clone(), vec![first.clone()]);
    fixture.asked();
    let [carried, other] = [9, 10].map(Uuid::from_u128);
    let beneath = fixture.row(first.id).center() + Vec2::new(0.0, 140.0);
    for linked in [true, false] {
        let from = Some(ListedIn {
            container: other,
            linked,
        });
        fixture.arrive_from(carried, from, beneath, true, DropAction::Move);
        fixture.settle();
        assert_eq!(
            fixture.asked()[0],
            (
                carried,
                BlockCommand::Move {
                    change: Uuid::nil(),
                    block_type: PLAIN,
                    source: BlockParent::Block(other),
                    destination: folder.id,
                    is_reference: linked,
                }
            )
        );
    }

    fixture.lift(first.id);
    let started = fixture.test.take_drags();
    let [Some(start)] = &started[..] else {
        panic!("the row left the files once: {started:?}");
    };
    let blocks = start.items.iter().find_map(|item| item.decode::<Blocks>());
    assert_eq!(
        blocks.unwrap().blocks[0].listed_in,
        Some(ListedIn {
            container: folder.id,
            linked: false,
        }),
        "a row says where it is carried out of"
    );
}
