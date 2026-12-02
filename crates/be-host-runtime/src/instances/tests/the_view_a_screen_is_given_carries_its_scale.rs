use super::*;

#[test]
fn the_view_a_screen_is_given_carries_its_scale() {
    let mut instances = placed();
    instances.next_screens(PASS);
    instances.serving.set_view(
        INSTANCE,
        EditorView {
            rect: Rect::from_min_size(pos2(4.0, 6.0), vec2(200.0, 100.0)),
            scale: 0.5,
        },
    );

    let screens = instances.next_screens(PASS).screens;

    assert!(screens.iter().any(|request| request.instance == INSTANCE
        && request.view_frame.as_ref().is_some_and(|frame| {
            frame.view == Rect::from_min_size(pos2(4.0, 6.0), vec2(200.0, 100.0))
                && frame.scale == 0.5
        })));
    assert_eq!(
        instances.configure(&[Outbound::App(AppCall::Screens(screens))]),
        Some(AppCall::Configure(1)),
        "a view is host state an app lays out against, so the screens it comes with start a new \
         serial"
    );
}
