use be_sdk_api as api;
use be_sdk_api::{DockTabPath, ViewState};
use beui::Image;
use beui::dock::{
    DockAlign, DockBarMove, DockBarPane, DockBarPlacement, DockCompact, DockDeclaration,
    DockDeclaredBar, DockDeclaredDialog, DockDeclaredGroup, DockDeclaredHost, DockDeclaredTab,
    DockDragStage, DockEdge, DockHosted, DockMode, DockOutside, DockOutsidePlace, DockRequest,
    DockSnap, DockSpec, DockSpecBar, DockSpecEntry, DockSpecHome, DockSpecNode, DockSpecPane,
    DockSpecPlace, DockSpecWindow, DockState, DockWindowPlace, SplitSize, TabId, joined_host,
    joined_key,
};
use beui::icons::Glyph;

use crate::Paths;

pub type PathOf<'a> = &'a dyn Fn(TabId) -> Option<DockTabPath>;
pub type TabOf<'a> = &'a mut dyn FnMut(&DockTabPath) -> Option<TabId>;

fn direction_to_api(direction: beui::Direction) -> api::DockDirection {
    match direction {
        beui::Direction::Horizontal => api::DockDirection::Horizontal,
        beui::Direction::Vertical => api::DockDirection::Vertical,
    }
}

fn direction_from_api(direction: api::DockDirection) -> beui::Direction {
    match direction {
        api::DockDirection::Horizontal => beui::Direction::Horizontal,
        api::DockDirection::Vertical => beui::Direction::Vertical,
    }
}

fn size_to_api(size: SplitSize) -> api::DockSplitSize {
    match size {
        SplitSize::Fraction(fraction) => api::DockSplitSize::Fraction(fraction),
        SplitSize::First(points) => api::DockSplitSize::First(points),
        SplitSize::Second(points) => api::DockSplitSize::Second(points),
    }
}

fn size_from_api(size: api::DockSplitSize) -> SplitSize {
    match size {
        api::DockSplitSize::Fraction(fraction) => SplitSize::Fraction(fraction),
        api::DockSplitSize::First(points) => SplitSize::First(points),
        api::DockSplitSize::Second(points) => SplitSize::Second(points),
    }
}

pub fn spec_panes(spec: &DockSpec) -> Vec<&DockSpecPane> {
    fn walk<'a>(node: &'a DockSpecNode, out: &mut Vec<&'a DockSpecPane>) {
        match node {
            DockSpecNode::Split { first, second, .. } => {
                walk(first, out);
                walk(second, out);
            }
            DockSpecNode::Pane(pane) => {
                out.push(pane);
                for entry in &pane.entries {
                    if let DockSpecEntry::Group { root, .. } = entry {
                        walk(root, out);
                    }
                }
            }
        }
    }
    let mut panes = Vec::new();
    for root in spec.main.iter().chain(
        spec.windows
            .iter()
            .filter_map(|window| window.root.as_ref()),
    ) {
        walk(root, &mut panes);
    }
    panes
}

pub type EmptyOf<'a> = &'a dyn Fn(&DockSpecPane) -> Option<DockTabPath>;

fn spec_node(node: &DockSpecNode, path: PathOf<'_>, empty: EmptyOf<'_>) -> api::DockNode {
    match node {
        DockSpecNode::Split {
            key,
            direction,
            size,
            first,
            second,
        } => api::DockNode::Split {
            split: api::DockSplit {
                key: key.clone(),
                direction: direction_to_api(*direction),
                size: size_to_api(*size),
            },
            first: Box::new(spec_node(first, path, empty)),
            second: Box::new(spec_node(second, path, empty)),
        },
        DockSpecNode::Pane(pane) => {
            let mut kept = Vec::new();
            let mut shown = None;
            for (index, entry) in pane.entries.iter().enumerate() {
                let entry = match entry {
                    DockSpecEntry::Tab(tab) => path(*tab).map(api::DockEntry::Tab),
                    DockSpecEntry::Group { key, pinned, root } => Some(api::DockEntry::Group {
                        group: api::DockGroup {
                            key: key.clone(),
                            pinned: *pinned,
                            child: None,
                            joined: None,
                            title: String::new(),
                        },
                        root: Box::new(spec_node(root, path, empty)),
                    }),
                };
                if let Some(entry) = entry {
                    if index == pane.active {
                        shown = Some(kept.len() as u32);
                    }
                    kept.push(entry);
                }
            }
            api::DockNode::Pane {
                pane: api::DockPane {
                    key: pane.key.clone(),
                    active: shown.or((!kept.is_empty()).then_some(0)),
                    vertical: pane.vertical,
                    icons_only: pane.icons_only,
                    sidebar: pane.sidebar,
                    keep: pane.keep,
                    area: pane.area.clone(),
                    empty: empty(pane),
                    bare: pane.bare,
                    hide_empty_bar: pane.hide_empty_bar,
                },
                entries: kept,
            }
        }
    }
}

