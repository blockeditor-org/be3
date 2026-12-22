use be_sdk_app_host::{
    calls::{AppCall, Heard},
    wire::Wire,
};

use super::*;

/// A host that asks for a frame and then hides the app's last screen, before the app stepped (a
/// press on another tab), hears an answer to its draw: unanswered, the frame stayed in flight,
/// and the host waited on it in every frame it drew until it showed the app again.
#[test]
fn a_draw_that_finds_its_screens_gone_is_answered_with_nothing_presented() {
    let Rig {
        screens,
        surfaces,
        requests,
        ..
    } = Rig::new(None);
    let wire = crate::wire::Shared::default();
    let executor = wire.executor();
    let mut runtime = crate::runtime::Runtime::from_parts(
        screens,
        surfaces,
        crate::Waker::default(),
        &[
            accepted(SurfaceSpec {
                format: SurfaceFormat::Rgba8Unorm,
                render: true,
            }),
            Delivery::New(INSTANCE),
            opening(),
        ],
    );
    executor
        .enter(|| {
            runtime.step(
                vec![Delivery::Screens(requests), Delivery::Configure(1)],
                false,
                &wire,
            )
        })
        .expect("the screens are taken in");

    let mut host = Wire::default();
    host.send([
        AppCall::Draw {
            now_micros: 1,
            wall_micros: 1,
            seen: true,
        },
        AppCall::Screens(Vec::new()),
        AppCall::Configure(2),
    ]);
    let mut sent = Vec::new();
    executor
        .step(host.take_outbound(), &mut sent)
        .expect("the host's frames decode");
    executor
        .enter(|| runtime.step(wire.take_inbox(), false, &wire))
        .expect("the draw and the screens are taken in");
    executor
        .step(Vec::new(), &mut sent)
        .expect("the host's frames decode");

    let mut heard = Vec::new();
    for frame in sent {
        host.receive(&frame, &mut heard)
            .expect("the app's frames decode");
    }
    let presents: Vec<_> = heard
        .iter()
        .filter_map(|heard| match heard {
            Heard::Presented(commit) => Some((commit.serial, commit.presented.is_some())),
            _ => None,
        })
        .collect();
    assert_eq!(
        presents,
        [(2, false)],
        "the draw is answered once, with nothing presented"
    );
}
