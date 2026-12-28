use be_sdk_api::{
    EditorInstanceId, HelloAccepted, OpenBlock, Opening, OpeningKind, ParentView, ScreenId,
    ScreenRequest, SurfaceFormat, SurfaceSpec, TimedInput, Vec2, ViewId, ViewPlacement, ViewRef,
    ViewportMetrics,
};
use uuid::Uuid;

use crate::editor_session::EditorSession;
use crate::screens::Screens;
use crate::wasm::Surfaces;
use crate::wire::Delivery;
use crate::{EditorHost, Frame, Instance, ShownView, ViewHandler, Waker};

const INSTANCE: EditorInstanceId = EditorInstanceId(1);

struct Unpainted(EditorHost);

impl Instance for Unpainted {
    fn connect(&mut self, _block_id: Uuid) {}

    fn open_view(&mut self, _view: be_sdk_api::View) {
        if !self.0.handles_views() {
            self.0.handle_views(Box::new(UnpaintedViews));
        }
    }
}

struct UnpaintedViews;

thread_local! {
    static UNRENDERED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl ViewHandler for UnpaintedViews {
    fn input(&mut self, _region: &ShownView, _event: &TimedInput, _over: Option<ViewRef>) {}

    fn frame(&mut self, regions: &[ShownView]) -> Vec<Frame> {
        regions
            .iter()
            .map(|region| Frame {
                changed: true,
                painted: vec![region.rect],
                ..Frame::default()
            })
            .collect()
    }

    fn paint(
        &mut self,
        _region: ViewRef,
        _target: &crate::PaintTarget<'_>,
    ) -> Option<Vec<be_sdk_api::SurfaceRect>> {
        panic!("a surface the host does not render was painted")
    }

    fn unrendered(&mut self, _region: ViewRef) {
        UNRENDERED.set(UNRENDERED.get() + 1);
    }
}

#[test]
fn a_surface_the_host_does_not_render_runs_its_frames_without_a_gpu() {
    let spec = SurfaceSpec {
        format: SurfaceFormat::Rgba8Unorm,
        render: false,
    };
    let mut screens = Screens::new(Vec::new(), Waker::default());
    screens.deliver(Delivery::Accepted(HelloAccepted {
        host_name: "test host".into(),
        surface: Some(spec),
        preferences: be_sdk_api::Preferences::default(),
    }));
    let host = EditorHost::new(Waker::default());
    screens.adopt(
        INSTANCE,
        EditorSession::adopt(INSTANCE, Box::new(Unpainted(host.clone())), host),
    );
    for delivery in [
        Delivery::Open(Opening {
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
        }),
        Delivery::Screens(vec![ScreenRequest {
            screen: ScreenId(1),
            instance: INSTANCE,
            view: ViewId::MAIN,
            placement: ViewPlacement::Parent(ParentView::Main),
            frame: None,
            metrics: ViewportMetrics {
                logical: Vec2 { x: 100.0, y: 80.0 },
                visible: be_sdk_api::Pos2::ZERO,
                pixel_width: 100,
                pixel_height: 80,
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
        }]),
        Delivery::Configure(1),
    ] {
        screens.deliver(delivery);
    }

    let mut surfaces = Surfaces::new(spec).expect("surfaces need no gpu when not rendered");
    surfaces.place(screens.layout().clone());
    let (commit, ran) = surfaces
        .lay_out(&mut screens)
        .expect("the app lays out one frame");
    assert_eq!(commit.reports.len(), 1, "the editor's frame ran");
    let presented = surfaces
        .paint(&mut screens, commit.serial, ran)
        .expect("the frame runs");
    assert_eq!(
        presented.serial, commit.serial,
        "the present names the layout it painted"
    );
    let presented = presented
        .presented
        .expect("an unrendered frame is still presented, so the host knows what it shows");
    assert_eq!(
        presented
            .painted
            .iter()
            .map(|placement| placement.screen)
            .collect::<Vec<_>>(),
        [ScreenId(1)],
        "the present names the screen it painted"
    );
    assert_eq!(
        UNRENDERED.get(),
        1,
        "the view hears that what it had to paint is done with, and presents it no more"
    );
}
