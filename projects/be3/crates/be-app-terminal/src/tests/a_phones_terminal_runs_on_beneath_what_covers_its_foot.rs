use super::*;
use be_sdk_beui::beui::Sides;

/// The lines run on to the screen's bottom edge, beneath a phone's gesture bar, while the last rests
/// clear of it and the program is given only the rows that are.
#[test]
fn a_phones_terminal_runs_on_beneath_what_covers_its_foot() {
    let mut harness = Harness::new(true);
    harness.show(&[prompt()]);
    harness.connect_host();
    let whole = harness.size();
    harness.editor = harness.editor.beneath(Sides::ZERO.bottom(48.0));
    let clear = harness.size();
    assert!(
        clear.rows < whole.rows,
        "{} rows of {}",
        clear.rows,
        whole.rows
    );

    let history: Vec<TerminalLine> = (0..60).map(log_line).collect();
    harness.hold(Screen::rows(vec![prompt()]).history(history));
    let screen = harness.editor.rect();
    harness
        .editor
        .scroll(screen.center(), Vec2::new(0.0, -240.0));
    harness.editor.settle();
    harness
        .editor
        .snapshot("a_phones_terminal_runs_on_beneath_what_covers_its_foot");
}
