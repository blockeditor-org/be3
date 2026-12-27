use super::*;

/// What a guest is given and answers with nothing waits, as the next it sends may say that a secret
/// was among it.
#[test]
fn a_guest_that_sends_nothing_stops_no_other() {
    let run = Run::new("a_guest_that_sends_nothing_stops_no_other");
    let mut silent = recorded(&guest("(nop)"), &run);
    let mut other = recorded(&guest("(call $send)"), &run);
    silent.start().unwrap();
    other.start().unwrap();
    for _ in 0..200 {
        silent.deliver(vec![vec![0; 32 * 1024]]);
        silent.step().unwrap();
    }
    other.step().unwrap();
    let left_out = run.reports.kept().left_out;
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(left_out[0].contains("too much at once"), "{left_out:?}");
    let recordings = run.recordings();
    let of_other = replay(recordings[1].1.clone(), &guest("(call $send)"));
    let mut of_other = of_other;
    assert_eq!(steps(&mut of_other).len(), 2);
}
