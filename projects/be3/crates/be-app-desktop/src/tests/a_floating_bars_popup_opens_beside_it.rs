use super::*;

#[test]
fn a_floating_bars_popup_opens_beside_it() {
    let mut fixture = Fixture::with_windows(&[1, 2]);
    fixture.bar_menu(STATUS_BAR, &["over.ends", "over.top.right"]);
    fixture.test.click("desktop.status");
    fixture.settle();
    fixture
        .test
        .snapshot("a_floating_bars_popup_opens_beside_it");
}
