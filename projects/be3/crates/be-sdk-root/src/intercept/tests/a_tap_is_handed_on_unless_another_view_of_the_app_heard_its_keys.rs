use super::*;

#[test]
fn a_tap_is_handed_on_unless_another_view_of_the_app_heard_its_keys() {
    let to = session(Some(Handed::Screen(SESSION, SESSION_SURFACE)));
    let focused = |surface| Hearer {
        at: Some((PALETTE, surface)),
        ..Hearer::default()
    };
    let view = |instance| Surface::Screen {
        instance,
        surface: 7,
    };
    let session = Some((SESSION, SESSION_SURFACE));
    assert_eq!(to.tapped(0, &Hearer::default()), session, "nothing focused");
    assert_eq!(to.tapped(0, &focused(view(4))), session, "another app");
    assert_eq!(to.tapped(0, &focused(PALETTE_SURFACE)), session);
    assert_eq!(
        to.tapped(0, &focused(view(3))),
        None,
        "a panel of the session's on another display hears the keys themselves"
    );
}
