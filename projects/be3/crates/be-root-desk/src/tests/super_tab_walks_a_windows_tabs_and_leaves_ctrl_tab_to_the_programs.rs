use super::*;

#[test]
fn super_tab_walks_a_windows_tabs_and_leaves_ctrl_tab_to_the_programs() {
    let mut fixture = Fixture::with_windows(&[1, 2]);
    fixture.join_first_two();
    assert!(
        !fixture.press(Modifiers::CTRL, Key::Tab),
        "the desk leaves Ctrl+Tab to the programs"
    );
    assert!(fixture.press(Modifiers::LOGO, Key::Tab));
    assert!(
        fixture.window_rect(1).is_some() && fixture.window_rect(2).is_none(),
        "Super+Tab shows the window's other tab"
    );
    assert!(fixture.press(shifted(Modifiers::LOGO), Key::Tab));
    assert!(
        fixture.window_rect(2).is_some(),
        "Super+Shift+Tab walks back"
    );

    fixture.around.update(|around| around.programs = false);
    fixture.test.settle();
    assert!(
        fixture.press(Modifiers::CTRL, Key::Tab) && fixture.window_rect(1).is_some(),
        "and Ctrl+Tab walks them where no program wants it"
    );
}
