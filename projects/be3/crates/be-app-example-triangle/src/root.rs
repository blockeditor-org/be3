use be_sdk::wgpu;
use std::any::Any;
use std::collections::HashMap;

use be_sdk::be_block_content::BlockContent;
use be_sdk::{
    App, Frame, Input, Module, Opening, PaintTarget, ShownView, SurfaceRect, TimedInput,
    ViewHandler, ViewRef,
};
use be_type_example_triangle::TriangleContent;

pub struct Triangle;

impl App for Triangle {
    fn open(opening: Opening) -> Box<dyn Any> {
        if let Opening::Creation(creation) = opening {
            creation.on_create(|creation| async move {
                Ok(creation.create(&TriangleContent::default()))
            });
        }
        Box::new(())
    }

    fn views(_module: &Module) -> Box<dyn ViewHandler> {
        Box::new(TriangleViews::default())
    }
}

#[derive(Default)]
pub(crate) struct TriangleViews {
    painted: HashMap<ViewRef, bool>,
    /// What of each view's edges its placer draws over, in pixels, which the triangle keeps clear of.
    insets: HashMap<ViewRef, [u32; 4]>,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// The tree each view described to its host (`ShownView::describe`), which later frames
    /// describe nothing new of.
    described: HashMap<ViewRef, u64>,
    /// An update to its tree that is not one, which a view describes on its next frame once a
    /// digit key asked for it: what a host's tests check a host refuses, stopping the app.
    broken: HashMap<ViewRef, Broken>,
    /// The views that draw every frame, since a press of A: what a
    /// host's tests check it asks a hidden tab's editor for no frame with.
    animated: std::collections::HashSet<ViewRef>,
}

/// An update to the triangle's tree that AccessKit would reject, which keys 1 to 4 ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Broken {
    /// 1: its window lists the triangle twice.
    DuplicateChild,
    /// 2: it adds a text run without the text it runs over.
    TextRun,
    /// 3: the triangle and a node under it are each other's child.
    Cycle,
    /// 4: it focuses a node it never defines.
    Focus,
}

impl Broken {
    fn of(key: be_sdk::Key) -> Option<Self> {
        match key {
            be_sdk::Key::One => Some(Self::DuplicateChild),
            be_sdk::Key::Two => Some(Self::TextRun),
            be_sdk::Key::Three => Some(Self::Cycle),
            be_sdk::Key::Four => Some(Self::Focus),
            _ => None,
        }
    }
}

const WINDOW: be_sdk::accesskit::NodeId = be_sdk::accesskit::NodeId(1);
const TRIANGLE: be_sdk::accesskit::NodeId = be_sdk::accesskit::NodeId(2);
const UNDER: be_sdk::accesskit::NodeId = be_sdk::accesskit::NodeId(3);

/// The triangle's tree: its window, and the triangle in it, `size` points large.
fn tree(size: be_sdk::Vec2) -> be_sdk::accesskit::TreeUpdate {
    use be_sdk::accesskit::{Node, Rect, Role, Tree, TreeId, TreeUpdate};
    let bounds = Rect::new(0.0, 0.0, size.x.into(), size.y.into());
    let mut window = Node::new(Role::Window);
    window.set_bounds(bounds);
    window.set_children(vec![TRIANGLE]);
    let mut triangle = Node::new(Role::Image);
    triangle.set_label("Triangle");
    triangle.set_bounds(bounds);
    TreeUpdate {
        nodes: vec![(WINDOW, window), (TRIANGLE, triangle)],
        tree: Some(Tree::new(WINDOW)),
        tree_id: TreeId::ROOT,
        focus: WINDOW,
    }
}

/// An update to `tree` that is not one, as `broken` says.
fn broken(broken: Broken) -> be_sdk::accesskit::TreeUpdate {
    use be_sdk::accesskit::{Node, NodeId, Role, TreeId, TreeUpdate};
    let parent = |role, children: Vec<NodeId>| {
        let mut node = Node::new(role);
        node.set_children(children);
        node
    };
    let (nodes, focus) = match broken {
        Broken::DuplicateChild => (
            vec![(WINDOW, parent(Role::Window, vec![TRIANGLE, TRIANGLE]))],
            WINDOW,
        ),
        Broken::TextRun => (
            vec![
                (WINDOW, parent(Role::Window, vec![TRIANGLE, UNDER])),
                (UNDER, Node::new(Role::TextRun)),
            ],
            WINDOW,
        ),
        Broken::Cycle => (
            vec![
                (WINDOW, parent(Role::Window, vec![])),
                (TRIANGLE, parent(Role::Image, vec![UNDER])),
                (UNDER, parent(Role::Group, vec![TRIANGLE])),
            ],
            WINDOW,
        ),
        Broken::Focus => (Vec::new(), NodeId(9)),
    };
    TreeUpdate {
        nodes,
        tree: None,
        tree_id: TreeId::ROOT,
        focus,
    }
}

