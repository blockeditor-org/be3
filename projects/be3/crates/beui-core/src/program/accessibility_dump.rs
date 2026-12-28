use be_lib_stable_hash::{HashMap, HashSet};
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use accesskit::{Affine, Node, NodeId, Rect, Role, TreeUpdate};

use crate::frame_output::FrameOutput;

pub const ACTIONS: [accesskit::Action; 16] = [
    accesskit::Action::Click,
    accesskit::Action::Focus,
    accesskit::Action::Blur,
    accesskit::Action::Expand,
    accesskit::Action::Collapse,
    accesskit::Action::Increment,
    accesskit::Action::Decrement,
    accesskit::Action::SetValue,
    accesskit::Action::ReplaceSelectedText,
    accesskit::Action::ScrollUp,
    accesskit::Action::ScrollDown,
    accesskit::Action::ScrollLeft,
    accesskit::Action::ScrollRight,
    accesskit::Action::ScrollIntoView,
    accesskit::Action::ShowContextMenu,
    accesskit::Action::ShowTooltip,
];

#[derive(Default, Clone)]
pub struct AccessibilityDump {
    held: Rc<Held>,
}

#[derive(Default)]
struct Held {
    tree: RefCell<Nodes>,
    rendered: RefCell<Option<Rc<Rendered>>>,
}

#[derive(Default)]
struct Nodes {
    nodes: HashMap<NodeId, Node>,
    root: Option<NodeId>,
    focus: Option<NodeId>,
    kept: usize,
    described: HashMap<NodeId, Described>,
}

struct Described {
    placed: Placed,
    line: Option<Rc<Line>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Placed {
    transform: Affine,
    clip: Rect,
    depth: usize,
    focused: bool,
}

#[derive(Default)]
pub struct Rendered {
    lines: Vec<Rc<Line>>,
    scale: f32,
    written: OnceCell<String>,
    test_ids: OnceCell<Rc<TestIds>>,
}

impl Rendered {
    pub fn text(&self) -> &str {
        self.written
            .get_or_init(|| beui_types::drive::render(&self.lines))
    }

    pub fn lines(&self) -> &[Rc<Line>] {
        &self.lines
    }

