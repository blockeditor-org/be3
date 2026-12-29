use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

#[test]
fn the_demo_is_cleared_to_the_background_of_the_editors_theme() {
    let host = Host::default();
    let mut test = BeuiTest::<BeuiGalleryRoot>::new(open(&host, Uuid::new_v4()))
        .with_size(Vec2::new(1000.0, 700.0));
    test.set_preferences(be_sdk_beui::Preferences {
        theme: be_sdk_beui::ThemeKind::Light,
        ..Default::default()
    });
    test.run();
    test.snapshot("the_demo_is_cleared_to_the_background_of_the_editors_theme");
}