/// Has each group say with `name` what the declaration says of it: its title
/// (`DockDeclaredGroup`), or the tab a joined dock took the place of (`DockDeclaredHost`).
fn name_groups(node: &mut api::DockNode, name: &dyn Fn(&mut api::DockGroup)) {
    match node {
        api::DockNode::Split { first, second, .. } => {
            name_groups(first, name);
            name_groups(second, name);
        }
        api::DockNode::Pane { entries, .. } => {
            for entry in entries {
                if let api::DockEntry::Group { group, root } = entry {
                    name(group);
                    name_groups(root, name);
                }
            }
        }
    }
}

fn spec_nodes(spec: &DockSpec, path: PathOf<'_>, empty: EmptyOf<'_>) -> api::DockNodes {
    api::DockNodes {
        main: spec.main.as_ref().map(|main| spec_node(main, path, empty)),
        windows: spec
            .windows
            .iter()
            .map(|window| api::DockFloating {
                window: api::DockWindow {
                    key: window.key.clone(),
                    rect: window.rect,
                    placed: window.placed.clone(),
                    hidden: window.hidden,
                },
                root: window
                    .root
                    .as_ref()
                    .map(|root| spec_node(root, path, empty)),
            })
            .collect(),
    }
}

pub fn declaration_to_api(
    declaration: &DockDeclaration,
    path: PathOf<'_>,
    empty: EmptyOf<'_>,
    size: &dyn Fn(TabId) -> beui::Vec2,
    kind: &dyn Fn(&str) -> String,
) -> api::DockDeclaration {
    let spec = &declaration.spec;
    let mut nodes = spec_nodes(spec, path, empty);
    let name = |group: &mut api::DockGroup| {
        if let Some(title) = declaration.group_title(&group.key) {
            group.title = title.to_owned();
        }
        let host = joined_host(&group.key).and_then(|host| declaration.host(host));
        group.joined = host.and_then(|host| {
            Some(api::DockJoinedTab {
                tab: path(host.tab.tab)?,
                shown: host.focus.and_then(path),
            })
        });
    };
    let windows = nodes.windows.iter_mut();
    let windows = windows.filter_map(|window| window.root.as_mut());
    for root in nodes.main.iter_mut().chain(windows) {
        name_groups(root, &name);
    }
    api::DockDeclaration {
        tree: api::DockTree::flatten(&nodes, spec.focus.and_then(path)),
        tabs: declaration
            .tabs
            .iter()
            .chain(declaration.hosts.iter().map(|host| &host.tab))
            .filter_map(|tab| {
                Some(api::DockTab {
                    tab: path(tab.tab)?,
                    key: tab.key.clone(),
                    title: tab.title.clone(),
                    glyph: tab
                        .icon
                        .map(|icon| icon.as_str().to_owned())
                        .unwrap_or_default(),
                    closable: tab.closable,
                    back_closes: tab.back_closes,
                    unread: tab.unread,
                    group: tab.group.clone(),
                    notice: tab.notice.clone(),
                    picture: tab.picture.as_ref().map(image_picture),
                    may_fullscreen: tab.may_fullscreen,
                    view: ViewState::default(),
                })
            })
            .collect(),
        dialogs: declaration
            .dialogs
            .iter()
            .filter_map(|dialog| {
                Some(api::DockDialog {
                    tab: path(dialog.tab)?,
                    parent: path(dialog.parent)?,
                    title: dialog.title.clone(),
                    notice: dialog.notice.clone(),
                    glyph: dialog
                        .icon
                        .map(|icon| icon.as_str().to_owned())
                        .unwrap_or_default(),
                    size: dialog.size,
                    modal: dialog.modal,
                    dismiss_on_outside_press: dialog.dismiss_on_outside_press,
                    closable: dialog.closable,
                })
            })
            .collect(),
        bars: declaration
            .bars
            .iter()
            .filter_map(|bar| {
                Some(api::DockBar {
                    tab: path(bar.tab)?,
                    key: bar.key.clone(),
                    kind: kind(&bar.kind),
                    owner: match bar.owner {
                        Some(owner) => Some(path(owner)?),
                        None => None,
                    },
                    placement: placement_to_api(bar.placement),
                    size: size(bar.tab),
                    pane: bar.pane.and_then(path),
                })
            })
            .collect(),
    }
}

