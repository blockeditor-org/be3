use beui_types::{PreferenceSource, Preferences, ThemeKind};

use super::the_chrome_around_a_curved_panel::window;
use super::*;

#[test]
fn the_chrome_follows_the_theme() {
    let (mut space, now, context) = painted_space();
    let mut main = window(&context, WindowId::MAIN, PLATFORM, "Main");
    main.window.appearance.title = Some("Workspace".to_owned());
    let windows = [main];
    space.compose(&windows, &[], &view(now));
    space.chrome.slider = Some(WindowId::MAIN);
    space.chrome.hovered = Some((WindowId::MAIN, Part::Move));
    for (theme, name) in [
        (ThemeKind::Dark, "the_chrome_follows_the_theme_dark"),
        (ThemeKind::Light, "the_chrome_follows_the_theme_light"),
    ] {
        let preferences = Preferences {
            theme,
            ..Preferences::default()
        };
        context
            .preferences()
            .set_layer(PreferenceSource::System, preferences.into());
        assert_scene(&mut space, now, &windows, name);
    }
}
