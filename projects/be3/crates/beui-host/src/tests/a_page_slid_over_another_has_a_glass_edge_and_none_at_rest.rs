use super::*;
use crate::reactive::*;
use crate::styled::theme::Theme;
use crate::styled::{BackSlide, Text, ThemeProvider};
use be_lib_window_system::app::SafeArea;
use beui::input::{BackEdge, BackGesture};

/// The edge is as high as the window, what covers the window's edges too, and takes nothing of the
/// page but its bevel. E-paper has a line there and no glass.
#[test]
fn a_page_slid_over_another_has_a_glass_edge_and_none_at_rest() {
    for (theme, glass) in [
        (Theme::DARK, true),
        (Theme::OLED, true),
        (Theme::LIGHT, true),
        (Theme::EPAPER, false),
    ] {
        let _root = RootScope::new();
        let document = build_node(move || {
            view! {
                <ThemeProvider theme>
                    <BackSlide
                        behind={|| view! {
                            <Text>"Beneath"</Text>
                        }}
                    >
                        <Text>"Over"</Text>
                    </BackSlide>
                </ThemeProvider>
            }
        });
        let mut harness = Harness::sized(document, vec2(390.0, 600.0));
        harness.safe_area = SafeArea {
            left: 0.0,
            top: 24.0,
            right: 0.0,
            bottom: 20.0,
        };
        harness
            .context()
            .windows()
            .set_hosted_effect(crate::WindowId::MAIN, Some(NAME));
        harness.settle();
        let panes = |harness: &Harness| panes_in(harness.document(), WindowId::MAIN);
        assert_eq!(panes(&harness), [], "at rest");
        harness.frame(vec![
            Input::Back(BackGesture::Started {
                edge: BackEdge::Left,
            }),
            Input::Back(BackGesture::Progressed(1.0)),
        ]);
        let shown = panes(&harness);
        if !glass {
            assert_eq!(shown, []);
            continue;
        }
        let [edge] = &shown[..] else {
            panic!("one edge: {shown:?}");
        };
        let look = GlassLook::of(&edge.params).expect("it is glass");
        assert_eq!(look.only, Some(GlassSide::Left));
        assert!(edge.rect.left() > 50.0, "{edge:?}");
        assert_eq!(edge.rect.width(), 390.0, "it is the page's");
        assert_eq!((edge.rect.top(), edge.rect.bottom()), (0.0, 600.0));
        let output = harness.frame(Vec::new());
        let cut: Vec<Rect> = output
            .main()
            .shapes()
            .iter()
            .filter_map(|shape| match shape {
                Shape::Punch { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        let [cut] = cut[..] else {
            panic!("only its edge is cut out of the page: {cut:?}");
        };
        assert_eq!((cut.left(), cut.width()), (edge.rect.left(), 2.0));
    }
}
