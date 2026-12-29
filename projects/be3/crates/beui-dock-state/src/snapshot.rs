use super::{
    Bar, DockSpec, DockSpecBar, DockSpecEntry, DockSpecNode, DockSpecPane, DockSpecWindow,
    DockState, DockWindowOpening, Entry, Group, GroupId, MIN_SIDEBAR_WIDTH, Node, Split, SplitId,
    Surface, SurfaceId,
};

impl DockState {
    pub fn spec(&self) -> DockSpec {
        let mut spec = DockSpec::default();
        for (index, surface) in self.surfaces.iter().enumerate() {
            let root = self.spec_node(&surface.root);
            match (index, surface.window) {
                (0, _) => spec.main = Some(root),
                (_, Some(rect)) => spec.windows.push(DockSpecWindow {
                    key: surface.key.clone(),
                    opens: DockWindowOpening::At(rect),
                    placed: surface.placed.clone(),
                    hidden: self.is_hidden(surface.id),
                    root: Some(root),
                }),
                (_, None) => {}
            }
        }
        spec.focus = self.focused_tab();
        spec.openers.clone_from(&self.openers);
        spec.see_through.clone_from(&self.see_through);
        spec.side_panes.clone_from(&self.side_panes);
        spec.bars = self
            .bars
            .iter()
            .map(|bar| DockSpecBar {
                bar: bar.bar,
                owner: bar.owner,
                placement: bar.placement,
                hidden: bar.hidden,
                pane: bar.pane.clone(),
                home: bar.home.clone(),
                display: bar.display.clone(),
                slot: bar.slot,
            })
            .collect();
        spec.outside = self.outside.clone();
        spec.compact.clone_from(&self.compact);
        spec.together.clone_from(&self.together);
        spec.auto_hidden.clone_from(&self.auto_hidden);
        spec.unlocked.clone_from(&self.unlocked);
        spec
    }

    fn spec_node(&self, node: &Node) -> DockSpecNode {
        match node {
            Node::Leaf(leaf) => DockSpecNode::Pane(DockSpecPane {
                key: leaf.key.clone(),
                entries: leaf
                    .entries
                    .iter()
                    .filter_map(|entry| match entry {
                        Entry::Tab(tab) => Some(DockSpecEntry::Tab(*tab)),
                        Entry::Group(group) => {
                            let group = self.group(*group)?;
                            Some(DockSpecEntry::Group {
                                key: group.key.clone(),
                                pinned: group.pinned,
                                root: Box::new(self.spec_node(&group.root)),
                            })
                        }
                    })
                    .collect(),
                active: leaf.active,
                vertical: leaf.vertical,
                icons_only: leaf.icons_only,
                sidebar: leaf.sidebar,
                keep: leaf.keep,
                area: leaf.area.clone(),
                bare: leaf.bare,
                hide_empty_bar: leaf.hide_empty_bar,
            }),
            Node::Split(split) => DockSpecNode::Split {
                key: split.key.clone(),
                direction: split.direction,
                size: split.size,
                first: Box::new(self.spec_node(&split.first)),
                second: Box::new(self.spec_node(&split.second)),
            },
        }
    }

    pub fn from_spec(spec: &DockSpec) -> Self {
        let mut state = DockState::new(Vec::new());
        state.recent.clear();
        if let Some(main) = &spec.main {
            let root = state.restore_node(main);
            state.surfaces[0].root = root;
        }
        for window in &spec.windows {
            let root = match &window.root {
                Some(root) => state.restore_node(root),
                None => Node::Leaf(state.new_leaf(Vec::new())),
            };
            let id = SurfaceId(state.mint());
            let key = state.named(&window.key);
            state.surfaces.push(Surface {
                id,
                root,
                window: Some(super::framed(window.opens.rect())),
                placed: window.placed.clone(),
                key,
            });
            if window.hidden {
                state.hidden.push(id);
            }
        }
        state.invalidate();
        state.openers.clone_from(&spec.openers);
        state.see_through.clone_from(&spec.see_through);
        state.side_panes.clone_from(&spec.side_panes);
        state.set_bars(&spec.bars);
        state.outside = spec.outside.clone();
        state.compact.clone_from(&spec.compact);
        state.together.clone_from(&spec.together);
        state.auto_hidden.clone_from(&spec.auto_hidden);
        state.unlocked.clone_from(&spec.unlocked);
        state.focus = spec
            .focus
            .and_then(|tab| state.find(tab))
            .map(|position| position.leaf)
            .or(state.focus);
        state.settle_focus();
        state.remember_focus();
        state.seeded = true;
        state
    }

    fn set_bars(&mut self, bars: &[DockSpecBar]) {
        self.bars = bars
            .iter()
            .map(|bar| Bar {
                bar: bar.bar,
                owner: bar.owner,
                placement: bar.placement,
                hidden: bar.hidden,
                pane: bar.pane.clone(),
                home: bar.home.clone(),
                display: bar.display.clone(),
                slot: bar.slot,
            })
            .collect();
    }

    /// It with the bars, the compact sizes and the bands that hide which `spec` has.
    pub fn arranged(mut self, spec: &DockSpec) -> Self {
        self.set_bars(&spec.bars);
        self.compact.clone_from(&spec.compact);
        self.auto_hidden.clone_from(&spec.auto_hidden);
        self
    }

    fn restore_node(&mut self, node: &DockSpecNode) -> Node {
        match node {
            DockSpecNode::Pane(pane) => {
                let entries: Vec<Entry> = pane
                    .entries
                    .iter()
                    .map(|entry| match entry {
                        DockSpecEntry::Tab(tab) => Entry::Tab(*tab),
                        DockSpecEntry::Group { key, pinned, root } => {
                            let root = self.restore_node(root);
                            let group = GroupId(self.mint());
                            let key = self.named(key);
                            self.groups.push(Group {
                                id: group,
                                root,
                                pinned: *pinned,
                                key,
                            });
                            Entry::Group(group)
                        }
                    })
                    .collect();
                let mut leaf = self.new_leaf(entries);
                leaf.active = pane.active.min(leaf.entries.len().saturating_sub(1));
                leaf.vertical = pane.vertical;
                leaf.icons_only = pane.icons_only;
                leaf.sidebar = pane.sidebar.max(MIN_SIDEBAR_WIDTH);
                leaf.key = self.named(&pane.key);
                leaf.keep = pane.keep && leaf.is_declared();
                leaf.area.clone_from(&pane.area);
                leaf.bare = pane.bare;
                leaf.hide_empty_bar = pane.hide_empty_bar;
                Node::Leaf(leaf)
            }
            DockSpecNode::Split {
                key,
                direction,
                size,
                first,
                second,
            } => {
                let first = self.restore_node(first);
                let second = self.restore_node(second);
                let key = self.named(key);
                Node::Split(Split {
                    id: SplitId(self.mint()),
                    direction: *direction,
                    size: size.clamped(),
                    first: Box::new(first),
                    second: Box::new(second),
                    key,
                    adjusted: false,
                })
            }
        }
    }
}
