use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// A press `drag` declines is the source's own drag once it moves the drag threshold: its
/// first drag is at the point that crossed it, a whole move from the press, and it stays a
/// drag however near its start it comes back, so a pan returned to its origin ends there. A
/// press that ends short of the threshold is a click and never drags.
#[test]
fn a_press_its_drag_declines_drags_from_the_threshold_on() {
    let _root = RootScope::new();
    let heard = create_signal(Vec::<f32>::new());
    let document = build_node(move || {
        crate::unstyled::drag_board();
        let press =
            beui::styled::Press::new().on_click(move || heard.update(|heard| heard.push(-1.0)));
        let drag_source = beui::styled::DragSource::new(Func::new(|_: PointerPress| None))
            .drag(
                beui::styled::Drag::new()
                    .on_drag(move |press: PointerPress| {
                        heard.update(|heard| heard.push(press.local.y))
                    })
                    .press(press),
            )
            .build();
        view! {
            <Interactive
                @node_ref={&drag_source.node()}
                presses={drag_source.presses()}
                every_sample={drag_source.every_sample()}
                on_pointer={drag_source.on_pointer()}
                takes={drag_source.takes_none()}
            >
                <beui::styled::CarryFace carried={drag_source.clone()}>
                    <Frame @test_id="board" width=200.0 height=200.0 />
                </beui::styled::CarryFace>
            </Interactive>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let grab = harness.center(harness.find("board"));
    let start = grab.y - harness.rect(harness.find("board")).top();
    harness.down(grab, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(grab + vec2(0.0, 2.0))]);
    assert!(
        heard.get_untracked().is_empty(),
        "a move short of the threshold is no drag"
    );
    harness.frame(vec![Input::PointerMoved(grab + vec2(0.0, 20.0))]);
    assert_eq!(
        heard.get_untracked(),
        [start + 20.0],
        "past it, the first drag is where the press crossed it"
    );
    harness.frame(vec![Input::PointerMoved(grab + vec2(0.0, 1.0))]);
    harness.up(grab + vec2(0.0, 1.0), PointerButton::Primary);
    let pan: Vec<f32> = heard
        .get_untracked()
        .into_iter()
        .filter(|heard| *heard >= 0.0)
        .collect();
    assert_eq!(
        pan.last().copied(),
        Some(start + 1.0),
        "back within the threshold of its start, it still hears the move: {pan:?}"
    );

    heard.set(Vec::new());
    harness.down(grab, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(grab + vec2(0.0, 2.0))]);
    harness.up(grab + vec2(0.0, 2.0), PointerButton::Primary);
    assert_eq!(
        heard.get_untracked(),
        [-1.0],
        "a press that ends short of the threshold is only a click"
    );
}
