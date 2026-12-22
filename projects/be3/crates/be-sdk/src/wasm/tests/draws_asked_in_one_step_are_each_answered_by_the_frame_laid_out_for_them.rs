use be_sdk_app_host::{
    calls::{AppCall, Heard},
    wire::Wire,
};

use super::*;

/// Two draws the host asked before the app stepped, as a spawner that asks for its next frame
/// before the last is answered does, are both answered by the frame laid out for them: answering
/// one per frame left the later one unanswered until the host asked for another, which a host
/// waiting on that answer never did.
#[test]
fn draws_asked_in_one_step_are_each_answered_by_the_frame_laid_out_for_them() {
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
    let draw = || AppCall::Draw {
        now_micros: 1,
        wall_micros: 1,
        seen: true,
    };
    host.send([draw(), draw()]);
    let mut sent = Vec::new();
    executor
        .step(host.take_outbound(), &mut sent)
        .expect("the host's frames decode");
    let asked = wire.take_inbox();
    assert_eq!(asked.len(), 2, "both draws reach the app in one step");
    executor
        .enter(|| runtime.step(asked, false, &wire))
        .expect("the frame is laid out");
    // The frame laid out woke the app, whose next step paints it.
    executor
        .enter(|| runtime.step(Vec::new(), true, &wire))
        .expect("the frame is painted");
    executor
        .step(Vec::new(), &mut sent)
        .expect("the host's frames decode");

    let mut heard = Vec::new();
    for frame in sent {
        host.receive(&frame, &mut heard)
            .expect("the app's frames decode");
    }
    let presented = heard
        .iter()
        .filter(|heard| matches!(heard, Heard::Presented(_)))
        .count();
    assert_eq!(
        presented, 2,
        "each draw is answered by the frame painted for both"
    );
}
