use super::*;

/// A secondary button on a `Shade` fill, pointed at, takes the `Hover` fill: in every theme it
/// stands apart from the control's fill and the shade it sits on (in Dark all three were one).
#[test]
fn a_button_pointed_at_on_a_shaded_area_shows_it_in_every_theme() {
    for (theme, name) in [
        (beui::ThemeKind::Dark, "dark"),
        (beui::ThemeKind::OledDark, "oled"),
        (beui::ThemeKind::Light, "light"),
        (beui::ThemeKind::EPaper, "epaper"),
    ] {
        let mut test = demo_in(WIDE, theme);
        open(&mut test, Page::Buttons);
        reveal(&mut test, "buttons.shade.secondary");
        test.hover("buttons.shade.secondary");
        test.frame(Vec::new());
        test.settle();
        test.snapshot(&format!("a_button_pointed_at_on_a_shaded_area_{name}"));
    }
}