    pub fn test_ids(&self) -> &Rc<TestIds> {
        self.test_ids.get_or_init(|| {
            let mut named: HashMap<String, Vec<TestIdAt>> = HashMap::default();
            for line in &self.lines {
                let Some(bounds) = line.bounds else {
                    continue;
                };
                for test_id in &line.test_ids {
                    named.entry(test_id.clone()).or_default().push(TestIdAt {
                        rect: bounds.scaled(self.scale.recip()),
                        visible: line.visible,
                    });
                }
            }
            Rc::new(TestIds { named })
        })
    }
}

#[derive(Default)]
pub struct TestIds {
    named: HashMap<String, Vec<TestIdAt>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TestIdAt {
    pub rect: beui_types::Rect,
    pub visible: bool,
}

impl TestIds {
    pub fn rect(&self, test_id: &str) -> Option<beui_types::Rect> {
        match self.named.get(test_id).map(Vec::as_slice) {
            None | Some([]) => None,
            Some([shown]) => Some(shown.rect),
            Some(shown) => panic!(
                "test id {test_id:?} names {} nodes on screen; give each its own id",
                shown.len()
            ),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &[TestIdAt])> {
        self.named
            .iter()
            .map(|(test_id, shown)| (test_id.as_str(), shown.as_slice()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: NodeId,
    pub actions: Vec<accesskit::Action>,
    pub depth: usize,
    pub role: Role,
    pub label: String,
    pub value: String,
    pub toggled: Option<accesskit::Toggled>,
    pub disabled: bool,
    pub focused: bool,
    pub text: String,
    pub bounds: Option<beui_types::Rect>,
    pub visible: bool,
    pub shown: Option<beui_types::Rect>,
    pub test_ids: Vec<String>,
}

impl beui_types::target::TreeLine for Line {
    fn depth(&self) -> usize {
        self.depth
    }
    fn text(&self) -> &str {
        &self.text
    }
    fn test_ids(&self) -> &[String] {
        &self.test_ids
    }
    fn bounds(&self) -> Option<beui_types::Rect> {
        self.bounds
    }
    fn visible(&self) -> bool {
        self.visible
    }
    fn shown(&self) -> Option<beui_types::Rect> {
        self.shown
    }
}

impl AccessibilityDump {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes what a frame says changed of its program's tree: kept from every frame's, it holds
    /// the whole of it.
    pub fn follow(&mut self, output: &FrameOutput) {
        let main = output.main();
        let title = main.window.appearance.title.as_deref().unwrap_or_default();
        self.update(output.accessibility_tree(title, main.size));
    }

    pub fn update(&mut self, update: TreeUpdate) {
        let mut tree = self.held.tree.borrow_mut();
        tree.check_attached(&update);
        let root = update.tree.map(|tree| tree.root).or(tree.root);
        let mut changed = root != tree.root || tree.focus != Some(update.focus);
        tree.root = root;
        tree.focus = Some(update.focus);
        for (id, node) in update.nodes {
            if tree.nodes.get(&id) == Some(&node) {
                continue;
            }
            changed = true;
            tree.described.remove(&id);
            tree.nodes.insert(id, node);
        }
        if !changed {
            return;
        }
        *self.held.rendered.borrow_mut() = None;
        if tree.nodes.len() > 2 * tree.kept + 1024 {
            tree.prune();
        }
    }

    pub fn rendered(&self) -> Rc<Rendered> {
        if let Some(rendered) = &*self.held.rendered.borrow() {
            return Rc::clone(rendered);
        }
        let rendered = Rc::new(self.held.tree.borrow_mut().render());
        *self.held.rendered.borrow_mut() = Some(Rc::clone(&rendered));
        rendered
    }
}

impl Nodes {
    fn check_attached(&self, update: &TreeUpdate) {
        if let Some((child, first, second)) =
            be_lib_window_system::accessibility::duplicate_child(update)
        {
            panic!(
                "the update lists {child:?} as a child of both {first:?} and {second:?}, which accesskit rejects as a duplicate child"
            );
        }
        let claimed: HashSet<NodeId> = update
            .nodes
            .iter()
            .flat_map(|(_, node)| node.children().iter().copied())
            .collect();
        let root = update.tree.as_ref().map(|tree| tree.root);
        let unclaimed: Vec<NodeId> = update
            .nodes
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| Some(*id) != root && !claimed.contains(id))
            .collect();
        if unclaimed.is_empty() {
            return;
        }
        let mut reached = HashSet::default();
        if let Some(root) = self.root {
            self.reach(root, &mut reached);
        }
        let detached: Vec<NodeId> = unclaimed
            .into_iter()
            .filter(|id| !reached.contains(id))
            .collect();
        assert!(
            detached.is_empty(),
            "the update includes {} nodes which are neither in the current tree nor a child of another node from the update, which accesskit rejects: {detached:?}",
            detached.len()
        );
    }

    fn reach(&self, id: NodeId, reached: &mut HashSet<NodeId>) {
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if let Some(node) = self.nodes.get(&id)
                && reached.insert(id)
            {
                pending.extend(node.children().iter().copied());
            }
        }
    }

    fn prune(&mut self) {
        let mut reached = HashSet::default();
        if let Some(root) = self.root {
            self.reach(root, &mut reached);
        }
        self.nodes.retain(|id, _| reached.contains(id));
        self.described.retain(|id, _| reached.contains(id));
        self.kept = self.nodes.len();
    }

    fn render(&mut self) -> Rendered {
        let Some(root) = self.root else {
            return Rendered::default();
        };
        let mut walk = Walk {
            nodes: &self.nodes,
            focus: self.focus,
            described: &mut self.described,
            reached: HashSet::default(),
            lines: Vec::new(),
            window: self
                .nodes
                .get(&root)
                .and_then(|root| {
                    let transform = root.transform().copied().unwrap_or(Affine::IDENTITY);
                    Some(transform.transform_rect_bbox(root.bounds()?))
                })
                .unwrap_or(Rect::new(f64::MIN, f64::MIN, f64::MAX, f64::MAX)),
        };
        walk.node(root, Affine::IDENTITY, walk.window, 0);
        let Walk { reached, lines, .. } = walk;
        self.nodes.retain(|id, _| reached.contains(id));
        self.described.retain(|id, _| reached.contains(id));
        self.kept = self.nodes.len();
        let scale = self
            .nodes
            .get(&root)
            .and_then(Node::transform)
            .map_or(1.0, |transform| transform.as_coeffs()[0] as f32);
        Rendered {
            lines,
            scale,
            ..Rendered::default()
        }
    }
}

struct Walk<'a> {
    nodes: &'a HashMap<NodeId, Node>,
    focus: Option<NodeId>,
    described: &'a mut HashMap<NodeId, Described>,
    reached: HashSet<NodeId>,
    lines: Vec<Rc<Line>>,
    /// All a layer can show in, whatever clips where it is anchored.
    window: Rect,
}

impl Walk<'_> {
    /// Describes `id` and everything under it in preorder, with a stack of its own rather than
    /// the thread's: an app's tree may be as deep as it likes.
    fn node(&mut self, id: NodeId, parent: Affine, clip: Rect, depth: usize) {
        let mut pending = vec![(id, parent, clip, depth)];
        while let Some((id, parent, clip, depth)) = pending.pop() {
            let start = pending.len();
            self.visit(id, parent, clip, depth, &mut pending);
            pending[start..].reverse();
        }
    }

