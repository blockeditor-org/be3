use super::*;

#[test]
fn what_is_written_on_a_panels_controls_can_be_read_over_any_page() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT] {
        let look = Material::Panel.look(theme.kind, false, [0; 3], false);
        let (GlassStain::AtMost(light) | GlassStain::AtLeast(light)) = look.stain else {
            panic!("a panel is stained");
        };
        let ground = Color32::from_gray((light.powf(1.0 / 2.2) * 255.0).round() as u8);
        for fill in [theme.on_panel, theme.on_panel_hover, theme.on_panel_pressed] {
            for ink in [theme.text, theme.text_muted, theme.danger, theme.accent] {
                let ratio = contrast(held(ink, theme.kind, READABLE), over(fill, ground));
                assert!(ratio >= READABLE, "{:?}: {ratio} on {fill:?}", theme.kind);
            }
        }
    }
}
