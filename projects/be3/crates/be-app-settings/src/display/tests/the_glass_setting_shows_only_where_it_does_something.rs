use super::*;
use be_sdk_beui::testing::Host;

#[test]
fn the_glass_setting_shows_only_where_it_does_something() {
    assert!(!Harness::new().says("Glass"), "the host draws none");

    let host = Host::default();
    host.set_watched::<PreferenceSourcesWatch>(&HostPreferenceSources {
        effects: HostEffects::Slow,
        ..Default::default()
    });
    let mut settings = Harness::with_host(host);
    assert!(settings.says("Glass"));
    settings.choose(GLASS, 2);
    assert_eq!(settings.content().root().glass, Some(GlassUse::On));
    settings
        .editor
        .snapshot("the_glass_setting_shows_only_where_it_does_something");

    let e_paper = ThemeKind::ALL
        .iter()
        .position(|kind| *kind == ThemeKind::EPaper);
    settings.choose(THEME, e_paper.expect("a theme") + 1);
    assert_eq!(settings.content().root().theme, Some(ThemeKind::EPaper));
    assert!(!settings.says("Glass"), "the E-paper theme has none");
}
