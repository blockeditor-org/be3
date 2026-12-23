use super::*;
use crate::reactive::*;

/// Of what a paused scope holds, a timer waits, firing once it goes on if it was due meanwhile,
/// and an animation finishes; one outside it runs all the while.
#[test]
fn what_is_paused_asks_for_no_frames_and_goes_on_after() {
    let _root = RootScope::new();
    let paused = create_signal(false);
    let (ticks, moved) = (create_signal(0), create_signal(0.0_f32));
    let restart = create_signal(false);
    let document = build_node(move || {
        view! {
            <Pausing paused ticks moved restart />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    assert_eq!(harness.frame(Vec::new()).repaint_after, Duration::ZERO);

    let ran = ticks.get_untracked();
    paused.set(true);
    harness.frame(Vec::new());
    assert_eq!(harness.frame(Vec::new()).repaint_after, Duration::MAX);
    assert_eq!(moved.get_untracked(), 1.0, "the animation finished");
    harness.advance(Duration::from_secs(5));
    assert_eq!(harness.frame(Vec::new()).repaint_after, Duration::MAX);
    restart.set(true);
    harness.frame(Vec::new());
    assert_eq!(
        harness.frame(Vec::new()).repaint_after,
        Duration::MAX,
        "nor does what starts one meanwhile ask for a frame"
    );
    assert_eq!(ticks.get_untracked(), ran, "the timer waited");

    paused.set(false);
    harness.frame(Vec::new());
    assert!(ticks.get_untracked() > ran, "and goes on");
}

#[component]
fn Pausing(
    paused: Signal<bool>,
    ticks: Signal<i32>,
    moved: Signal<f32>,
    restart: Signal<bool>,
) -> NodeId {
    pause_while(create_memo(move || paused.get()));
    let ticking = create_timer(move || {
        ticks.update(|ticks| *ticks += 1);
        Some(Duration::from_millis(16))
    });
    ticking.start(Duration::ZERO);
    let moving = create_animation(
        move |frame| {
            moved.set(frame.elapsed.as_secs_f32() / 60.0);
            frame.elapsed < Duration::from_secs(60)
        },
        move || moved.set(1.0),
    );
    moving.start();
    create_effect(move || {
        if restart.get() {
            ticking.restart(Duration::ZERO);
            moving.start();
        }
    });
    view! {
        <Frame height=10.0 />
    }
}
