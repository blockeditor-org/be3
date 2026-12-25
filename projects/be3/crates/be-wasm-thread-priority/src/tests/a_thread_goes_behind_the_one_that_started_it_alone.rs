use crate::{background, nice, thread};

#[test]
fn a_thread_goes_behind_the_one_that_started_it_alone() {
    let own = || thread().and_then(nice).expect("Linux says");
    let before = own();
    let set = std::thread::spawn(move || {
        background();
        own()
    });
    let set = set.join().expect("the thread ran");
    // One started lower stays there.
    assert_eq!(set, before.max(10));
    assert_eq!(own(), before);
}
