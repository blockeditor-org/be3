use std::hash::BuildHasher;

use be_lib_stable_hash::{HashSet, State};

use crate::{
    ChildId, DecodeError, DockBar, DockBarPlacement, DockCompact, DockDeclaration, DockGroup,
    DockHold, DockHome, DockHosted, DockItem, DockItemKind, DockLayout, DockMessage, DockOutside,
    DockOutsidePlace, DockPane, DockPicture, DockPlace, DockPlacedBar, DockPlacedWindow,
    DockRequest, DockSplit, DockSplitSize, DockTab, DockTabPath, DockTree, DockUpdate, DockWindow,
    DockWindowOpening, DockWindowPlace, Pos2, Rect, collection, nesting, string,
};

mod children;
mod splice;

pub use children::ChildDocks;
pub use splice::{dock_prefix, dock_prefix_block};

pub const MAX_DOCK_DEPTH: usize = 32;
pub const MAX_DOCK_NESTING: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum DockNode {
    Split {
        split: DockSplit,
        first: Box<DockNode>,
        second: Box<DockNode>,
    },
    Pane {
        pane: DockPane,
        entries: Vec<DockEntry>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockEntry {
    Tab(DockTabPath),
    Group {
        group: DockGroup,
        root: Box<DockNode>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockFloating {
    pub window: DockWindow,
    pub root: Option<DockNode>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockNodes {
    pub main: Option<DockNode>,
    pub windows: Vec<DockFloating>,
}

enum Built {
    Node(DockNode),
    Entry(DockEntry),
    Window(DockFloating),
}

impl DockTabPath {
    pub fn own(tab: u64) -> Self {
        Self {
            via: Vec::new(),
            tab,
        }
    }

    pub fn is_own(&self) -> bool {
        self.via.is_empty()
    }

    pub fn through(mut self, child: ChildId) -> Self {
        self.via.insert(0, child);
        self
    }

    pub fn within(&self, child: ChildId) -> Option<Self> {
        let (first, rest) = self.via.split_first()?;
        (*first == child).then(|| Self {
            via: rest.to_vec(),
            tab: self.tab,
        })
    }

    fn validate(&self) -> Result<(), DecodeError> {
        if self.via.len() > MAX_DOCK_NESTING {
            Err(DecodeError::LimitExceeded("dock nesting"))
        } else {
            Ok(())
        }
    }
}

impl DockNode {
    fn tabs<'a>(&'a self, out: &mut Vec<&'a DockTabPath>) {
        match self {
            Self::Split { first, second, .. } => {
                first.tabs(out);
                second.tabs(out);
            }
            Self::Pane { entries, .. } => {
                for entry in entries {
                    match entry {
                        DockEntry::Tab(tab) => out.push(tab),
                        DockEntry::Group { root, .. } => root.tabs(out),
                    }
                }
            }
        }
    }

    fn keys<'a>(&'a self, out: &mut Vec<(&'static str, &'a str)>) {
        match self {
            Self::Split {
                split,
                first,
                second,
            } => {
                out.push(("split", &split.key));
                first.keys(out);
                second.keys(out);
            }
            Self::Pane { pane, entries } => {
                out.push(("pane", &pane.key));
                for entry in entries {
                    if let DockEntry::Group { group, root } = entry {
                        out.push(("group", &group.key));
                        root.keys(out);
                    }
                }
            }
        }
    }

    fn groups<'a>(&'a self, out: &mut Vec<&'a DockGroup>) {
        match self {
            Self::Split { first, second, .. } => {
                first.groups(out);
                second.groups(out);
            }
            Self::Pane { entries, .. } => {
                for entry in entries {
                    if let DockEntry::Group { group, root } = entry {
                        out.push(group);
                        root.groups(out);
                    }
                }
            }
        }
    }

    fn panes<'a>(&'a self, out: &mut Vec<&'a DockPane>) {
        match self {
            Self::Split { first, second, .. } => {
                first.panes(out);
                second.panes(out);
            }
            Self::Pane { pane, entries } => {
                out.push(pane);
                for entry in entries {
                    if let DockEntry::Group { root, .. } = entry {
                        root.panes(out);
                    }
                }
            }
        }
    }

    fn flatten(&self, depth: u32, out: &mut Vec<DockItem>) {
        match self {
            Self::Split {
                split,
                first,
                second,
            } => {
                out.push(item(depth, DockItemKind::Split(split.clone())));
                first.flatten(depth + 1, out);
                second.flatten(depth + 1, out);
            }
            Self::Pane { pane, entries } => {
                out.push(item(depth, DockItemKind::Pane(pane.clone())));
                for entry in entries {
                    match entry {
                        DockEntry::Tab(tab) => {
                            out.push(item(depth + 1, DockItemKind::Tab(tab.clone())));
                        }
                        DockEntry::Group { group, root } => {
                            out.push(item(depth + 1, DockItemKind::Group(group.clone())));
                            root.flatten(depth + 2, out);
                        }
                    }
                }
            }
        }
    }
}

fn item(depth: u32, kind: DockItemKind) -> DockItem {
    DockItem { depth, kind }
}

impl DockNodes {
    pub fn tabs(&self) -> Vec<&DockTabPath> {
        let mut tabs = Vec::new();
        for root in self.roots() {
            root.tabs(&mut tabs);
        }
        tabs
    }

    fn roots(&self) -> impl Iterator<Item = &DockNode> {
        self.main.iter().chain(
            self.windows
                .iter()
                .filter_map(|window| window.root.as_ref()),
        )
    }

    fn keys(&self) -> Vec<(&'static str, &str)> {
        let mut keys = Vec::new();
        for window in &self.windows {
            keys.push(("window", window.window.key.as_str()));
        }
        for root in self.roots() {
            root.keys(&mut keys);
        }
        keys
    }

    pub fn panes(&self) -> Vec<&DockPane> {
        let mut panes = Vec::new();
        for root in self.roots() {
            root.panes(&mut panes);
        }
        panes
    }

    pub fn groups(&self) -> Vec<&DockGroup> {
        let mut groups = Vec::new();
        for root in self.roots() {
            root.groups(&mut groups);
        }
        groups
    }

    fn spliced(&self) -> bool {
        self.groups().iter().any(|group| group.child.is_some())
    }
}

impl DockTree {
    pub fn nest(&self) -> Result<DockNodes, DecodeError> {
        if let Some(focus) = &self.focus {
            focus.validate()?;
        }
        let built = nesting::nest_within(
            self.items.clone(),
            (MAX_DOCK_DEPTH, "dock depth"),
            |item| item.depth,
            |item, children| built(item.kind, children),
        )?;
        let mut nodes = DockNodes::default();
        for top in built {
            match top {
                Built::Node(node) if nodes.main.is_none() => nodes.main = Some(node),
                Built::Window(window) => nodes.windows.push(window),
                Built::Node(_) | Built::Entry(_) => return Err(DecodeError::MalformedPayload),
            }
        }
        let tabs = nodes.tabs();
        if tabs.iter().collect::<HashSet<_>>().len() != tabs.len() {
            return Err(DecodeError::MalformedPayload);
        }
        Ok(nodes)
    }

    pub fn flatten(nodes: &DockNodes, focus: Option<DockTabPath>) -> Self {
        let mut items = Vec::new();
        if let Some(main) = &nodes.main {
            main.flatten(0, &mut items);
        }
        for window in &nodes.windows {
            items.push(item(0, DockItemKind::Window(window.window.clone())));
            if let Some(root) = &window.root {
                root.flatten(1, &mut items);
            }
        }
        Self { items, focus }
    }
}

fn built(kind: DockItemKind, children: Vec<Built>) -> Result<Built, DecodeError> {
    match kind {
        DockItemKind::Split(split) => {
            string(&split.key)?;
            let valid = match split.size {
                DockSplitSize::Fraction(fraction) => {
                    fraction.is_finite() && (0.0..=1.0).contains(&fraction)
                }
                DockSplitSize::First(points) | DockSplitSize::Second(points) => {
                    points.is_finite() && points >= 0.0
                }
            };
            if !valid {
                return Err(DecodeError::MalformedPayload);
            }
            let [Built::Node(first), Built::Node(second)] =
                <[Built; 2]>::try_from(children).map_err(|_| DecodeError::MalformedPayload)?
            else {
                return Err(DecodeError::MalformedPayload);
            };
            Ok(Built::Node(DockNode::Split {
                split,
                first: Box::new(first),
                second: Box::new(second),
            }))
        }
        DockItemKind::Pane(pane) => {
            string(&pane.key)?;
            if let Some(area) = &pane.area {
                string(area)?;
            }
            if let Some(empty) = &pane.empty {
                empty.validate()?;
            }
            if !(pane.sidebar.is_finite() && pane.sidebar >= 0.0) {
                return Err(DecodeError::MalformedPayload);
            }
            let entries = children
                .into_iter()
                .map(|child| match child {
                    Built::Entry(entry) => Ok(entry),
                    Built::Node(_) | Built::Window(_) => Err(DecodeError::MalformedPayload),
                })
                .collect::<Result<Vec<_>, _>>()?;
            if pane
                .active
                .is_some_and(|active| active as usize >= entries.len().max(1))
            {
                return Err(DecodeError::MalformedPayload);
            }
            Ok(Built::Node(DockNode::Pane { pane, entries }))
        }
        DockItemKind::Tab(tab) if children.is_empty() => {
            tab.validate()?;
            Ok(Built::Entry(DockEntry::Tab(tab)))
        }
        DockItemKind::Group(group) => {
            string(&group.key)?;
            if let Some(host) = &group.host {
                host.validate()?;
            }
            let [Built::Node(root)] =
                <[Built; 1]>::try_from(children).map_err(|_| DecodeError::MalformedPayload)?
            else {
                return Err(DecodeError::MalformedPayload);
            };
            Ok(Built::Entry(DockEntry::Group {
                group,
                root: Box::new(root),
            }))
        }
        DockItemKind::Window(window) => {
            string(&window.key)?;
            match window.opens {
                DockWindowOpening::At(rect) => finite(rect)?,
                DockWindowOpening::Sized(size) | DockWindowOpening::Filling(size) => {
                    finite(Rect::from_min_size(Pos2::ZERO, size))?;
                }
            }
            let mut children = children.into_iter();
            let root = match (children.next(), children.next()) {
                (None, _) => None,
                (Some(Built::Node(root)), None) => Some(root),
                _ => return Err(DecodeError::MalformedPayload),
            };
            Ok(Built::Window(DockFloating { window, root }))
        }
        DockItemKind::Tab(_) => Err(DecodeError::MalformedPayload),
    }
}

fn finite(rect: Rect) -> Result<(), DecodeError> {
    let values = [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
    if values.iter().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(DecodeError::MalformedPayload)
    }
}

impl DockDeclaration {
    pub fn tab(&self, tab: &DockTabPath) -> Option<&DockTab> {
        self.tabs.iter().find(|declared| declared.tab == *tab)
    }

    /// This as it is sent after `before`: without the pixels of the pictures that one has.
    pub fn sent_after(mut self, before: Option<&Self>) -> Self {
        for picture in self.pictures_mut() {
            if before.is_some_and(|before| before.pixels(picture.name).is_some()) {
                picture.pixels = None;
            }
        }
        self
    }

    /// This, `sent_after` the one before it, `before`, whole again.
    pub fn heard_after(mut self, before: Option<&Self>) -> Self {
        for picture in self.pictures_mut() {
            if picture.pixels.is_none() {
                let held = before.and_then(|before| before.pixels(picture.name));
                picture.pixels = held.cloned();
            }
        }
        self
    }

    fn pictures_mut(&mut self) -> impl Iterator<Item = &mut DockPicture> {
        self.tabs.iter_mut().filter_map(|tab| tab.picture.as_mut())
    }

    fn pixels(&self, name: u64) -> Option<&crate::Picture> {
        let pictures = self.tabs.iter().filter_map(|tab| tab.picture.as_ref());
        let mut named = pictures.filter(|picture| picture.name == name);
        named.find_map(|picture| picture.pixels.as_ref())
    }

    pub fn nest(&self) -> Result<DockNodes, DecodeError> {
        let nodes = self.tree.nest()?;
        let keys = nodes.keys();
        if keys.iter().any(|(_, key)| key.is_empty())
            || keys.iter().collect::<HashSet<_>>().len() != keys.len()
            || nodes
                .panes()
                .iter()
                .any(|pane| pane.area.as_ref().is_some_and(|area| *area != pane.key))
        {
            return Err(DecodeError::MalformedPayload);
        }
        collection(self.tabs.len())?;
        for tab in &self.tabs {
            tab.tab.validate()?;
            string(&tab.key)?;
            string(&tab.title)?;
            string(&tab.glyph)?;
            for said in [&tab.group, &tab.notice].into_iter().flatten() {
                string(said)?;
            }
            let picture = tab.picture.as_ref();
            let pixels = picture.and_then(|picture| picture.pixels.as_ref());
            if !pixels.is_none_or(crate::Picture::whole) {
                return Err(DecodeError::MalformedPayload);
            }
        }
        let declared: HashSet<&DockTabPath> = self.tabs.iter().map(|tab| &tab.tab).collect();
        let keys: HashSet<&str> = self.tabs.iter().map(|tab| tab.key.as_str()).collect();
        // A tab a group took the place of is described too, so the group can stand for it.
        let hosts = nodes
            .groups()
            .into_iter()
            .filter_map(|group| group.host.as_ref());
        let held: HashSet<&DockTabPath> = nodes.tabs().into_iter().chain(hosts).collect();
        if declared.len() != self.tabs.len()
            || keys.len() != self.tabs.len()
            || keys.contains("")
            || declared != held
        {
            return Err(DecodeError::MalformedPayload);
        }
        collection(self.dialogs.len())?;
        let mut bodies: HashSet<&DockTabPath> = HashSet::default();
        for dialog in &self.dialogs {
            dialog.tab.validate()?;
            dialog.parent.validate()?;
            string(&dialog.title)?;
            if let Some(notice) = &dialog.notice {
                string(notice)?;
            }
            string(&dialog.glyph)?;
            let size = [dialog.size.x, dialog.size.y];
            if !size.iter().all(|side| side.is_finite() && *side >= 0.0) {
                return Err(DecodeError::MalformedPayload);
            }
            if held.contains(&dialog.tab) || !bodies.insert(&dialog.tab) {
                return Err(DecodeError::MalformedPayload);
            }
        }
        for empty in nodes.panes().iter().filter_map(|pane| pane.empty.as_ref()) {
            if held.contains(empty) || !bodies.insert(empty) {
                return Err(DecodeError::MalformedPayload);
            }
        }
        collection(self.bars.len())?;
        let mut bar_keys: HashSet<&str> = HashSet::default();
        for bar in &self.bars {
            bar.validate()?;
            string(&bar.key)?;
            string(&bar.kind)?;
            let size = [bar.size.x, bar.size.y];
            if !size.iter().all(|side| side.is_finite() && *side >= 0.0)
                || bar.key.is_empty()
                || keys.contains(bar.key.as_str())
                || !bar_keys.insert(&bar.key)
                || bar
                    .owner
                    .as_ref()
                    .is_some_and(|owner| !held.contains(owner))
                || held.contains(&bar.tab)
                || !bodies.insert(&bar.tab)
            {
                return Err(DecodeError::MalformedPayload);
            }
        }
        Ok(nodes)
    }

    pub fn bar(&self, tab: &DockTabPath) -> Option<&DockBar> {
        self.bars.iter().find(|bar| bar.tab == *tab)
    }

    pub fn dialog(&self, tab: &DockTabPath) -> Option<&crate::DockDialog> {
        self.dialogs.iter().find(|dialog| dialog.tab == *tab)
    }

    pub fn shows_body(&self, tab: &DockTabPath) -> bool {
        self.dialog(tab).is_some()
            || self.bar(tab).is_some()
            || self.nest().is_ok_and(|nodes| {
                nodes
                    .panes()
                    .iter()
                    .any(|pane| pane.empty.as_ref() == Some(tab))
            })
    }

    pub fn validate(&self) -> Result<(), DecodeError> {
        self.nest().map(|_| ())
    }

    pub fn validate_own(&self) -> Result<(), DecodeError> {
        let nodes = self.nest()?;
        let bodies_own =
            self.dialogs
                .iter()
                .all(|dialog| dialog.tab.is_own() && dialog.parent.is_own())
                && nodes
                    .panes()
                    .iter()
                    .filter_map(|pane| pane.empty.as_ref())
                    .all(DockTabPath::is_own)
                && self.bars.iter().all(|bar| {
                    bar.tab.is_own() && bar.owner.as_ref().is_none_or(DockTabPath::is_own)
                });
        if nodes.tabs().iter().all(|tab| tab.is_own()) && !nodes.spliced() && bodies_own {
            Ok(())
        } else {
            Err(DecodeError::MalformedPayload)
        }
    }
}

impl DockLayout {
    pub fn validate(&self) -> Result<(), DecodeError> {
        self.tree.nest()?;
        collection(self.homes.len())?;
        self.homes.iter().try_for_each(DockHome::validate)?;
        collection(self.bars.len())?;
        self.bars.iter().try_for_each(DockPlacedBar::validate)?;
        collection(self.outside.len())?;
        self.outside.iter().try_for_each(DockOutside::validate)?;
        collection(self.unlocked.len())?;
        self.unlocked.iter().try_for_each(DockPlace::validate)?;
        collection(self.compact.len())?;
        self.compact.iter().try_for_each(DockCompact::validate)?;
        collection(self.auto_hidden.len())?;
        let mut bands = self.auto_hidden.iter();
        bands.try_for_each(|band| named(&band.display))
    }
}

/// A display's name, where there is one.
fn named(display: &Option<String>) -> Result<(), DecodeError> {
    display.as_deref().map_or(Ok(()), string)
}

impl DockCompact {
    fn validate(&self) -> Result<(), DecodeError> {
        self.stage.validate()?;
        if let Some(shown) = &self.shown {
            shown.validate()?;
        }
        let finite = |points: Option<f32>| points.is_none_or(f32::is_finite);
        match finite(self.portrait) && finite(self.landscape) {
            true => Ok(()),
            false => Err(DecodeError::MalformedPayload),
        }
    }
}

impl DockBarPlacement {
    fn validate(&self) -> Result<(), DecodeError> {
        match self {
            Self::Over(_) | Self::Beside(_) => Ok(()),
            Self::Window(window) if window.origin.x.is_finite() && window.origin.y.is_finite() => {
                Ok(())
            }
            Self::Window(_) => Err(DecodeError::MalformedPayload),
        }
    }
}

impl DockBar {
    fn validate(&self) -> Result<(), DecodeError> {
        self.tab.validate()?;
        if let Some(owner) = &self.owner {
            owner.validate()?;
        }
        if let Some(pane) = &self.pane {
            pane.validate()?;
        }
        named(&self.display)?;
        self.placement.validate()
    }
}

impl DockPlacedBar {
    fn validate(&self) -> Result<(), DecodeError> {
        self.bar.validate()?;
        if let Some(owner) = &self.owner {
            owner.validate()?;
        }
        if let Some(pane) = &self.pane {
            pane.validate()?;
        }
        named(&self.home)?;
        named(&self.display)?;
        self.placement.validate()
    }
}

impl DockOutside {
    fn validate(&self) -> Result<(), DecodeError> {
        self.tab.validate()?;
        match &self.place {
            DockOutsidePlace::Pane(pane) => string(&pane.key),
            DockOutsidePlace::Window(rect) => finite(*rect),
        }
    }
}

impl DockHome {
    fn validate(&self) -> Result<(), DecodeError> {
        self.tab.validate()?;
        self.place.validate()
    }
}

impl DockPlace {
    fn validate(&self) -> Result<(), DecodeError> {
        match self {
            DockPlace::Area(key) | DockPlace::Group(key) => string(key),
        }
    }
}

impl DockPicture {
    pub fn of(pixels: crate::Picture) -> Self {
        let seen = (pixels.width, pixels.height, &pixels.rgba);
        Self {
            name: State::default().hash_one(seen),
            pixels: Some(pixels),
        }
    }
}

impl crate::Picture {
    /// Whether it has pixels, and as many as it says.
    pub fn whole(&self) -> bool {
        let pixels = u64::from(self.width) * u64::from(self.height);
        pixels > 0 && pixels.checked_mul(4) == Some(self.rgba.len() as u64)
    }
}

impl DockPlacedWindow {
    fn validate(&self) -> Result<(), DecodeError> {
        self.tab.validate()?;
        match &self.place {
            DockWindowPlace::Hidden | DockWindowPlace::Snapped(_) => Ok(()),
            DockWindowPlace::At(at) => finite(at.rect),
        }
    }
}

impl DockHosted {
    pub fn validate(&self) -> Result<(), DecodeError> {
        self.layout.validate()?;
        for tabs in [&self.tabs, &self.visible] {
            collection(tabs.len())?;
            tabs.iter().try_for_each(DockTabPath::validate)?;
        }
        collection(self.covers.len())?;
        for cover in &self.covers {
            cover.tab.validate()?;
            finite(cover.rect)?;
        }
        collection(self.areas.len())?;
        for area in &self.areas {
            string(&area.name)?;
            finite(area.rect)?;
        }
        collection(self.windows.len())?;
        self.windows
            .iter()
            .try_for_each(DockPlacedWindow::validate)?;
        if let Some(called) = &self.called {
            called.tab.validate()?;
        }
        [&self.focused, &self.shown, &self.fullscreen]
            .into_iter()
            .flatten()
            .try_for_each(DockTabPath::validate)
    }
}

impl DockRequest {
    pub fn validate(&self) -> Result<(), DecodeError> {
        match self {
            Self::Show(tab) => tab.validate(),
            Self::Restore(layout) => layout.validate(),
            Self::Fullscreen(tab) => tab.as_ref().map_or(Ok(()), DockTabPath::validate),
            Self::PlaceBar(place) => {
                place.bar.validate()?;
                place
                    .placement
                    .as_ref()
                    .map_or(Ok(()), DockBarPlacement::validate)
            }
            Self::HideBar(hide) => hide.bar.validate(),
            Self::PlaceWindow(window) => window.validate(),
            Self::MoveBar(moved) => {
                moved.bar.validate()?;
                match moved.at.x.is_finite() && moved.at.y.is_finite() {
                    true => Ok(()),
                    false => Err(DecodeError::MalformedPayload),
                }
            }
        }
    }
}

impl DockMessage {
    pub fn validate(&self) -> Result<(), DecodeError> {
        match self {
            Self::Declare(declare) => declare
                .declaration
                .as_ref()
                .map_or(Ok(()), DockDeclaration::validate_own),
            Self::Request(request) => request.request.validate(),
            Self::Host(host) => match &host.hold {
                DockHold::Hosted(hosted) => hosted.validate(),
                DockHold::Placing | DockHold::Released => Ok(()),
            },
            Self::Close(close) => close.tab.validate(),
        }
    }
}

impl DockUpdate {
    pub fn validate(&self) -> Result<(), DecodeError> {
        match self {
            Self::Hosted(hosted) => hosted.as_ref().map_or(Ok(()), DockHosted::validate),
            Self::Close(tab) => tab.validate(),
            Self::Child(child) => child
                .declaration
                .as_ref()
                .map_or(Ok(()), DockDeclaration::validate),
            Self::ChildRequest(request) => {
                if request.owner.len() > MAX_DOCK_NESTING {
                    return Err(DecodeError::LimitExceeded("dock nesting"));
                }
                request.request.validate()
            }
        }
    }

    /// Adds `update` to `updates`, which wait to be told: the latest of a view's or a child's dock
    /// replaces the one before.
    pub fn queue(updates: &mut Vec<Self>, mut update: Self) {
        // One still waiting is never heard, so the one in its place has the pictures it brought.
        if let Self::Child(child) = &mut update
            && let Some(Self::Child(waiting)) = updates
                .iter()
                .find(|waiting| matches!(waiting, Self::Child(held) if held.child == child.child))
        {
            let before = waiting.declaration.as_ref();
            child.declaration = child.declaration.take().map(|now| now.heard_after(before));
        }
        match &update {
            Self::Hosted(hosted) => updates.retain(
                |waiting| !matches!(waiting, Self::Hosted(held) if held.view == hosted.view),
            ),
            Self::Child(child) => updates.retain(
                |waiting| !matches!(waiting, Self::Child(held) if held.child == child.child),
            ),
            Self::Close(_) | Self::ChildRequest(_) => {}
        }
        updates.push(update);
    }
}