fn api_node(node: &api::DockNode, tab: TabOf<'_>) -> DockSpecNode {
    match node {
        api::DockNode::Split {
            split,
            first,
            second,
        } => DockSpecNode::Split {
            key: split.key.clone(),
            direction: direction_from_api(split.direction),
            size: size_from_api(split.size),
            first: Box::new(api_node(first, tab)),
            second: Box::new(api_node(second, tab)),
        },
        api::DockNode::Pane { pane, entries } => {
            let mut kept = Vec::new();
            let mut active = 0;
            for (index, entry) in entries.iter().enumerate() {
                let entry = match entry {
                    api::DockEntry::Tab(path) => tab(path).map(DockSpecEntry::Tab),
                    api::DockEntry::Group { group, root } => Some(DockSpecEntry::Group {
                        key: group.key.clone(),
                        pinned: group.pinned,
                        root: Box::new(api_node(root, tab)),
                    }),
                };
                if let Some(entry) = entry {
                    if pane.active == Some(index as u32) {
                        active = kept.len();
                    }
                    kept.push(entry);
                }
            }
            DockSpecNode::Pane(DockSpecPane {
                key: pane.key.clone(),
                entries: kept,
                active,
                vertical: pane.vertical,
                icons_only: pane.icons_only,
                sidebar: pane.sidebar,
                keep: pane.keep,
                area: pane.area.clone(),
                bare: pane.bare,
                hide_empty_bar: pane.hide_empty_bar,
            })
        }
    }
}

fn nodes_spec(nodes: &api::DockNodes, tab: TabOf<'_>) -> DockSpec {
    DockSpec {
        main: nodes.main.as_ref().map(|main| api_node(main, tab)),
        windows: nodes
            .windows
            .iter()
            .map(|window| DockSpecWindow {
                key: window.window.key.clone(),
                rect: window.window.rect,
                placed: window.window.placed.clone(),
                hidden: window.window.hidden,
                root: window.root.as_ref().map(|root| api_node(root, tab)),
            })
            .collect(),
        ..DockSpec::default()
    }
}

fn each_group(node: &api::DockNode, each: &mut dyn FnMut(&api::DockGroup, &api::DockNode)) {
    match node {
        api::DockNode::Split { first, second, .. } => {
            each_group(first, each);
            each_group(second, each);
        }
        api::DockNode::Pane { entries, .. } => {
            for entry in entries {
                if let api::DockEntry::Group { group, root } = entry {
                    each(group, root);
                    each_group(root, each);
                }
            }
        }
    }
}

