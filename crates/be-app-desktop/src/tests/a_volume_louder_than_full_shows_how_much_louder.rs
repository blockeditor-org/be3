use super::*;

#[test]
fn a_volume_louder_than_full_shows_how_much_louder() {
    let mut fixture = Fixture::new();
    fixture.settle();
    assert!(fixture.test.host_key(Modifiers::NONE, Key::VolumeUp));
    fixture.hear(1.5, false, SPEAKERS);
    assert!(fixture.test.shown("desktop.osd.0"));
    fixture.test.snapshot("the_volume_louder_than_full");
    assert!(
        fixture.status_label().contains("150%"),
        "{}",
        fixture.status_label()
    );
}
