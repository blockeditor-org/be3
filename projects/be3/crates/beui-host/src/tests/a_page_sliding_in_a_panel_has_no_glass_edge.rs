use be_lib_glass_look::NAME;
use be_lib_window_system::app::SafeArea;
use beui::input::{BackEdge, BackGesture};

use super::*;
use crate::WindowId;
use crate::reactive::*;
use crate::styled::{BackSlide, Card, Dialog, Text};

/// On the panel's own glass the moving page hides the one behind by cutting it away; on something
/// opaque in the panel it is filled, and cuts nothing.
#[test]
fn a_page_sliding_in_a_panel_has_no_glass_edge() {
    for carded in [false, true] {
        let _root = RootScope::new();
        let document = build_node(move || {
            let slide = move || {
                view! {
                    <BackSlide
                        behind={|| view! {
                            <Text>"Beneath"</Text>
                        }}
                    >
                        <Text>"Over"</Text>
                    </BackSlide>
                }
            };
            view! {
                <Dialog open=true title="A form" on_dismiss={|| ()}>
                    {match carded {
                        true => view! {
                            <Card>{slide()}</Card>
                        },
                        false => slide(),
                    }}
                </Dialog>
            }
        });
        let mut harness = Harness::sized(document, vec2(1000.0, 700.0));
        harness.safe_area = SafeArea::default();
        harness
            .context()
            .windows()
            .set_hosted_effect(WindowId::MAIN, Some(NAME));
        harness.settle();
        let punches = |harness: &mut Harness| {
            let shapes = harness.frame(Vec::new()).main().shapes();
            (shapes.iter())
                .filter(|shape| matches!(shape, Shape::Punch { .. }))
                .count()
        };
        assert_eq!(punches(&mut harness), 1, "the dialog's panel");
        harness.frame(vec![
            Input::Back(BackGesture::Started {
                edge: BackEdge::Left,
            }),
            Input::Back(BackGesture::Progressed(1.0)),
        ]);
        let panes = panes_in(harness.document(), WindowId::MAIN);
        assert_eq!(panes.len(), 1, "{panes:?}");
        assert_eq!(punches(&mut harness), 1 + usize::from(!carded));
    }
}
