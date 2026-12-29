use super::*;
use beui_components_styled::material::{Material, READABLE, SEEN, held};
use beui_components_styled::theme::Theme;
use beui_types::{Color32, ThemeKind};

fn luminance([red, green, blue]: [u8; 3]) -> f32 {
    let linear = |part: u8| match f32::from(part) / 255.0 {
        part if part <= 0.04045 => part / 12.92,
        part => ((part + 0.055) / 1.055).powf(2.4),
    };
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

fn contrast(one: [u8; 3], other: [u8; 3]) -> f32 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn rgb(color: Color32) -> [u8; 3] {
    let [red, green, blue, _] = color.to_array();
    [red, green, blue]
}

/// Black, grey, white and the strongest colours.
const COLORS: [[u8; 3]; 9] = [
    [0; 3],
    [128; 3],
    [255; 3],
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 0],
    [0, 255, 255],
    [255, 0, 255],
];

#[test]
fn text_on_a_windows_frame_can_be_read_whatever_shows_through_it() {
    let bench = bench();
    let mut dim = Vec::new();
    for kind in [ThemeKind::Dark, ThemeKind::OledDark, ThemeKind::Light] {
        let theme = Theme::of(kind);
        let colors = [
            ("default", theme.text),
            ("muted", theme.text_muted),
            ("accent", theme.accent),
            ("danger", theme.danger),
        ];
        // A plate is its own colour, and nothing is written on a bar. The close button shows a glyph
        // in the default colour alone, which takes less to be seen, as every icon does.
        let materials = [
            (Material::Chrome, &colors[..], &[READABLE, SEEN][..]),
            (Material::Active, &colors[..], &[READABLE, SEEN][..]),
            (Material::Panel, &colors[..], &[READABLE, SEEN][..]),
            (Material::Danger, &colors[..1], &[SEEN][..]),
        ];
        for (material, colors, needed) in materials {
            for (hovered, over_page) in [(false, false), (true, false), (false, true), (true, true)]
            {
                for behind in COLORS {
                    let look = material.look(kind, hovered, rgb(theme.background), over_page);
                    let glass = [slab(vec![pane(8.0, 40.0, 240.0, 100.0, look)])];
                    let pixels = bench.drawn(|_, _| [behind[0], behind[1], behind[2], 255], &glass);
                    let [red, green, blue, _] = at(&pixels, 128, 90);
                    let written = colors
                        .iter()
                        .flat_map(|color| needed.iter().map(move |least| (color, *least)));
                    for ((name, color), least) in written {
                        let ratio = contrast(rgb(held(*color, kind, least)), [red, green, blue]);
                        if ratio < least {
                            dim.push(format!(
                                "{kind:?} {name} on {material:?}, hovered {hovered}, over a page {over_page}, over \
                                 {behind:?}: {ratio:.2} of {least} (glass {:.3})",
                                luminance([red, green, blue]),
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(dim.is_empty(), "{}", dim.join("\n"));
}
