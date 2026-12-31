use super::*;

#[test]
fn every_themes_muted_text_can_be_read_wherever_it_lies() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT, Theme::EPAPER] {
        let on_picked = Theme::on_picked(theme.kind).unwrap_or(theme);
        for (name, ground) in grounds(&theme) {
            let ink = match name {
                "pressed" | "picked" | "picked and hovered" => on_picked.text_muted,
                _ => theme.text_muted,
            };
            let ratio = contrast(ink, ground);
            assert!(ratio >= 4.5, "{:?} on {name}: {ratio:.2}:1", theme.kind);
        }
    }
}
