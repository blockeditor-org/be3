use std::hash::BuildHasher;

use be_lib_stable_hash::{HashSet, State};

use crate::{
    ChildId, DecodeError, DockArranged, DockBar, DockBarPlacement, DockCompact, DockDeclaration,
    DockGoTo, DockHold, DockHosted, DockMessage, DockNodeId, DockPicture, DockPlacedBar,
    DockPlacedWindow, DockRenamed, DockRequest, DockTab, DockTabEvent, DockTabPath, DockUpdate,
    DockWindowPlace, Rect, collection, string,
};

mod children;
mod splice;
mod tree;

pub use children::{ChildDocks, ChildTree};
pub use splice::dock_prefix;
pub use tree::{DockRefusal, HeldTree, OwnedTree};

pub const MAX_DOCK_NESTING: usize = 16;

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

    pub fn validate(&self) -> Result<(), DecodeError> {
        collection(self.tabs.len())?;
        for tab in &self.tabs {
            tab.tab.validate()?;
            tab.node.validate()?;
            tab.within.as_ref().map_or(Ok(()), DockNodeId::validate)?;
            tab.side_pane_of
                .as_ref()
                .map_or(Ok(()), DockTabPath::validate)?;
            string(&tab.key)?;
            string(&tab.title)?;
            string(&tab.glyph)?;
            collection(tab.path.len())?;
            for place in &tab.path {
                string(&place.title)?;
                string(&place.glyph)?;
            }
            for said in [&tab.group, &tab.notice].into_iter().flatten() {
                string(said)?;
            }
            let picture = tab.picture.as_ref();
            let pixels = picture.and_then(|picture| picture.pixels.as_ref());
            if !pixels.is_none_or(crate::Picture::whole) {
                return Err(DecodeError::MalformedPayload);
            }
        }
        self.focus.as_ref().map_or(Ok(()), DockTabPath::validate)?;
        collection(self.groups.len())?;
        for group in &self.groups {
            if group.via.len() > MAX_DOCK_NESTING {
                return Err(DecodeError::LimitExceeded("dock nesting"));
            }
            group.node.validate()?;
            string(&group.title)?;
        }
        let declared: HashSet<&DockTabPath> = self.tabs.iter().map(|tab| &tab.tab).collect();
        let keys: HashSet<&str> = self.tabs.iter().map(|tab| tab.key.as_str()).collect();
        if declared.len() != self.tabs.len() || keys.len() != self.tabs.len() || keys.contains("") {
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
            if !size.iter().all(|side| side.is_finite() && *side >= 0.0)
                || declared.contains(&dialog.tab)
                || !bodies.insert(&dialog.tab)
            {
                return Err(DecodeError::MalformedPayload);
            }
        }
        collection(self.bars.len())?;
        let mut bar_keys: HashSet<&str> = HashSet::default();
        for bar in &self.bars {
            bar.validate()?;
            string(&bar.key)?;
            let size = [bar.size.x, bar.size.y];
            let owner = bar.owner.as_ref();
            if !size.iter().all(|side| side.is_finite() && *side >= 0.0)
                || bar.key.is_empty()
                || keys.contains(bar.key.as_str())
                || !bar_keys.insert(&bar.key)
                || owner.is_some_and(|owner| !declared.contains(owner))
                || declared.contains(&bar.tab)
                || !bodies.insert(&bar.tab)
            {
                return Err(DecodeError::MalformedPayload);
            }
        }
        collection(self.closed.len())?;
        for closed in &self.closed {
            closed.tab.validate()?;
            string(&closed.title)?;
            string(&closed.glyph)?;
            if declared.contains(&closed.tab) || !bodies.insert(&closed.tab) {
                return Err(DecodeError::MalformedPayload);
            }
        }
        collection(self.lifted.len())?;
        for lifted in &self.lifted {
            lifted.tab.validate()?;
            string(&lifted.title)?;
            string(&lifted.glyph)?;
        }
        Ok(())
    }

    pub fn bar(&self, tab: &DockTabPath) -> Option<&DockBar> {
        self.bars.iter().find(|bar| bar.tab == *tab)
    }

    pub fn dialog(&self, tab: &DockTabPath) -> Option<&crate::DockDialog> {
        self.dialogs.iter().find(|dialog| dialog.tab == *tab)
    }

    /// Whether `tab` is a dialog's or a bar's body.
    pub fn shows_body(&self, tab: &DockTabPath) -> bool {
        self.dialog(tab).is_some() || self.bar(tab).is_some()
    }

    pub fn validate_own(&self) -> Result<(), DecodeError> {
        self.validate()?;
        let bars = self.bars.iter();
        let own = self.tabs.iter().all(|tab| {
            tab.tab.is_own() && tab.side_pane_of.as_ref().is_none_or(DockTabPath::is_own)
        }) && self.focus.as_ref().is_none_or(DockTabPath::is_own)
            && self.groups.iter().all(|group| group.via.is_empty())
            && self.closed.iter().all(|closed| closed.tab.is_own())
            && self.lifted.iter().all(|lifted| lifted.tab.is_own())
            && (self.dialogs.iter()).all(|dialog| dialog.tab.is_own() && dialog.parent.is_own())
            && bars
                .into_iter()
                .all(|bar| bar.tab.is_own() && bar.owner.as_ref().is_none_or(DockTabPath::is_own));
        own.then_some(()).ok_or(DecodeError::MalformedPayload)
    }
}

