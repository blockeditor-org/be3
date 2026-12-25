use super::*;

#[test]
fn a_panel_opened_by_its_key_brings_its_auto_hidden_band_out() {
    let mut fixture = Fixture::with_windows(&[1]);
    fixture.auto_hidden();
    fixture.wait(500);
    assert!(!fixture.test.shown("bar.0"));

    fixture.panel.set(true);
    fixture.wait(500);
    let (bar, panel) = (
        fixture.test.rect_of("bar.0"),
        fixture.test.rect_of("panel.content"),
    );
    assert!(
        SCREEN.contains(bar.center()) && panel.bottom() <= bar.top() + 1.0,
        "the band comes out and the panel opens from it: {bar:?} {panel:?}"
    );
    fixture.wait(1000);
    assert!(
        fixture.test.shown("bar.0") && fixture.test.shown("panel.content"),
        "the band stays out while its panel is open"
    );

    fixture.panel.set(false);
    fixture.wait(1000);
    assert!(
        !fixture.test.shown("panel.content") && !fixture.test.shown("bar.0"),
        "once the panel closes, the band goes with the pointer away"
    );
}
