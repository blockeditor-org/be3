use super::*;
use crate::painter::Shape;
use crate::reactive::*;
use crate::styled::material::{READABLE, held};
use crate::styled::theme::Theme;
use crate::styled::*;

fn written(theme: Theme) -> impl Fn(&str) -> Color32 {
    let document = build_node(move || {
        view! {
            <ThemeProvider theme>
                <MenuRows
                    items={view! {
                        <MenuNote label="Not verified" />
                        <MenuItem label="Paste" disabled=true />
                        <MenuItem label="Delete" danger=true />
                        <MenuItem label="Discard" danger=true disabled=true />
                    }}
                />
            </ThemeProvider>
        }
    });
    let output = Harness::new(document).frame(Vec::new());
    let written: Vec<(String, Color32)> = (output.main().shapes().iter())
        .filter_map(|shape| match shape {
            Shape::Text { galley, color, .. } => Some((galley.text().to_owned(), *color)),
            _ => None,
        })
        .collect();
    move |label| {
        let found = written.iter().find(|(text, _)| text == label);
        found.expect("the row is written").1
    }
}

#[test]
fn a_menu_row_that_says_something_is_muted_and_one_that_cannot_be_done_looks_so() {
    let _root = crate::reactive::RootScope::new();
    let dark = written(Theme::DARK);
    let muted = held(Theme::DARK.text_muted, Theme::DARK.kind, READABLE);
    assert_eq!(dark("Not verified"), muted, "it is to be read");
    assert_eq!(
        dark("Paste"),
        dark("Discard"),
        "what can't be done is one colour, dangerous or not"
    );

    let paper = written(Theme::EPAPER);
    assert_eq!(paper("Delete"), Theme::EPAPER.danger);
    for muted in ["Not verified", "Paste", "Discard"] {
        assert_eq!(paper(muted), Theme::EPAPER.text_muted, "{muted}");
    }
}
