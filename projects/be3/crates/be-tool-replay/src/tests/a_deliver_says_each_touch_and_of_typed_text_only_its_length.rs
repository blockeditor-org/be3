use be_lib_ui_types::{
    Input, TouchId, TouchPhase,
    input::{Timed, encode},
};
use be_wasm_ops::{Carried, FrameHead, OpKind};
use be_wasm_root_api::input::__args::{INPUT_DELIVER, InputDeliverArgs};

use crate::frames::Names;

/// In points, where the platform said pixels.
#[test]
fn a_deliver_says_each_touch_and_of_typed_text_only_its_length() {
    let events = encode(&[
        Timed {
            input: Input::Touch {
                id: TouchId {
                    device: 7,
                    finger: 1,
                },
                phase: TouchPhase::Start,
                pos: beui_types::pos2(200.0, 50.0),
                force: None,
            },
            time: Some(1_500_000_000),
        },
        Timed {
            input: Input::Text("secret".to_owned()),
            time: None,
        },
    ]);
    let frame = FrameHead::Start {
        op: 1,
        parent: None,
        method: INPUT_DELIVER,
        kind: OpKind::Awaited,
    }
    .frame(&Carried::of(&InputDeliverArgs {
        window: None,
        scale: 2.0,
        events,
    }));
    let told = Names::of([]).frame(&frame);
    let lines: Vec<&str> = told.lines().skip(1).map(str::trim).collect();
    assert_eq!(
        lines,
        [
            "finger 1 Start at 100.0, 25.0, sampled at 1.5000 s",
            "text of 6 B"
        ],
        "{told}"
    );
}
