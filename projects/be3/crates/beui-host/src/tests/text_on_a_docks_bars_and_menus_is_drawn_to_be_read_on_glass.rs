use super::*;
use crate::painter::Shape;
use styled::material::{READABLE, held};
use styled::theme::Theme;

/// Whatever is written on a dock's title bars, its tabs, its grips and its menus is in the colour
/// that can be read there over any page, though the host here draws no glass.
#[test]
fn text_on_a_docks_bars_and_menus_is_drawn_to_be_read_on_glass() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = dock_of(3);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    floated_window(&mut harness, dock);
    right_click(&mut harness, dock, "Tab 1");
    let output = harness.frame(Vec::new());

    let theme = Theme::DARK;
    let muted = held(theme.text_muted, theme.kind, READABLE);
    assert_ne!(muted, theme.text_muted, "it is too dim for glass");
    let written: Vec<(String, Color32)> = (output.main().shapes().iter())
        .filter_map(|shape| match shape {
            Shape::Text { galley, color, .. } => Some((galley.text().to_owned(), *color)),
            _ => None,
        })
        .collect();
    let dim: Vec<_> = (written.iter())
        .filter(|(_, color)| *color == theme.text_muted)
        .collect();
    assert!(dim.is_empty(), "{dim:?} of {written:?}");
    assert!(
        written.iter().any(|(_, color)| *color == muted),
        "a tab beside the shown one is muted: {written:?}"
    );
}
