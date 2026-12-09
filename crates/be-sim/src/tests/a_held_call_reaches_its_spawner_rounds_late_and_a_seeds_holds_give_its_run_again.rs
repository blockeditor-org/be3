use super::*;

/// The rounds in which the spawner took each call of two callers asked for a step every round,
/// by caller, with the holds the rounds made.
fn taken(run: Run, schedule: Schedule, holds: &[Hold]) -> (Vec<(u64, String, usize)>, Vec<Hold>) {
    let rounds = Rounds::scheduled(run, schedule);
    for hold in holds {
        Pacer::hold(&rounds, hold.clone()).expect("the rounds hold calls");
    }
    let names = ["a", "b"];
    let mut callers: Vec<_> = paced(Arc::new(rounds.clone()), || {
        names.iter().map(|name| caller(name)).collect()
    });
    let mut heard = Vec::new();
    for round in 1..=12 {
        rounds.round().expect("the round runs");
        for (at, caller) in callers.iter_mut().enumerate() {
            assert_eq!(caller.poll(), None, "{} runs", names[at]);
            let calls = caller.take_received().len();
            if calls > 0 {
                heard.push((round, names[at].to_owned(), calls));
            }
            // Asked for another step every round, as a guest kept busy is.
            assert_eq!(caller.queue(vec![b"again".to_vec()]), None);
        }
    }
    (heard, rounds.holds_made())
}

/// A call held back (`Pacer::hold`, named by its guest, its method and its number) reaches its
/// spawner as many rounds late, and what its guest produced after it waits behind it; the other
/// guest's calls are not held. A seeded schedule's holds (`Rounds::holds_made`), held on the
/// canonical schedule, give the seeded run again, one at a time and in parallel.
#[test]
fn a_held_call_reaches_its_spawner_rounds_late_and_a_seeds_holds_give_its_run_again() {
    let (canonical, none) = taken(Run::OneAtATime, Schedule::Canonical, &[]);
    assert!(none.is_empty(), "the canonical schedule holds nothing");
    let hold = Hold {
        guest: "a".to_owned(),
        method: format!("{METHOD:#x}"),
        call: 3,
        rounds: 2,
    };
    let (held, made) = taken(
        Run::Parallel,
        Schedule::Canonical,
        std::slice::from_ref(&hold),
    );
    assert_eq!(made, [hold.clone()], "the hold asked for is the one made");
    let of = |heard: &[(u64, String, usize)], name: &str| -> Vec<(u64, usize)> {
        heard
            .iter()
            .filter(|(_, guest, _)| guest == name)
            .map(|(round, _, calls)| (*round, *calls))
            .collect()
    };
    assert_eq!(
        of(&held, "b"),
        of(&canonical, "b"),
        "b's calls are not held"
    );
    assert_ne!(
        of(&held, "a"),
        of(&canonical, "a"),
        "a's third call is late"
    );
    assert_eq!(
        of(&held, "a").iter().map(|(_, calls)| calls).sum::<usize>(),
        of(&canonical, "a")
            .iter()
            .map(|(_, calls)| calls)
            .sum::<usize>()
            - 2,
        "the held call and the one after it are still held at the end, two rounds behind"
    );

    for seed in 1..=4 {
        let (seeded, holds) = taken(Run::OneAtATime, Schedule::Seeded(seed), &[]);
        assert!(!holds.is_empty(), "seed {seed} holds something back");
        assert_eq!(
            taken(Run::Parallel, Schedule::Seeded(seed), &[]),
            (seeded.clone(), holds.clone()),
            "seed {seed} in parallel"
        );
        assert_eq!(
            taken(Run::Parallel, Schedule::Canonical, &holds).0,
            seeded,
            "seed {seed}'s holds, held, give its run again"
        );
    }
}
