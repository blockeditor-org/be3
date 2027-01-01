use super::*;
use crate::tests::a_copy_of_a_guests_memory_takes_the_place_of_what_came_before::COUNTS;

#[test]
fn another_asked_aside_leaves_the_replay_as_it_was() {
    let run = Run::new("aside");
    let module = guest(COUNTS);
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    for _ in 0..5 {
        app.step().unwrap();
    }

    // What it sends counts the steps it did.
    let counted = |frames: Vec<Vec<u8>>| frames[0][1];
    let mut again = replay(run.recording(), &module);
    again.step().unwrap().expect("it started");
    for done in 1..=5 {
        let step = again.step().unwrap().expect("it did five");
        assert_eq!(counted(step.sent), done);
        let aside = again.aside().unwrap();
        for more in 1..=2 {
            assert_eq!(counted(aside.ask(Vec::new()).unwrap()), done + more);
        }
    }
    assert!(again.step().unwrap().is_none());
    assert_eq!(again.app.copy_memory(), app.copy_memory());
}
