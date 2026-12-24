use beui::dock::{DockSnap, DockWindowPlace};

use super::*;

#[test]
fn the_switcher_shows_on_the_display_of_the_focused_window() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[1, 2]);
    assert!(fixture.hold(Modifiers::ALT, Key::Tab));
    let first = fixture.test.rect_of("dock.switch");
    assert!(SCREEN.contains_rect(first), "{first:?}");
    fixture.let_go();

    let focused = fixture.layout.focused().expect("a window is focused");
    let place = DockWindowPlace::Snapped {
        snap: DockSnap::Fill,
        display: 1,
    };
    fixture.layout.place_window(&focused, place);
    fixture.test.settle();
    assert_eq!(fixture.display_of(focused), Some(1));
    assert!(fixture.hold(Modifiers::ALT, Key::Tab));
    let second = fixture.test.rect_of("dock.switch");
    assert!(BESIDE.contains_rect(second), "{second:?}");
    fixture.let_go();
}
