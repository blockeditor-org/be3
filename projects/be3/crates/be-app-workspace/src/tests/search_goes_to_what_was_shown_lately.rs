use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, Search, SearchResults};

use super::*;

/// Enter goes to the first, a folder as to any other, and what was deleted since is not among them.
#[test]
fn search_goes_to_what_was_shown_lately() {
    for (size, sheet, painting) in [
        (Vec2::new(600.0, 600.0), None, "search_goes_to_a_file"),
        (
            Vec2::new(390.0, 844.0),
            Some(0),
            "search_goes_to_a_file_on_a_phone",
        ),
        (
            Vec2::new(844.0, 390.0),
            Some(0),
            "search_goes_to_a_file_on_a_phone_on_its_side",
        ),
    ] {
        let (mut fixture, _) = editor_sized(Some(size));
        fixture.test.catalog(catalog());
        let places = places(&mut fixture);
        let mut gone = be_sdk_beui::BlockInfo::new(places.trips, SHOWN_TYPE, BlockParent::Unfiled);
        gone.deleted = true;
        fixture.test.store().add_block(gone);
        let recent = vec![places.trips, places.q4, places.budget, places.minutes];
        let going = going_from(BlockParent::Block(places.work), recent);
        let mut fixture = picking_with(&fixture, going, BlockParent::Unfiled, sheet);
        fixture.host.set_search(
            Search {
                most: 0,
                ..typing("")
            },
            SearchResults {
                kinds: vec![SHOWN_TYPE, FolderContent::CONTENT_TYPE],
                searched: true,
                ..SearchResults::default()
            },
        );
        fixture.test.settle();
        assert!(
            !fixture
                .test
                .shown(&format!("picker.blocks.{}", places.trips))
        );
        fixture.test.snapshot(painting);
        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.test.settle();
        let picked = fixture.test.take_picked();
        assert!(
            matches!(picked.as_slice(), [Ok(Some(picked))] if picked.block_id == places.q4),
            "answered {picked:?}"
        );
    }
}
