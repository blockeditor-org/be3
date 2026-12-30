use be_lib_ui_types::Input;
use be_sdk_api::{AppInput, InputBatch, InputOver, ScreenId, TimedInput, host::__args::HOST_INPUT};
use be_wasm_ops::{Carried, FrameHead, OpKind};
use beui_types::pos2;

use crate::frames::Names;

#[test]
fn an_apps_input_says_its_screen_and_the_one_it_is_over() {
    let mut names = Names::of([]);
    let start = FrameHead::Start {
        op: 3,
        parent: None,
        method: HOST_INPUT,
        kind: OpKind::Standing,
    };
    names.frame(&start.frame(&Carried::of(&())));
    let input = |input, over| TimedInput {
        input,
        time_micros: Some(1_500_000),
        over,
    };
    let events = vec![
        input(
            Input::PointerMoved(pos2(100.0, 25.0)),
            Some(InputOver {
                screen: ScreenId(5),
                pos: pos2(4.0, 6.0),
            }),
        ),
        input(Input::Text("secret".to_owned()), None),
    ];
    let item = vec![AppInput::Batch(InputBatch {
        screen: ScreenId(2),
        events,
        every_sample: false,
        dismissed: Vec::new(),
    })];
    let told = names.frame(&FrameHead::Yield { op: 3 }.frame(&Carried::of(&item)));
    let lines: Vec<&str> = told.lines().skip(1).map(str::trim).collect();
    assert_eq!(
        lines,
        [
            "ScreenId(2): pointer moved at 100.0, 25.0, over ScreenId(5) at 4.0, 6.0, sampled at 1.5000 s",
            "ScreenId(2): text of 6 B, sampled at 1.5000 s"
        ],
        "{told}"
    );
}
