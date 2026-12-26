use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::screen_simulation::ScreenSimulation;
use crate::styled::*;

#[test]
fn a_simulated_screen_larger_than_the_window_is_shrunk_to_fit() {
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
    harness
        .context()
        .simulation()
        .set_screen(Some(ScreenSimulation {
            size: WIDE_VIEWPORT * 2.0,
            zoom: None,
        }));
    harness.frame(Vec::new());

    harness.assert_screen_size(WIDE_VIEWPORT * 2.0);
    let scale = harness.document().screen_scale();
    assert!(scale < 0.5);
    let laid_out = harness.rect(checkbox);
    let shown = harness
        .test_ids()
        .rect("option")
        .expect("the option was shown");
    assert!((shown.width() - laid_out.width() * scale).abs() < 0.01);

    let target = shown.center();
    harness.click(target);

    assert!(
        harness
            .document()
            .api::<styled::ToggleApi>(checkbox)
            .checked()
            .get()
    );
}