pub(crate) fn declaration_from_api(
    declaration: &api::DockDeclaration,
    paths: &mut Paths,
) -> Option<DockDeclaration> {
    let nodes = declaration.nest().ok()?;
    let spec = nodes_spec(&nodes, &mut |path| Some(paths.tab(path)));
    let bars = declaration.bars.iter().map(|bar| DockSpecBar {
        bar: paths.tab(&bar.tab),
        owner: bar.owner.as_ref().map(|owner| paths.tab(owner)),
        placement: placement_from_api(&bar.placement),
        hidden: false,
        pane: bar
            .pane
            .as_ref()
            .map(|pane| DockBarPane::own(paths.tab(pane))),
        slot: None,
    });
    let spec = DockSpec {
        bars: bars.collect(),
        ..spec
    };
    let spec = DockSpec {
        focus: declaration
            .tree
            .focus
            .as_ref()
            .map(|focus| paths.tab(focus)),
        ..spec
    };
    let mut tabs: Vec<DockDeclaredTab> = declaration
        .tabs
        .iter()
        .map(|tab| DockDeclaredTab {
            tab: paths.tab(&tab.tab),
            key: tab.key.clone(),
            title: tab.title.clone(),
            icon: Glyph::from_codepoint(&tab.glyph),
            picture: paths.picture(&tab.tab, tab.picture.as_ref()),
            closable: tab.closable,
            back_closes: tab.back_closes,
            unread: tab.unread,
            group: tab.group.clone(),
            notice: tab.notice.clone(),
            may_fullscreen: tab.may_fullscreen,
        })
        .collect();
    let dialogs = declaration
        .dialogs
        .iter()
        .map(|dialog| DockDeclaredDialog {
            tab: paths.tab(&dialog.tab),
            key: String::new(),
            parent: paths.tab(&dialog.parent),
            title: dialog.title.clone(),
            notice: dialog.notice.clone(),
            icon: Glyph::from_codepoint(&dialog.glyph),
            size: dialog.size,
            modal: dialog.modal,
            dismiss_on_outside_press: dialog.dismiss_on_outside_press,
            closable: dialog.closable,
        })
        .collect();
    let bars = declaration
        .bars
        .iter()
        .map(|bar| DockDeclaredBar {
            tab: paths.tab(&bar.tab),
            key: bar.key.clone(),
            kind: bar.kind.clone(),
            owner: bar.owner.as_ref().map(|owner| paths.tab(owner)),
            placement: placement_from_api(&bar.placement),
            pane: bar.pane.as_ref().map(|pane| paths.tab(pane)),
        })
        .collect();
    let mut hosts = Vec::new();
    // The groups of docks joined within one this dock holds, whose keys name no tab of it.
    let mut within = Vec::new();
    let mut find_hosts = |group: &api::DockGroup, root: &api::DockNode| {
        let Some(joined) = &group.joined else {
            return;
        };
        let host = paths.tab(&joined.tab);
        let Some(at) = tabs.iter().position(|tab| tab.tab == host) else {
            return;
        };
        let tab = tabs.remove(at);
        if group.key != joined_key(host) {
            within.push(DockDeclaredGroup {
                key: group.key.clone(),
                title: tab.title,
            });
        } else {
            hosts.push(DockDeclaredHost {
                tab,
                root: api_node(root, &mut |path| Some(paths.tab(path))),
                focus: joined.shown.as_ref().map(|shown| paths.tab(shown)),
            });
        }
    };
    let windows = nodes.windows.iter();
    let windows = windows.filter_map(|window| window.root.as_ref());
    for root in nodes.main.iter().chain(windows) {
        each_group(root, &mut find_hosts);
    }
    let groups = nodes
        .groups()
        .into_iter()
        .filter(|group| !group.title.is_empty())
        .map(|group| DockDeclaredGroup {
            key: group.key.clone(),
            title: group.title.clone(),
        })
        .chain(within)
        .collect();
    Some(DockDeclaration {
        spec,
        tabs,
        dialogs,
        bars,
        groups,
        hosts,
    })
}

pub fn spec_to_layout(spec: &DockSpec, path: PathOf<'_>) -> api::DockLayout {
    let nodes = spec_nodes(spec, path, &|_| None);
    api::DockLayout {
        tree: api::DockTree::flatten(&nodes, spec.focus.and_then(path)),
        homes: spec
            .homes
            .iter()
            .filter_map(|home| {
                Some(api::DockHome {
                    tab: path(home.tab)?,
                    place: api_place(&home.place),
                })
            })
            .collect(),
        bars: spec
            .bars
            .iter()
            .filter_map(|bar| {
                Some(api::DockPlacedBar {
                    bar: path(bar.bar)?,
                    owner: match bar.owner {
                        Some(owner) => Some(path(owner)?),
                        None => None,
                    },
                    placement: placement_to_api(bar.placement),
                    hidden: bar.hidden,
                    pane: bar
                        .pane
                        .as_ref()
                        .and_then(DockBarPane::resolved)
                        .and_then(path),
                })
            })
            .collect(),
        outside: spec
            .outside
            .iter()
            .filter_map(|outside| {
                Some(api::DockOutside {
                    tab: path(outside.tab)?,
                    place: match &outside.place {
                        DockOutsidePlace::Pane { key, index } => {
                            api::DockOutsidePlace::Pane(api::DockOutsidePane {
                                key: key.clone(),
                                index: *index as u32,
                            })
                        }
                        DockOutsidePlace::Window { rect } => api::DockOutsidePlace::Window(*rect),
                    },
                })
            })
            .collect(),
        unlocked: spec.unlocked.iter().map(api_place).collect(),
        compact: spec
            .compact
            .iter()
            .filter_map(|compact| {
                Some(api::DockCompact {
                    stage: path(compact.stage)?,
                    shown: compact.shown.and_then(path),
                    portrait: compact.portrait,
                    landscape: compact.landscape,
                    folded: compact.folded,
                })
            })
            .collect(),
        auto_hidden: spec.auto_hidden.iter().copied().map(edge_to_api).collect(),
    }
}