    fn visit(
        &mut self,
        id: NodeId,
        parent: Affine,
        clip: Rect,
        depth: usize,
        pending: &mut Vec<(NodeId, Affine, Rect, usize)>,
    ) {
        if !self.reached.insert(id) {
            return;
        }
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        let transform = parent * node.transform().copied().unwrap_or(Affine::IDENTITY);
        let rect = node
            .bounds()
            .map(|bounds| transform.transform_rect_bbox(bounds));
        let placed = Placed {
            transform,
            clip,
            depth,
            focused: self.focus == Some(id),
        };
        let line = match self.described.get(&id) {
            Some(described) if described.placed == placed => described.line.clone(),
            _ => {
                let line = describe(id, node, rect, placed).map(Rc::new);
                self.described.insert(
                    id,
                    Described {
                        placed,
                        line: line.clone(),
                    },
                );
                line
            }
        };
        let shown = line.is_some();
        if let Some(line) = line {
            self.lines.push(line);
        }
        let depth = depth + usize::from(shown);
        let clip = match rect {
            _ if node.class_name() == Some(crate::accessibility::LAYER_CLASS) => self.window,
            Some(rect) if matches!(node.role(), Role::Window | Role::ScrollView | Role::Pane) => {
                clip.intersect(rect)
            }
            _ => clip,
        };
        pending.extend(
            node.children()
                .iter()
                .map(|child| (*child, transform, clip, depth)),
        );
    }
}

fn geometry_rect(rect: Rect) -> beui_types::Rect {
    beui_types::Rect::from_min_max(
        beui_types::pos2(rect.x0 as f32, rect.y0 as f32),
        beui_types::pos2(rect.x1 as f32, rect.y1 as f32),
    )
}

fn describe(id: NodeId, node: &Node, rect: Option<Rect>, placed: Placed) -> Option<Line> {
    let label = node.label().filter(|label| !label.is_empty());
    let numeric = node.numeric_value().map(|value| {
        let value = (value * 1000.0).round() / 1000.0;
        value.to_string()
    });
    let value = node
        .value()
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or(numeric);
    let value = value.as_deref();
    let test_ids: Vec<String> = node
        .author_id()
        .map(|ids| {
            ids.split(crate::accessibility::TEST_ID_SEPARATOR)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let shown = node.role() != Role::GenericContainer
        || label.is_some()
        || value.is_some()
        || !test_ids.is_empty();
    if !shown {
        return None;
    }
    let toggled = node.toggled().map(|toggled| format!("{toggled:?}"));
    let described = beui_types::drive::describe(
        placed.depth,
        beui_types::drive::Description {
            role: &format!("{:?}", node.role()),
            label,
            value,
            description: node.description().filter(|said| !said.is_empty()),
            toggled: toggled.as_deref(),
            disabled: node.is_disabled(),
            selected: node.is_selected() == Some(true),
            focused: placed.focused,
            test_ids,
            bounds: rect.map(geometry_rect),
            clip: geometry_rect(placed.clip),
        },
        (),
    );
    Some(Line {
        id,
        actions: ACTIONS
            .into_iter()
            .filter(|action| node.supports_action(*action))
            .collect(),
        depth: placed.depth,
        role: node.role(),
        label: label.unwrap_or_default().to_owned(),
        value: value.unwrap_or_default().to_owned(),
        toggled: node.toggled(),
        disabled: node.is_disabled(),
        focused: placed.focused,
        text: described.text,
        bounds: described.bounds,
        visible: described.visible,
        shown: described.shown,
        test_ids: described.test_ids,
    })
}
