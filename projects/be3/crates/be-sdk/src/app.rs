use std::time::Duration;

use be_lib_geometry::{Pos2, Rect, Vec2};
#[cfg(target_arch = "wasm32")]
use be_sdk_api::SurfaceRect;
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, EditorInstanceId, FrameChrome, FrameSpec, Insets, TimedInput,
    View, ViewId, ViewRef, WindowRequests,
};
use uuid::Uuid;

use crate::{Artifact, EditorHost, ExportDialogRequest};

pub trait App: 'static {
    fn open(host: EditorHost) -> Box<dyn Instance>;
}

pub trait Instance: std::any::Any {
    fn connect(&mut self, block_id: Uuid);

    /// Opens as a host component on `block_id` (projects/be3/guides/apps/host_services.md, "Host
    /// components"): connected as `connect` does, but never shown, so whatever it runs it runs
    /// here.
    fn connect_host(&mut self, block_id: Uuid) {
        self.connect(block_id);
    }

    /// Opens on `block_id` as a Join member (`opening-kind.join`; projects/be3/guides/blocks/hosted.md,
    /// "Hosting"): connected as `connect` does, but given no content, only the block's host
    /// channel (`EditorHost::joined`, `EditorHost::take_channel_events`).
    fn connect_join(&mut self, block_id: Uuid) {
        self.connect(block_id);
    }

    /// Runs for a host component or an artifact instance each time it is woken, in place of
    /// the frame it is never given: it takes in what changed (its content first) as
    /// `begin_frame` does for an editor.
    fn pass(&mut self) {}

    fn connect_creation(&mut self, _template: String) {}

    fn create_block(&mut self) -> Result<Uuid, String> {
        Err("this editor does not create blocks".into())
    }

    /// Opens to keep an artifact block made (`opening-kind.artifact`) from `data`, its settings as
    /// stored.
    fn connect_artifact(&mut self, _artifact: Artifact, _data: &[u8]) {}

    /// Opens as the dialog of an artifact's settings (`opening-kind.artifact-settings`), which
    /// makes nothing.
    fn connect_artifact_settings(&mut self, _artifact: Artifact) {}

    /// Opens as the Export dialog of another block (`opening-kind.export`), which the instance
    /// draws and closes with a dialog answer once the export is done or cancelled.
    fn connect_export(&mut self, _export: ExportDialogRequest) {}

    fn describe_artifact(&mut self, _data: &[u8]) -> Result<String, String> {
        Err("this editor does not generate artifacts".into())
    }

    fn regenerate_artifact(&mut self, _data: &[u8]) {}

    fn poll_artifact(&mut self) -> Option<Result<(), String>> {
        None
    }

    /// Why the artifact could not be made again as its source last changed, or none once it
    /// was, whether or not the host asked for it.
    fn artifact_failure(&mut self) -> Option<String> {
        None
    }

    fn intrinsic_size(&mut self) -> Option<Vec2> {
        None
    }

    fn resized(&mut self, _size: Vec2) {}

    fn presence_visible(&mut self, _visible: bool) {}

    fn open_view(&mut self, _view: View) {}
}

pub trait ViewHandler: std::any::Any {
    fn input(&mut self, region: &ShownView, event: &TimedInput, over: Option<ViewRef>);

    fn dismiss_anchored(&mut self, _region: &ShownView, _views: &[ViewId]) {}

    fn run_action(&mut self, _region: &ShownView, _id: &str) {}

    fn node_action(&mut self, _region: &ShownView, _request: be_sdk_api::accesskit::ActionRequest) {
    }

    fn frame(&mut self, regions: &[ShownView]) -> Vec<Frame>;

    fn laid_out(&mut self, _views: &[ViewRef]) {}

    fn frame_opened(&mut self, regions: &[ShownView]) -> Vec<Frame> {
        regions.iter().map(|_| Frame::default()).collect()
    }

    fn painting(&mut self, _region: ViewRef) -> Option<beui_paint_format::Painting> {
        None
    }

    fn overflows(&mut self, _region: ViewRef) -> Vec<String> {
        Vec::new()
    }

