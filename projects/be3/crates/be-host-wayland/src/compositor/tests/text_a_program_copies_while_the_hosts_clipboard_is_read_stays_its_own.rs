use super::*;
use crate::selection::client;

#[test]
fn text_a_program_copies_while_the_hosts_clipboard_is_read_stays_its_own() {
    let mut harness = Harness::new();
    let control = harness.client.data_control();
    harness.settle();
    harness.client.copy_with_control(&control, "copied first");
    harness.settle();
    harness.frame(vec![Input::Focus(false)]);
    harness
        .stepped
        .ask(&["clipboard", "copied outside"])
        .expect("the platform's clipboard is set");

    // Focused again, the host reads what was copied outside, and the program copies before it is
    // answered.
    harness.frame(vec![Input::Focus(true)]);
    harness.client.copy_with_control(&control, "copied since");
    harness.settle();
    let offer = client::selection().expect("the program's copy is offered");
    let answer = client::ask(&offer);
    harness.settle();
    assert_eq!(
        client::answer(answer),
        "copied since",
        "the program's copy is newer than the one outside"
    );
}
