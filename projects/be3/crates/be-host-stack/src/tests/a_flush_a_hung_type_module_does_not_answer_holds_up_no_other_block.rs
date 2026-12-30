use super::*;

/// A flush has every open block sealed, which each block's type module answers when it can: one
/// that hangs holds up the flush, not what is asked of the other blocks meanwhile.
#[test]
fn a_flush_a_hung_type_module_does_not_answer_holds_up_no_other_block() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let hung = Uuid::new_v4();
    let other = Uuid::new_v4();
    make(hung, CounterContent::CONTENT_TYPE);
    make(other, be_type_text::TextContent::CONTENT_TYPE);
    open(hung, CounterContent::CONTENT_TYPE);
    add(hung, 2);
    wait_for_count(hung, 2);
    ask_for(vec![Query::Block(other)]);
    crate::wait_until("the other block is known", |shared| {
        shared.graph.get(other).map(|_| ())
    });

    crate::types::hang(true);
    let kept = background();
    let (read, answered) = std::sync::mpsc::channel();
    plain_file(other, move |file| {
        let _ = read.send(file.map(|_| ()));
    });
    let answer = crate::wait_for_answer(&answered, FLUSH_TIMEOUT);
    assert_eq!(answer, Some(Ok(())), "the other block is read as a file");
    assert!(!kept(), "the hung block's edit is not known to be sealed");

    crate::types::hang(false);
    crate::wait_until("the flush was answered", |_| kept().then_some(()));
}
