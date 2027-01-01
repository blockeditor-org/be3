use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, Failure, PickedBlock, Preferences, ThemeKind};
use be_type_workspace::WorkspaceContent;

use super::*;

/// The button names the place, or says how many people see the blocks there who don't now, or that it
/// can't be told. It does nothing until another place than where the blocks are is chosen.
#[test]
fn blocks_are_moved_to_a_place_chosen_from_all_there_are() {
    const MOVE: &str = "picker.places.move";
    let card = Vec2::new(440.0, 520.0);
    let phone = Vec2::new(390.0, 844.0);
    for (named, size, sheet, theme) in [
        ("", card, None, ThemeKind::Dark),
        (
            "_on_a_tablet",
            Vec2::new(1024.0, 768.0),
            Some(0),
            ThemeKind::Dark,
        ),
        ("_on_a_phone", phone, Some(0), ThemeKind::Dark),
        ("_in_a_light_theme", card, None, ThemeKind::Light),
        ("_on_e_paper", card, None, ThemeKind::EPaper),
    ] {
        let (mut beside, _) = editor_sized(Some(size));
        beside.test.catalog(catalog());
        let places = places(&mut beside);
        let mut fixture = moving(&beside, places.budget, sheet);
        if theme != ThemeKind::Dark {
            fixture.test.set_preferences(Preferences {
                theme,
                ..Preferences::default()
            });
        }
        fixture.test.settle();
        let row = |place: Uuid| format!("picker.places.{place}.row");
        assert!(fixture.says("Move \u{201c}Budget\u{201d}"));
        assert!(fixture.test.label(&row(places.work)).contains("Here now"));
        for place in [places.space, places.trips, places.q4] {
            assert!(!fixture.test.label(&row(place)).contains("Here now"));
        }
        assert!(
            !fixture.test.shown(&row(places.minutes)),
            "it holds nothing"
        );
        fixture.test.click(MOVE);
        fixture.test.click(row(places.work));
        fixture.settle();
        fixture.test.click(MOVE);
        fixture.settle();
        assert_eq!(fixture.test.take_picked(), [], "it is there now");

        fixture.test.click(row(places.trips));
        fixture.settle();
        assert_eq!(fixture.test.label(MOVE), "Move to Trips");
        fixture.test.set_gaining(Err(Failure::Unavailable));
        fixture.test.click(row(places.q4));
        fixture.settle();
        assert_eq!(fixture.test.label(MOVE), "Move to Q4");
        assert!(fixture.says("Can\u{2019}t tell who gains access right now."));
        fixture.test.set_gaining(Ok(4));
        fixture.test.click(row(places.space));
        fixture.settle();
        fixture.test.settle();
        assert_eq!(fixture.test.label(MOVE), "Move and share with 4 people");
        fixture
            .test
            .snapshot(&format!("blocks_are_moved_to_a_place_chosen{named}"));

        // What is chosen stays so as the keyboard goes on.
        match sheet {
            Some(_) => fixture.test.click(MOVE),
            None => {
                fixture.test.key(Key::Enter, Modifiers::NONE);
            }
        }
        fixture.settle();
        assert_eq!(
            fixture.test.take_picked(),
            [Ok(Some(PickedBlock {
                block_id: places.space,
                block_type: WorkspaceContent::CONTENT_TYPE,
                linked: true,
                name: Some("Team space".to_owned()),
                placed: None,
                at: None,
            }))]
        );
        assert_eq!(
            fixture.test.store().block(places.budget).unwrap().parent,
            Some(BlockParent::Block(places.work)),
            "who asked moves them"
        );
    }
}
