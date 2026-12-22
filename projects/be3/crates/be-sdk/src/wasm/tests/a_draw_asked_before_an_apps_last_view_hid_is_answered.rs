use be_sdk_app_host::{
    calls::{AppCall, Heard},
    wire::Wire,
};

use super::*;

/// The host asks for a draw, then hides the app's last view, before the app stepped: the draw is
/// answered all the same, with nothing painted, or the host would wait on it for good.
#[test]
fn a_draw_asked_before_an_apps_last_view_hid_is_answered() {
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
    let mut presented = |hides: bool| {
        host.app_call(AppCall::Draw {
            now_micros: 1,
            wall_micros: 1,
            seen: true,
        });
        let mut sent = Vec::new();
        executor
            .step(host.take_outbound(), &mut sent)
            .expect("the host's frames decode");
        let mut asked = wire.take_inbox();
        if hides {
            asked.extend([Delivery::Screens(Vec::new()), Delivery::Configure(2)]);
        }
        // The frame laid out in the first step is painted in the second.
        for deliveries in [asked, Vec::new()] {
            executor
                .enter(|| runtime.step(deliveries, false, &wire))
                .expect("the app steps");
        }
        executor
            .step(Vec::new(), &mut sent)
            .expect("the host's frames decode");
        let mut heard = Vec::new();
        for frame in sent {
            host.receive(&frame, &mut heard)
                .expect("the app's frames decode");
        }
        let answered: Vec<_> = heard
            .into_iter()
            .filter_map(|heard| match heard {
                Heard::Presented(commit) => Some(commit.presented.is_some()),
                _ => None,
            })
            .collect();
        answered
    };
    assert_eq!(presented(false), [true], "its view shows");
    assert_eq!(presented(true), [false], "its view hid: nothing painted");
}
