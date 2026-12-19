use be_sdk::wgpu;
use std::collections::HashMap;

use be_sdk::{
    App, BlockParent, EditorHost, Frame, Input, Instance, PaintTarget, ShownView, SurfaceRect,
    TimedInput, View, ViewHandler, ViewRef,
};
use be_type_example_triangle::TriangleContent;
use uuid::Uuid;

pub struct TriangleApp;

impl App for TriangleApp {
    fn open(host: EditorHost) -> Box<dyn Instance> {
        Box::new(Triangle::new(host))
    }
}

pub(crate) struct Triangle {
    host: EditorHost,
}

impl Triangle {
    pub(crate) fn new(host: EditorHost) -> Self {
        Self { host }
    }
}

#[derive(Default)]
pub(crate) struct TriangleViews {
    painted: HashMap<ViewRef, bool>,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// What input each view heard, which tints its background (`Heard::tint`), so a host's
    /// test sees its input reach the triangle.
    heard: HashMap<ViewRef, Heard>,
    /// Its host, which a view asks to paste on P, and again once it loses the keyboard, and
    /// copies back what a paste brings it: a root's tests see the first ask read for it, the
    /// second refused, and whether a paste reached it (be-wasm-root-host's).
    host: EditorHost,
    /// The views it described to its host since they were asked to describe themselves, which
    /// later frames describe nothing new of.
    described: HashMap<ViewRef, u64>,
    /// An update to its tree that is not one, which a view describes on its next frame once a
    /// digit key asked for it: what a host's tests check a host refuses, stopping the app.
    broken: HashMap<ViewRef, Broken>,
    /// The views whose windows take the clipboard's keys themselves, as a terminal's does, once
    /// K asked for it, and whether the frame saying so has been framed yet. Such a view asks its
    /// host for a paste once its window says so, and again for each paste it hears: a root's
    /// test reads those asks (be-wasm-root-web-testing's) to see whether a paste reached a window
    /// that hears Ctrl+V alone.
    clipboard_keys: HashMap<ViewRef, bool>,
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

/// What input a view heard: a key, a pointer's press, a touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Heard {
    pub(crate) key: bool,
    pub(crate) press: bool,
    pub(crate) touch: bool,
}

impl Heard {
    /// The background a view that heard this is cleared to: red for a key, green for a press,
    /// blue for a touch, added together; none, leaving it clear, for a view that heard none.
    pub(crate) fn tint(self) -> Option<wgpu::Color> {
        let channel = |heard: bool| if heard { 0.8 } else { 0.0 };
        (self != Self::default()).then(|| wgpu::Color {
            r: channel(self.key),
            g: channel(self.press),
            b: channel(self.touch),
            a: 1.0,
        })
    }
}

impl Instance for Triangle {
    fn connect(&mut self, _block_id: Uuid) {}

    fn create_block(&mut self) -> Result<Uuid, String> {
        Ok(self
            .host
            .graph()
            .create(&TriangleContent::default(), BlockParent::Detached))
    }

    fn open_view(&mut self, _view: View) {
        if !self.host.handles_views() {
            self.host.handle_views(Box::new(TriangleViews {
                host: self.host.clone(),
                ..TriangleViews::default()
            }));
        }
    }
}

