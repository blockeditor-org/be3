use super::*;

/// A paced guest's thread runs under its pacer, so the guest it spawns there joins the same
/// rounds rather than running free: both step in rounds, and what the child answered reaches
/// the test through its parent.
#[test]
fn a_guest_a_paced_guest_spawns_steps_in_the_same_rounds() {
    let rounds = Rounds::new(Run::Parallel);
    let mut parent = paced(Arc::new(rounds.clone()), || spawner("parent"));
    let mut heard = Vec::new();
    for round in 0..8 {
        rounds.round().expect("the round runs");
        assert_eq!(parent.poll(), None);
        heard.extend(parent.take_received());
        assert_eq!(parent.queue(vec![format!("{round}").into_bytes()]), None);
    }
    let stepped: Vec<String> = rounds.trace().into_iter().map(|step| step.guest).collect();
    assert!(
        stepped.iter().any(|guest| guest == "child"),
        "the child stepped in rounds: {stepped:?}"
    );
    assert!(
        heard.iter().any(|frame| frame.starts_with(b"child:")),
        "what the child answered reached the test: {heard:?}"
    );
}
