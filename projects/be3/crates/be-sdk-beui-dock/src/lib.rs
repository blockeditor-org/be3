//! beui's dock across the app protocol (projects/be3/guides/beui/docking.md, Nested docks and the host seam):
//! beui's plain declarations, requests and reports as be-sdk-api's and back, and `host_child`,
//! which hosts in a beui dock what a child declares through the protocol. be-sdk-beui hosts its
//! editors' children with it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use be_sdk_api as api;
use be_sdk_api::{ChildDocks, ChildId, DockTabPath, DockTreeNode};
use beui::dock::{
    DockBodies, DockDeclaration, DockHostEvent, DockHostLink, DockHosted, DockRequest, DockState,
    TabId,
};
use beui::reactive::*;
use beui::{Image, NodeId};

mod bar;
mod convert;
mod menu;
mod place;
mod tree;

pub use bar::{BarBody, DockBarRoom};
pub use convert::{
    declaration_to_api, hosted_from_api, own_arrange, own_arranged, picture_image, request_to_api,
    spec_panes,
};
pub use menu::{MenuMirror, RunAction, tab_menu};
pub use place::{Placed, keyboard_asks, stacked};
pub use tree::{TabKeys, kept_nodes, lengths, own_edit, own_state, split_size, tab_node};

use convert::{arrange_root, declaration_from_api, hosted_to_api, request_from_api};
use tree::{Names, Trees, empty_of, stands_aside};

/// A child's tab paths as the beui dock's tab ids.
#[derive(Default)]
struct Paths {
    tabs: HashMap<DockTabPath, TabId>,
    paths: HashMap<TabId, DockTabPath>,
    /// Each tab's picture, by its name, as the image made of it, which is the same image until it
    /// changes.
    pictures: HashMap<DockTabPath, (u64, Image)>,
    next: u64,
}

impl Paths {
    fn tab(&mut self, path: &DockTabPath) -> TabId {
        if let Some(tab) = self.tabs.get(path) {
            return *tab;
        }
        self.next += 1;
        let tab = TabId::new(self.next);
        self.tabs.insert(path.clone(), tab);
        self.paths.insert(tab, path.clone());
        tab
    }

    fn path(&self, tab: TabId) -> Option<DockTabPath> {
        self.paths.get(&tab).cloned()
    }

    fn picture(&mut self, path: &DockTabPath, picture: Option<&api::DockPicture>) -> Option<Image> {
        let Some(picture) = picture else {
            self.pictures.remove(path);
            return None;
        };
        if let Some((held, image)) = self.pictures.get(path)
            && *held == picture.name
        {
            return Some(image.clone());
        }
        let image = picture_image(picture.pixels.as_ref()?)?;
        self.pictures
            .insert(path.clone(), (picture.name, image.clone()));
        Some(image)
    }
}

/// What a body of a child's dock is of.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyOf {
    Tab,
    Dialog,
    Bar,
    /// A pane holding no tab.
    Empty,
}

/// A body of the dock `host_child` hosts, which its caller places: the view `tab` leads to of the
/// child `child`, once the child is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct ChildBody {
    pub shown: Option<(ChildId, DockTabPath)>,
    pub of: BodyOf,
    /// The block of the child the tab is of, where that is one placed within `child`.
    pub owner: Option<uuid::Uuid>,
    /// The tab stands aside of its document's page, as a panel beside an editor's stage does.
    pub aside: bool,
}

/// The dock `host_child` hosts of a child.
#[derive(Default)]
struct Hosting {
    child: Option<ChildId>,
    looks: Option<Rc<api::DockDeclaration>>,
    names: Names,
    declared: Option<DockDeclaration>,
    /// The nodes of each tree as the dock was last hosted, and its layout then, unless a tree was
    /// changed since.
    split: BTreeMap<u64, Vec<DockTreeNode>>,
    told: Option<DockState>,
    /// What was asked of the dock that it has yet to do.
    asked: Vec<api::DockRequest>,
    refused: bool,
}