impl ViewHandler for TriangleViews {
    fn input(&mut self, region: &ShownView, event: &TimedInput, _over: Option<ViewRef>) {
        let heard = self.heard.entry(region.id()).or_default();
        let before = *heard;
        match &event.input {
            Input::Key(stroke) => {
                heard.key = true;
                if stroke.pressed && stroke.key == Some(be_sdk::Key::P) {
                    self.host.request_paste();
                }
                if let Some(broken) = stroke.key.filter(|_| stroke.pressed).and_then(Broken::of) {
                    self.broken.insert(region.id(), broken);
                }
                // K: its window takes the clipboard's keys from its next frame on.
                if stroke.pressed && stroke.key == Some(be_sdk::Key::K) {
                    self.clipboard_keys.entry(region.id()).or_insert(false);
                }
            }
            Input::PointerButton { pressed: true, .. } => heard.press = true,
            Input::Touch { .. } => heard.touch = true,
            // Asked once the keyboard went elsewhere, which its host refuses: the clipboard is
            // read only for the editor that has the keyboard.
            Input::Focus(false) => self.host.request_paste(),
            Input::Paste(item) => {
                if self.clipboard_keys.contains_key(&region.id()) {
                    self.host.request_paste();
                }
                self.host.copy(
                    vec![be_sdk::OfferedClipItem {
                        format: item.format.clone(),
                        body: Some(item.clone().into_body()),
                    }],
                    std::rc::Rc::new(|_, answer| answer(None)),
                );
            }
            _ => {}
        }
        if *heard != before {
            self.painted.insert(region.id(), false);
        }
    }

    fn frame(&mut self, regions: &[ShownView]) -> Vec<Frame> {
        self.painted
            .retain(|id, _| regions.iter().any(|region| region.id() == *id));
        self.heard
            .retain(|id, _| regions.iter().any(|region| region.id() == *id));
        self.described
            .retain(|id, _| regions.iter().any(|region| region.id() == *id));
        self.clipboard_keys
            .retain(|id, _| regions.iter().any(|region| region.id() == *id));
        regions
            .iter()
            .map(|region| {
                let mut frame = Frame {
                    changed: !self.painted.get(&region.id()).copied().unwrap_or_default(),
                    painted: vec![region.rect],
                    description: self.describe(region),
                    ..Frame::default()
                };
                // It takes a paste as plain text, which is what a paste asked for it reads.
                frame.window.pastes = vec![be_sdk::clipboard::formats::TEXT.to_owned()];
                if let Some(framed) = self.clipboard_keys.get_mut(&region.id()) {
                    frame.window.clipboard_keys = true;
                    // Its window says so from this frame on: it tells its host's test once.
                    if !std::mem::replace(framed, true) {
                        self.host.request_paste();
                    }
                }
                frame
            })
            .collect()
    }

    fn paint(&mut self, region: ViewRef, target: &PaintTarget<'_>) -> Vec<SurfaceRect> {
        self.paint_triangle(region, target)
    }
}

impl TriangleViews {
    /// What a view describes of its tree this frame while its host asks (`ShownView::describe`):
    /// all of it once asked anew, then nothing, unless a key asked for an update that is not a
    /// tree.
    fn describe(&mut self, region: &ShownView) -> Option<be_sdk::Description> {
        let Some(asked) = region.describe else {
            self.described.remove(&region.id());
            return None;
        };
        let tree = match self.broken.remove(&region.id()) {
            Some(kind) => Some(broken(kind)),
            None => (self.described.insert(region.id(), asked) != Some(asked))
                .then(|| tree(region.rect.size())),
        };
        Some(be_sdk::Description {
            tree,
            ..be_sdk::Description::default()
        })
    }

    fn paint_triangle(&mut self, region: ViewRef, target: &PaintTarget<'_>) -> Vec<SurfaceRect> {
        let (width, height) = (target.width, target.height);
        let side = width.min(height);
        if side == 0 {
            return Vec::new();
        }
        let pipeline = match &self.pipeline {
            Some((format, pipeline)) if *format == target.format => pipeline,
            _ => {
                let pipeline = pipeline(target.device, target.format);
                &self.pipeline.insert((target.format, pipeline)).1
            }
        };
        let mut encoder = target
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("triangle"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: match self.heard.get(&region).and_then(|heard| heard.tint()) {
                            Some(tint) => wgpu::LoadOp::Clear(tint),
                            None => wgpu::LoadOp::Load,
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(
                ((width - side) / 2) as f32,
                ((height - side) / 2) as f32,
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
        target.whole()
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