impl ViewHandler for TriangleViews {
    fn input(
        &mut self,
        region: &ShownView,
        event: &TimedInput,
        _over: Option<(ViewRef, be_sdk::Pos2)>,
    ) {
        match &event.input {
            Input::Key(stroke) if stroke.pressed => {
                if stroke.key == Some(be_sdk::Key::P) {
                    region.editor.request_paste();
                }
                // What the block holds, as a page over it: any app asks for one like this.
                if stroke.key == Some(be_sdk::Key::O) {
                    let block = region.editor.block_id();
                    region.editor.open(be_sdk::OpenRequest {
                        editor: Some(be_sdk::be_block::FILES_EDITOR),
                        page: Some(be_sdk::PagePlace::Over),
                        keyboard: true,
                        ..be_sdk::OpenRequest::of(block, TriangleContent::CONTENT_TYPE)
                    });
                }
                if stroke.key == Some(be_sdk::Key::A) {
                    self.animated.insert(region.id());
                }
                if let Some(broken) = stroke.key.and_then(Broken::of) {
                    self.broken.insert(region.id(), broken);
                }
            }
            // Asked once the keyboard went elsewhere, which its host refuses: the clipboard is
            // read only for the editor that has the keyboard. A host test sees it read for P and
            // not for this.
            Input::Focus(false) => region.editor.request_paste(),
            _ => {}
        }
    }

    fn frame(&mut self, regions: &[ShownView]) -> Vec<Frame> {
        self.painted
            .retain(|id, _| regions.iter().any(|region| region.id() == *id));
        self.insets
            .retain(|id, _| regions.iter().any(|region| region.id() == *id));
        self.described
            .retain(|id, _| regions.iter().any(|region| region.id() == *id));
        regions
            .iter()
            .map(|region| {
                let animating = self.animated.contains(&region.id());
                let edges = region.insets;
                let edges = [edges.left, edges.top, edges.right, edges.bottom];
                let insets = edges.map(|edge| (edge * region.raster).ceil() as u32);
                if self.insets.insert(region.id(), insets) != Some(insets) {
                    self.painted.remove(&region.id());
                }
                let mut frame = Frame {
                    repaint_after: animating.then_some(std::time::Duration::ZERO),
                    animating,
                    changed: animating
                        || !self.painted.get(&region.id()).copied().unwrap_or_default(),
                    painted: vec![region.rect],
                    description: self.describe(region),
                    ..Frame::default()
                };
                // It takes a paste as plain text, which is what a paste asked for it reads.
                frame.window.pastes = vec![be_sdk::clipboard::formats::TEXT.to_owned()];
                frame
            })
            .collect()
    }

    fn paint(&mut self, region: ViewRef, target: &PaintTarget<'_>) -> Option<Vec<SurfaceRect>> {
        self.paint_triangle(region, target)
    }
}

impl TriangleViews {
    /// What a view describes of its tree this frame: all of it when its host holds none of it
    /// (`ShownView::describe`), then nothing, unless a key asked for an update that is not a tree.
    fn describe(&mut self, region: &ShownView) -> Option<be_sdk::Description> {
        let held = region.describe?;
        let tree = match self.broken.remove(&region.id()) {
            Some(kind) => broken(kind),
            None if self.described.insert(region.id(), held) == Some(held) => return None,
            None => tree(region.rect.size()),
        };
        Some(be_sdk::Description {
            tree,
            kept: Vec::new(),
        })
    }

    fn paint_triangle(
        &mut self,
        region: ViewRef,
        target: &PaintTarget<'_>,
    ) -> Option<Vec<SurfaceRect>> {
        let [left, top, right, bottom] = self.insets.get(&region).copied().unwrap_or_default();
        let width = target.width.saturating_sub(left + right);
        let height = target.height.saturating_sub(top + bottom);
        let side = width.min(height);
        if side == 0 {
            return None;
        }
        let pipeline = match &self.pipeline {
            Some((format, pipeline)) if *format == target.format => pipeline,
            _ => {
                let pipeline = pipeline(target.device, target.format);
                &self.pipeline.insert((target.format, pipeline)).1
            }
        };
        let view = target
            .buffer
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = target
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("triangle"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(
                (left + (width - side) / 2) as f32,
                (top + (height - side) / 2) as f32,
                side as f32,
                side as f32,
                0.0,
                1.0,
            );
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
        target.queue.submit([encoder.finish()]);
        self.painted.insert(region, true);
        Some(target.whole())
    }
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("triangle.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("triangle"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("corner"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fill"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
