use super::*;
use beui::reactive::view;
use beui::{BackEdge, BackGesture, TouchPhase, vec2};

/// A sheet swiped down, and `again` done to it while it slides out: how often its owner is asked
/// to close it.
fn asked(again: impl Fn(&mut DocumentTest)) -> usize {
    let open = create_signal(true);
    let asked = create_signal(0);
    let document = build(move || {
        view! {
            <Root>
                <ModalSheet
                    open
                    detent=Detent::Middle
                    on_dismiss={move || {
                        asked.update(|asked| *asked += 1);
                        open.set(false);
                    }}
                >
                    <Frame height={Length::Size(Size::Custom(600.0))} />
                </ModalSheet>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, vec2(411.0, 914.0));
    test.settle();
    let at = |y: f32| [(1, pos2(200.0, y))];
    test.fingers(TouchPhase::Start, &at(500.0));
    for step in 1..=6 {
        test.fingers(TouchPhase::Move, &at(500.0 + step as f32 * 25.0));
    }
    test.fingers(TouchPhase::End, &at(650.0));
    test.frame(Vec::new());
    assert_eq!(asked.get_untracked(), 0, "it is still in sight");
    again(&mut test);
    test.settle();
    assert!(!test.shown("sheet.handle"), "it is gone");
    let once = asked.get_untracked();
    open.set(true);
    test.settle();
    assert!(
        open.get_untracked() && test.shown("sheet.handle"),
        "and opens again"
    );
    once
}

#[test]
fn a_sheet_closed_again_on_its_way_out_asks_once() {
    let _root = beui::reactive::RootScope::new();
    let started = || {
        Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        })
    };
    assert_eq!(
        asked(|test| {
            test.key(Key::Escape, Modifiers::NONE);
        }),
        1,
        "Escape"
    );
    assert_eq!(
        asked(|test| {
            test.frame(vec![started(), Input::Back(BackGesture::Invoked)]);
        }),
        1,
        "back"
    );
    assert_eq!(
        asked(|test| {
            test.frame(vec![started()]);
            test.frame(vec![Input::Back(BackGesture::Progressed(0.3))]);
            test.frame(vec![Input::Back(BackGesture::Cancelled)]);
        }),
        1,
        "a back gesture taken back leaves it going where it was"
    );
}
