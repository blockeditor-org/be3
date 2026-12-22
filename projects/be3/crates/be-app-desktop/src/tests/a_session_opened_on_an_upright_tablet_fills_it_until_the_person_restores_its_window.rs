use super::*;

const UPRIGHT: Vec2 = Vec2::new(936.0, 1248.0);

#[test]
fn a_session_opened_on_an_upright_tablet_fills_it_until_the_person_restores_its_window() {
    let (mut fixture, sessions) = Fixture::new().with_sessions(&[("Notes", WORKSPACE_EDITOR)]);
    fixture.test.set_size(UPRIGHT);
    fixture.settle();
    fixture.test.click("desktop.apps");
    fixture.settle();
    fixture
        .test
        .click(format!("desktop.apps.sessions.{}", sessions[0]));
    fixture.settle();
    let session = |fixture: &Fixture| {
        let [(_, _, rect)] = fixture.placed_blocks()[..] else {
            panic!("one session is open: {:?}", fixture.placed_blocks());
        };
        rect
    };
    let filling = session(&fixture);
    assert!(
        filling.width() > 900.0 && filling.height() > 1100.0,
        "no other window fits beside it, so it takes the screen: {filling:?}"
    );
    fixture
        .test
        .snapshot("a_session_opened_on_an_upright_tablet_fills_it");

    assert!(fixture.test.host_key(Modifiers::LOGO, Key::ArrowDown));
    fixture.settle();
    let restored = session(&fixture);
    assert!(
        restored.width() < 800.0,
        "restored, it floats: {restored:?}"
    );

    let mut resumed = Fixture::holding(fixture.saved());
    resumed.test.set_size(UPRIGHT);
    resumed.settle();
    assert_eq!(
        session(&resumed),
        restored,
        "after a restart it is as it was left"
    );
}