fn api_place(place: &DockSpecPlace) -> api::DockPlace {
    match place {
        DockSpecPlace::Area(area) => api::DockPlace::Area(area.clone()),
        DockSpecPlace::Group(group) => api::DockPlace::Group(group.clone()),
    }
}

fn spec_place(place: &api::DockPlace) -> DockSpecPlace {
    match place {
        api::DockPlace::Area(area) => DockSpecPlace::Area(area.clone()),
        api::DockPlace::Group(group) => DockSpecPlace::Group(group.clone()),
    }
}

pub fn layout_to_spec(layout: &api::DockLayout, tab: TabOf<'_>) -> DockSpec {
    let Ok(nodes) = layout.tree.nest() else {
        return DockSpec::default();
    };
    let spec = nodes_spec(&nodes, tab);
    DockSpec {
        focus: layout.tree.focus.as_ref().and_then(&mut *tab),
        homes: layout
            .homes
            .iter()
            .filter_map(|home| {
                Some(DockSpecHome {
                    tab: tab(&home.tab)?,
                    place: spec_place(&home.place),
                })
            })
            .collect(),
        bars: layout
            .bars
            .iter()
            .filter_map(|bar| {
                Some(DockSpecBar {
                    bar: tab(&bar.bar)?,
                    owner: match &bar.owner {
                        Some(owner) => Some(tab(owner)?),
                        None => None,
                    },
                    placement: placement_from_api(&bar.placement),
                    hidden: bar.hidden,
                    pane: bar.pane.as_ref().and_then(&mut *tab).map(DockBarPane::own),
                    slot: None,
                })
            })
            .collect(),
        outside: layout
            .outside
            .iter()
            .filter_map(|outside| {
                Some(DockOutside {
                    tab: tab(&outside.tab)?,
                    place: match &outside.place {
                        api::DockOutsidePlace::Pane(pane) => DockOutsidePlace::Pane {
                            key: pane.key.clone(),
                            index: pane.index as usize,
                        },
                        api::DockOutsidePlace::Window(rect) => {
                            DockOutsidePlace::Window { rect: *rect }
                        }
                    },
                })
            })
            .collect(),
        unlocked: layout.unlocked.iter().map(spec_place).collect(),
        compact: layout
            .compact
            .iter()
            .filter_map(|compact| {
                Some(DockCompact {
                    stage: tab(&compact.stage)?,
                    shown: compact.shown.as_ref().and_then(&mut *tab),
                    portrait: compact.portrait,
                    landscape: compact.landscape,
                    folded: compact.folded,
                })
            })
            .collect(),
        auto_hidden: layout
            .auto_hidden
            .iter()
            .copied()
            .map(edge_from_api)
            .collect(),
        ..spec
    }
}

pub fn hosted_from_api(hosted: &api::DockHosted, tab: TabOf<'_>) -> DockHosted {
    let state = DockState::from_spec(&layout_to_spec(&hosted.layout, tab));
    let mut list =
        |paths: &[DockTabPath]| -> Vec<TabId> { paths.iter().filter_map(&mut *tab).collect() };
    let tabs = list(&hosted.tabs);
    let visible = list(&hosted.visible);
    let windows = hosted
        .windows
        .iter()
        .filter_map(|window| Some((tab(&window.tab)?, place_from_api(window.place))))
        .collect();
    let called = hosted
        .called
        .as_ref()
        .and_then(|called| Some((tab(&called.tab)?, called.count)));
    let covers = hosted
        .covers
        .iter()
        .filter_map(|cover| Some((tab(&cover.tab)?, cover.rect)))
        .collect();
    DockHosted {
        state,
        tabs,
        focused: hosted.focused.as_ref().and_then(&mut *tab),
        shown: hosted.shown.as_ref().and_then(&mut *tab),
        visible,
        fullscreen: hosted.fullscreen.as_ref().and_then(&mut *tab),
        mode: match hosted.mode {
            api::DockMode::Tiled => DockMode::Tiled,
            api::DockMode::Compact => DockMode::Compact,
            api::DockMode::Stacked => DockMode::Stacked,
        },
        covers,
        area: hosted.area,
        windows,
        called,
    }
}

