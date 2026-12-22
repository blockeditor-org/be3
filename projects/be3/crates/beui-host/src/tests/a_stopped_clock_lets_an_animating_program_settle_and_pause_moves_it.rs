use super::*;

struct Animating(Signal<Option<std::time::Instant>>);

impl Program for Animating {
    fn update(&mut self, context: &Context, _rect: Rect) {
        self.0.set(Some(context.clock().now()));
        context.request_repaint();
    }
}

#[test]
fn a_stopped_clock_lets_an_animating_program_settle_and_pause_moves_it() {
    let _root = crate::reactive::RootScope::new();
    let now = create_signal(None);
    let mut driven = headless(Animating(now));

    driven
        .ask(&["clock", "stop"])
        .expect("the clock stops and the program settles");
    let stopped = now.get_untracked().expect("a frame ran");
    driven
        .ask(&["settle"])
        .expect("an animating program settles while time stands still");
    let state = driven.ask(&["state"]).expect("the state is read");
    assert!(state.contains("clock stopped"), "{state}");

    driven.ask(&["pause", "500"]).expect("time passes");
    let later = now.get_untracked().expect("frames ran");
    assert!(
        later.duration_since(stopped) >= std::time::Duration::from_millis(500),
        "the program saw half a second pass"
    );
}
