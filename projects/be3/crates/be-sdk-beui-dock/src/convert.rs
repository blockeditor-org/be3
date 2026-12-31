use be_lib_stable_hash::HashSet;
use be_sdk_api as api;
use be_sdk_api::{DockTabPath, ViewState};
use beui::Image;
use beui::dock::{
    DockAlign, DockBand, DockBarMove, DockBarPlacement, DockCompact, DockDeclaration,
    DockDeclaredBar, DockDeclaredClosed, DockDeclaredDialog, DockDeclaredGroup, DockDeclaredHost,
    DockDeclaredLifted, DockDeclaredTab, DockDragStage, DockEdge, DockGoingBack, DockHosted,
    DockHostedArea, DockMode, DockOpener, DockPathPlace, DockRequest, DockSnap, DockSpec,
    DockSpecBar, DockSpecEntry, DockSpecNode, DockSpecPane, DockState, DockWindowOpening,
    DockWindowPlace, TabId, joined_host,
};
use beui::icons::Glyph;

use crate::tree::{TabKeys, group_node};
use crate::{BarBody, Paths};

/// An instance's name for its own tab.
pub(crate) fn own(tab: TabId) -> DockTabPath {
    DockTabPath::own(tab.value())
}

fn is_own(path: &DockTabPath) -> Option<TabId> {
    path.is_own().then(|| TabId::new(path.tab))
}

type PathOf<'a> = &'a dyn Fn(TabId) -> Option<DockTabPath>;
type TabOf<'a> = &'a mut dyn FnMut(&DockTabPath) -> Option<TabId>;

pub(crate) fn direction_to_api(direction: beui::Direction) -> api::DockDirection {
    match direction {
        beui::Direction::Horizontal => api::DockDirection::Horizontal,
        beui::Direction::Vertical => api::DockDirection::Vertical,
    }
}

