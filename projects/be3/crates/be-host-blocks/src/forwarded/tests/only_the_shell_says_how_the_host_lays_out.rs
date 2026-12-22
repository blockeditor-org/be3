use super::*;

use be_type_example_counter::CounterContent;

#[test]
fn only_the_shell_says_how_the_host_lays_out() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (block, _) = saved_counter();
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);

    let asked = editor.ask(|| services::set_phone_layout(true));
    assert!(matches!(asked.take(), Some(Ok(Err(_)))));

    let shell = editor.instance;
    editor.forwarded.set_shell(shell);
    assert!(!editor.forwarded.phone_layout());
    let asked = editor.ask(|| services::set_phone_layout(true));
    assert!(matches!(asked.take(), Some(Ok(Ok(())))));
    assert!(editor.forwarded.phone_layout());
}
