use be_sdk_beui::{ChildMode, InteractionMode};

use super::*;

#[test]
fn a_block_in_a_text_is_left_whenever_the_host_takes_it_back_and_entered_again_by_a_tap() {
    let mut editor = showing_a_canvas();
    let tap = |editor: &mut BeuiTest<TextRoot>| {
        editor.tap(canvas_in(editor).rect.center());
        editor.run();
        canvas_in(editor).mode
    };
    let told = |editor: &mut BeuiTest<TextRoot>, active: bool, taken_back: u64| {
        editor.report_children(|_, status| {
            status.interaction = InteractionMode::Live;
            status.active = active;
            status.taken_back = taken_back.try_into().ok();
        });
        editor.run();
        canvas_in(editor).mode
    };

    // What the host said before it was entered takes nothing back.
    assert_eq!(tap(&mut editor), entered(1));
    assert_eq!(told(&mut editor, false, 0), entered(1));

    // Taken back before the host ever said that it is active.
    assert_eq!(told(&mut editor, false, 1), ChildMode::Passive);

    // Entered again, by a tap the text hears twice, the second as the host has it active already.
    assert_eq!(tap(&mut editor), entered(2));
    assert_eq!(told(&mut editor, true, 0), entered(2));
    assert_eq!(tap(&mut editor), entered(3));
    assert_eq!(told(&mut editor, false, 3), ChildMode::Passive);

    // A tap that comes before the text hears that it was taken back asks for it anew.
    assert_eq!(tap(&mut editor), entered(4));
    assert_eq!(told(&mut editor, true, 0), entered(4));
    assert_eq!(tap(&mut editor), entered(5));
    assert_eq!(told(&mut editor, false, 4), entered(5));
}
