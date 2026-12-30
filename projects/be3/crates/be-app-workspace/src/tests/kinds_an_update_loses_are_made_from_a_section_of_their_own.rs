use be_sdk_beui::{BlockInfo, NamedBlock, Search, SearchResults};

use super::*;

#[test]
fn kinds_an_update_loses_are_made_from_a_section_of_their_own() {
    const LOST: &str = "Lost when the app updates";
    let phone = Vec2::new(390.0, 844.0);
    for (named, size, sheet) in [
        ("", Vec2::new(520.0, 560.0), None),
        ("_on_a_phone", phone, Some(0)),
    ] {
        let (mut fixture, _) = editor_sized(Some(size));
        let template = keep_a_template(&mut fixture);
        let plan = Uuid::from_u128(0x7e_2000);
        for (block, name, parent) in [
            (template, "Weekly plan", BlockParent::Unfiled),
            (plan, "Plan", BlockParent::Root),
        ] {
            let mut info = BlockInfo::new(block, TEMPLATE_TYPE, parent);
            info.set_name(name);
            fixture.test.store().add_block(info);
        }
        fixture.test.catalog(early_catalog());
        let mut picker = picking_with(&fixture, filter(), BlockParent::Unfiled, sheet);
        picker.test.settle();
        let kinds = [
            format!("picker.lost.{TEMPLATE_EDITOR}/main"),
            format!("picker.lost.{template}"),
        ];
        assert_eq!(picker.test.label("picker.lost"), LOST);
        let heading = picker.test.rect_of("picker.lost");
        assert!(picker.test.rect_of("picker.new.import").bottom() <= heading.top());
        for kind in &kinds {
            assert!(picker.test.rect_of(kind).top() >= heading.bottom());
            assert!(
                !picker.test.label(kind).contains(LOST),
                "its heading says so"
            );
        }
        picker
            .test
            .snapshot(&format!("kinds_an_update_loses{named}"));

        picker.test.type_text("plan");
        picker.settle();
        let search = Search {
            text: "plan".to_owned(),
            within: None,
            types: Vec::new(),
        };
        let found = SearchResults {
            names: vec![NamedBlock {
                block_id: plan,
                block_type: TEMPLATE_TYPE,
                name: "Plan".to_owned(),
                parent: Some(BlockParent::Root),
                folders: vec!["Work".to_owned()],
            }],
            searched: true,
            complete: true,
            ..SearchResults::default()
        };
        picker.host.set_search(search, found);
        picker.settle();
        for row in [
            format!("picker.named.{plan}"),
            format!("picker.new.named.{TEMPLATE_EDITOR}/main"),
        ] {
            let says = picker.test.label(&row);
            assert!(says.contains(LOST), "{row} says {says}");
        }
        picker
            .test
            .snapshot(&format!("what_an_update_loses_among_what_is_typed{named}"));
    }
}
