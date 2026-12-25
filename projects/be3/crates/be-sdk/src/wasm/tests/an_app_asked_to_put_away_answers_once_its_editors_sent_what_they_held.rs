use be_block_content::{EditorView, ViewStateKind};
use be_sdk_app_host::{
    calls::{AppCall, Heard},
    wire::Wire,
};
use be_wasm_schema::Schema;

use super::*;
use crate::{EditorCore, HostContent};

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Scrolled(u32);

impl ViewStateKind for Scrolled {
    const ID: Uuid = Uuid::from_u128(1);
}

/// It waits for no frame, which a host in the background may not draw.
#[test]
fn an_app_asked_to_put_away_answers_once_its_editors_sent_what_they_held() {
    crate::clock::restart();
    let Rig {
        mut screens,
        surfaces,
        ..
    } = Rig::new(None);
    let view = Uuid::from_u128(7);
    let editor_host = EditorHost::default();
    editor_host.set_view_block(Some(view));
    let editor = EditorCore::new(editor_host.clone(), Uuid::from_u128(8));
    let _ = editor.view_content().map(|view| view.pump());
    editor_host.set_content_of(view, HostContent::of(&EditorView::document(None)));
    editor.begin_frame();
    editor.set_view_state(Some(&Scrolled(1)));
    editor_host.settle_view_state();
    editor.set_view_state(Some(&Scrolled(2)));
    assert!(editor_host.holds_view_state());
    let layered = Layered {
        host: editor_host.clone(),
        shared: Rc::default(),
    };
    screens.adopt(
        INSTANCE,
        EditorSession::adopt(INSTANCE, Box::new(layered), editor_host.clone()),
    );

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
    let mut host = Wire::default();
    host.send([AppCall::PutAway]);
    let mut sent = Vec::new();
    executor
        .step(host.take_outbound(), &mut sent)
        .expect("the host's frames decode");
    assert!(sent.is_empty(), "it answers before it did");
    executor
        .enter(|| runtime.step(wire.take_inbox(), &wire))
        .expect("the app steps");
    assert!(!editor_host.holds_view_state());
    executor
        .step(Vec::new(), &mut sent)
        .expect("the host's frames decode");

    let mut heard = Vec::new();
    for frame in sent {
        host.receive(&frame, &mut heard)
            .expect("the app's frames decode");
    }
    assert!(
        heard.iter().any(|heard| matches!(heard, Heard::PutAway)),
        "{heard:?}"
    );
}
