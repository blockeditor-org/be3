use crate::{
    ChildId, DockArranged, DockBar, DockCalled, DockCarriedBar, DockCompact, DockCover,
    DockDeclaration, DockHosted, DockOpen, DockOpener, DockPlacedBar, DockPlacedWindow,
    DockRequest, DockTab, DockTabPath,
};

pub fn dock_prefix(host_key: &str, block: uuid::Uuid) -> String {
    format!("{host_key}/{}", block.simple())
}

fn prefixed(prefix: &str, key: &str) -> String {
    match key.is_empty() {
        true => String::new(),
        false => format!("{prefix}/{key}"),
    }
}

impl DockDeclaration {
    /// Adds what `inner` declares, whose dock `child` is joined in place of the tab `host`, as
    /// this one's. `lent` is the first tab of that dock, which the bars of the tab it took the
    /// place of are of now, and its own. Whether there is such a tab.
    pub fn splice(
        &mut self,
        host: u64,
        child: ChildId,
        prefix: &str,
        inner: &DockDeclaration,
        lent: Option<DockTabPath>,
    ) -> bool {
        let host = DockTabPath::own(host);
        if self.tab(&host).is_none() {
            return false;
        }
        let lent = lent.map(|tab| tab.through(child));
        self.tabs.extend(inner.tabs.iter().map(|tab| DockTab {
            tab: tab.tab.clone().through(child),
            side_pane_of: tab.side_pane_of.clone().map(|of| of.through(child)),
            key: prefixed(prefix, &tab.key),
            ..tab.clone()
        }));
        self.groups.extend(inner.groups.iter().map(|group| {
            let mut group = group.clone();
            group.via.insert(0, child);
            group
        }));
        self.dialogs
            .extend(inner.dialogs.iter().map(|dialog| crate::DockDialog {
                tab: dialog.tab.clone().through(child),
                parent: dialog.parent.clone().through(child),
                ..dialog.clone()
            }));
        let closed = inner.closed.iter();
        self.closed
            .extend(closed.map(|closed| crate::DockClosedTab {
                tab: closed.tab.clone().through(child),
                ..closed.clone()
            }));
        let lifted = inner.lifted.iter();
        self.lifted
            .extend(lifted.map(|lifted| crate::DockLiftedTab {
                tab: lifted.tab.clone().through(child),
                ..lifted.clone()
            }));
        self.bars.retain_mut(|bar| {
            if bar.owner.as_ref() != Some(&host) {
                return true;
            }
            bar.owner.clone_from(&lent);
            lent.is_some()
        });
        self.bars.extend(inner.bars.iter().filter_map(|bar| {
            let owner = match &bar.owner {
                Some(owner) => owner.clone().through(child),
                None => lent.clone()?,
            };
            Some(DockBar {
                tab: bar.tab.clone().through(child),
                key: prefixed(prefix, &bar.key),
                owner: Some(owner),
                like: bar.like.clone().map(|like| like.through(child)),
                ..bar.clone()
            })
        }));
        true
    }

    pub fn splice_bars(
        &mut self,
        host: Option<u64>,
        child: ChildId,
        prefix: &str,
        inner: &DockDeclaration,
        stays: impl Fn(&DockBar) -> bool,
    ) {
        let host = host.map(DockTabPath::own);
        self.bars.retain(|bar| {
            let elsewhere = host.is_some() && bar.owner != host;
            elsewhere || stays(bar)
        });
        self.bars.extend(inner.bars.iter().map(|bar| {
            DockBar {
                tab: bar.tab.clone().through(child),
                key: prefixed(prefix, &bar.key),
                owner: host
                    .clone()
                    .or_else(|| bar.owner.clone().map(|owner| owner.through(child))),
                like: bar.like.clone().map(|like| like.through(child)),
                ..bar.clone()
            }
        }));
    }
}

