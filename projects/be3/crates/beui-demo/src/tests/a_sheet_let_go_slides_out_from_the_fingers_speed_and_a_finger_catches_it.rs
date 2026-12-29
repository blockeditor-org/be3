use super::*;
use beui::reactive::view;
use beui::{TouchPhase, vec2};

const FINGER: f32 = 25.0;

fn at(y: f32) -> Pos2 {
    pos2(200.0, y)
}

/// Flicks the sheet down by `FINGER` points a frame, and answers where its handle is then.
fn flick_down(test: &mut DocumentTest) -> f32 {
    test.fingers(TouchPhase::Start, &[(1, at(500.0))]);
    for step in 1..=6 {
        test.fingers(TouchPhase::Move, &[(1, at(500.0 + step as f32 * FINGER))]);
    }
    test.fingers(TouchPhase::End, &[(1, at(500.0 + 6.0 * FINGER))]);
    test.rect_of("sheet.handle").top()
}

/// The sheet is its finger's until it is out of sight: it goes on at the speed it was let go at,
/// touched again it is held and rises, and its owner, which empties it at once, hears of it only
/// at the end.
#[test]
fn a_sheet_let_go_slides_out_from_the_fingers_speed_and_a_finger_catches_it() {
    let _root = beui::reactive::RootScope::new();
    let open = create_signal(true);
    let document = build(move || {
        view! {
            <Root>
                <ModalSheet open detent=Detent::Middle on_dismiss={move || open.set(false)}>
                    <List spacing=Space::None>
                        <ForEach
                            value={move || match open.get() {
                                true => (1..=60).collect::<Vec<usize>>(),
                                false => Vec::new(),
                            }}
                        >|row: usize|
                            <ActionRow label={format!("Row {row}")} />
                        </ForEach>
                    </List>
                </ModalSheet>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, vec2(411.0, 914.0));
    test.settle();
    let rest = test.rect_of("sheet.handle").top();

    let released = flick_down(&mut test);
    test.frame(Vec::new());
    let first = test.rect_of("sheet.handle").top() - released;
    assert!(
        first >= FINGER * 0.9,
        "it goes on at the finger's speed, not {first} points in a frame"
    );
    let y = test.rect_of("sheet.handle").top() + 20.0;
    test.fingers(TouchPhase::Start, &[(1, at(y))]);
    for step in 1..=10 {
        test.fingers(TouchPhase::Move, &[(1, at(y - step as f32 * FINGER))]);
    }
    for _ in 0..4 {
        test.frame(Vec::new());
    }
    test.fingers(TouchPhase::End, &[(1, at(y - 10.0 * FINGER))]);
    test.settle();
    assert_eq!(
        (test.rect_of("sheet.handle").top(), open.get_untracked()),
        (rest, true),
        "caught on its way and pushed up, it rests where it did"
    );

    let mut stood = flick_down(&mut test);
    while open.get_untracked() {
        test.frame(Vec::new());
        if test.shown("sheet.handle") {
            let now = test.rect_of("sheet.handle").top();
            assert!(now >= stood, "it only sinks: {stood}, then {now}");
            stood = now;
        }
    }
    assert!(stood > 900.0, "and is asked to close out of sight: {stood}");

    open.set(true);
    test.settle();
    test.fingers(TouchPhase::Start, &[(1, at(100.0))]);
    test.fingers(TouchPhase::End, &[(1, at(100.0))]);
    assert!(!open.get_untracked(), "a tap over it asks at once");
    let mut frames = 0;
    while test.shown("sheet.handle") {
        let top = test.rect_of("sheet.handle").top();
        assert!(
            frames > 0 || top < rest + 60.0,
            "emptied, it slides out from where it stood ({rest}), not from {top}"
        );
        frames += 1;
        test.frame(Vec::new());
    }
    assert!(frames > 5, "over {frames} frames");
}
