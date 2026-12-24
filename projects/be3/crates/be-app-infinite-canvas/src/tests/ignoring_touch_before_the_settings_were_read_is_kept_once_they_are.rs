use super::*;
use be_sdk_beui::be_block::DisplaySettingsContent;
use be_sdk_beui::beui::{CanvasTouch, TouchPhase};

/// The button is there from the canvas's first frame, as its settings may come later: it never
/// shows greyed out for a moment, and a press meanwhile shows and is not lost, and a second takes
/// it back.
#[test]
fn ignoring_touch_before_the_settings_were_read_is_kept_once_they_are() {
    let mut editor = phone(&[]);
    let settings = settings_listed(&mut editor);
    let toggle = "infinite-canvas.dock.ignore-touch";
    editor.reveal(toggle);
    let at = editor.point_of(toggle);
    let ignores =
        |editor: &BeuiTest<CanvasRoot>| editor.described_action("canvas.ignore-touch").checked;
    for ignored in [true, false, true] {
        editor.fingers(TouchPhase::Start, &[(1, at)]);
        editor.fingers(TouchPhase::End, &[(1, at)]);
        assert_eq!(ignores(&editor), Some(ignored));
    }

    let display = hold_settings(&mut editor, settings);
    editor.run();
    assert_eq!(
        editor
            .content::<DisplaySettingsContent>(Some(display))
            .root()
            .canvas_touch,
        Some(CanvasTouch::Off)
    );
    assert_eq!(
        ignores(&editor),
        Some(true),
        "it stays checked until the settings say so themselves"
    );
}
