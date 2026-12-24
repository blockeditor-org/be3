use super::*;

#[test]
fn a_new_display_hides_its_bar_while_the_first_does() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[]);
    fixture.bars.set(vec![0]);
    fixture.show_on([(0, SCREEN)]);
    fixture.open_bar_menu();
    fixture.test.click("grip.dock.bar.hide");
    fixture.wait(300);
    assert!(!fixture.test.shown("bar.0"));

    fixture.show_on([(0, SCREEN), (1, BESIDE)]);
    assert!(!fixture.test.shown("bar.1"), "hidden like the first's");
    fixture.layout.show_bar(&(BARS + 1));
    fixture.test.settle();
    let own = fixture.test.rect_of("bar.1");
    assert!(BESIDE.contains_rect(own), "{own:?}");
    assert!(!fixture.test.shown("bar.0"), "each is shown by itself");
}
