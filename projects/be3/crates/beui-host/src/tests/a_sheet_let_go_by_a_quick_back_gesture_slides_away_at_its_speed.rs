use super::*;
use crate::primitives::Frame;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::*;
use beui::input::{BackEdge, BackGesture};

/// A back gesture that lowers a sheet quickly and is let go carries that speed into the
/// sheet's slide away, rather than the sheet starting again from rest. One whose finger rested
/// first starts from rest.
#[test]
fn a_sheet_let_go_by_a_quick_back_gesture_slides_away_at_its_speed() {
    let (step, thrown) = let_go_after(0);
    assert!(
        thrown > step * 0.5,
        "let go, it goes on down at about the speed the gesture lowered it, {thrown} a frame \
         after {step}"
    );
    let (_, rested) = let_go_after(12);
    assert!(
        thrown - rested > step * 0.25,
        "let go after a rest, it sets out slowly: {rested} in its first frame, not {thrown}"
    );
}

/// How far a back gesture lowers a sheet each frame, and how far the sheet goes in the first once
/// it is let go, `rested` frames after the finger last moved.
fn let_go_after(rested: usize) -> (f32, f32) {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(true);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Frame />
                </ListItem>
                <ModalSheet open={open} detent=Detent::Fit on_dismiss={move || open.set(false)}>
                    <Frame height=200.0 />
                </ModalSheet>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let handle = harness.find("sheet.handle");
    let resting = harness.rect(handle).top();

    harness.frame(vec![Input::Back(BackGesture::Started {
        edge: BackEdge::Left,
    })]);
    for progress in [0.25, 0.5, 0.75, 1.0] {
        harness.frame(vec![Input::Back(BackGesture::Progressed(progress))]);
    }
    let held = harness.rect(handle).top();
    let step = (held - resting) / 4.0;
    assert!(step > 5.0, "the gesture lowers the sheet, to {held}");

    for _ in 0..rested {
        harness.frame(Vec::new());
    }
    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    assert!(!open.get_untracked());
    harness.frame(Vec::new());
    let leaving = harness.rect(handle).top();
    harness.settle();
    (step, leaving - held)
}