impl Hosting {
    /// Declares to `link` what the child does now, if that changed since.
    fn declare(
        &mut self,
        docks: &RefCell<ChildDocks>,
        child: ChildId,
        link: &dyn DockHostLink,
        hosted: Option<&DockHosted>,
        paths: &mut Paths,
    ) {
        let looks = docks.borrow().declared(child);
        let edited = docks.borrow_mut().take_edited(child) || self.child != Some(child);
        let same = match (&looks, &self.looks) {
            (Some(looks), Some(held)) => Rc::ptr_eq(looks, held),
            (looks, held) => looks.is_none() && held.is_none(),
        };
        if self.child != Some(child) {
            self.names = Names::default();
            self.split.clear();
        }
        self.child = Some(child);
        if same && !edited {
            return;
        }
        self.told = None;
        self.looks.clone_from(&looks);
        let Some(looks) = looks else {
            if self.declared.take().is_some() {
                self.split.clear();
                link.withdraw();
            }
            return;
        };
        let trees = docks.borrow().trees(child);
        let current = hosted.map(|hosted| hosted.state.spec());
        let mut trees = Trees::new(&trees, &looks, paths, &mut self.names);
        let mut spec = trees.spec(current.as_ref());
        let layout = edited.then(|| {
            let layout = DockState::from_spec(&spec);
            match &current {
                Some(current) => layout.arranged(current),
                None => layout,
            }
        });
        spec.belongs = trees.belongs(&looks);
        let titles = trees.titles(&looks);
        let before = self.declared.as_ref();
        let before = before.and_then(|declared| declared.arranged.clone());
        let mut declaration = declaration_from_api(&looks, spec, titles, paths);
        declaration.arranged = match layout {
            Some(layout) => Some((before.map_or(1, |(count, _)| count + 1), layout)),
            None => before,
        };
        if self.declared.as_ref() != Some(&declaration) {
            self.declared = Some(declaration.clone());
            link.declare(declaration);
        }
    }

    /// Asks `link` what the child asked, except to arrange bars and tabs the dock has yet to have.
    fn ask(&mut self, link: &dyn DockHostLink, hosted: Option<&DockHosted>, paths: &mut Paths) {
        let mut waiting = Vec::new();
        for request in std::mem::take(&mut self.asked) {
            let api::DockRequest::Arrange(arranged) = &request else {
                if let Some(request) = request_from_api(&request, paths) {
                    link.request(request);
                }
                continue;
            };
            let there = hosted.map(|hosted| hosted.state.bars());
            let missing = |bar: &api::DockPlacedBar, paths: &mut Paths| {
                let looks = self.looks.as_ref();
                looks.is_some_and(|looks| looks.bar(&bar.bar).is_some())
                    && !(there.as_ref()).is_some_and(|bars| bars.contains(&paths.tab(&bar.bar)))
            };
            let awaited = |tab: &DockTabPath, paths: &mut Paths| {
                let looks = self.looks.as_ref();
                looks.is_some_and(|looks| looks.tab(tab).is_some())
                    && !hosted.is_some_and(|hosted| {
                        hosted.state.contains(hosted.state.shown_of(paths.tab(tab)))
                    })
            };
            let waits = arranged.bars.iter().any(|bar| missing(bar, paths))
                || (arranged.openers.iter())
                    .any(|opener| awaited(&opener.tab, paths) || awaited(&opener.from, paths));
            match hosted {
                Some(hosted) if !waits => {
                    let state = arrange_root(&hosted.state, arranged, paths);
                    link.request(DockRequest::Restore(state));
                }
                _ => waiting.push(request),
            }
        }
        self.asked = waiting;
    }

    /// Tells the owners of the trees what the user made of them, going by the dock as it is hosted.
    /// Which nodes that touches is known by comparing: one change of a layout tidies the panes,
    /// groups and windows around it. So it is done only once the layout changed, and not for what
    /// else is said of a hosted dock.
    fn tell(&mut self, docks: &RefCell<ChildDocks>, state: &DockState, paths: &mut Paths) {
        let (Some(child), Some(looks)) = (self.child, self.looks.clone()) else {
            return;
        };
        if self.told.as_ref() == Some(state) {
            return;
        }
        self.told = Some(state.clone());
        let held = docks.borrow().trees(child);
        let mut trees = Trees::new(&held, &looks, paths, &mut self.names);
        let mut split = trees.split(&state.spec());
        for (tree, put, gone) in trees.changes(&self.split, &split) {
            let changed = docks.borrow_mut().change(tree, put, gone);
            if let Err(why) = changed {
                // The whole of it is told again once more is heard.
                split.remove(&tree);
                self.told = None;
                if !std::mem::replace(&mut self.refused, true) {
                    eprintln!("a dock is not laid out as its root has it: {why:?}");
                }
            }
        }
        self.split = split;
    }
}

