use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{Camera, PanZoom, PanZoomView};

#[test]
fn dragging_a_pan_zoom_with_space_held_pans_it_and_presses_nothing_in_it() {
    let _root = crate::reactive::RootScope::new();
    let clicks = create_signal(0);
    let document = build_node(move || {
        let camera = Camera::new(None);
        let press =
            beui::styled::Press::new().on_click(move || clicks.update(|clicks| *clicks += 1));
        view! {
            <PanZoom camera @test_id="stage">
                <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                    <Frame />
                </Interactive>
            </PanZoom>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = harness.document().api::<Camera>(harness.find("stage"));

    harness.drag(pos2(200.0, 150.0), pos2(240.0, 180.0));
    harness.frame(Vec::new());
    assert_eq!(camera.kept().get(), None, "a plain drag is what it holds's");

    harness.key_down(Key::Space);
    harness.click(pos2(200.0, 150.0));
    harness.drag(pos2(200.0, 150.0), pos2(240.0, 180.0));
    harness.frame(Vec::new());
    assert_eq!(
        camera.kept().get(),
        Some(PanZoomView::new(pos2(-40.0, -30.0), 1.0))
    );
    let before = clicks.get_untracked();
    harness.key_up(Key::Space);
    harness.click(pos2(200.0, 150.0));
    assert_eq!(clicks.get_untracked(), before + 1);
    assert!(before <= 1, "nothing in it was pressed with Space held");
}
