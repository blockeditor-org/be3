//! beui's dock across the app protocol (projects/be3/guides/beui/docking.md, Nested docks and the host seam):
//! beui's plain declarations, requests and reports as be-sdk-api's and back, and `host_child`,
//! which hosts in a beui dock what a child declares through the protocol. be-sdk-beui hosts its
//! editors' children with it.

use std::cell::RefCell;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use be_sdk_api as api;
use be_sdk_api::{ChildId, DockTabPath};
use beui::dock::{
    DockBodies, DockDeclaration, DockHostEvent, DockHostLink, DockHosted, DockMapping, DockRequest,
    DockState, TabId, joined_key,
};
use beui::reactive::*;
use beui::{Image, NodeId};

mod bar;
mod convert;
mod menu;
mod place;

pub use bar::{BarBody, DockBarRoom};
pub use convert::*;
pub use menu::{MenuMirror, RunAction, tab_menu};
pub use place::{Placed, keyboard_asks, stacked};

/// A child's tab paths as the beui dock's tab ids.
#[derive(Default)]
struct Paths {
    tabs: HashMap<DockTabPath, TabId>,
    paths: HashMap<TabId, DockTabPath>,
    joined: HashMap<TabId, (String, Option<ChildId>)>,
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

impl Names for Paths {
    fn path(&self, tab: TabId) -> Option<DockTabPath> {
        self.paths.get(&tab).cloned()
    }

