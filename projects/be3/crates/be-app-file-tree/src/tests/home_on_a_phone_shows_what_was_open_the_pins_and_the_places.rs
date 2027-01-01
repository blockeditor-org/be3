use be_sdk_beui::be_block::{Home, HomeContent, Settings, SettingsContent};
use be_sdk_beui::be_block_content::be_block_model::BlockRef;
use be_sdk_beui::be_block_content::{BlockContent, ICON, ICON_COLOR, SETTINGS};
use be_sdk_beui::beui::Sides;
use be_sdk_beui::beui::styled::{LOADING_GRACE, ThemeKind};
use be_sdk_beui::{BlockQuery, OpenRequest, Preferences};

use super::*;

#[test]
fn home_on_a_phone_shows_what_was_open_the_pins_and_the_places() {
    let mut fixture = beside_tabs(true, &[&[11], &[12, 13], &[14]]);
    containers_hold_blocks(&mut fixture);
    let (settings, home) = (Uuid::from_u128(7), Uuid::from_u128(8));
    let mut pinned = named_block(12, PLAIN, MY_FILES, "Note 12");
    pinned.metadata.insert(&ICON, &"star".to_owned());
    pinned.metadata.insert(&ICON_COLOR, &[203, 91, 125]);
    let pin = pinned.id;
    let mut files = files_workspace(&fixture.host, std::slice::from_ref(&pinned));
    files.metadata.insert(&SETTINGS, &BlockRef(settings));
    fixture.host.set_blocks(BlockQuery::Roots, vec![files]);
    fixture
        .host
        .set_blocks(BlockQuery::Block(pin), vec![pinned]);
    fixture.settle();
    let mut kinds = SettingsContent::default();
    kinds.apply(&Settings::set_kind(HomeContent::CONTENT_TYPE, home));
    fixture.test.hold(Some(settings), kinds);
    let mut kept = HomeContent::default();
    kept.apply(&Home::pin(pin, true));
    fixture.test.hold(Some(home), kept);
    fixture.settle();

    fixture.test = fixture
        .test
        .with_size(Vec2::new(412.0, 915.0))
        .beneath(Sides {
            top: 72.0,
            bottom: 34.0,
            ..Sides::ZERO
        });
    fixture.settle();
    for (theme, painting) in [
        (ThemeKind::Dark, "home_on_a_phone"),
        (ThemeKind::Light, "home_on_a_phone_in_light"),
        (ThemeKind::EPaper, "home_on_a_phone_on_e_paper"),
    ] {
        fixture.test.set_preferences(Preferences {
            theme,
            ..Preferences::default()
        });
        fixture.settle();
        // No picture comes.
        fixture.test.advance(LOADING_GRACE);
        fixture.test.snapshot(painting);
    }

    fixture.opened();
    fixture.test.click(format!("file-tree.pinned.{pin}"));
    fixture.settle();
    let opens: Vec<OpenRequest> = fixture.test.take_opens();
    assert_eq!(opens.len(), 1);
    assert_eq!(opens[0].block_id, pin);
}
