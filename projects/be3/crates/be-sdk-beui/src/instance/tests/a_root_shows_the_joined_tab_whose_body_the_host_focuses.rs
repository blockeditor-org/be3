use super::*;
use be_sdk_api::shell_types::SurfaceEvent;

#[test]
fn a_root_shows_the_joined_tab_whose_body_the_host_focuses() {
    let (mut session, layout) = joined_then_away();

    let body = joined_body(&session, 5);
    session.surface_event(SurfaceEvent::ChildFocused(body));
    show_docked(&mut session, WIDE, false);
    assert_eq!(
        layout.focused(),
        Some(1),
        "focus entering the joined tab's body shows that tab, which stands for tab 1"
    );
}
