use crate::{background, nice, normal, runs, thread};

#[test]
fn a_thread_goes_behind_the_one_that_started_it_alone() {
    let own = || thread().and_then(nice).expect("Linux says");
    let before = own();
    let set = std::thread::spawn(move || {
        background();
        let set = own();
        normal();
        assert_eq!(own(), set, "never put ahead again");
        (set, thread().expect("Linux says"))
    });
    let (set, ended) = set.join().expect("the thread ran");
    assert!(!runs(ended) && nice(ended).is_none());
    // One started lower stays there.
    assert_eq!(set, before.max(10));
    assert_eq!(own(), before);
}
