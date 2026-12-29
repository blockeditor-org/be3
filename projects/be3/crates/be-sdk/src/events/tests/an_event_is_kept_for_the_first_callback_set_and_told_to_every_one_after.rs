use super::*;

#[test]
fn an_event_is_kept_for_the_first_callback_set_and_told_to_every_one_after() {
    let (events, heard) = (Events::default(), Heard::default());
    events.came(1);
    events.tell(|| {});
    events.came(2);

    let first = events.on(note(&heard, 'a'));
    assert_eq!(heard.take(), [('a', 1), ('a', 2)], "set late, it hears all");
    let second = events.on(note(&heard, 'b'));
    assert_eq!(heard.take(), [], "a second one hears only what comes");

    events.came(3);
    assert_eq!(heard.take(), [], "told in the editor's turn");
    events.tell(|| {});
    assert_eq!(heard.take(), [('a', 3), ('b', 3)]);

    drop((first, second));
    events.came(4);
    events.tell(|| {});
    let _third = events.on(note(&heard, 'c'));
    assert_eq!(
        heard.take(),
        [('c', 4)],
        "kept again once the last one went"
    );
}
