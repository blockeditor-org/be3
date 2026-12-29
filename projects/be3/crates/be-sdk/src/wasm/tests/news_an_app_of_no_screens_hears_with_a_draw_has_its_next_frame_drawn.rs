use std::time::Duration;

use be_sdk_app_host::{
    calls::{AppCall, Heard},
    pacing::{Ask, Asking, Pacing},
    wire::Wire,
};

use super::*;

const EDITOR: Uuid = Uuid::from_bytes([6; 16]);

thread_local! {
    static HOST: RefCell<Option<EditorHost>> = const { RefCell::new(None) };
}

fn open(opening: crate::Opening) -> Box<dyn std::any::Any> {
    HOST.set(Some(opening.editor().host().clone()));
    Box::new(())
}

fn views(_module: &crate::Module) -> Box<dyn ViewHandler> {
    panic!("it has no screen")
}

/// An app with a surface and no screen, as an exporter is, that hears news in the step that takes
/// a draw in lays out nothing. It says so all the same, before the frame it needs for the news:
/// a host takes a `frame-needed` it hears before the layout as met by the frame in flight, and
/// the app, which asked, would ask for none again.
#[test]
fn news_an_app_of_no_screens_hears_with_a_draw_has_its_next_frame_drawn() {
    let spec = SurfaceSpec {
        format: SurfaceFormat::Rgba8Unorm,
        render: true,
    };
    let opener = crate::screens::Opener {
        open,
        views,
        capabilities: crate::EditorCapabilities::default(),
    };
    let mut screens = Screens::new(vec![(EDITOR, opener)], crate::Waker::default());
    screens.deliver(accepted(spec));
    let wire = crate::wire::Shared::default();
    let executor = wire.executor();
    let mut runtime = crate::runtime::Runtime::from_parts(
        screens,
        Surfaces::new(spec).expect("the test runner has a gpu"),
        crate::Waker::default(),
        &[accepted(spec), Delivery::New(INSTANCE)],
    );
    executor
        .enter(|| runtime.step(vec![opening()], &wire))
        .expect("the editor opens");

    let mut host = Wire::default();
    let mut pacing = Pacing::default();
    // The app takes a draw in and answers it, and the host hears what it said, in order.
    let mut draw = |pacing: &mut Pacing| {
        let mut sent = Vec::new();
        host.send([AppCall::Draw {
            now_micros: 1,
            wall_micros: 1,
        }]);
        executor
            .step(host.take_outbound(), &mut sent)
            .expect("the host's frames decode");
        executor
            .enter(|| runtime.step(wire.take_inbox(), &wire))
            .expect("the draw is taken in");
        executor
            .step(Vec::new(), &mut sent)
            .expect("the app's frames go out");
        let mut heard = Vec::new();
        for frame in sent {
            host.receive(&frame, &mut heard)
                .expect("the app's frames decode");
        }
        for heard in heard {
            match heard {
                Heard::LaidOut(_) => pacing.laid_out(),
                Heard::FrameNeeded { .. } => pacing.app_needs(),
                Heard::Presented(_) => pacing.presented(Duration::ZERO, false, None, false),
                _ => {}
            }
        }
    };
    let mut passes = 0..;
    let mut ask = |pacing: &mut Pacing| {
        pacing.ask(Asking {
            drawing: true,
            now: Duration::ZERO,
            pass: passes.next().expect("passes never end") + 1,
            held: false,
            holds_input: false,
        })
    };

    // What its editor says of itself as it opens goes with its first layouts, not empty yet.
    pacing.need();
    let mut drawn = 0;
    while ask(&mut pacing) == Ask::Draw {
        draw(&mut pacing);
        drawn += 1;
        assert!(drawn < 10, "an app that hears nothing asks for no more");
    }

    pacing.need();
    assert_eq!(ask(&mut pacing), Ask::Draw);
    HOST.with_borrow(|host| host.as_ref().expect("it opened").waker().wake());
    draw(&mut pacing);
    assert_eq!(ask(&mut pacing), Ask::Draw, "the news is still to be drawn");
}
