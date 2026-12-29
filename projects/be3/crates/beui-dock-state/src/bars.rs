use be_lib_geometry::{Direction, Pos2};

use super::joined::joined_host;
use super::{DockState, GroupId, TabId, Tree};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DockEdge {
    Top,
    Bottom,
    Left,
    Right,
}

impl DockEdge {
    pub const ALL: [DockEdge; 4] = [
        DockEdge::Top,
        DockEdge::Bottom,
        DockEdge::Left,
        DockEdge::Right,
    ];

    pub fn direction(self) -> Direction {
        match self {
            DockEdge::Top | DockEdge::Bottom => Direction::Horizontal,
            DockEdge::Left | DockEdge::Right => Direction::Vertical,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DockEdge::Top => "top",
            DockEdge::Bottom => "bottom",
            DockEdge::Left => "left",
            DockEdge::Right => "right",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum DockAlign {
    Start,
    #[default]
    Center,
    End,
}

impl DockAlign {
    pub const ALL: [DockAlign; 3] = [DockAlign::Start, DockAlign::Center, DockAlign::End];

    pub fn side(self, edge: DockEdge) -> Option<&'static str> {
        match (self, edge.direction()) {
            (DockAlign::Center, _) => None,
            (DockAlign::Start, Direction::Horizontal) => Some("left"),
            (DockAlign::End, Direction::Horizontal) => Some("right"),
            (DockAlign::Start, Direction::Vertical) => Some("top"),
            (DockAlign::End, Direction::Vertical) => Some("bottom"),
        }
    }
}

/// `Over` floats over the body, which keeps its full size; `Beside` docks in a band along the whole
/// edge that the body gives up room for; `Window` pops out into a dock window (`origin` from the corner
/// of the pane that shows its tab, or, for a bar of the dock's own, of the dock), which floats over the
/// body's edge in a stacked dock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DockBarPlacement {
    Over(DockEdge, DockAlign),
    Beside(DockEdge, DockAlign),
    Window { edge: DockEdge, origin: Pos2 },
}

impl DockBarPlacement {
    pub fn edge(self) -> DockEdge {
        match self {
            DockBarPlacement::Over(edge, _)
            | DockBarPlacement::Beside(edge, _)
            | DockBarPlacement::Window { edge, .. } => edge,
        }
    }

    pub fn direction(self) -> Direction {
        self.edge().direction()
    }

    pub fn align(self) -> DockAlign {
        match self {
            DockBarPlacement::Over(_, align) | DockBarPlacement::Beside(_, align) => align,
            DockBarPlacement::Window { .. } => DockAlign::Center,
        }
    }

    pub fn is_beside(self) -> bool {
        matches!(self, DockBarPlacement::Beside(..))
    }

    pub fn is_window(self) -> bool {
        matches!(self, DockBarPlacement::Window { .. })
    }

    pub fn name(self) -> String {
        let (kind, edge, align) = match self {
            DockBarPlacement::Over(edge, align) => ("over", edge, align),
            DockBarPlacement::Beside(edge, align) => ("beside", edge, align),
            DockBarPlacement::Window { .. } => return "window".to_owned(),
        };
        match align.side(edge) {
            Some(side) => format!("{kind}.{}.{side}", edge.name()),
            None => format!("{kind}.{}", edge.name()),
        }
    }

    pub fn same_place(self, other: DockBarPlacement) -> bool {
        match (self, other) {
            (DockBarPlacement::Window { .. }, DockBarPlacement::Window { .. }) => true,
            _ => self == other,
        }
    }
}

/// A band of the dock's own bars: the one along `edge` of a display, as `Bar::home` names it.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct DockBand {
    pub display: Option<String>,
    pub edge: DockEdge,
}

/// A bar of a tab lies around what the tab shows: its page, or the whole of a dock joined in its
/// place. One of the dock itself is on a display instead, `home` the one it was declared on and
/// `display` the one it was moved to since, each by the name its host knows it by, or none for the
/// first display, whichever that is. Bars of one owner lie in the order they are held in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bar {
    pub(super) bar: TabId,
    pub(super) owner: Option<TabId>,
    pub(super) placement: DockBarPlacement,
    pub(super) hidden: bool,
    pub(super) home: Option<String>,
    pub(super) display: Option<String>,
}

impl Bar {
    fn shown_on(&self, displays: &[String]) -> Option<usize> {
        let place = |name: &String| displays.iter().position(|display| display == name);
        let moved = self.display.as_ref().and_then(place);
        moved.or_else(|| match &self.home {
            Some(home) => place(home).filter(|at| *at > 0),
            None => Some(0),
        })
    }
}

