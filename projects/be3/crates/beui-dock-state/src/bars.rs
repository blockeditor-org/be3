use be_lib_geometry::{Direction, Pos2};

use super::joined::joined_host;

const MAX_HOSTING_DEPTH: usize = 16;
use super::{DockState, Entry, GroupId, LeafId, TabId, Tree};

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
/// edge that the body gives up room for; `Window` pops out into a dock window (`origin` relative to
/// the dock), which floats over the body's edge in a stacked dock.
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

/// A tab whose pane shows a bar: `tab`, of the dock reached from this one through the hosting
/// tabs `via`, outermost first (each a tab of the dock the one before it hosts); with no `via`, a
/// tab of this dock. A saved layout names a pane of a dock joined below its own this way, since
/// it keeps none of that dock's tabs; a live dock holds `via` only until the dock it names joins.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct DockBarPane {
    pub via: Vec<TabId>,
    pub tab: TabId,
}

impl DockBarPane {
    pub fn own(tab: TabId) -> Self {
        Self {
            via: Vec::new(),
            tab,
        }
    }

    /// This tab of this dock: `None` while `via` still names a dock to reach it through.
    pub fn resolved(&self) -> Option<TabId> {
        self.via.is_empty().then_some(self.tab)
    }

    /// The same pane in the ids of the dock `tab` maps into: its first step (`via`'s first
    /// tab, else `tab`) mapped, the rest kept, as they name tabs of docks below.
    pub fn mapped(&self, tab: &dyn Fn(TabId) -> Option<TabId>) -> Option<Self> {
        let mut mapped = self.clone();
        match mapped.via.first_mut() {
            Some(first) => *first = tab(*first)?,
            None => mapped.tab = tab(mapped.tab)?,
        }
        Some(mapped)
    }
}

/// A band of the dock's own bars: the one along `edge` of a display, as `Bar::home` names it.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct DockBand {
    pub display: Option<String>,
    pub edge: DockEdge,
}

