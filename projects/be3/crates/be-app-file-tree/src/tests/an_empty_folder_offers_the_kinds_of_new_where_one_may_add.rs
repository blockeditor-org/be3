use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{ChildContent, PickPurpose};

use super::a_folders_page_shows_what_it_holds_by_its_picture_or_its_icon::kinds;
use super::*;

#[test]
fn an_empty_folder_offers_the_kinds_of_new_where_one_may_add() {
    let folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "House move");
    for (phone, named) in [(false, "wide"), (true, "on_a_phone")] {
        let mut fixture = page_shaped(folder.clone(), Vec::new(), |test| match phone {
            true => test.with_size(Vec2::new(390.0, 700.0)).on_phone(),
            false => test,
        });
        fixture.test.catalog(kinds());
        fixture
            .test
            .hold(Some(PAGE_VIEW), EditorViewContent::default());
        fixture.settle();
        assert!(fixture.says("Empty folder"));
        fixture.test.snapshot(&format!("an_empty_folder_{named}"));

        let kind = FolderContent::CONTENT_TYPE;
        fixture.test.click(format!("file-tree.make.{kind}"));
        fixture.settle();
        let picker = fixture.test.placed_picker().expect("it is made by New");
        let ChildContent::Picker { filter, .. } = picker.content else {
            unreachable!("placed_picker finds a picker")
        };
        let place = BlockParent::Block(folder.id);
        assert_eq!(filter.purpose, PickPurpose::New(place));
        assert_eq!(filter.block_types, [kind]);
    }

    let mut viewed = folder.clone();
    viewed.access = AccessLevel::View;
    let mut fixture = page(viewed, Vec::new());
    assert!(fixture.says("You can view this folder but not add to it."));
    assert!(!fixture.test.shown("file-tree.new"));
    fixture.test.snapshot("an_empty_folder_that_is_only_viewed");
}
