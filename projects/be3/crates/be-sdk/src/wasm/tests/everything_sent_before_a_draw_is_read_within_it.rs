use be_sdk_api::{AppInput, Input, InputBatch, Preferences, shell_types::SurfaceEvent};
use be_sdk_app_host::{calls::AppCall, wire::Wire};

use super::*;

const DRAW: AppCall = AppCall::Draw {
    now_micros: 1,
    wall_micros: 1,
};

fn typed(text: &str) -> AppCall {
    let mut batch = InputBatch::new(SCREEN, false);
    batch.push(Input::Text(text.to_owned()));
    AppCall::Input(AppInput::Batch(batch))
}

fn command() -> AppCall {
    AppCall::Input(AppInput::RunAction {
        view: ViewRef {
            instance: INSTANCE,
            view: ViewId::MAIN,
        },
        id: "editor.undo".to_owned(),
        anchor: None,
    })
}

/// What the app took in, by name, and what the person did of it, in order.
fn read(inbox: Vec<Delivery>) -> (Vec<&'static str>, Vec<String>) {
    let mut names = Vec::new();
    let mut did = Vec::new();
    for delivery in inbox {
        names.push(delivery.name());
        match delivery {
            Delivery::Input(AppInput::Batch(batch)) => {
                did.extend(batch.events.iter().map(|event| match &event.input {
                    Input::Text(text) => text.clone(),
                    other => panic!("{other:?} was never typed"),
                }));
            }
            Delivery::Input(AppInput::RunAction { id, .. }) => did.push(id),
            _ => {}
        }
    }
    names.sort_unstable();
    names.dedup();
    (names, did)
}

/// The app takes in all the host sent before a draw in the step that takes the draw in, what the
/// person did in the order they did it. What it has no room for yet holds the draw back at the host
/// (`Wire::holds_input`).
#[test]
fn everything_sent_before_a_draw_is_read_within_it() {
    let wire = crate::wire::Shared::default();
    let executor = wire.executor();
    executor.enter(|| wire.watch());
    let mut host = Wire::default();
    let step = |frames: Vec<Vec<u8>>| {
        let mut sent = Vec::new();
        executor.step(frames, &mut sent).expect("frames decode");
        sent
    };
    let hear = |host: &mut Wire, sent: Vec<Vec<u8>>| {
        for frame in sent {
            host.receive(&frame, &mut Vec::new())
                .expect("frames decode");
        }
    };
    hear(&mut host, step(Vec::new()));

    host.send([
        AppCall::Preferences(Preferences::default()),
        AppCall::UtcOffset(3600),
        AppCall::Screens(Vec::new()),
        typed("a"),
        command(),
        typed("b"),
        AppCall::Surface(INSTANCE, SurfaceEvent::Dismiss),
        AppCall::Configure(1),
        DRAW,
    ]);
    let sent = step(host.take_outbound());
    let (names, did) = read(wire.take_inbox());
    assert_eq!(
        names,
        [
            "a UTC offset",
            "a configure",
            "a draw request",
            "an editor call",
            "input",
            "preferences",
            "screens",
        ]
    );
    assert_eq!(did, ["a", "editor.undo", "b"]);

    host.send([typed("c"), command(), typed("d")]);
    assert!(
        host.holds_input(),
        "the app has yet to say it took the last"
    );
    hear(&mut host, sent);
    assert!(!host.holds_input());
    host.send([DRAW]);
    step(host.take_outbound());
    let (_, did) = read(wire.take_inbox());
    assert_eq!(did, ["c", "editor.undo", "d"]);
}
