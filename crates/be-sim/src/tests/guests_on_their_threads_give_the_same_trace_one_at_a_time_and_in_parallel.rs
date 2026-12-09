use super::*;

/// What a test of three guests in a ring hears, round by round: each guest's frames as its
/// spawner took them, the guest named, in the order the guests joined.
fn ring(run: Run) -> (Vec<(u64, String, Vec<Vec<u8>>)>, Vec<Stepped>) {
    let rounds = Rounds::new(run);
    let names = ["a", "b", "c"];
    let mut guests: Vec<_> = paced(Arc::new(rounds.clone()), || {
        names.iter().map(|name| teller(name)).collect()
    });
    guests[0].queue(vec![b"go".to_vec(), b"and go".to_vec()]);
    let mut heard = Vec::new();
    for round in 1..=24 {
        rounds.round().expect("the round runs");
        let mut passed = vec![Vec::new(); names.len()];
        for (at, guest) in guests.iter_mut().enumerate() {
            assert_eq!(guest.poll(), None, "{} runs", names[at]);
            let frames = guest.take_received();
            if !frames.is_empty() {
                heard.push((round, names[at].to_owned(), frames.clone()));
            }
            passed[(at + 1) % names.len()] = frames;
        }
        for (guest, frames) in guests.iter_mut().zip(passed) {
            assert_eq!(guest.queue(frames), None);
        }
    }
    (heard, rounds.trace())
}

/// Guests on threads of their own stepped in rounds give the same trace, step by step and
/// frame by frame, whether a round runs its steps one at a time or all at once, however their
/// threads race: run 100 times each way, which is the load.
#[test]
fn guests_on_their_threads_give_the_same_trace_one_at_a_time_and_in_parallel() {
    let (expected, steps) = ring(Run::OneAtATime);
    assert!(
        expected.len() > 30,
        "the ring passes frames around: {expected:?}"
    );
    assert!(
        steps.iter().any(|stepped| stepped.step > 5),
        "each guest steps many times"
    );
    for run in 0..100 {
        let way = match run % 2 {
            0 => Run::Parallel,
            _ => Run::OneAtATime,
        };
        assert_eq!(
            ring(way),
            (expected.clone(), steps.clone()),
            "run {run}, {way:?}"
        );
    }
}