/// `arranged` with the tabs `tab` has names for.
fn arranged_as(
    arranged: &DockArranged,
    tab: &dyn Fn(&DockTabPath) -> Option<DockTabPath>,
) -> DockArranged {
    let bars = arranged.bars.iter().filter_map(|bar| {
        Some(DockPlacedBar {
            bar: tab(&bar.bar)?,
            owner: match &bar.owner {
                Some(owner) => Some(tab(owner)?),
                None => None,
            },
            ..bar.clone()
        })
    });
    let compact = arranged.compact.iter().filter_map(|compact| {
        Some(DockCompact {
            stage: tab(&compact.stage)?,
            shown: compact.shown.as_ref().and_then(tab),
            ..compact.clone()
        })
    });
    let openers = arranged.openers.iter().filter_map(|opener| {
        let (tab, from) = (tab(&opener.tab)?, tab(&opener.from)?);
        // Two tabs of a dock joined in place of one are both that one here.
        (tab != from).then_some(DockOpener {
            tab,
            from,
            going_back: opener.going_back,
        })
    });
    DockArranged {
        bars: bars.collect(),
        compact: compact.collect(),
        auto_hidden: None,
        openers: openers.collect(),
    }
}

impl DockRequest {
    pub fn through(&self, child: ChildId) -> DockRequest {
        match self {
            Self::Show(tab) => Self::Show(tab.clone().through(child)),
            Self::Open(open) => Self::Open(DockOpen {
                tab: open.tab.clone().through(child),
                from: open.from.clone().map(|from| from.through(child)),
            }),
            Self::GiveKeyboard(tab) => Self::GiveKeyboard(tab.clone().through(child)),
            Self::Arrange(arranged) => Self::Arrange(arranged_as(arranged, &|tab| {
                Some(tab.clone().through(child))
            })),
            Self::Fullscreen(fullscreen) => {
                Self::Fullscreen(fullscreen.clone().map(|tab| tab.through(child)))
            }
            Self::Switch => Self::Switch,
            Self::PlaceBar(place) => Self::PlaceBar(crate::DockBarPlace {
                bar: place.bar.clone().through(child),
                placement: place.placement,
            }),
            Self::MoveBar(moved) => Self::MoveBar(crate::DockBarMove {
                bar: moved.bar.clone().through(child),
                ..moved.clone()
            }),
            Self::HideBar(hide) => Self::HideBar(crate::DockBarHide {
                bar: hide.bar.clone().through(child),
                hidden: hide.hidden,
            }),
            Self::PlaceWindow(window) => Self::PlaceWindow(DockPlacedWindow {
                tab: window.tab.clone().through(child),
                place: window.place,
            }),
        }
    }
}

impl DockHosted {
    /// The part of it that is the instance's own, whose tabs `hosts` have docks joined in their
    /// place.
    pub fn own(&self, hosts: &[(ChildId, u64)]) -> DockHosted {
        let path = |tab: &DockTabPath| match tab.via.first() {
            None => Some(tab.clone()),
            Some(child) => {
                let host = hosts.iter().find(|(hosted, _)| hosted == child);
                host.map(|(_, tab)| DockTabPath::own(*tab))
            }
        };
        let own = |tab: &DockTabPath| tab.is_own().then(|| tab.clone());
        let mut tabs: Vec<DockTabPath> = self.tabs.iter().filter_map(own).collect();
        tabs.extend(
            hosts
                .iter()
                .map(|(_, tab)| DockTabPath::own(*tab))
                .filter(|tab| !self.tabs.contains(tab)),
        );
        let bars = self.arranged.bars.iter().filter(|bar| bar.bar.is_own());
        let bars = bars.cloned().collect();
        let bars = arranged_as(
            &DockArranged {
                bars,
                ..DockArranged::default()
            },
            &path,
        )
        .bars;
        DockHosted {
            arranged: DockArranged {
                bars,
                auto_hidden: self.arranged.auto_hidden.clone(),
                ..arranged_as(&self.arranged, &own)
            },
            tabs,
            focused: self.focused.as_ref().and_then(path),
            shown: self.shown.as_ref().and_then(path),
            visible: self.visible.iter().filter_map(own).collect(),
            fullscreen: self.fullscreen.as_ref().and_then(own),
            mode: self.mode,
            covers: self
                .covers
                .iter()
                .filter(|cover| cover.tab.is_own())
                .cloned()
                .collect(),
            areas: self.areas.clone(),
            windows: self.windows_as(&path),
            pointed: self.pointed,
            called: self.called_as(&path),
            carried: self.carried_as(&|bar| path(&own(bar)?)),
        }
    }

