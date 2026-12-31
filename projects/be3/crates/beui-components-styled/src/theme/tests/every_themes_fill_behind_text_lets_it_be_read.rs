use super::*;

#[test]
fn every_themes_fill_behind_text_lets_it_be_read() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT, Theme::EPAPER] {
        for fill in [
            theme.accent_fill,
            theme.accent_fill_hover,
            theme.accent_fill_active,
        ] {
            let ratio = contrast(theme.on_accent, fill);
            assert!(ratio >= 4.5, "{:?} on {fill:?}: {ratio:.2}:1", theme.kind);
        }
    }
}
