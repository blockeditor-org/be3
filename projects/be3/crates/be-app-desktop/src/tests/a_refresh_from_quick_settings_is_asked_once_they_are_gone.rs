use super::*;

#[test]
fn a_refresh_from_quick_settings_is_asked_once_they_are_gone() {
    let mut fixture = Fixture::new();
    fixture.test.set_watched::<EpaperWatch>(&true);
    fixture.settle();
    fixture.test.click("desktop.status");
    fixture.settle();
    fixture.test.settle();
    fixture.test.click("desktop.quick.refresh");
    let asked = |fixture: &mut Fixture| {
        fixture
            .test
            .take_host_calls(be_sdk_test::requested::epaper_refresh)
            .len()
    };
    while fixture.test.shown("desktop.quick") {
        assert_eq!(asked(&mut fixture), 0, "the panel would keep their ghost");
        fixture.test.run();
    }
    assert_eq!(asked(&mut fixture), 0, "the frame without them goes first");
    fixture.test.run();
    assert_eq!(asked(&mut fixture), 1);
}