pub(crate) fn hosted_to_api(hosted: &DockHosted, path: PathOf<'_>) -> api::DockHosted {
    let list = |tabs: &[TabId]| tabs.iter().filter_map(|tab| path(*tab)).collect();
    api::DockHosted {
        layout: spec_to_layout(&hosted.state.spec(), path),
        tabs: list(&hosted.tabs),
        focused: hosted.focused.and_then(path),
        shown: hosted.shown.and_then(path),
        visible: list(&hosted.visible),
        fullscreen: hosted.fullscreen.and_then(path),
        mode: match hosted.mode {
            DockMode::Tiled => api::DockMode::Tiled,
            DockMode::Compact => api::DockMode::Compact,
            DockMode::Stacked => api::DockMode::Stacked,
        },
        covers: hosted
            .covers
            .iter()
            .filter_map(|(tab, rect)| {
                Some(api::DockCover {
                    tab: path(*tab)?,
                    rect: *rect,
                })
            })
            .collect(),
        // The host counts restores (`EditorHost::take_child_dock_requests`).
        restored: 0,
        area: hosted.area,
        windows: hosted
            .windows
            .iter()
            .filter_map(|(tab, place)| {
                Some(api::DockPlacedWindow {
                    tab: path(*tab)?,
                    place: place_to_api(*place),
                })
            })
            .collect(),
        called: hosted.called.and_then(|(tab, count)| {
            Some(api::DockCalled {
                tab: path(tab)?,
                count,
            })
        }),
    }
}

pub fn request_to_api(request: &DockRequest, path: PathOf<'_>) -> Option<api::DockRequest> {
    Some(match request {
        DockRequest::Show(tab) => api::DockRequest::Show(path(*tab)?),
        DockRequest::Restore(state) => {
            api::DockRequest::Restore(spec_to_layout(&state.spec(), path))
        }
        DockRequest::Fullscreen(None) => api::DockRequest::Fullscreen(None),
        DockRequest::Fullscreen(Some((tab, area))) => {
            api::DockRequest::Fullscreen(Some(api::DockFullscreen {
                tab: path(*tab)?,
                area: *area,
            }))
        }
        DockRequest::PlaceBar(bar, placement) => api::DockRequest::PlaceBar(api::DockBarPlace {
            bar: path(*bar)?,
            placement: placement.map(placement_to_api),
        }),
        DockRequest::HideBar(bar, hidden) => api::DockRequest::HideBar(api::DockBarHide {
            bar: path(*bar)?,
            hidden: *hidden,
        }),
        DockRequest::PlaceWindow(tab, place) => {
            api::DockRequest::PlaceWindow(api::DockPlacedWindow {
                tab: path(*tab)?,
                place: place_to_api(*place),
            })
        }
        DockRequest::MoveBar(bar, moved) => api::DockRequest::MoveBar(api::DockBarMove {
            bar: path(*bar)?,
            at: moved.at,
            stage: match moved.stage {
                DockDragStage::Move => api::DockDragStage::Move,
                DockDragStage::Drop => api::DockDragStage::Drop,
                DockDragStage::Cancel => api::DockDragStage::Cancel,
            },
        }),
    })
}

pub(crate) fn request_from_api(
    request: &api::DockRequest,
    paths: &mut Paths,
) -> Option<DockRequest> {
    Some(match request {
        api::DockRequest::Show(tab) => DockRequest::Show(paths.tab(tab)),
        api::DockRequest::Restore(layout) => {
            DockRequest::Restore(DockState::from_spec(&layout_to_spec(layout, &mut |path| {
                Some(paths.tab(path))
            })))
        }
        api::DockRequest::Fullscreen(None) => DockRequest::Fullscreen(None),
        api::DockRequest::Fullscreen(Some(fullscreen)) => {
            DockRequest::Fullscreen(Some((paths.tab(&fullscreen.tab), fullscreen.area)))
        }
        api::DockRequest::PlaceBar(place) => DockRequest::PlaceBar(
            paths.tab(&place.bar),
            place.placement.as_ref().map(placement_from_api),
        ),
        api::DockRequest::HideBar(hide) => DockRequest::HideBar(paths.tab(&hide.bar), hide.hidden),
        api::DockRequest::PlaceWindow(window) => {
            DockRequest::PlaceWindow(paths.tab(&window.tab), place_from_api(window.place))
        }
        api::DockRequest::MoveBar(moved) => DockRequest::MoveBar(
            paths.tab(&moved.bar),
            DockBarMove {
                at: moved.at,
                stage: match moved.stage {
                    api::DockDragStage::Move => DockDragStage::Move,
                    api::DockDragStage::Drop => DockDragStage::Drop,
                    api::DockDragStage::Cancel => DockDragStage::Cancel,
                },
            },
        ),
    })
}

