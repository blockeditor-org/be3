use super::*;
use beui_components_styled::material::Material;
use beui_components_styled::theme::Theme;
use beui_types::ThemeKind;

#[test]
fn a_light_themes_glass_is_told_from_its_page_on_every_side() {
    let bench = bench();
    let [red, green, blue, _] = Theme::of(ThemeKind::Light).background.to_array();
    for material in [Material::Chrome, Material::Active, Material::Panel] {
        let look = material.look(ThemeKind::Light, false, [red, green, blue], true);
        let glass = [slab(vec![pane(8.0, 40.0, 240.0, 100.0, look)])];
        let pixels = bench.drawn(|_, _| [red, green, blue, 255], &glass);
        let sides = [
            ("top", [(128, 40), (128, 41)]),
            ("bottom", [(128, 139), (128, 138)]),
            ("left", [(8, 90), (9, 90)]),
            ("right", [(247, 90), (246, 90)]),
        ];
        for (side, near) in sides {
            // The page is nearly white, so blue on it is less red.
            let least = near.map(|(x, y)| at(&pixels, x, y)[0]).into_iter().min();
            let least = least.expect("a side has pixels");
            // One that is chosen is the brightest, so its outline is the faintest.
            let wanted = if material == Material::Active { 4 } else { 14 };
            assert!(
                least + wanted <= red,
                "{material:?} at its {side}: {least} on {red}"
            );
        }
        let [face_red, _, face_blue, _] = at(&pixels, 128, 90);
        assert!(face_blue >= face_red + 12, "{material:?} is grey");
    }
}
