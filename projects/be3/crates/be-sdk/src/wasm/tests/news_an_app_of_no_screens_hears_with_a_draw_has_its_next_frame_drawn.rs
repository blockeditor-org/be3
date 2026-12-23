use std::time::Duration;

use be_sdk_app_host::{
    calls::{AppCall, Heard},
    pacing::{Ask, Asking, Pacing},
    wire::Wire,
};

use super::*;

const EDITOR: Uuid = Uuid::from_bytes([6; 16]);

struct Screenless;

impl Instance for Screenless {
    fn connect(&mut self, _block_id: Uuid) {}
}

thread_local! {
    static HOST: RefCell<Option<EditorHost>> = const { RefCell::new(None) };
}

fn open(host: EditorHost) -> Box<dyn Instance> {
    HOST.set(Some(host));
    Box::new(Screenless)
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
    let mut screens = Screens::new(
        vec![(EDITOR, (open, crate::EditorCapabilities::default()))],
        crate::Waker::default(),
    );
    screens.deliver(accepted(spec));
    let wire = crate::wire::Shared::default();
    let executor = wire.executor();
    let mut runtime = crate::runtime::Runtime::from_parts(
        screens,
        Surfaces::new(spec).expect("the test runner has a gpu"),
        crate::Waker::default(),
        &[accepted(spec), Delivery::New(INSTANCE)],
    );
    let mut sent = Vec::new();
    executor
        .enter(|| runtime.step(vec![opening()], &wire))
        .expect("the editor opens");
    let mut host = Wire::default();
    let mut heard = Vec::new();
    executor
        .step(Vec::new(), &mut sent)
        .expect("the app's frames go out");
    for frame in sent.drain(..) {
        host.receive(&frame, &mut heard)
            .expect("the app's frames decode");
    }
    heard.clear();

    let asking = |pass| Asking {
        drawing: true,
        seen: true,
        now: Duration::from_millis(1),
        pass,
        held: false,
        holds_input: false,
    };
    let mut pacing = Pacing::default();
    pacing.need();
    assert_eq!(pacing.ask(asking(1)), Ask::Draw);
    host.send([AppCall::Draw {
        now_micros: 1,
        wall_micros: 1,
        seen: true,
    }]);
    executor
        .step(host.take_outbound(), &mut sent)
        .expect("the host's frames decode");
    HOST.with_borrow(|host| host.as_ref().expect("it opened").waker().wake());
    executor
        .enter(|| runtime.step(wire.take_inbox(), &wire))
        .expect("the draw is taken in");
    executor
        .step(Vec::new(), &mut sent)
        .expect("the app's frames go out");
    for frame in sent {
        host.receive(&frame, &mut heard)
            .expect("the app's frames decode");
    }
    for heard in &heard {
        match heard {
            Heard::LaidOut(_) => pacing.laid_out(),
            Heard::FrameNeeded => pacing.app_needs(),
            Heard::Presented(_) => {
                pacing.presented(Duration::from_millis(1), false, None, false);
            }
            _ => {}
        }
    }
    assert_eq!(pacing.ask(asking(2)), Ask::Draw, "heard {heard:?}");
}