fn place_to_api(place: DockWindowPlace) -> api::DockWindowPlace {
    match place {
        DockWindowPlace::Hidden => api::DockWindowPlace::Hidden,
        DockWindowPlace::Snapped { snap, display } => {
            api::DockWindowPlace::Snapped(api::DockSnapped {
                snap: match snap {
                    DockSnap::Left => api::DockSnap::Left,
                    DockSnap::Right => api::DockSnap::Right,
                    DockSnap::Fill => api::DockSnap::Fill,
                },
                display,
            })
        }
        DockWindowPlace::At { rect, display } => {
            api::DockWindowPlace::At(api::DockWindowAt { rect, display })
        }
    }
}

fn place_from_api(place: api::DockWindowPlace) -> DockWindowPlace {
    match place {
        api::DockWindowPlace::Hidden => DockWindowPlace::Hidden,
        api::DockWindowPlace::Snapped(snapped) => DockWindowPlace::Snapped {
            snap: match snapped.snap {
                api::DockSnap::Left => DockSnap::Left,
                api::DockSnap::Right => DockSnap::Right,
                api::DockSnap::Fill => DockSnap::Fill,
            },
            display: snapped.display,
        },
        api::DockWindowPlace::At(at) => DockWindowPlace::At {
            rect: at.rect,
            display: at.display,
        },
    }
}

/// `picture` as an image, if it is whole.
pub fn picture_image(picture: &api::Picture) -> Option<Image> {
    picture
        .whole()
        .then(|| Image::from_rgba(picture.width, picture.height, picture.rgba.clone()))
}

fn image_picture(image: &Image) -> api::Picture {
    api::Picture {
        width: image.width(),
        height: image.height(),
        rgba: image.pixels().to_vec(),
    }
}

fn edge_to_api(edge: DockEdge) -> api::DockEdge {
    match edge {
        DockEdge::Top => api::DockEdge::Top,
        DockEdge::Bottom => api::DockEdge::Bottom,
        DockEdge::Left => api::DockEdge::Left,
        DockEdge::Right => api::DockEdge::Right,
    }
}

fn edge_from_api(edge: api::DockEdge) -> DockEdge {
    match edge {
        api::DockEdge::Top => DockEdge::Top,
        api::DockEdge::Bottom => DockEdge::Bottom,
        api::DockEdge::Left => DockEdge::Left,
        api::DockEdge::Right => DockEdge::Right,
    }
}

fn placement_to_api(placement: DockBarPlacement) -> api::DockBarPlacement {
    let at = |edge: DockEdge, align: DockAlign| api::DockBarEdge {
        edge: edge_to_api(edge),
        align: match align {
            DockAlign::Start => api::DockAlign::Start,
            DockAlign::Center => api::DockAlign::Center,
            DockAlign::End => api::DockAlign::End,
        },
    };
    match placement {
        DockBarPlacement::Over(edge, align) => api::DockBarPlacement::Over(at(edge, align)),
        DockBarPlacement::Beside(edge, align) => api::DockBarPlacement::Beside(at(edge, align)),
        DockBarPlacement::Window { edge, origin } => {
            api::DockBarPlacement::Window(api::DockBarWindow {
                edge: edge_to_api(edge),
                origin,
            })
        }
    }
}

fn placement_from_api(placement: &api::DockBarPlacement) -> DockBarPlacement {
    let align = |at: &api::DockBarEdge| match at.align {
        api::DockAlign::Start => DockAlign::Start,
        api::DockAlign::Center => DockAlign::Center,
        api::DockAlign::End => DockAlign::End,
    };
    match placement {
        api::DockBarPlacement::Over(at) => {
            DockBarPlacement::Over(edge_from_api(at.edge), align(at))
        }
        api::DockBarPlacement::Beside(at) => {
            DockBarPlacement::Beside(edge_from_api(at.edge), align(at))
        }
        api::DockBarPlacement::Window(window) => DockBarPlacement::Window {
            edge: edge_from_api(window.edge),
            origin: window.origin,
        },
    }
}
