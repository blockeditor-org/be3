use super::*;

#[test]
fn an_auto_hidden_band_stays_out_while_a_power_dialog_from_it_is_open() {
    let mut fixture = Fixture::with_windows(&[1]);
    fixture.allow_power(EVERYTHING);
    let thick = fixture.auto_hidden().height();
    fixture.rest_on_foot(0.0);
    fixture.screen_input(at_foot(thick * 3.0, true, true));
    fixture.wait(500);
    assert!(fixture.test.shown("desktop.bar.status"));

    fixture.test.click("desktop.status");
    fixture.settle();
    fixture.test.click("desktop.power.restart");
    fixture.settle();
    fixture.test.settle();
    assert!(
        fixture.test.shown("desktop.power.dialog"),
        "restarting asks first"
    );
    fixture.screen_input(at_foot(thick * 3.0, false, false));
    fixture.wait(1000);
    assert!(
        fixture.test.shown("desktop.bar.status") && fixture.test.shown("desktop.power.dialog"),
        "the pointer leaving the band leaves it and the dialog opened from it out"
    );

    fixture.test.click("desktop.power.cancel");
    fixture.settle();
    fixture.test.settle();
    fixture.wait(500);
    assert!(
        !fixture.test.shown("desktop.power.dialog") && !fixture.test.shown("desktop.bar.status"),
        "once the dialog is cancelled, the band goes with the pointer away"
    );
}