impl DockState {
    pub fn bars(&self) -> Vec<TabId> {
        self.bars.iter().map(|bar| bar.bar).collect()
    }

    pub fn bars_of(&self, owner: Option<TabId>) -> Vec<TabId> {
        self.bars
            .iter()
            .filter(|bar| bar.owner == owner)
            .map(|bar| bar.bar)
            .collect()
    }

    pub fn bar_owner(&self, bar: TabId) -> Option<TabId> {
        self.bar(bar)?.owner
    }

    /// The place among `displays`, the names of those the dock is on, of the one the dock's own bar
    /// `bar` shows on: the one it was moved to while that is there, else its home. None shows it
    /// while neither is, or while its home is the first, whose own bars show there.
    pub fn bar_display(&self, bar: TabId, displays: &[String]) -> Option<usize> {
        self.bar(bar)?.shown_on(displays)
    }

    /// The display the dock's own bar `bar` was declared on, none for the first.
    pub fn bar_home(&self, bar: TabId) -> Option<&str> {
        self.bar(bar)?.home.as_deref()
    }

    /// The displays but the first the dock's own bars were declared on.
    pub fn bar_homes(&self) -> Vec<String> {
        let homes = self.bars.iter().filter_map(|bar| bar.home.clone());
        let mut homes: Vec<String> = homes.collect();
        homes.sort();
        homes.dedup();
        homes
    }

    /// The dock's own bars that show on the display at `at` among `displays`.
    pub fn bars_on(&self, at: usize, displays: &[String]) -> Vec<TabId> {
        let own = self.bars.iter().filter(|bar| bar.owner.is_none());
        own.filter(|bar| bar.shown_on(displays) == Some(at))
            .map(|bar| bar.bar)
            .collect()
    }

    pub fn is_dock_bar(&self, bar: TabId) -> bool {
        self.bar(bar).is_some_and(|bar| bar.owner.is_none())
    }

    pub fn bar_placement(&self, bar: TabId) -> Option<DockBarPlacement> {
        self.bar(bar).map(|bar| bar.placement)
    }

    pub fn set_bar_placement(&mut self, bar: TabId, placement: DockBarPlacement) {
        if let Some(held) = self.bars.iter_mut().find(|held| held.bar == bar) {
            held.placement = placement;
        }
    }

    pub fn is_bar_hidden(&self, bar: TabId) -> bool {
        self.bar(bar).is_some_and(|bar| bar.hidden)
    }

    pub fn set_bar_hidden(&mut self, bar: TabId, hidden: bool) {
        if let Some(held) = self.bars.iter_mut().find(|held| held.bar == bar) {
            held.hidden = hidden;
        }
    }

    pub fn add_bar(&mut self, bar: TabId, owner: Option<TabId>, placement: DockBarPlacement) {
        match self.bars.iter_mut().find(|held| held.bar == bar) {
            Some(held) => held.owner = owner,
            None => self.bars.push(Bar {
                bar,
                owner,
                placement,
                hidden: false,
                home: None,
                display: None,
            }),
        }
    }

    pub fn remove_bar(&mut self, bar: TabId) {
        self.bars.retain(|held| held.bar != bar);
    }

    pub fn is_bar_shown(&self, bar: TabId, mode: crate::DockMode) -> bool {
        if self.is_bar_hidden(bar) {
            return false;
        }
        if self.is_dock_bar(bar) {
            return true;
        }
        self.bar_owner(bar)
            .is_some_and(|owner| self.is_page_shown(owner, mode))
    }

    /// Whether `tab` shows, or the dock joined in its place does.
    pub fn is_page_shown(&self, tab: TabId, mode: crate::DockMode) -> bool {
        !self.shown_of_page(tab, mode).is_empty()
    }

    /// `tab` if it shows, or those of the dock joined in its place that do.
    pub fn shown_of_page(&self, tab: TabId, mode: crate::DockMode) -> Vec<TabId> {
        let joined = self.joined_group(tab);
        let inside = joined.map(|group| self.group_tabs(group));
        let tabs = std::iter::once(tab).chain(inside.unwrap_or_default());
        tabs.filter(|tab| self.is_shown(*tab, mode)).collect()
    }

    /// The tabs in whose places the docks holding `tree` are joined, outermost first.
    fn hosts_of(&self, tree: Tree) -> Vec<TabId> {
        let mut hosts = Vec::new();
        let mut at = Some(tree);
        while let Some(Tree::Group(group)) = at {
            hosts.extend(self.group_key(group).and_then(joined_host));
            let holder = self.holder(group);
            at = holder.and_then(|(leaf, _)| self.tree_of(leaf));
        }
        hosts.reverse();
        hosts
    }

