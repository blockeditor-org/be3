use super::*;

/// Whether a caller held back three rounds is heard once its spawner's frame ends after one
/// round, with its holds kept within the frame or not.
fn heard_at_frames_end(within: bool) -> bool {
    let rounds = Rounds::new(Run::OneAtATime);
    let pacer: Arc<dyn Pacer> = Arc::new(rounds.clone());
    pacer
        .hold(Hold {
            guest: "a".to_owned(),
            method: format!("{METHOD:#x}"),
            call: 1,
            rounds: 3,
        })
        .expect("the rounds hold calls");
    pacer
        .hold_within_frame(within)
        .expect("the rounds keep holds within the frame when asked");
    let mut a = paced(Arc::clone(&pacer), || caller("a"));
    assert_eq!(
        pacer.frame_rounds(),
        None,
        "the canonical schedule gives no frame a deadline"
    );
    rounds.round().expect("the round runs");
    assert_eq!(
        rounds.holding(),
        !within,
        "its start's call is held, unless kept within the frame, where no other guest is ready"
    );
    pacer.frame_done().expect("the frame ends");
    assert_eq!(a.poll(), None, "a runs");
    let heard = !a.take_received().is_empty();
    assert_eq!(
        heard,
        !rounds.holding(),
        "what was heard is what was released"
    );
    heard
}

/// Kept within the frame (`Pacer::hold_within_frame`), what is held lands in it: at the round's
/// barrier once no guest is ready to step, else as the frame ends; otherwise it lands after the
/// frame. A seed gives some
/// frames a deadline of one to three rounds and others none, the same for the same seed, and
/// none while holds are kept within the frame.
#[test]
fn a_frames_end_keeps_its_holds_within_it_only_when_asked_and_a_seed_gives_frames_deadlines() {
    assert!(heard_at_frames_end(true), "kept within the frame, it lands");
    assert!(!heard_at_frames_end(false), "else it lands after the frame");

    let deadlines = |within: bool| -> Vec<Option<usize>> {
        let rounds = Rounds::scheduled(Run::OneAtATime, Schedule::Seeded(7));
        Pacer::hold_within_frame(&rounds, within).expect("the rounds keep holds when asked");
        (0..40).map(|_| Pacer::frame_rounds(&rounds)).collect()
    };
    let seeded = deadlines(false);
    assert!(
        seeded.iter().any(Option::is_none) && seeded.iter().any(Option::is_some),
        "a seed gives some frames a deadline and others none: {seeded:?}"
    );
    assert!(
        seeded
            .iter()
            .flatten()
            .all(|rounds| (1..=3).contains(rounds)),
        "each deadline is one to three rounds: {seeded:?}"
    );
    assert_eq!(deadlines(false), seeded, "the same for the same seed");
    assert!(
        deadlines(true).iter().all(Option::is_none),
        "kept within the frame, no frame has a deadline"
    );
}
