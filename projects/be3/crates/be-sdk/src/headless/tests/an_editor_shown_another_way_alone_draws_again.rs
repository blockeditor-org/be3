use std::cell::Cell;
use std::rc::Rc;

use be_sdk_api::{
    EditorInstanceId, HelloAccepted, OpenBlock, Opening, OpeningKind, ParentView, ScreenId,
    ScreenRequest, SurfaceFormat, SurfaceSpec, TimedInput, Vec2, ViewId, ViewPlacement, ViewRef,
    ViewportMetrics,
};
use uuid::Uuid;

use crate::headless::HeadlessApp;
use crate::host::Host;
use crate::{Frame, ShownView, ViewHandler, Waker};

const CANVAS: EditorInstanceId = EditorInstanceId(1);
const OTHER: EditorInstanceId = EditorInstanceId(2);

/// The views of an editor that counts the frames it draws.
struct CountedViews(Rc<Cell<u32>>);

impl ViewHandler for CountedViews {
    fn input(
        &mut self,
        _region: &ShownView,
        _event: &TimedInput,
        _over: Option<(ViewRef, be_lib_geometry::Pos2)>,
    ) {
    }

    fn frame(&mut self, regions: &[ShownView]) -> Vec<Frame> {
        self.0.set(self.0.get() + 1);
        regions
            .iter()
            .map(|region| Frame {
                painted: vec![region.rect],
                ..Frame::default()
            })
            .collect()
    }

    #[cfg(target_arch = "wasm32")]
    fn paint(
        &mut self,
        _region: ViewRef,
        target: &crate::PaintTarget<'_>,
    ) -> Option<Vec<be_sdk_api::SurfaceRect>> {
        Some(target.whole())
    }
}

fn opening(instance: EditorInstanceId) -> Opening {
    Opening {
        instance,
        editor: Uuid::from_bytes([6; 16]),
        account_id: Uuid::from_bytes([3; 16]),
        organization_id: Uuid::from_bytes([4; 16]),
        client_id: Uuid::from_bytes([5; 16]),
        settings: Vec::new(),
        offers_share: true,
        context: be_sdk_api::EditorContext {
            editable: true,
            ..Default::default()
        },
        kind: OpeningKind::Block(OpenBlock {
            block_id: Uuid::from_bytes([instance.0 as u8; 16]),
            block_type: Uuid::from_bytes([2; 16]),
            view_block: None,
            page_origin: String::new(),
            host_palette: false,
        }),
    }
}

fn request(instance: EditorInstanceId, presenting: bool) -> ScreenRequest {
    ScreenRequest {
        screen: ScreenId(instance.0),
        instance,
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: None,
        metrics: ViewportMetrics {
            logical: Vec2 { x: 100.0, y: 100.0 },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: 100,
            pixel_height: 100,
            scale_factor: 1.0,
            raster: 1.0,
        },
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: be_sdk_api::EditorShown {
            presenting,
            ..be_sdk_api::EditorShown::default()
        },
        insets: Default::default(),
        effects: Default::default(),
    }
}

/// Adopts `instance` in `app`, counting its frames in `drawn`, and opens it.
fn open(app: &mut HeadlessApp, instance: EditorInstanceId, drawn: &Rc<Cell<u32>>) {
    let drawn = Rc::clone(drawn);
    app.adopt(
        instance,
        Host::new(Waker::default()),
        Box::new(|_| Box::new(())),
        Box::new(move |_| Box::new(CountedViews(Rc::clone(&drawn)))),
    );
    app.open(opening(instance)).unwrap();
}

/// A changed way of showing an editor asks again for the same screens (`screen-request.shown`):
/// only the editor shown otherwise draws again.
#[test]
fn an_editor_shown_another_way_alone_draws_again() {
    let mut app = HeadlessApp::new("counted", "Counted", "1");
    app.accept(HelloAccepted {
        host_name: "test host".into(),
        surface: Some(SurfaceSpec {
            format: SurfaceFormat::Rgba8Unorm,
            render: true,
        }),
        surroundings: be_sdk_api::Surroundings::default(),
    })
    .unwrap();
    let (canvas, other) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    open(&mut app, CANVAS, &canvas);
    open(&mut app, OTHER, &other);
    app.screens(vec![request(CANVAS, false), request(OTHER, false)])
        .unwrap();
    app.draw();
    app.outbound();
    let (canvas_before, other_before) = (canvas.get(), other.get());

    app.screens(vec![request(CANVAS, true), request(OTHER, false)])
        .unwrap();
    app.draw();
    app.outbound();
    assert_eq!(
        canvas.get(),
        canvas_before + 1,
        "the editor now presented draws again"
    );
    assert_eq!(other.get(), other_before, "and the other does not");
}
