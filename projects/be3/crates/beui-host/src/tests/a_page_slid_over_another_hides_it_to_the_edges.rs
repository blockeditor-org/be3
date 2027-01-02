use super::*;
use crate::reactive::*;
use crate::styled::{BackSlide, Text};
use be_lib_window_system::app::SafeArea;
use beui::input::{BackEdge, BackGesture};

/// The page moved over another paints a background of its own, under what covers the window's edges
/// too, though nothing in it does; at rest there is nothing beneath to hide.
#[test]
fn a_page_slid_over_another_hides_it_to_the_edges() {
    let _root = RootScope::new();
    let document = build_node(move || {
        view! {
            <BackSlide
                behind={|| view! {
                    <Text>"Beneath"</Text>
                }}
            >
                <Text>"Over"</Text>
            </BackSlide>
        }
    });
    let size = vec2(390.0, 600.0);
    let mut harness = Harness::sized(document, size);
    harness.safe_area = SafeArea {
        left: 0.0,
        top: 24.0,
        right: 0.0,
        bottom: 20.0,
        keyboard: 0.0,
    };
    let covering = |output: &crate::native::FrameOutput| {
        let shapes = output.main().shapes();
        let whole = shapes.iter().filter_map(|shape| match shape {
            crate::painter::Shape::Rect { rect, .. } if rect.size() == size => Some(rect.min),
            _ => None,
        });
        whole.collect::<Vec<Pos2>>()
    };
    harness.settle();
    assert_eq!(covering(&harness.frame(Vec::new())), [], "at rest");

    let moved = harness.frame(vec![
        Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        }),
        Input::Back(BackGesture::Progressed(1.0)),
    ]);
    // The shade over the page beneath, which moves too, then the page's own.
    let covering_it = covering(&moved);
    let page = covering_it.last().expect("the page paints a background");
    assert_eq!(covering_it.len(), 2, "{covering_it:?}");
    assert!(page.x > 50.0 && page.y == 0.0, "{page:?}");
}
