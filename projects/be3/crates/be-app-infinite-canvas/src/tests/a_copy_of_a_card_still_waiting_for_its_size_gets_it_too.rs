use super::a_dropped_card_takes_its_childs_size_in_the_step_that_added_it::{
    dropped, report, shows,
};
use super::*;
use be_sdk_beui::Vec2;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn a_copy_of_a_card_still_waiting_for_its_size_gets_it_too() {
    let mut editor = dropped();
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    editor.key(Key::D, ctrl);
    editor.run();
    assert_eq!(entities(&editor).len(), 2);
    report(&mut editor, Some(Vec2::new(440.0, 480.0)));
    editor.run();
    let sizes: Vec<Vec2> = entities(&editor).iter().map(shows).collect();
    assert_eq!(sizes, [Vec2::new(440.0, 480.0); 2]);
}