pub(crate) fn direction_from_api(direction: api::DockDirection) -> beui::Direction {
    match direction {
        api::DockDirection::Horizontal => beui::Direction::Horizontal,
        api::DockDirection::Vertical => beui::Direction::Vertical,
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

/// How an instance's own dock looks. `keys` names its tabs in its tree.
pub fn declaration_to_api(
    declaration: &DockDeclaration,
    keys: &TabKeys,
    body: &dyn Fn(TabId) -> BarBody,
) -> api::DockDeclaration {
    let within = declaration.spec.pinned_tabs();
    let groups = declaration.groups.iter().map(|group| api::DockGroupTitle {
        via: Vec::new(),
        node: group_node(&group.key, keys),
        title: group.title.clone(),
    });
    api::DockDeclaration {
        focus: declaration.spec.focus.map(own),
        groups: groups.collect(),
        closed: (declaration.closed.iter())
            .map(|closed| api::DockClosedTab {
                tab: own(closed.tab),
                title: closed.title.clone(),
                glyph: closed
                    .icon
                    .map(|icon| icon.as_str().to_owned())
                    .unwrap_or_default(),
            })
            .collect(),
        lifted: (declaration.lifted.iter())
            .map(|lifted| api::DockLiftedTab {
                lifted: lifted.lifted,
                tab: own(lifted.tab),
                title: lifted.title.clone(),
                glyph: lifted
                    .icon
                    .map(|icon| icon.as_str().to_owned())
                    .unwrap_or_default(),
            })
            .collect(),
        tabs: declaration
            .described()
            .filter_map(|tab| {
                Some(api::DockTab {
                    tab: own(tab.tab),
                    node: keys.node(tab.tab)?,
                    within: within.get(&tab.tab).map(|group| group_node(group, keys)),
                    key: tab.key.clone(),
                    title: tab.title.clone(),
                    glyph: tab
                        .icon
                        .map(|icon| icon.as_str().to_owned())
                        .unwrap_or_default(),
                    closable: tab.closable,
                    adds: tab.adds,
                    back_closes: tab.back_closes,
                    path: (tab.path.iter())
                        .map(|place| api::DockPathPlace {
                            title: place.title.clone(),
                            glyph: (place.icon)
                                .map(|icon| icon.as_str().to_owned())
                                .unwrap_or_default(),
                        })
                        .collect(),
                    unread: tab.unread,
                    side_pane_of: declaration.spec.side_panes.get(&tab.tab).copied().map(own),
                    group: tab.group.clone(),
                    notice: tab.notice.clone(),
                    picture: tab.picture.as_ref().map(image_picture),
                    may_fullscreen: tab.may_fullscreen,
                    may_hide: tab.may_hide,
                    view: ViewState::default(),
                })
            })
            .collect(),
        dialogs: declaration
            .dialogs
            .iter()
            .map(|dialog| api::DockDialog {
                tab: own(dialog.tab),
                parent: own(dialog.parent),
                title: dialog.title.clone(),
                notice: dialog.notice.clone(),
                glyph: dialog
                    .icon
                    .map(|icon| icon.as_str().to_owned())
                    .unwrap_or_default(),
                size: dialog.size,
                modal: dialog.modal,
                closable: dialog.closable,
            })
            .collect(),
        bars: declaration
            .bars
            .iter()
            .map(|bar| {
                let BarBody {
                    size,
                    direction,
                    open,
                } = body(bar.tab);
                api::DockBar {
                    tab: own(bar.tab),
                    key: bar.key.clone(),
                    owner: bar.owner.map(own),
                    placement: placement_to_api(bar.placement),
                    size,
                    vertical: direction == beui::Direction::Vertical,
                    open,
                    display: bar.display.clone(),
                    like: bar.like.map(own),
                }
            })
            .collect(),
    }
}

/// What the docks `declaration` describes look like, laid out as `spec` is: the tabs it has no
/// place for are left out.
pub(crate) fn declaration_from_api(
    declaration: &api::DockDeclaration,
    spec: DockSpec,
    groups: Vec<(String, String)>,
    paths: &mut Paths,
) -> DockDeclaration {
    let bars = declaration.bars.iter().map(|bar| DockSpecBar {
        bar: paths.tab(&bar.tab),
        owner: bar.owner.as_ref().map(|owner| paths.tab(owner)),
        placement: placement_from_api(&bar.placement),
        hidden: false,
        home: bar.display.clone(),
        display: None,
    });
    let spec = DockSpec {
        bars: bars.collect(),
        ..spec
    };
    let spec = DockSpec {
        focus: declaration.focus.as_ref().map(|focus| paths.tab(focus)),
        side_panes: declaration
            .tabs
            .iter()
            .filter_map(|tab| {
                let of = tab.side_pane_of.as_ref()?;
                Some((paths.tab(&tab.tab), paths.tab(of)))
            })
            .collect(),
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
            adds: tab.adds,
            back_closes: tab.back_closes,
            path: (tab.path.iter())
                .map(|place| DockPathPlace {
                    title: place.title.clone(),
                    icon: Glyph::from_codepoint(&place.glyph),
                })
                .collect(),
            unread: tab.unread,
            group: tab.group.clone(),
            notice: tab.notice.clone(),
            may_fullscreen: tab.may_fullscreen,
            may_hide: tab.may_hide,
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
            closable: dialog.closable,
        })
        .collect();
    let bars = declaration
        .bars
        .iter()
        .map(|bar| DockDeclaredBar {
            tab: paths.tab(&bar.tab),
            key: bar.key.clone(),
            owner: bar.owner.as_ref().map(|owner| paths.tab(owner)),
            placement: placement_from_api(&bar.placement),
            display: bar.display.clone(),
            like: bar.like.as_ref().map(|like| paths.tab(like)),
            // The host leaves out what a child of its editor holds.
            shown: true,
        })
        .collect();
    let hosts = joined_roots(&spec)
        .into_iter()
        .filter_map(|(host, root)| {
            let tab = tabs.iter().position(|tab| tab.tab == host)?;
            Some(DockDeclaredHost {
                tab: tabs.remove(tab),
                root: root.clone(),
                focus: None,
            })
        })
        .collect();
    let there: HashSet<TabId> = spec.tabs().into_iter().collect();
    tabs.retain(|tab| there.contains(&tab.tab));
    let groups = groups.into_iter();
    let groups = groups.map(|(key, title)| DockDeclaredGroup { key, title });
    DockDeclaration {
        spec,
        tabs,
        dialogs,
        bars,
        groups: groups.collect(),
        hosts,
        closed: (declaration.closed.iter())
            .map(|closed| DockDeclaredClosed {
                tab: paths.tab(&closed.tab),
                title: closed.title.clone(),
                icon: Glyph::from_codepoint(&closed.glyph),
            })
            .collect(),
        lifted: (declaration.lifted.iter())
            .map(|lifted| DockDeclaredLifted {
                lifted: lifted.lifted,
                tab: paths.tab(&lifted.tab),
                title: lifted.title.clone(),
                icon: Glyph::from_codepoint(&lifted.glyph),
            })
            .collect(),
        arranged: None,
    }
}

/// The groups of `spec` that took a tab's place (`joined_key`), innermost first.
fn joined_roots(spec: &DockSpec) -> Vec<(TabId, &DockSpecNode)> {
    let mut roots = Vec::new();
    for pane in spec_panes(spec) {
        for entry in &pane.entries {
            if let DockSpecEntry::Group { key, root, .. } = entry
                && let Some(host) = joined_host(key)
            {
                roots.push((host, &**root));
            }
        }
    }
    roots.reverse();
    roots
}

/// What of `spec` no tree says.
fn arranged_to_api(spec: &DockSpec, path: PathOf<'_>) -> api::DockArranged {
    let bands = spec.auto_hidden.iter().map(|band| api::DockBand {
        display: band.display.clone(),
        edge: edge_to_api(band.edge),
    });
    api::DockArranged {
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
                    home: bar.home.clone(),
                    display: bar.display.clone(),
                })
            })
            .collect(),
        compact: spec
            .compact
            .iter()
            .filter_map(|compact| {
                Some(api::DockCompact {
                    stage: path(compact.stage)?,
                    shown: compact.shown.and_then(|tab| path(tab)),
                    portrait: compact.portrait,
                    landscape: compact.landscape,
                    folded: compact.folded,
                })
            })
            .collect(),
        auto_hidden: Some(bands.collect()),
        openers: spec
            .openers
            .iter()
            .filter_map(|(page, opener)| {
                Some(api::DockOpener {
                    tab: path(*page)?,
                    from: path(opener.from)?,
                    going_back: match opener.going_back {
                        DockGoingBack::Stays => api::DockGoingBack::Stays,
                        DockGoingBack::Closes => api::DockGoingBack::Closes,
                    },
                })
            })
            .collect(),
    }
}

