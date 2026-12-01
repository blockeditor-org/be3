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

    let opened = instances.next_screens(PASS).opened;

    assert!(opened.iter().any(|message| matches!(
        message,
        Outbound::Event(instance, EditorEvent::ViewChanged(frame)) if *instance == INSTANCE
            && frame.view == Rect::from_min_size(pos2(4.0, 6.0), vec2(200.0, 100.0))
            && frame.scale == 0.5
    )));
    assert_eq!(
        instances.configure(&opened),
        Some(AppCall::Configure(1)),
        "a view is host state an app lays out against, so sending one starts a new serial"
    );
}