    /// Paints the view on `target`, and answers what of it changed, nothing or not. None if it
    /// painted nothing at all, not what the target lacks either: the view then shows nothing.
    #[cfg(target_arch = "wasm32")]
    fn paint(&mut self, region: ViewRef, target: &PaintTarget<'_>) -> Option<Vec<SurfaceRect>>;

    /// The view was presented to a host that renders nothing (`SurfaceSpec::render` false), in place
    /// of a `paint`.
    #[cfg(target_arch = "wasm32")]
    fn unrendered(&mut self, _region: ViewRef) {}
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownView {
    pub instance: EditorInstanceId,
    pub view: View,
    pub block: Option<Uuid>,
    pub rect: Rect,
    pub visible: Vec2,
    pub scale_factor: f32,
    pub raster: f32,
    pub pixels: [u32; 2],
    pub spec: FrameSpec,
    /// The number of the accessibility tree the host holds of the view, whose changes the view
    /// describes each frame: another number is another tree (its screen changed), which it
    /// describes whole. None for a view the host takes no tree of.
    pub describe: Option<u64>,
    /// Nothing shows its editor (`editor-shown.hidden`).
    pub hidden: bool,
    pub windows: bool,
    pub fit: bool,
    pub docked: bool,
    /// The host draws over it: the dock it declares is hosted there.
    pub covered: bool,
    pub host_place: Option<String>,
    pub anchor_space: Option<AnchorSpace>,
    pub origin: Option<Pos2>,
    /// What of its edges its placer draws over (`screen-request.insets`).
    pub insets: Insets,
}

impl ShownView {
    pub fn id(&self) -> ViewRef {
        ViewRef {
            instance: self.instance,
            view: self.view.id,
        }
    }

    pub fn chrome_drawn(&self) -> bool {
        self.spec.chrome == FrameChrome::Drawn
    }
}

pub fn fitted_pixels(fitted: be_lib_geometry::Vec2, raster: f32) -> (u32, u32) {
    let raster = match raster.is_finite() && raster > 0.0 {
        true => raster,
        false => 1.0,
    };
    let pixels = |size: f32| ((size * raster).ceil() as u32).max(1);
    (pixels(fitted.x), pixels(fitted.y))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub changed: bool,
    pub repaint_after: Option<Duration>,
    pub animating: bool,
    /// The frame has not yet taken in all the input it was sent
    /// (`present-commit.input-waiting`).
    pub input_waiting: bool,
    pub content: Option<Rect>,
    pub painted: Vec<Rect>,
    pub floating: Vec<Rect>,
    pub floating_painted: Vec<Rect>,
    /// The parts of `floating` that are marks over the view's own children rather than
    /// overlays, and of `floating_painted`, `marks_painted` (`frame-report.marks`).
    pub marks: Vec<Rect>,
    pub marks_painted: Vec<Rect>,
    pub drawing: Vec<Rect>,
    pub claims: Vec<Claim>,
    pub keeps_focus: Vec<Rect>,
    pub window: WindowRequests,
    pub description: Option<be_sdk_api::Description>,
    /// The view's actions when they changed since its last frame, whether or not the host asks
    /// the app to describe (`view-state.actions`).
    pub actions: Option<Vec<be_sdk_api::Action>>,
    pub stopped: Option<be_sdk_api::Stopped>,
    pub asks: Vec<be_sdk_api::WindowRequest>,
    pub anchored: Vec<Anchored>,
    /// What the view dims, one it anchored (`frame-report.scrim`).
    pub scrim: Option<be_sdk_api::Scrim>,
    pub fitted: Option<Vec2>,
    /// The opaque color the view is cleared to; see `FrameReport::backdrop`.
    pub backdrop: Option<be_sdk_api::accessibility::Color>,
    /// What the view shows still waits for something (`presented-frame.loading`).
    pub loading: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchored {
    pub view: ViewId,
    pub placement: AnchoredPlacement,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Claim {
    pub modifiers: be_sdk_api::Modifiers,
    pub rect: Rect,
}

#[cfg(target_arch = "wasm32")]
pub struct PaintTarget<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub format: wgpu::TextureFormat,
    /// The canvas: the size the view is laid out and painted at, at the texture's top left.
    pub width: u32,
    pub height: u32,
    /// The size of `buffer`, which holds the canvas and may be larger: a
    /// renderer whose attachments must match its target renders at this size.
    pub texture: (u32, u32),
    /// The texture to paint, which a painter that paints less than all of it, or nothing, also
    /// brings up to what the surface shows: `behind` is what it lacks, none when it is painted
    /// whole.
    pub buffer: &'a wgpu::Texture,
    pub behind: Option<&'a be_wasm_gpu_guest::Behind>,
}

#[cfg(target_arch = "wasm32")]
impl PaintTarget<'_> {
    pub fn whole(&self) -> Vec<SurfaceRect> {
        vec![SurfaceRect {
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
        }]
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
pub struct SurfaceGpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
}

#[cfg(target_arch = "wasm32")]
pub fn surface_gpu() -> Option<SurfaceGpu> {
    crate::wasm::surface_gpu()
}