/// Has `spec` arranged as `arranged` says.
fn arrange_from_api(arranged: &api::DockArranged, tab: TabOf<'_>, spec: DockSpec) -> DockSpec {
    let bands = arranged.auto_hidden.iter().flatten().map(|band| DockBand {
        display: band.display.clone(),
        edge: edge_from_api(band.edge),
    });
    DockSpec {
        bars: arranged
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
                    home: bar.home.clone(),
                    display: bar.display.clone(),
                })
            })
            .collect(),
        compact: arranged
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
        auto_hidden: bands.collect(),
        openers: arranged
            .openers
            .iter()
            .filter_map(|opener| {
                let page = tab(&opener.tab)?;
                let from = tab(&opener.from)?;
                let going_back = match opener.going_back {
                    api::DockGoingBack::Stays => DockGoingBack::Stays,
                    api::DockGoingBack::Closes => DockGoingBack::Closes,
                };
                Some((page, DockOpener { from, going_back }))
            })
            .collect(),
        ..spec
    }
}

/// How the dock laid out as `state` is arranged, at the instance whose own it is.
pub fn own_arranged(state: &DockState) -> api::DockArranged {
    arranged_to_api(&state.spec(), &|tab| Some(own(tab)))
}

/// `state`, an instance's own dock, arranged as `arranged` says of the tabs `tab` has.
pub fn own_arrange(
    state: &DockState,
    arranged: &api::DockArranged,
    tab: &mut dyn FnMut(&DockTabPath) -> Option<TabId>,
) -> DockState {
    DockState::from_spec(&arrange_from_api(arranged, tab, state.spec()))
}

/// The dock `state`, a root's, once a dock joined in it, or the outermost, is arranged as
/// `arranged` says.
pub(crate) fn arrange_root(
    state: &DockState,
    arranged: &api::DockArranged,
    paths: &mut Paths,
) -> DockState {
    let mut tab = |path: &DockTabPath| Some(paths.tab(path));
    let asked = arrange_from_api(arranged, &mut tab, DockSpec::default());
    let mut spec = state.spec();
    for bar in asked.bars {
        if let Some(at) = spec.bars.iter().position(|held| held.bar == bar.bar) {
            let held = spec.bars.remove(at);
            spec.bars.push(DockSpecBar {
                owner: held.owner,
                home: held.home,
                ..bar
            });
        }
    }
    for compact in asked.compact {
        spec.compact.retain(|held| held.stage != compact.stage);
        spec.compact.push(compact);
    }
    if arranged.auto_hidden.is_some() {
        spec.auto_hidden = asked.auto_hidden;
    }
    let mut state = state.clone().arranged(&spec);
    state.set_openers(asked.openers);
    state
}

/// What the root says it holds of an instance's own dock, whose tree is laid out as `state`.
pub fn hosted_from_api(hosted: &api::DockHosted, state: &DockState) -> DockHosted {
    let tab: TabOf<'_> = &mut is_own;
    let spec = DockSpec {
        focus: hosted.focused.as_ref().and_then(&mut *tab),
        ..state.spec()
    };
    let state = DockState::from_spec(&arrange_from_api(&hosted.arranged, tab, spec));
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
    let carried = hosted.carried.as_ref().and_then(|carried| {
        let placement = placement_from_api(&carried.placement);
        Some((tab(&carried.bar)?, placement))
    });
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
        areas: hosted
            .areas
            .iter()
            .map(|area| DockHostedArea {
                display: area.display,
                name: area.name.clone(),
                rect: area.rect,
            })
            .collect(),
        windows,
        pointed: hosted.pointed,
        called,
        carried,
        unturned: Vec::new(),
    }
}

