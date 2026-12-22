use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::primitives::*;
use beui::Overflow;

/// A box as wide as its text comes out of the layout a rounding error narrower at some places,
/// which is no reason to end the text in an ellipsis.
#[test]
fn text_given_its_own_width_is_left_whole_wherever_it_is_placed() {
    const LETTERS: &str = "qwertyuiopasdfghjklzxcvbnm";
    let document = build_node(|| {
        view! {
            <List direction=Direction::Horizontal spacing=0.0>
                <ForEach value={LETTERS.chars().collect::<Vec<_>>()}>|letter: char| {
                    view! {
                        <ListItem grow=1.0>
                            <Frame height=40.0 align=Align2::CENTER>
                                <Text overflow=Overflow::Ellipsis>{letter.to_string()}</Text>
                            </Frame>
                        </ListItem>
                    }
                }</ForEach>
            </List>
        }
    });
    // At a scale whose pixels are no round number of points, as the PineNote's.
    let window = be_lib_window_system::window::WindowSize {
        size: vec2(936.0, 40.0),
        scale: 1.5,
    };
    let mut harness = Stepped::new(context(), Showing(document), window, None);
    for width in [936.0, 933.3, 871.7, 777.1, 641.9] {
        harness.resize(vec2(width, 40.0));
        let output = harness.frame(Vec::new());
        let painted: String = output
            .main()
            .shapes()
            .iter()
            .filter_map(|shape| match shape {
                crate::native::Shape::Text { galley, .. } => Some(galley.text()),
                _ => None,
            })
            .collect();
        assert_eq!(painted, LETTERS, "in {width}");
    }
}