impl DockArranged {
    pub fn validate(&self) -> Result<(), DecodeError> {
        collection(self.bars.len())?;
        self.bars.iter().try_for_each(DockPlacedBar::validate)?;
        collection(self.compact.len())?;
        self.compact.iter().try_for_each(DockCompact::validate)?;
        collection(self.auto_hidden.iter().flatten().count())?;
        let mut bands = self.auto_hidden.iter().flatten();
        bands.try_for_each(|band| named(&band.display))?;
        collection(self.openers.len())?;
        self.openers.iter().try_for_each(|opener| {
            opener.tab.validate()?;
            opener.from.validate()
        })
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
        if let Some(like) = &self.like {
            like.validate()?;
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
        named(&self.home)?;
        named(&self.display)?;
        self.placement.validate()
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
        self.arranged.validate()?;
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
            Self::Show(tab) | Self::GiveKeyboard(tab) => tab.validate(),
            Self::Open(open) => {
                open.tab.validate()?;
                open.from.as_ref().map_or(Ok(()), DockTabPath::validate)
            }
            Self::Arrange(arranged) => arranged.validate(),
            Self::Switch => Ok(()),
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
            Self::Edit(edited) => edited.edit.validate(),
            Self::ChildEdit(edited) => edited.edit.validate(),
            Self::Request(request) => request.request.validate(),
            Self::Host(host) => match &host.hold {
                DockHold::Hosted(hosted) => hosted.validate(),
                DockHold::Placing | DockHold::Released => Ok(()),
            },
            Self::Event(told) => told.event.tab().validate(),
        }
    }
}

impl DockTabEvent {
    pub fn tab(&self) -> &DockTabPath {
        match self {
            Self::Close(tab) | Self::Add(tab) | Self::Open(tab) => tab,
            Self::GoTo(to) => &to.tab,
            Self::Rename(renamed) => &renamed.tab,
        }
    }

    /// The same of `tab`.
    pub fn at(&self, tab: DockTabPath) -> Self {
        match self {
            Self::Close(_) => Self::Close(tab),
            Self::Add(_) => Self::Add(tab),
            Self::Open(_) => Self::Open(tab),
            Self::GoTo(to) => Self::GoTo(DockGoTo { tab, ..*to }),
            Self::Rename(renamed) => Self::Rename(DockRenamed {
                tab,
                name: renamed.name.clone(),
            }),
        }
    }
}

impl DockUpdate {
    pub fn validate(&self) -> Result<(), DecodeError> {
        match self {
            Self::Hosted(hosted) => hosted.as_ref().map_or(Ok(()), DockHosted::validate),
            Self::Event(event) => event.tab().validate(),
            Self::Child(child) => child
                .declaration
                .as_ref()
                .map_or(Ok(()), DockDeclaration::validate),
            Self::Edit(edit) => edit.validate(),
            Self::Joined(joined) => match joined.owner.len() > MAX_DOCK_NESTING {
                true => Err(DecodeError::LimitExceeded("dock nesting")),
                false => Ok(()),
            },
            Self::ChildEdit(edited) => edited.edit.validate(),
            Self::Left(_) => Ok(()),
            Self::ChildRequest(request) => request.request.validate(),
        }
    }

    /// Adds `update` to `updates`, which wait to be told: the latest of its own or a child's dock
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
            Self::Hosted(_) => updates.retain(|waiting| !matches!(waiting, Self::Hosted(_))),
            Self::Child(child) => updates.retain(
                |waiting| !matches!(waiting, Self::Child(held) if held.child == child.child),
            ),
            Self::Event(_)
            | Self::ChildRequest(_)
            | Self::Edit(_)
            | Self::Joined(_)
            | Self::ChildEdit(_)
            | Self::Left(_) => {}
        }
        updates.push(update);
    }
}
