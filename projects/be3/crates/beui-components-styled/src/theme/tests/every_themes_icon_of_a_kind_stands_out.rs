use super::*;

/// Colours an app may have for a kind of thing: as strong as one on a dark page is.
const KINDS: [[u8; 3]; 5] = [
    [172, 145, 47],
    [211, 126, 59],
    [64, 155, 173],
    [44, 158, 128],
    [46, 112, 178],
];

#[test]
fn every_themes_icon_of_a_kind_stands_out() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT] {
        for [r, g, b] in KINDS {
            let ink = icon_ink(Color32::from_rgb(r, g, b), theme.text.into());
            let ink = ink.as_literal().expect("a mix of literals");
            for ground in [theme.background, theme.surface, theme.control] {
                let ratio = contrast(ink, ground);
                assert!(ratio >= 3.0, "{:?}: {ink:?} at {ratio:.2}:1", theme.kind);
            }
        }
    }
}
