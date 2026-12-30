use super::*;

#[test]
fn a_person_sees_no_editor_that_is_hidden() {
    let host = Host::default();
    let mut session = plain(&host);
    session.presence_visible(true);
    assert!(host.visible());
    let mut shown = session.shown;
    shown.hidden = true;
    session.set_shown(shown);
    assert!(!host.visible());
    session.presence_visible(true);
    assert!(!host.visible());
    shown.hidden = false;
    session.set_shown(shown);
    assert!(host.visible());
}
