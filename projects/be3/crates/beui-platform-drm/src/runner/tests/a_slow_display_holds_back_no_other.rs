use super::*;

/// Two displays at different refresh rates: the one whose frame is still on its way takes the
/// latest picture once it flips, and the other shows each meanwhile.
#[test]
fn a_slow_display_holds_back_no_other() {
    let mut slow = display(2, "B", 48);
    slow.modes[0].mode.refresh_millihertz = 1_000;
    let mut rig = Rig::new(vec![display(1, "A", 32), slow]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    rig.frames();

    rig.desk.borrow_mut().slow = Some("B".to_owned());
    for color in [BLUE, RED, GREEN] {
        rig.asked.borrow_mut().further = color;
        rig.fill(color);
        rig.shows(&[("A", Some(color))]);
    }
    let shown = |name: &str, color| (name.to_owned(), color);
    let (first, second): (Vec<_>, Vec<_>) =
        rig.frames().into_iter().partition(|(name, _)| name == "A");
    assert_eq!(
        first,
        [shown("A", BLUE), shown("A", RED), shown("A", GREEN)]
    );
    assert_eq!(second, [shown("B", BLUE)]);

    rig.desk.borrow_mut().slow = None;
    rig.shows(&[("B", Some(GREEN))]);
    assert_eq!(rig.frames(), [shown("B", GREEN)]);
}
