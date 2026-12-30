use super::*;

#[test]
fn every_themes_warning_can_be_read() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT, Theme::EPAPER] {
        let ratio = contrast(theme.text, theme.warning_soft);
        assert!(ratio >= 4.5, "{:?}: {ratio:.2}:1", theme.kind);
    }
}
