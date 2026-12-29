use be_sdk_beui::beui::{PointerButton, Pos2};
use be_sdk_beui::{Preferences, ThemeKind};

use super::*;

#[test]
fn two_files_show_together_on_a_phone() {
    for (way, size) in [
        ("upright", Vec2::new(390.0, 800.0)),
        ("on_its_side", Vec2::new(800.0, 390.0)),
    ] {
        let (mut fixture, _) = profiled_sized(Some(size), None);
        fixture.test.set_preferences(Preferences {
            theme: ThemeKind::Light,
            ..Preferences::default()
        });
        let places = places(&mut fixture);
        for file in [places.minutes, places.budget] {
            show(&mut fixture, file, None);
        }
        fixture.test.click("dock.switch");
        fixture.settle();
        fixture.test.settle();

        let card = fixture.test.rect_of("dock.switcher.tab.2").center();
        let over = Pos2::ZERO + size * 0.75;
        fixture.test.down(card, PointerButton::Primary);
        fixture.test.hover(over);
        fixture.settle();
        fixture.test.settle();
        assert_eq!(fixture.shown(), vec![places.budget]);
        fixture
            .test
            .snapshot(&format!("a_file_is_carried_to_a_half_of_a_phone_{way}"));

        fixture.test.up(over, PointerButton::Primary);
        fixture.settle();
        fixture.test.settle();
        let shown = fixture.shown();
        assert!(shown.contains(&places.minutes) && shown.contains(&places.budget));
        fixture
            .test
            .snapshot(&format!("two_files_show_together_on_a_phone_{way}"));
    }
}
