use super::*;

#[test]
fn a_window_partly_off_every_monitor_says_how_to_reach_the_rest() {
    let off = |frame| {
        let entry = window(2, frame);
        is_partly_off_screen(&snapshot(vec![entry.clone()]), &entry)
    };
    assert!(off(Rect::new(1800, 600, 2400, 1200)));
    assert!(off(Rect::new(-200, 100, 300, 300)));
    assert!(!off(Rect::new(100, 100, 900, 700)));
    assert!(!off(Rect::new(1800, 100, 2400, 700)), "across two monitors");

    let entry = window(2, Rect::new(1800, 600, 2400, 1200));
    let snapshot = snapshot(vec![entry.clone()]);
    let mut notes = Notes {
        hotkey: HotkeyState::Registered(Hotkey::DEFAULT),
        ..Notes::default()
    };
    assert_eq!(told(&snapshot, &entry, &notes), None);
    notes.focused = Some(entry.id);
    assert_eq!(
        told(&snapshot, &entry, &notes).as_deref(),
        Some(
            "Ctrl+Alt+Space comes back to be-host. Part of it is off screen: drag it by its \
             title bar to reach that part"
        )
    );
}