/// `pane` is a tab of the joined dock its owner hosts: the bar shows on the pane that holds that
/// tab, else on the joined dock's first pane. A bar of the dock itself is on a display instead,
/// `home` the one it was declared on and `display` the one it was moved to since, each by the name
/// its host knows it by, or none for the first display, whichever that is. `slot` is where a saved
/// layout had the bar among its pane's bars, counting every layer's: a restore puts the bars of
/// layers saved apart back in that order, whichever layer comes back first.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bar {
    pub(super) bar: TabId,
    pub(super) owner: Option<TabId>,
    pub(super) placement: DockBarPlacement,
    pub(super) hidden: bool,
    pub(super) pane: Option<DockBarPane>,
    pub(super) home: Option<String>,
    pub(super) display: Option<String>,
    pub(super) slot: Option<usize>,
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
            None => {
                let added = Bar {
                    bar,
                    owner,
                    placement,
                    hidden: false,
                    pane: None,
                    home: None,
                    display: None,
                    slot: None,
                };
                let at = self.layer_place(&added);
                self.bars.insert(at, added);
            }
        }
    }

    /// Where a bar new to a pane goes among the pane's bars: after the last of its own layer or a
    /// layer outside it, else before the layers inside it, so outer layers sit nearer the edge
    /// until someone drops a bar among another layer's.
    fn layer_place(&self, added: &Bar) -> usize {
        let Some((tab, depth)) = self.bar_pane(added) else {
            return self.bars.len();
        };
        let on_pane = |at: &usize| {
            self.bar_pane(&self.bars[*at])
                .is_some_and(|(shown, _)| shown == tab)
        };
        let depth_of = |at: usize| self.bar_pane(&self.bars[at]).map_or(0, |(_, held)| held);
        let mut held = (0..self.bars.len()).filter(on_pane);
        match (0..self.bars.len())
            .filter(on_pane)
            .rfind(|at| depth_of(*at) >= depth)
        {
            Some(last) => last + 1,
            None => held.next().unwrap_or(self.bars.len()),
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
        self.bar_tab(bar)
            .is_some_and(|tab| self.is_shown(tab, mode))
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

    pub fn bar_tab(&self, bar: TabId) -> Option<TabId> {
        self.bar_pane(self.bar(bar)?).map(|(tab, _)| tab)
    }

    pub fn bar_depth(&self, bar: TabId) -> Option<usize> {
        if self.is_dock_bar(bar) {
            return Some(0);
        }
        self.bar_pane(self.bar(bar)?).map(|(_, depth)| depth)
    }

    /// The tabs whose panes a bar may show on: every pane of the joined dock its owner hosts (at
    /// any depth), else its owner's own pane. Empty for the dock's own bars.
    pub fn bar_panes(&self, bar: TabId) -> Vec<TabId> {
        let Some(owner) = self.bar_owner(bar) else {
            return Vec::new();
        };
        let Some(group) = self.hosted_group(owner) else {
            return self
                .owner_pane(owner)
                .map(|(tab, _)| tab)
                .into_iter()
                .collect();
        };
        let mut panes = Vec::new();
        self.group_panes(group, 0, &mut panes);
        panes
    }

    /// A pane's bars stay with the pane: when `left` leaves its pane, the bars shown there by it
    /// are shown by `staying`, a tab still in that pane.
    pub(super) fn repoint_bars(&mut self, left: TabId, staying: TabId) {
        for held in &mut self.bars {
            if held.pane.as_ref().and_then(DockBarPane::resolved) == Some(left) {
                held.pane = Some(DockBarPane::own(staying));
            }
        }
    }

    /// The bars a pane shows, in order from its edges: bars of every layer joined there, outer
    /// layers first unless a bar was dropped among another layer's.
    pub fn pane_bars(&self, tab: TabId) -> Vec<TabId> {
        self.bars
            .iter()
            .filter(|held| self.bar_pane(held).is_some_and(|(shown, _)| shown == tab))
            .map(|held| held.bar)
            .collect()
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

    /// Moves a tab's bar to `placement`, `slot` places in among the bars already there. `pane`, one
    /// of `bar_panes`, moves it to the pane holding that tab (a tab that is none of them, to its
    /// joined dock's first pane); `None` keeps it on its pane.
    pub fn place_bar_on(
        &mut self,
        bar: TabId,
        pane: Option<TabId>,
        placement: DockBarPlacement,
        slot: usize,
    ) {
        self.move_bar(bar, placement, slot, |state, moved| {
            if let (Some(pane), Some(owner)) = (pane, moved.owner) {
                moved.pane = state
                    .pane_under(owner, pane)
                    .is_some()
                    .then(|| DockBarPane::own(pane));
            }
            let tab = state.bar_pane(moved).map(|(tab, _)| tab);
            tab.map(|tab| state.pane_bars(tab)).unwrap_or_default()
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
        self.number_bar_slots();
    }

    /// Where each bar is among its pane's bars (`Bar::slot`), counting every layer's bars: the
    /// outermost dock, which holds them all, numbers them as a bar moves, and the joined docks'
    /// states and snapshots carry its numbers.
    fn number_bar_slots(&mut self) {
        let shown: Vec<Option<TabId>> = self.bars.iter().map(|held| self.slot_pane(held)).collect();
        for (at, held) in self.bars.iter_mut().enumerate() {
            held.slot = shown[at].map(|tab| {
                shown[..at]
                    .iter()
                    .filter(|other| **other == Some(tab))
                    .count()
            });
        }
    }

    /// The tab whose pane a bar counts on for its slot: where it shows, or, for a joined dock's
    /// own bar placed on one of its panes, that pane.
    fn slot_pane(&self, held: &Bar) -> Option<TabId> {
        if held.owner.is_some() {
            return self.bar_pane(held).map(|(tab, _)| tab);
        }
        let pane = held.pane.as_ref()?.resolved()?;
        self.leaf_pane(self.find(pane)?.leaf, 0).map(|(tab, _)| tab)
    }

    /// Puts a bar that came with a saved slot among its pane's bars by slot: before the first
    /// with a later one, else after the last with an earlier one. A pane's bars are those
    /// `number_bar_slots` counted on it (`slot_pane`). With no slot, or none of the
    /// pane's others with one, it stays where it is, or goes where a new bar would.
    pub fn place_by_slot(&mut self, bar: TabId) {
        let Some(from) = self.bars.iter().position(|held| held.bar == bar) else {
            return;
        };
        let Some(slot) = self.bars[from].slot else {
            return;
        };
        let moved = self.bars.remove(from);
        let tab = self.slot_pane(&moved);
        let slotted: Vec<(usize, usize)> = self
            .bars
            .iter()
            .enumerate()
            .filter(|(_, held)| tab.is_some() && self.slot_pane(held) == tab)
            .filter_map(|(at, held)| Some((at, held.slot?)))
            .collect();
        let at = match (
            slotted.iter().find(|(_, other)| *other > slot),
            slotted.iter().rev().find(|(_, other)| *other <= slot),
        ) {
            (Some((at, _)), _) => *at,
            (None, Some((at, _))) => at + 1,
            (None, None) => from,
        };
        self.bars.insert(at, moved);
    }

    /// The tab a bar is placed on, as `place_bar_on` or a restore placed it.
    pub fn bar_pane_tab(&self, bar: TabId) -> Option<&DockBarPane> {
        self.bar(bar)?.pane.as_ref()
    }

    pub fn set_bar_pane_tab(&mut self, bar: TabId, pane: Option<DockBarPane>) {
        if let Some(held) = self.bars.iter_mut().find(|held| held.bar == bar) {
            held.pane = pane;
        }
    }

    pub fn bar_windows(&self, key: &dyn Fn(TabId) -> String) -> Vec<(String, Vec<TabId>)> {
        let mut windows: Vec<(String, Vec<TabId>)> = Vec::new();
        for held in self.bars.iter().filter(|held| held.placement.is_window()) {
            let shared = key(held.bar);
            match windows.iter_mut().find(|(held, _)| *held == shared) {
                Some((_, bars)) => bars.push(held.bar),
                None => windows.push((shared, vec![held.bar])),
            }
        }
        windows
    }

    /// The bar a key's shared window shows: the one whose tab was focused last and is shown. The other
    /// bars stay laid out in the window, clipped to nothing, so their bodies keep running.
    pub fn followed_bar(&self, bars: &[TabId]) -> Option<TabId> {
        let recent = self.recent_tabs();
        bars.iter()
            .copied()
            .filter(|bar| self.is_bar_shown(*bar, crate::DockMode::Tiled))
            .min_by_key(|bar| {
                self.bar_tab(*bar)
                    .and_then(|tab| recent.iter().position(|held| *held == tab))
                    .unwrap_or(usize::MAX)
            })
    }

    /// Places every bar of this bar's key the same way, so every instance's bar of one kind moves
    /// together.
    pub fn share_bar_placement(&mut self, bar: TabId, key: &dyn Fn(TabId) -> String) {
        let Some((placement, hidden)) = self.bar(bar).map(|bar| (bar.placement, bar.hidden)) else {
            return;
        };
        let shared = key(bar);
        for held in self.bars.iter_mut() {
            if held.bar != bar && key(held.bar) == shared {
                held.placement = placement;
                held.hidden = hidden;
            }
        }
    }

    /// Places each bar this has and `before` had not as the bar of its key `before` had: one on its
    /// own home, else the first display's, whose window it does not land over but is docked along its
    /// edge. A display none of whose bars it had hides the bands the
    /// first does.
    pub fn adopt_bar_placements(&mut self, before: &DockState, key: &dyn Fn(TabId) -> String) {
        let arrived: Vec<TabId> = self
            .bars
            .iter()
            .map(|held| held.bar)
            .filter(|bar| before.bar(*bar).is_none())
            .collect();
        for bar in arrived {
            let shared = key(bar);
            let home = self.bar_home(bar).map(str::to_owned);
            let there = self.bars.iter().map(|held| held.bar).collect::<Vec<_>>();
            let alike = |home: &Option<String>| {
                let mut held = before.bars.iter();
                held.find(|held| {
                    held.home == *home && there.contains(&held.bar) && key(held.bar) == shared
                })
                .map(|held| (held.placement, held.hidden))
            };
            let first = || {
                let (placement, hidden) = alike(&None)?;
                let placement = match placement {
                    DockBarPlacement::Window { edge, .. } => {
                        let declared = self.bar_placement(bar)?;
                        DockBarPlacement::Beside(edge, declared.align())
                    }
                    placed => placed,
                };
                Some((placement, hidden))
            };
            if let Some((placement, hidden)) = alike(&home).or_else(first) {
                self.set_bar_placement(bar, placement);
                self.set_bar_hidden(bar, hidden);
            }
            if home.is_some() && !before.bars.iter().any(|held| held.home == home) {
                for edge in DockEdge::ALL {
                    let band = |display| DockBand { display, edge };
                    let hidden = before.is_band_auto_hidden(&band(None));
                    self.set_band_auto_hidden(band(home.clone()), hidden);
                }
            }
        }
    }

    /// The tab whose pane shows a bar, and how many joined docks deep that pane is.
    fn bar_pane(&self, held: &Bar) -> Option<(TabId, usize)> {
        let owner = held.owner?;
        held.pane
            .as_ref()
            .and_then(DockBarPane::resolved)
            .and_then(|pane| self.pane_under(owner, pane))
            .or_else(|| self.owner_pane(owner))
    }

    fn owner_pane(&self, owner: TabId) -> Option<(TabId, usize)> {
        if self.contains(owner) {
            return Some((owner, 0));
        }
        let group = self.hosted_group(owner)?;
        let (tab, depth) = self.first_pane_tab(group, 0)?;
        Some((tab, depth + 1))
    }

    fn hosted_group(&self, owner: TabId) -> Option<GroupId> {
        self.groups
            .iter()
            .find(|group| group.key.as_deref().and_then(joined_host) == Some(owner))
            .map(|group| group.id)
    }

    fn is_joined(&self, group: GroupId) -> bool {
        self.group(group)
            .and_then(|held| held.key.as_deref())
            .and_then(joined_host)
            .is_some()
    }

    /// The pane holding `pane` inside the joined dock `owner` hosts: the tab it shows, and how
    /// many joined docks deep it is.
    fn pane_under(&self, owner: TabId, pane: TabId) -> Option<(TabId, usize)> {
        let group = self.hosted_group(owner)?;
        let leaf = self.find(pane)?.leaf;
        let mut depth = 0;
        let mut at = leaf;
        for _ in 0..=MAX_HOSTING_DEPTH {
            let Tree::Group(within) = self.tree_of(at)? else {
                return None;
            };
            depth += usize::from(self.is_joined(within));
            if within == group {
                return self.leaf_pane(leaf, depth);
            }
            at = self.holder(within)?.0;
        }
        None
    }

    fn leaf_pane(&self, leaf: LeafId, depth: usize) -> Option<(TabId, usize)> {
        match self.active_entry(leaf)? {
            Entry::Tab(tab) => Some((tab, depth)),
            Entry::Group(inner) => {
                let (tab, nested) = self.first_pane_tab(inner, 0)?;
                Some((tab, depth + nested + usize::from(self.is_joined(inner))))
            }
        }
    }

    fn group_panes(&self, group: GroupId, nested: usize, out: &mut Vec<TabId>) {
        if nested > MAX_HOSTING_DEPTH {
            return;
        }
        for leaf in self.tree_leaves(Tree::Group(group)) {
            match self.active_entry(leaf) {
                Some(Entry::Tab(tab)) => out.push(tab),
                Some(Entry::Group(inner)) => self.group_panes(inner, nested + 1, out),
                None => {}
            }
        }
    }

    fn first_pane_tab(&self, group: GroupId, nested: usize) -> Option<(TabId, usize)> {
        if nested > MAX_HOSTING_DEPTH {
            return None;
        }
        let leaf = *self.tree_leaves(Tree::Group(group)).first()?;
        match self.active_entry(leaf)? {
            Entry::Tab(tab) => Some((tab, 0)),
            Entry::Group(inner) => {
                let (tab, depth) = self.first_pane_tab(inner, nested + 1)?;
                let hosted = self
                    .group(inner)
                    .and_then(|held| held.key.as_deref())
                    .and_then(joined_host);
                Some((tab, depth + usize::from(hosted.is_some())))
            }
        }
    }

    fn bar(&self, bar: TabId) -> Option<&Bar> {
        self.bars.iter().find(|held| held.bar == bar)
    }
}
