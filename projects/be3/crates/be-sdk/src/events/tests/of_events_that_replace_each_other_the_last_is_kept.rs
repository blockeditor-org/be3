use super::*;

#[test]
fn of_events_that_replace_each_other_the_last_is_kept() {
    let (events, heard) = (Events::default(), Heard::default());
    events.came_last(1);
    events.came_last(2);
    let _first = events.on(note(&heard, 'a'));
    assert_eq!(heard.take(), [('a', 2)]);
}
