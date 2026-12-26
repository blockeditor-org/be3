use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::screen_simulation::{MARGIN, ScreenSimulation};
use crate::styled::*;

#[test]
fn zooming_into_the_simulated_screen_follows_the_pointer() {
    let (document, [_, checkbox]) = toolbar_of(|| {
        [
            view! {
                <Frame width=400.0 height=300.0 />
            },
            view! {
                <Checkbox @test_id={"option"} label="Far option" checked=false />
            },
        ]
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    let margin = vec2(MARGIN, MARGIN);
    harness
        .context()
        .simulation()
        .set_screen(Some(ScreenSimulation {
            size: WIDE_VIEWPORT - margin * 2.0,
            zoom: Some(2.0),
        }));
    harness.frame(Vec::new());

    let root = harness.document().root().expect("the toolbar was built");
    let target = harness.center(checkbox) - harness.rect(root).min.to_vec2() + margin;
    harness.frame(vec![Input::PointerMoved(target)]);

    let laid_out = harness.rect(checkbox);
    let shown = harness
        .test_ids()
        .rect("option")
        .expect("the option was shown");
    assert!((shown.width() - laid_out.width() * 2.0).abs() < 0.01);
    assert!(shown.contains(target), "the pointer is not over the option");

    harness.click(target);

    assert!(
        harness
            .document()
            .api::<styled::ToggleApi>(checkbox)
            .checked()
            .get()
    );
}
