use super::*;
use crate::painter::Shape;
use crate::reactive::*;
use crate::styled::theme::Theme;
use crate::styled::*;

fn ticks(theme: Theme, checked: bool, disabled: bool) -> Vec<Color32> {
    let document = build_node(move || {
        view! {
            <ThemeProvider theme>
                <Checkbox checked={create_signal(checked)} disabled />
            </ThemeProvider>
        }
    });
    let output = Harness::new(document).frame(Vec::new());
    (output.main().shapes().iter())
        .filter_map(|shape| match shape {
            Shape::Text { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

#[test]
fn a_checked_checkbox_has_a_tick_seen_in_every_theme() {
    let _root = crate::reactive::RootScope::new();
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT, Theme::EPAPER] {
        assert_eq!(ticks(theme, false, false), []);
        assert_eq!(ticks(theme, true, false), [theme.on_accent]);
        let disabled = match theme.lined {
            true => theme.text_muted,
            false => theme.text,
        };
        assert_eq!(
            ticks(theme, true, true),
            [disabled],
            "the box of a disabled one is too pale for the other"
        );
    }
}
