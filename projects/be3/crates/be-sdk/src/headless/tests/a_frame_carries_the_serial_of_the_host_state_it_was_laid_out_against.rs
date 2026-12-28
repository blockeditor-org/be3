use be_sdk_api::{
    EditorInstanceId, HelloAccepted, LayoutCommit, OpenBlock, Opening, OpeningKind, ParentView,
    ScreenId, ScreenRequest, SurfaceFormat, SurfaceSpec, TimedInput, Vec2, ViewId, ViewPlacement,
    ViewRef, ViewportMetrics,
};
use uuid::Uuid;

use crate::headless::HeadlessApp;
use crate::{EditorHost, Frame, Instance, ShownView, ViewHandler, Waker};

const INSTANCE: EditorInstanceId = EditorInstanceId(1);
const SCREEN: ScreenId = ScreenId(1);

struct Still(EditorHost);

impl Instance for Still {
    fn connect(&mut self, _block_id: Uuid) {}

    fn open_view(&mut self, _view: be_sdk_api::View) {
        if !self.0.handles_views() {
            self.0.handle_views(Box::new(StillViews));
        }
    }
}

struct StillViews;

impl ViewHandler for StillViews {
    fn input(&mut self, _region: &ShownView, _event: &TimedInput, _over: Option<ViewRef>) {}

    fn frame(&mut self, regions: &[ShownView]) -> Vec<Frame> {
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

fn configure(app: &mut HeadlessApp, height: f32, serial: u64) {
    app.screens(vec![ScreenRequest {
        screen: SCREEN,
        instance: INSTANCE,
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: None,
        metrics: ViewportMetrics {
            logical: Vec2 {
                x: 100.0,
                y: height,
            },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: 100,
            pixel_height: height as u32,
            scale_factor: 1.0,
            raster: 1.0,
        },
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
    }])
    .unwrap();
    app.configure(serial).unwrap();
}

fn drawn(app: &mut HeadlessApp) -> LayoutCommit {
    app.draw();
    app.outbound().expect("a drawn app commits a frame")
}

#[test]
fn a_frame_carries_the_serial_of_the_host_state_it_was_laid_out_against() {
    let mut app = HeadlessApp::new("still", "Still", "1");
    app.accept(HelloAccepted {
        host_name: "test host".into(),
        surface: Some(SurfaceSpec {
            format: SurfaceFormat::Rgba8Unorm,
            render: true,
        }),
        preferences: be_sdk_api::Preferences::default(),
    })
    .unwrap();
    let host = EditorHost::new(Waker::default());
    app.adopt(INSTANCE, Box::new(Still(host.clone())), host);
    app.open(Opening {
        instance: INSTANCE,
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
            block_id: Uuid::from_bytes([1; 16]),
            block_type: Uuid::from_bytes([2; 16]),
            view_block: None,
            page_origin: String::new(),
            host_palette: false,
        }),
    })
    .unwrap();

    configure(&mut app, 100.0, 3);
    let first = drawn(&mut app);
    assert_eq!(first.serial, 3);
    assert_eq!(first.reports.len(), 1, "the frame carries what it laid out");

    configure(&mut app, 60.0, 4);
    let resized = drawn(&mut app);
    assert_eq!(
        resized.serial, 4,
        "the host stretches the painting and the children by the size it sent at this serial, \
         so a keyboard shrinking the editor reaches it even when no child moved"
    );
    assert_eq!(
        resized
            .sizes
            .iter()
            .map(|size| size.logical.y)
            .collect::<Vec<_>>(),
        [60.0]
    );
}