pub(crate) fn hosted_to_api(hosted: &DockHosted, path: PathOf<'_>) -> api::DockHosted {
    let list = |tabs: &[TabId]| tabs.iter().filter_map(|tab| path(*tab)).collect();
    api::DockHosted {
        arranged: arranged_to_api(&hosted.state.spec(), path),
        tabs: list(&hosted.tabs),
        focused: hosted.focused.and_then(|tab| path(tab)),
        shown: hosted.shown.and_then(|tab| path(tab)),
        visible: list(&hosted.visible),
        fullscreen: hosted.fullscreen.and_then(|tab| path(tab)),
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
        areas: hosted
            .areas
            .iter()
            .map(|area| api::DockHostedArea {
                display: area.display,
                name: area.name.clone(),
                rect: area.rect,
            })
            .collect(),
        pointed: hosted.pointed,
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
        carried: hosted.carried.and_then(|(bar, placement)| {
            Some(api::DockCarriedBar {
                bar: path(bar)?,
                placement: placement_to_api(placement),
            })
        }),
    }
}

/// What an instance asks of its own dock. A layout is no request but an edit of its tree.
pub fn request_to_api(request: &DockRequest) -> Option<api::DockRequest> {
    Some(match request {
        DockRequest::Show(tab) => api::DockRequest::Show(own(*tab)),
        DockRequest::Open(tab, from) => api::DockRequest::Open(api::DockOpen {
            tab: own(*tab),
            from: from.map(own),
        }),
        DockRequest::GiveKeyboard(tab) => api::DockRequest::GiveKeyboard(own(*tab)),
        DockRequest::Restore(_) => return None,
        DockRequest::Switch => api::DockRequest::Switch,
        DockRequest::Fullscreen(None) => api::DockRequest::Fullscreen(None),
        DockRequest::Fullscreen(Some(tab)) => api::DockRequest::Fullscreen(Some(own(*tab))),
        DockRequest::PlaceBar(bar, placement) => api::DockRequest::PlaceBar(api::DockBarPlace {
            bar: own(*bar),
            placement: placement.map(placement_to_api),
        }),
        DockRequest::HideBar(bar, hidden) => api::DockRequest::HideBar(api::DockBarHide {
            bar: own(*bar),
            hidden: *hidden,
        }),
        DockRequest::PlaceWindow(tab, place) => {
            api::DockRequest::PlaceWindow(api::DockPlacedWindow {
                tab: own(*tab),
                place: place_to_api(*place),
            })
        }
        DockRequest::MoveBar(bar, moved) => api::DockRequest::MoveBar(api::DockBarMove {
            bar: own(*bar),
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
        api::DockRequest::Open(open) => DockRequest::Open(
            paths.tab(&open.tab),
            open.from.as_ref().map(|from| paths.tab(from)),
        ),
        api::DockRequest::GiveKeyboard(tab) => DockRequest::GiveKeyboard(paths.tab(tab)),
        api::DockRequest::Arrange(_) => return None,
        api::DockRequest::Switch => DockRequest::Switch,
        api::DockRequest::Fullscreen(None) => DockRequest::Fullscreen(None),
        api::DockRequest::Fullscreen(Some(tab)) => DockRequest::Fullscreen(Some(paths.tab(tab))),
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

fn image_picture(image: &Image) -> api::DockPicture {
    api::DockPicture::of(api::Picture {
        width: image.width(),
        height: image.height(),
        rgba: image.pixels().to_vec(),
    })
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

pub(crate) fn opening_to_api(opens: DockWindowOpening) -> api::DockWindowOpening {
    match opens {
        DockWindowOpening::At(rect) => api::DockWindowOpening::At(rect),
        DockWindowOpening::Sized(size) => api::DockWindowOpening::Sized(size),
        DockWindowOpening::Filling(size) => api::DockWindowOpening::Filling(size),
    }
}

pub(crate) fn opening_from_api(opens: api::DockWindowOpening) -> DockWindowOpening {
    match opens {
        api::DockWindowOpening::At(rect) => DockWindowOpening::At(rect),
        api::DockWindowOpening::Sized(size) => DockWindowOpening::Sized(size),
        api::DockWindowOpening::Filling(size) => DockWindowOpening::Filling(size),
    }
}
