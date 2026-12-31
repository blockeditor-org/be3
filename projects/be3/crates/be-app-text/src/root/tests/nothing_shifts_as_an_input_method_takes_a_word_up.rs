use be_sdk_beui::beui::input::{ImeEvent, Input};

use super::*;

#[test]
fn nothing_shifts_as_an_input_method_takes_a_word_up() {
    let (mut editor, text) = every_line_shown(false);
    editor.click("text.surface");
    let mut shifts = shifts(&mut editor, &text);
    for line in lines(&text) {
        area(&editor).select(line.end..line.end);
        let composed = |event: ImeEvent| vec![Input::Ime(event)];
        editor.step(composed(ImeEvent::SetComposingRegion(line.clone())));
        shifts.look(&mut editor, &format!("{line:?} taken up"));
        editor.step(composed(ImeEvent::FinishComposing));
        shifts.look(&mut editor, &format!("{line:?} let go"));
    }
    shifts.none();
}