    pub fn frame_child(
        &self,
        child: ChildId,
        host: Option<u64>,
        owner: &dyn Fn(&DockTabPath) -> Option<Option<DockTabPath>>,
    ) -> DockHosted {
        let bars: Vec<DockPlacedBar> = self
            .arranged
            .bars
            .iter()
            .filter_map(|bar| {
                let tab = bar.bar.within(child)?;
                Some(DockPlacedBar {
                    owner: owner(&tab)?,
                    bar: tab,
                    ..bar.clone()
                })
            })
            .collect();
        let mut owners: Vec<DockTabPath> = Vec::new();
        for owner in bars.iter().filter_map(|bar| bar.owner.as_ref()) {
            if !owners.contains(owner) {
                owners.push(owner.clone());
            }
        }
        let covered = host.map(DockTabPath::own);
        let covers = self
            .covers
            .iter()
            .filter(|cover| covered.as_ref().is_none_or(|host| cover.tab == *host))
            .flat_map(|cover| {
                owners.iter().map(|tab| DockCover {
                    tab: tab.clone(),
                    rect: cover.rect,
                })
            })
            .collect();
        DockHosted {
            arranged: DockArranged {
                bars,
                ..DockArranged::default()
            },
            tabs: Vec::new(),
            focused: None,
            shown: None,
            visible: Vec::new(),
            fullscreen: None,
            mode: self.mode,
            covers,
            areas: Vec::new(),
            windows: Vec::new(),
            pointed: None,
            called: None,
            carried: self.carried_as(&|tab| tab.within(child)),
        }
    }

    /// The windows of the tabs `path` has names for, each tab once.
    fn windows_as(
        &self,
        path: &dyn Fn(&DockTabPath) -> Option<DockTabPath>,
    ) -> Vec<DockPlacedWindow> {
        let mut windows: Vec<DockPlacedWindow> = Vec::new();
        for window in &self.windows {
            if let Some(tab) = path(&window.tab)
                && windows.iter().all(|held| held.tab != tab)
            {
                windows.push(DockPlacedWindow {
                    tab,
                    place: window.place,
                });
            }
        }
        windows
    }

    fn called_as(&self, path: &dyn Fn(&DockTabPath) -> Option<DockTabPath>) -> Option<DockCalled> {
        let called = self.called.as_ref()?;
        Some(DockCalled {
            tab: path(&called.tab)?,
            count: called.count,
        })
    }

    fn carried_as(
        &self,
        path: &dyn Fn(&DockTabPath) -> Option<DockTabPath>,
    ) -> Option<DockCarriedBar> {
        let carried = self.carried.as_ref()?;
        Some(DockCarriedBar {
            bar: path(&carried.bar)?,
            ..carried.clone()
        })
    }

    pub fn own_dock_bars(&mut self, declaration: &DockDeclaration) {
        for bar in &mut self.arranged.bars {
            if declaration
                .bar(&bar.bar)
                .is_some_and(|declared| declared.owner.is_none())
            {
                bar.owner = None;
            }
        }
    }

    /// The part of it that is `child`'s, if it holds any tab of its.
    pub fn child(&self, child: ChildId) -> Option<DockHosted> {
        let within = |tab: &DockTabPath| tab.within(child);
        let tabs: Vec<DockTabPath> = self.tabs.iter().filter_map(within).collect();
        if tabs.is_empty() {
            return None;
        }
        let covers = self.covers.iter().filter_map(|cover| {
            Some(DockCover {
                tab: within(&cover.tab)?,
                rect: cover.rect,
            })
        });
        Some(DockHosted {
            arranged: arranged_as(&self.arranged, &within),
            tabs,
            focused: self.focused.as_ref().and_then(within),
            shown: self.shown.as_ref().and_then(within),
            visible: self.visible.iter().filter_map(within).collect(),
            fullscreen: self.fullscreen.as_ref().and_then(within),
            mode: self.mode,
            covers: covers.collect(),
            areas: Vec::new(),
            windows: Vec::new(),
            pointed: None,
            called: self.called_as(&within),
            carried: self.carried_as(&within),
        })
    }
}
