use be_sdk_api::{AccountStanding, StandingWatch};
use be_sdk_beui::{ChildContent, HostPanel};

use super::*;

/// Its button is the sidebar's, or on a phone in the bar above the page, and says while changes can't
/// be sent.
#[test]
fn the_account_is_one_press_away_from_home() {
    for (mut fixture, on_phone) in [(editor(), false), (phone(), true)] {
        fixture.settle();
        let says = |fixture: &Fixture| match on_phone {
            true => fixture.test.menu_entry("file-tree.host-menu").label,
            false => fixture
                .test
                .accessible_label("file-tree.host-menu")
                .expect("the button is named"),
        };
        assert_eq!(says(&fixture), "Account and settings");

        match on_phone {
            true => fixture.test.pick_menu("file-tree.host-menu"),
            false => fixture.test.click("file-tree.host-menu"),
        }
        fixture.settle();
        assert!(
            fixture
                .test
                .placed(|content| *content == ChildContent::Host(HostPanel::Menu))
                .is_some(),
            "the account button places the app's menu in a view it anchored"
        );

        fixture.test.set_watched::<StandingWatch>(&AccountStanding {
            held_up: true,
            among: Some("Tidy".to_owned()),
            ..Default::default()
        });
        fixture.settle();
        assert_eq!(
            says(&fixture),
            "Account and settings, changes wait to be sent"
        );
        assert!(fixture.test.shown("file-tree.organization"));
        if on_phone {
            assert!(fixture.test.menu_entry("file-tree.host-menu").marked);
        }
    }
}
