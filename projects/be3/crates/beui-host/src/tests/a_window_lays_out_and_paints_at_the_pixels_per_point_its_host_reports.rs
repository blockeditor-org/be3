use super::*;
use crate::WindowHandle;
use crate::primitives::Text;
use crate::reactive::pixels_per_point;
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};
use beui_view::measure::lay_out_text;

fn text_scales(shapes: Vec<Shape>) -> Vec<f32> {
    shapes
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Text { galley, .. } => Some(galley.pixels_per_point()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_window_lays_out_and_paints_at_the_pixels_per_point_its_host_reports() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let inside = create_signal(None::<(f32, f32)>);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Text @test_id="beside" color=Color32::WHITE>"Beside it"</Text>
                <Window id={window} size={vec2(120.0, 80.0)}>|_: WindowHandle| {
                    let scale = pixels_per_point();
                    create_effect(move || {
                        let block = lay_out_text(
                            "Panel",
                            FontId::proportional(14.0),
                            TextLayout::DEFAULT,
                            scale.get(),
                        );
                        inside.set(block.map(|block| (scale.get(), block.size().x)));
                    });
                    view! {
                        <Frame padding=1.3>
                            <Text @test_id="panel" color=Color32::WHITE>"Panel"</Text>
                        </Frame>
                    }
                }</Window>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness.frame(Vec::new());
    let output = harness.frame(Vec::new());
    let shown = output.window(window).expect("the window is shown");
    assert_eq!(shown.pixels_per_point, 1.0);
    assert_eq!(text_scales(shown.shapes()), [1.0]);
    assert_eq!(harness.rect(harness.find("panel")).min, pos2(1.0, 1.0));

    harness.report_window(WindowReport::Scaled {
        window,
        pixels_per_point: 2.5,
    });
    let output = harness.frame(Vec::new());
    let shown = output.window(window).expect("the window is shown");
    assert_eq!(
        shown.pixels_per_point, 2.5,
        "the window's output says the pixels per point it was drawn at"
    );
    assert_eq!(
        text_scales(shown.shapes()),
        [2.5],
        "its text is rasterised for that many pixels per point, so it is sharp at that size"
    );
    let panel = harness.rect(harness.find("panel"));
    assert_eq!(
        panel.min,
        pos2(1.2, 1.2),
        "what is in it is placed on its display's pixels, not the main window's"
    );
    let (scale, _) = inside.get_untracked().expect("text was laid out");
    assert_eq!(scale, 2.5, "what is built in it reads its pixels per point");
    assert!(
        shown.changed && shown.damage.bounds() == Rect::from_min_size(Pos2::ZERO, shown.size),
        "the whole window is drawn again at its new scale"
    );
    assert_eq!(
        output.main().pixels_per_point,
        1.0,
        "the main window keeps its own scale"
    );

    assert_eq!(text_scales(output.main().shapes()), [1.0]);

    let output = harness.frame(Vec::new());
    assert!(
        !output.window(window).is_some_and(|shown| shown.changed),
        "and once drawn at it, the window is not drawn again"
    );
}
