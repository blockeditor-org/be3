use super::*;

const UPRIGHT: Vec2 = Vec2::new(936.0, 1248.0);

#[test]
fn a_session_opened_on_an_upright_tablet_fills_it_until_the_person_resizes_it() {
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

    let edge = Pos2::new(filling.center().x, filling.bottom() + 1.0);
    fixture.test.drag(edge, edge - Vec2::new(0.0, 400.0));
    fixture.settle();
    let resized = session(&fixture);
    assert!(
        (resized.height() - filling.height() + 400.0).abs() < 4.0,
        "made shorter, it fills no more: {resized:?}"
    );

    let mut resumed = Fixture::holding(fixture.saved());
    resumed.test.set_size(UPRIGHT);
    resumed.settle();
    assert_eq!(
        session(&resumed),
        resized,
        "after a restart it is as it was left"
    );
}
