use super::*;

#[test]
fn a_window_a_host_shows_zoomed_keeps_its_popups_on_the_screen_as_it_shows_there() {
    // A host that composites a window itself (a root's layer) shows it at twice its size from
    // (100,100) on the 1000 by 700 screen: its own 200 pixels of height cover 400 points. A
    // popup it opens 150 pixels down, 200 tall, would reach 800 points down, past the screen,
    // so the compositor moves it to fit the screen as the window shows there, in the window's
    // own pixels: 300 of them reach the screen's bottom.
    let mut store = None;
    let mut harness = Harness::showing(None, |windows| {
        store = Some(windows);
        view! {
            <Frame />
        }
    });
    let windows = store.expect("the document was built");
    let (window, id) = harness.open();
    windows.place(
        id,
        Some(Placed {
            size: Vec2::new(300.0, 200.0),
            to_host: be_lib_layers::Affine::from_axes(
                Vec2::new(2.0, 0.0),
                Vec2::new(0.0, 2.0),
                pos2(100.0, 100.0),
            ),
        }),
    );
    harness.settle();
    harness.client.popup(
        harness.stepped.program_mut().compositor.server(),
        &window,
        (10, 150),
        (150, 200),
    );
    harness.settle();
    let (_, y, _, height) = harness
        .client
        .received
        .popup_geometry
        .expect("the popup is configured");
    assert!(
        y + height <= 300,
        "the popup fits the screen as the zoomed window shows there: from {y}, {height} tall"
    );
}
