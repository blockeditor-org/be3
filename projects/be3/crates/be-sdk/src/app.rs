use std::any::Any;
use std::time::Duration;

use be_lib_geometry::{Pos2, Rect, Vec2};
#[cfg(target_arch = "wasm32")]
use be_sdk_api::SurfaceRect;
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, EffectSlab, FrameChrome, FrameSpec, Insets, TimedInput, View,
    ViewEffects, ViewId, ViewRef, WindowRequests,
};
use uuid::Uuid;

use crate::toolkit::Toolkit;
use crate::{Artifact, Creation, Editor, ExportRequest, Module, OpenPicker, OpenRename};

/// An editor of an app, or its host component: what the app's entry point names for each its
/// manifest declares.
pub trait App: 'static {
    /// Opens an editor. What it returns is kept until the editor closes.
    fn open(opening: Opening) -> Box<dyn Any>;

    /// What draws the app's views, those of all its editors. Made once, as the first of them is
    /// shown, so every `App` of one app makes the same.
    fn views(module: &Module) -> Box<dyn ViewHandler>;
}

/// What an editor opens as (`opening-kind`).
pub enum Opening {
    Editor(Editor),
    /// The host component of the editor's block (projects/be3/guides/apps/host_services.md, "Host
    /// components"): never shown.
    Host(Editor),
    /// A Join member of the editor's block (projects/be3/guides/blocks/hosted.md, "Hosting"): given no
    /// content, only the block's host channel (`Editor::on_channel`, `Editor::tell_host`).
    Join(Editor),
    /// The dialog a block is made with.
    Creation(Creation),
    /// An artifact to keep made: never shown.
    Artifact(Artifact),
    /// The dialog of an artifact's settings, which makes nothing.
    ArtifactSettings(Artifact),
    /// The Export dialog of the editor's block, which it closes with a dialog answer.
    Export(Editor, ExportRequest),
    /// A picker of blocks.
    Picker(Editor, OpenPicker),
    /// A dialog that renames a block, which is not the editor's own.
    Rename(Editor, OpenRename),
}

impl Opening {
    /// The editor it opens, which for a dialog of a block to come has none, and for an artifact is
    /// its source's.
    pub fn editor(&self) -> Editor {
        match self {
            Self::Editor(editor)
            | Self::Host(editor)
            | Self::Join(editor)
            | Self::Export(editor, _)
            | Self::Picker(editor, _)
            | Self::Rename(editor, _) => *editor,
            Self::Creation(creation) => creation.editor(),
            Self::Artifact(artifact) | Self::ArtifactSettings(artifact) => artifact.editor(),
        }
    }
}

pub trait ViewHandler: Any {
    fn input(&mut self, region: &ShownView, event: &TimedInput, over: Option<(ViewRef, Pos2)>);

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

#[derive(Clone)]
pub struct ShownView {
    pub editor: Editor,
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
    /// The effects the host draws under it and what it anchors (`screen-request.effects`).
    pub effects: ViewEffects,
}

impl ShownView {
    pub fn id(&self) -> ViewRef {
        ViewRef {
            instance: Toolkit::of(self.editor)
                .instance()
                .expect("a shown editor has one"),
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
    pub claims: Vec<be_sdk_api::PressClaim>,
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
    /// It lacks something for good (`presented-frame.failed`).
    pub failed: bool,
    /// It has nothing to picture (`presented-frame.empty`).
    pub empty: bool,
    /// The slabs of effects the host draws under it, in the points of what is drawn of it
    /// (`presented-frame.effects`). One whose slabs changed has `changed`.
    pub effects: Vec<EffectSlab>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchored {
    pub view: ViewId,
    pub placement: AnchoredPlacement,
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
