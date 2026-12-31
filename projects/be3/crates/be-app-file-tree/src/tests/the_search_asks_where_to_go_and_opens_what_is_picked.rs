use be_sdk_beui::{ChildContent, PickPurpose, PickedBlock};

use super::*;

#[test]
fn the_search_asks_where_to_go_and_opens_what_is_picked() {
    for on_phone in [false, true] {
        let mut fixture = beside_tabs(on_phone, &[&[11], &[12, 13]]);
        fixture.test.click("file-tree.search");
        fixture.settle();
        let picker = fixture.test.placed_picker().expect("it opens a picker");
        let ChildContent::Picker { filter, .. } = picker.content else {
            unreachable!("placed_picker finds a picker")
        };
        assert_eq!(
            filter.purpose,
            PickPurpose::GoTo {
                place: BlockParent::Unfiled,
                recent: [11, 12, 13].map(Uuid::from_u128).to_vec(),
            }
        );
        fixture.opened();
        fixture.test.answer_picker(Ok(Some(PickedBlock {
            block_id: Uuid::from_u128(12),
            block_type: PLAIN,
            linked: true,
            name: None,
            placed: None,
            at: None,
        })));
        fixture.settle();
        assert_eq!(fixture.opened(), [Uuid::from_u128(12)]);
    }
}