/// Hosts the dock `child` declares in the beui dock `link` leads to, until its scope ends: it
/// declares there what the child does and passes on what the child asks, and says of the dock
/// what `link` hosts. `body` builds the body of each of its tabs, dialogs, bars and empty panes.
/// `heard` fires when `docks` heard of a child.
pub fn host_child(
    docks: Rc<RefCell<ChildDocks>>,
    heard: Trigger,
    child: ReadSignal<Option<ChildId>>,
    link: Rc<dyn DockHostLink>,
    body: RenderFn<ChildBody, NodeId>,
) {
    let paths = Rc::new(RefCell::new(Paths::default()));
    let hosting = Rc::new(RefCell::new(Hosting::default()));
    let hosted = link.hosted();
    {
        let link = Rc::clone(&link);
        let docks = Rc::clone(&docks);
        let paths = Rc::clone(&paths);
        let hosting = Rc::clone(&hosting);
        // Declares what the child declares to the dock, then takes its requests, in one effect
        // so that the dock hears a declaration before the requests heard with it: effects woken
        // by one change run in no set order (projects/be3/guides/reactive.md, "When things run"). It
        // tracks `hosted` for the requests that wait for what the dock has.
        create_effect(move || {
            heard.track();
            hosted.track();
            let Some(child) = child.get() else {
                return;
            };
            untrack(|| {
                let mut hosting = hosting.borrow_mut();
                let mut paths = paths.borrow_mut();
                let now = hosted.get_untracked();
                hosting.declare(&docks, child, &*link, now.as_ref(), &mut paths);
                let asked = docks.borrow_mut().take_requests(child);
                hosting.asked.extend(asked);
                hosting.ask(&*link, now.as_ref(), &mut paths);
            });
        });
    }
    {
        let docks = Rc::clone(&docks);
        let paths = Rc::clone(&paths);
        let hosting = Rc::clone(&hosting);
        create_effect(move || {
            let Some(child) = child.get() else {
                return;
            };
            let hosted = hosted.get();
            untrack(|| {
                let mut paths = paths.borrow_mut();
                let hold = match hosted {
                    Some(hosted) => {
                        let mut hosting = hosting.borrow_mut();
                        hosting.tell(&docks, &hosted.state, &mut paths);
                        api::DockHold::Hosted(hosted_to_api(&hosted, &|tab| paths.path(tab)))
                    }
                    None => api::DockHold::Placing,
                };
                docks.borrow_mut().host(child, hold);
            });
        });
    }
    {
        let docks = Rc::clone(&docks);
        let paths = Rc::clone(&paths);
        link.listen(Callback::new(move |event: DockHostEvent| {
            let paths = paths.borrow();
            let event = match event {
                DockHostEvent::Close(tab) => paths.path(tab).map(api::DockTabEvent::Close),
                DockHostEvent::Add(tab) => paths.path(tab).map(api::DockTabEvent::Add),
                DockHostEvent::Open(tab) => paths.path(tab).map(api::DockTabEvent::Open),
                DockHostEvent::Rename(tab, name) => paths
                    .path(tab)
                    .map(|tab| api::DockTabEvent::Rename(api::DockRenamed { tab, name })),
                DockHostEvent::GoTo(tab, place) => paths.path(tab).map(|tab| {
                    api::DockTabEvent::GoTo(api::DockGoTo {
                        tab,
                        place: place as u32,
                    })
                }),
            };
            if let (Some(child), Some(event)) = (child.get_untracked(), event) {
                docks.borrow_mut().tell(child, event);
            }
        }));
    }
    if let Some(scope) = owner_scope() {
        let declaring = Rc::clone(&docks);
        let tab_body = RenderFn::new(move |tab: TabId| {
            let shown = child.get_untracked().zip(paths.borrow().path(tab));
            let declared = shown
                .as_ref()
                .and_then(|(child, path)| Some((declaring.borrow().declared(*child)?, path)));
            let owner = |path: &DockTabPath| {
                let within = !path.via.is_empty();
                let trees = declaring
                    .borrow()
                    .trees(child.get_untracked().filter(|_| within)?);
                let of = trees.iter().find(|held| held.joined.owner == path.via)?;
                Some(of.joined.block)
            };
            let (of, owner) = match declared {
                Some((declared, path)) if declared.dialog(path).is_some() => (BodyOf::Dialog, None),
                Some((declared, path)) if declared.bar(path).is_some() => (BodyOf::Bar, None),
                Some((_, path)) => (BodyOf::Tab, owner(path)),
                None => (BodyOf::Tab, None),
            };
            let aside = of == BodyOf::Tab
                && (shown.as_ref()).is_some_and(|(child, path)| {
                    stands_aside(&declaring.borrow().trees(*child), path)
                });
            body.call(ChildBody {
                shown,
                of,
                owner,
                aside,
            })
        });
        let declaring = Rc::clone(&docks);
        let empty = RenderFn::new(move |key: String| {
            let child = child.get_untracked()?;
            let path = empty_of(
                &declaring.borrow().trees(child),
                &hosting.borrow().names,
                &key,
            )?;
            Some(body.call(ChildBody {
                shown: Some((child, path)),
                of: BodyOf::Empty,
                owner: None,
                aside: false,
            }))
        });
        link.place(DockBodies {
            scope,
            body: tab_body,
            empty,
            lent: RenderFn::new(|_: TabId| None),
            shows: Callback::new(|_| {}),
            hosts: create_memo(Vec::new),
        });
    }
    on_cleanup(move || {
        if let Some(child) = child.get_untracked() {
            docks.borrow_mut().host(child, api::DockHold::Released);
        }
        link.withdraw();
    });
}

#[cfg(test)]
mod tests;