    fn joined(&self, host: TabId) -> (String, Option<ChildId>) {
        self.joined
            .get(&host)
            .cloned()
            .unwrap_or_else(|| (joined_key(host), None))
    }
}

/// The tab that gave way to the dock of the descendant `owner` leads to.
fn hosting_tab(nodes: &api::DockNodes, owner: &[ChildId]) -> Option<DockTabPath> {
    fn find(node: &api::DockNode, child: ChildId) -> Option<(&api::DockGroup, &api::DockNode)> {
        match node {
            api::DockNode::Split { first, second, .. } => {
                find(first, child).or_else(|| find(second, child))
            }
            api::DockNode::Pane { entries, .. } => entries.iter().find_map(|entry| match entry {
                api::DockEntry::Tab(_) => None,
                api::DockEntry::Group { group, root } if group.child == Some(child) => {
                    Some((group, root.as_ref()))
                }
                api::DockEntry::Group { root, .. } => find(root, child),
            }),
        }
    }
    let roots: Vec<&api::DockNode> = nodes
        .main
        .iter()
        .chain(
            nodes
                .windows
                .iter()
                .filter_map(|window| window.root.as_ref()),
        )
        .collect();
    let (first, rest) = owner.split_first()?;
    let (mut group, mut root) = roots.iter().find_map(|root| find(root, *first))?;
    for child in rest {
        (group, root) = find(root, *child)?;
    }
    group.host.clone()
}

/// The docks of the children an instance placed, as it hosts them (be-sdk-api's `ChildDocks`).
pub trait HostsChildren {
    fn declared(&self, child: ChildId) -> Option<Rc<api::DockDeclaration>>;
    /// `ChildDocks::take_requests`.
    fn take_requests(
        &self,
        child: ChildId,
        take: &mut dyn FnMut(&[ChildId], &api::DockRequest) -> bool,
    );
    fn host(&self, child: ChildId, hold: api::DockHold);
    fn close(&self, child: ChildId, tab: DockTabPath);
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
    pub owner: Option<[u8; 16]>,
}

/// Hosts the dock `child` declares in the beui dock `link` leads to, until its scope ends: it
/// declares there what the child does and passes on what the child asks, and says of the dock
/// what `link` hosts. `body` builds the body of each of its tabs, dialogs, bars and empty panes.
/// `heard` fires when `docks` heard of a child.
pub fn host_child(
    docks: Rc<dyn HostsChildren>,
    heard: Trigger,
    child: ReadSignal<Option<ChildId>>,
    link: Rc<dyn DockHostLink>,
    body: RenderFn<ChildBody, NodeId>,
) {
    let paths = Rc::new(RefCell::new(Paths::default()));
    let hosted = link.hosted();
    {
        let link = Rc::clone(&link);
        let docks = Rc::clone(&docks);
        let paths = Rc::clone(&paths);
        let declared = RefCell::new(None::<(ChildId, DockDeclaration)>);
        // Declares what the child declares to the dock, then takes its requests, in one effect
        // so that the dock hears a declaration before the requests heard with it: effects woken
        // by one change run in no set order (projects/be3/guides/reactive.md, "When things run"). It tracks
        // `heard` for requests and declarations, `hosted` for what the root hosts, since
        // a descendant's restore waits until the root hosts the group it replaces, and `child`
        // for the child placed. It declares only a declaration that changed, so what the root
        // hosts changing does not declare it again.
        create_effect(move || {
            heard.track();
            hosted.track();
            let Some(child) = child.get() else {
                return;
            };
            untrack(|| {
                let declaration = docks.declared(child);
                let converted = declaration.as_ref().and_then(|declaration| {
                    declaration_from_api(declaration, &mut paths.borrow_mut())
                });
                match converted {
                    Some(converted) => {
                        let fresh = declared
                            .borrow()
                            .as_ref()
                            .is_none_or(|(held, last)| *held != child || *last != converted);
                        if fresh {
                            declared.replace(Some((child, converted.clone())));
                            link.declare(converted);
                        }
                    }
                    None if declared.take().is_some() => link.withdraw(),
                    None => {}
                }
                docks.take_requests(child, &mut |owner, request| {
                    let request = match (owner.is_empty(), &declaration) {
                        (true, _) => {
                            let asked = request_from_api(request, &mut paths.borrow_mut());
                            Ok(asked.map(|asked| going_on(asked, hosted)))
                        }
                        (false, Some(declaration)) => {
                            nested_restore(hosted, declaration, owner, request, &paths)
                        }
                        (false, None) => Ok(None),
                    };
                    match request {
                        Ok(Some(request)) => link.request(request),
                        Ok(None) => {}
                        Err(Waiting) => return false,
                    }
                    true
                });
            });
        });
    }
    {
        let docks = Rc::clone(&docks);
        let paths = Rc::clone(&paths);
        create_effect(move || {
            let Some(child) = child.get() else {
                return;
            };
            let hosted = hosted.get();
            untrack(|| {
                let paths = paths.borrow();
                let hold = match hosted {
                    Some(hosted) => api::DockHold::Hosted(hosted_to_api(&hosted, &*paths)),
                    None => api::DockHold::Placing,
                };
                docks.host(child, hold);
            });
        });
    }
    {
        let docks = Rc::clone(&docks);
        let paths = Rc::clone(&paths);
        link.listen(Callback::new(move |event: DockHostEvent| {
            let DockHostEvent::Close(tab) = event;
            let path = paths.borrow().path(tab);
            if let (Some(child), Some(path)) = (child.get_untracked(), path) {
                docks.close(child, path);
            }
        }));
    }
    if let Some(scope) = owner_scope() {
        let declaring = Rc::clone(&docks);
        let tab_body = RenderFn::new(move |tab: TabId| {
            let shown = child.get_untracked().zip(paths.borrow().path(tab));
            let declared = shown
                .as_ref()
                .and_then(|(child, path)| Some((declaring.declared(*child)?, path)));
            let (of, owner) = match declared {
                Some((declared, path)) if declared.dialog(path).is_some() => (BodyOf::Dialog, None),
                Some((declared, path)) if declared.bar(path).is_some() => (BodyOf::Bar, None),
                Some((declared, path)) => (BodyOf::Tab, declared.owner_block(&path.via)),
                None => (BodyOf::Tab, None),
            };
            body.call(ChildBody { shown, of, owner })
        });
        let declaring = Rc::clone(&docks);
        let empty = RenderFn::new(move |key: String| {
            let child = child.get_untracked()?;
            let nodes = declaring.declared(child)?.nest().ok()?;
            let panes = nodes.panes();
            let path = panes
                .into_iter()
                .find(|pane| pane.key == key)?
                .empty
                .clone()?;
            Some(body.call(ChildBody {
                shown: Some((child, path)),
                of: BodyOf::Empty,
                owner: None,
            }))
        });
        link.place(DockBodies {
            scope,
            body: tab_body,
            empty,
            hosts: create_memo(Vec::new),
        });
    }
    on_cleanup(move || {
        if let Some(child) = child.get_untracked() {
            docks.host(child, api::DockHold::Released);
        }
        link.withdraw();
    });
}

/// `request`, a layout it restores going on from the one hosted.
fn going_on(request: DockRequest, hosted: Memo<Option<DockHosted>>) -> DockRequest {
    match (request, hosted.get_untracked()) {
        (DockRequest::Restore(state), Some(hosted)) => {
            DockRequest::Restore(state.following(&hosted.state))
        }
        (request, _) => request,
    }
}

/// A descendant's restore of a group the root has yet to host.
struct Waiting;

/// The root's request for what a descendant of the child asked: `None` when it asks for
/// nothing the root can do, as a restore of a group the child no longer declares.
fn nested_restore(
    hosted: Memo<Option<DockHosted>>,
    declaration: &api::DockDeclaration,
    owner: &[ChildId],
    request: &api::DockRequest,
    paths: &Rc<RefCell<Paths>>,
) -> Result<Option<DockRequest>, Waiting> {
    let api::DockRequest::Restore(layout) = request else {
        return Ok(request_from_api(request, &mut paths.borrow_mut()));
    };
    let Some(host) = declaration
        .nest()
        .ok()
        .and_then(|nodes| hosting_tab(&nodes, owner))
    else {
        return Ok(None);
    };
    let mut state = hosted.get_untracked().ok_or(Waiting)?.state;
    let group = joined_key(paths.borrow_mut().tab(&host));
    let found = state.find_group(&group).ok_or(Waiting)?;
    let from = {
        let mut paths = paths.borrow_mut();
        DockState::from_spec(&layout_to_spec(layout, &mut |path| Some(paths.tab(path))))
    };
    state.graft(
        found,
        &from,
        &DockMapping {
            tab: &|tab| Some(tab),
            key: &|key| Some(key.to_owned()),
            group: &|_| None,
            pane: None,
        },
    );
    Ok(Some(DockRequest::Restore(state)))
}

#[cfg(test)]
mod tests;