    /// The tabs whose bars are around the page of `tab` in a dock that shows one tab at a time. The
    /// page is all that shows of the docks around it, so theirs are around it too.
    pub fn page_owners(&self, tab: TabId) -> Vec<TabId> {
        let staged = self.compact_tree_of(tab);
        let tree = staged.or_else(|| self.tree_of(self.find(tab)?.leaf));
        let mut owners = tree.map_or_else(Vec::new, |tree| self.hosts_of(tree));
        owners.extend(staged.is_none().then_some(tab));
        owners
    }

    /// Whether `band` hides until the dock's owner reveals it.
    pub fn is_band_auto_hidden(&self, band: &DockBand) -> bool {
        self.auto_hidden.contains(band)
    }

    pub fn set_band_auto_hidden(&mut self, band: DockBand, hidden: bool) {
        self.auto_hidden.retain(|held| *held != band);
        if hidden {
            self.auto_hidden.push(band);
        }
    }

    /// Moves the dock's own bar `bar` to `placement` on the display at `at` among `displays`
    /// (`bar_display`), `slot` places in among the bars already there.
    pub fn place_dock_bar(
        &mut self,
        bar: TabId,
        at: usize,
        displays: &[String],
        placement: DockBarPlacement,
        slot: usize,
    ) {
        self.move_bar(bar, placement, slot, |state, moved| {
            moved.display = None;
            if moved.shown_on(displays) != Some(at) {
                moved.display = displays.get(at).cloned();
            }
            let on = |held: &&Bar| held.owner.is_none() && held.shown_on(displays) == Some(at);
            state.bars.iter().filter(on).map(|held| held.bar).collect()
        });
    }

    /// Moves a tab's bar to `placement`, `slot` places in among the tab's bars already there.
    pub fn place_tab_bar(&mut self, bar: TabId, placement: DockBarPlacement, slot: usize) {
        self.move_bar(bar, placement, slot, |state, moved| {
            state.bars_of(moved.owner)
        });
    }

    /// Moves `bar` as `onto` puts it somewhere else, which answers the bars there.
    fn move_bar(
        &mut self,
        bar: TabId,
        placement: DockBarPlacement,
        slot: usize,
        onto: impl FnOnce(&Self, &mut Bar) -> Vec<TabId>,
    ) {
        let Some(from) = self.bars.iter().position(|held| held.bar == bar) else {
            return;
        };
        let mut moved = self.bars.remove(from);
        moved.placement = placement;
        let there = onto(self, &mut moved);
        let siblings: Vec<usize> = self
            .bars
            .iter()
            .enumerate()
            .filter(|(_, held)| there.contains(&held.bar) && held.placement.same_place(placement))
            .map(|(at, _)| at)
            .collect();
        let at = match (siblings.get(slot), siblings.last()) {
            (Some(at), _) => *at,
            (None, Some(last)) => last + 1,
            (None, None) => from.min(self.bars.len()),
        };
        self.bars.insert(at, moved);
    }

    /// Places each bar this has and `before` had not as the one it is `like` there, on another display,
    /// is: hidden with it, and docked along the edge of its window where that has one. A display none
    /// of whose bars `before` had hides the bands the first does.
    pub fn adopt_bars(&mut self, before: &DockState, like: &[(TabId, TabId)]) {
        for (bar, like) in like {
            if before.bar(*bar).is_some() {
                continue;
            }
            let (Some(declared), Some(like)) = (self.bar_placement(*bar), before.bar(*like)) else {
                continue;
            };
            let placement = match like.placement {
                DockBarPlacement::Window { edge, .. } => {
                    DockBarPlacement::Beside(edge, declared.align())
                }
                placed => placed,
            };
            self.set_bar_placement(*bar, placement);
            self.set_bar_hidden(*bar, like.hidden);
        }
        let known = before.bar_homes();
        for home in self.bar_homes() {
            if known.contains(&home) {
                continue;
            }
            for edge in DockEdge::ALL {
                let band = |display| DockBand { display, edge };
                let hidden = before.is_band_auto_hidden(&band(None));
                self.set_band_auto_hidden(band(Some(home.clone())), hidden);
            }
        }
    }

    fn joined_group(&self, host: TabId) -> Option<GroupId> {
        self.groups
            .iter()
            .find(|group| joined_host(&group.key) == Some(host))
            .map(|group| group.id)
    }

    fn bar(&self, bar: TabId) -> Option<&Bar> {
        self.bars.iter().find(|held| held.bar == bar)
    }
}
