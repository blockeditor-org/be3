use std::cell::Cell;
use std::rc::Rc;

use be_lib_geometry::{Rect, pos2, vec2};
use be_sdk_api::{
    EditorInstanceId, HelloAccepted, OpenBlock, Opening, OpeningKind, ParentView, ScreenId,
    ScreenRequest, SurfaceFormat, SurfaceSpec, TimedInput, Vec2, ViewFrame, ViewId, ViewPlacement,
    ViewRef, ViewportMetrics,
};
use uuid::Uuid;

use crate::headless::HeadlessApp;
use crate::{EditorHost, Frame, Instance, ShownView, ViewHandler, Waker};

const CANVAS: EditorInstanceId = EditorInstanceId(1);
const OTHER: EditorInstanceId = EditorInstanceId(2);

/// An editor that counts the frames it draws.
struct Counted(EditorHost, Rc<Cell<u32>>);

impl Instance for Counted {
    fn connect(&mut self, _block_id: Uuid) {}

    fn open_view(&mut self, _view: be_sdk_api::View) {
        if !self.0.handles_views() {
            self.0
                .handle_views(Box::new(CountedViews(Rc::clone(&self.1))));
        }
    }
}

struct CountedViews(Rc<Cell<u32>>);

impl ViewHandler for CountedViews {
    fn input(&mut self, _region: &ShownView, _event: &TimedInput, _over: Option<ViewRef>) {}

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

fn request(instance: EditorInstanceId, view_frame: Option<ViewFrame>) -> ScreenRequest {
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
            view_frame,
            ..be_sdk_api::EditorShown::default()
        },
        insets: Default::default(),
    }
}

fn panned(x: f32) -> Option<ViewFrame> {
    Some(ViewFrame {
        view: Rect::from_min_size(pos2(x, 0.0), vec2(100.0, 100.0)),
        scale: 1.0,
    })
}

/// Adopts `instance` in `app`, counting its frames in `drawn`, and opens it.
fn open(app: &mut HeadlessApp, instance: EditorInstanceId, drawn: &Rc<Cell<u32>>) {
    let host = EditorHost::new(Waker::default());
    app.adopt(
        instance,
        Box::new(Counted(host.clone(), Rc::clone(drawn))),
        host,
    );
    app.open(opening(instance)).unwrap();
}

/// A camera's move asks again for the same screens with another view
/// (`editor-shown.view-frame`): only the editor whose view moved is drawn again, none keeps
/// the last view, and an editor opened again is handed its view anew.
#[test]
fn a_moved_view_draws_only_its_editor_again() {
    let mut app = HeadlessApp::new("counted", "Counted", "1");
    app.accept(HelloAccepted {
        host_name: "test host".into(),
        surface: Some(SurfaceSpec {
            format: SurfaceFormat::Rgba8Unorm,
            render: true,
        }),
        preferences: be_sdk_api::Preferences::default(),
    })
    .unwrap();
    let (canvas, other) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    open(&mut app, CANVAS, &canvas);
    open(&mut app, OTHER, &other);
    app.screens(vec![request(CANVAS, panned(0.0)), request(OTHER, None)])
        .unwrap();
    app.draw();
    app.outbound();
    let view = |app: &HeadlessApp| app.host(CANVAS).and_then(|host| host.view());
    assert_eq!(
        view(&app),
        Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)))
    );
    let (canvas_before, other_before) = (canvas.get(), other.get());

    app.screens(vec![request(CANVAS, panned(40.0)), request(OTHER, None)])
        .unwrap();
    app.draw();
    app.outbound();
    assert_eq!(
        canvas.get(),
        canvas_before + 1,
        "the editor whose view moved draws again"
    );
    assert_eq!(other.get(), other_before, "and the other does not");
    assert_eq!(
        view(&app),
        Some(Rect::from_min_size(pos2(40.0, 0.0), vec2(100.0, 100.0)))
    );

    app.screens(vec![request(CANVAS, None), request(OTHER, None)])
        .unwrap();
    assert_eq!(
        view(&app),
        Some(Rect::from_min_size(pos2(40.0, 0.0), vec2(100.0, 100.0))),
        "none keeps the last view"
    );

    app.close(CANVAS).unwrap();
    open(&mut app, CANVAS, &canvas);
    app.screens(vec![request(CANVAS, panned(40.0)), request(OTHER, None)])
        .unwrap();
    assert_eq!(
        view(&app),
        Some(Rect::from_min_size(pos2(40.0, 0.0), vec2(100.0, 100.0))),
        "opened again, it is handed its view anew, though it is the one it had"
    );
}
