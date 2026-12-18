use super::*;

/// A program that asks for another frame every frame, and names no reason of its own: drive
/// owes it those frames, so a command that waits for it to settle is never answered.
struct Restless;

impl Program for Restless {
    fn update(&mut self, context: &Context, _rect: Rect) {
        context.request_repaint();
    }
}

/// A command a program never answers says what kept it busy, every reason drive weighed: the
/// frames drive itself is owed among them, not only what the program names. A program that
/// names nothing but keeps asking for frames once left such a failure reading "the program was
/// still busy: " and nothing more.
#[test]
fn a_command_left_unanswered_names_every_reason_the_program_was_busy() {
    let _root = crate::reactive::RootScope::new();
    let mut driven = headless(Restless);
    let Err(why) = driven.request(&["settle"], 20) else {
        panic!("a program that keeps asking for frames never settles");
    };
    assert!(
        why.contains("the program was still busy: a frame asks for another"),
        "the frame it keeps asking for is named: {why}"
    );
}
