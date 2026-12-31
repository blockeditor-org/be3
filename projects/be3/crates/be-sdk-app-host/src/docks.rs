//! Docks that join across apps (projects/be3/guides/apps/children.md): each instance's declaration, spliced
//! into the root's, and what the root hosts split back into each instance's own tabs. The layout
//! tree of each is the instance's own, which the host passes on with the edits either end makes: it
//! holds the tree toward the app, and owns it toward the root that shows it, if one does. The host
//! holds one `Docks` for every app it runs and tells it what each placer placed and what each app
//! said.

use be_lib_stable_hash::{HashMap, HashSet};
use std::collections::BTreeMap;

use be_sdk_api::{
    ChildId, DockBar, DockBarPlacement, DockChild, DockChildEdit, DockChildRequest,
    DockDeclaration, DockDeclaredChild, DockEdit, DockHold, DockHosted, DockJoined, DockJoinedEdit,
    DockLeft, DockMessage, DockMode, DockPlacedBar, DockRefusal, DockRequest, DockTabPath,
    DockUpdate, EditorInstanceId, HeldTree, MAX_DOCK_NESTING, OwnedTree, ViewId, ViewRef,
    ViewState, dock_prefix, shell_types::DockedTab,
};
use uuid::Uuid;

/// The child the outermost instance (`Docks::set_outermost`) is to the dock hosting its dock.
pub const OUTERMOST: ChildId = ChildId(ViewId::MAIN.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockedChild {
    pub child: ChildId,
    pub tab: u64,
    pub block: Uuid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    tab: u64,
    block: Uuid,
    placed: bool,
    /// Its placer let it go while the tab showed (`Docks::let_go`).
    let_go: bool,
    frame: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hosting {
    Awaited,
    Hosted,
}

/// Where an instance's own bar was last placed, kept while it is not shown so it comes back
/// there.
#[derive(Clone)]
struct Parked {
    placement: DockBarPlacement,
    hidden: bool,
    display: Option<String>,
}

/// Where `root` has the layout tree of `instance`'s dock joined: in place of the tab `tab` of the
/// dock that `owner` leads to from `child`, one of the root's.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct Joint {
    root: EditorInstanceId,
    child: ChildId,
    owner: Vec<ChildId>,
    instance: EditorInstanceId,
    tab: u64,
}

/// The layout tree of `instance`'s dock as `root` has it, joined where `joined` says.
struct Sent {
    root: EditorInstanceId,
    instance: EditorInstanceId,
    joined: DockJoined,
    tree: OwnedTree,
}

#[derive(Default)]
pub struct Docks {
    apps: HashMap<EditorInstanceId, String>,
    /// The child each instance is the editor of, and the other way round. Two children that show one
    /// block have an editor each, and so a dock each.
    places: HashMap<EditorInstanceId, DockChild>,
    editors: HashMap<DockChild, EditorInstanceId>,
    children: HashMap<EditorInstanceId, BTreeMap<ChildId, Placed>>,
    declared: HashMap<EditorInstanceId, DockDeclaration>,
    hosting: HashMap<(EditorInstanceId, ChildId), Hosting>,
    /// The children whose placer holds the tab they are placed in (`DockHold`, until `Released`):
    /// each stays open while that tab is hidden. A placer that joins another dock holds none of
    /// its tabs itself: its declaration says which it has (`alive`).
    held: HashSet<(EditorInstanceId, ChildId)>,
    delivered: HashMap<(EditorInstanceId, ChildId), DockDeclaration>,
    /// Each instance's layout tree.
    trees: HashMap<EditorInstanceId, HeldTree>,
    /// Those the roots have, each by its number.
    sent: BTreeMap<u64, Sent>,
    /// How many trees were sent.
    numbered: u64,
    /// The instances one of whose edits was no tree, which the log says once.
    refused: HashSet<EditorInstanceId>,
    hosted: HashMap<EditorInstanceId, DockHosted>,
    docked: HashSet<EditorInstanceId>,
    offscreen: HashSet<EditorInstanceId>,
    framed: HashSet<EditorInstanceId>,
    parked: HashMap<(EditorInstanceId, u64), Parked>,
    shown_bars: HashSet<(EditorInstanceId, u64)>,
    outbox: Vec<(EditorInstanceId, DockUpdate)>,
    details: Vec<(EditorInstanceId, ChildId)>,
    /// The menu of each view, with the actions it names (`ViewState::of_menu`).
    menus: HashMap<(EditorInstanceId, ViewId), ViewState>,
    changed: HashSet<String>,
    outermost: Option<Outermost>,
}

/// The instance no other placed, whose dock the holder of these docks hosts in one of its own,
/// and what that is yet to hear: updates of its child `OUTERMOST`, as a placer hears its
/// children's.
struct Outermost {
    instance: EditorInstanceId,
    declared: Option<DockDeclaration>,
    updates: Vec<DockUpdate>,
    /// The tabs of its dock whose bodies show, as that last said.
    visible: Vec<DockTabPath>,
    /// Those whose bodies are placed now (`Docks::place_outermost`).
    placed: Vec<DockTabPath>,
}

impl Outermost {
    fn shows(&self, tab: &DockTabPath) -> bool {
        self.visible.contains(tab) || self.placed.contains(tab)
    }
}

impl Sent {
    fn joint(&self) -> Joint {
        Joint {
            root: self.root,
            child: self.joined.child,
            owner: self.joined.owner.clone(),
            instance: self.instance,
            tab: self.joined.tab,
        }
    }

    /// Whether it is that of the instance whoever holds the docks hosts.
    fn is_outermost(&self) -> bool {
        self.root == self.instance
    }
}

impl Docks {
    /// Knows `instance`, which `app` runs, and the child of another that it is the editor of, if of
    /// one with a dock. The child has one editor until that is forgotten (`forget`).
    pub fn register(&mut self, instance: EditorInstanceId, app: &str, of: Option<DockChild>) {
        self.apps.insert(instance, app.to_owned());
        let Some(of) = of else {
            return;
        };
        if !self.places.contains_key(&instance) && !self.editors.contains_key(&of) {
            self.places.insert(instance, of);
            self.editors.insert(of, instance);
            self.refresh();
        }
    }

    /// Has the docks `instance` declares hosted by whoever holds these docks (`take_outermost`,
    /// `hear_outermost`). The docks of the children it places still join its own, which it hosts
    /// them in.
    pub fn set_outermost(&mut self, instance: EditorInstanceId) {
        let held = self.outermost.as_ref().map(|held| held.instance);
        if held != Some(instance) {
            self.outermost = Some(Outermost {
                instance,
                declared: None,
                updates: Vec::new(),
                visible: Vec::new(),
                placed: Vec::new(),
            });
            self.declare_outermost();
        }
    }

    /// The bodies of the tabs `placed` of the outermost instance's dock have their places now, which
    /// the dock hosting it says only a frame later (`DockHosted::visible`).
    pub fn place_outermost(&mut self, placed: Vec<DockTabPath>) {
        if let Some(outermost) = &mut self.outermost {
            outermost.placed = placed;
        }
    }

    /// What the dock hosting the outermost instance's has to hear since the last call.
    pub fn take_outermost(&mut self) -> Vec<DockUpdate> {
        self.outermost
            .as_mut()
            .map(|outermost| std::mem::take(&mut outermost.updates))
            .unwrap_or_default()
    }

    /// Hears what the dock hosting the outermost instance's says of it.
    pub fn hear_outermost(&mut self, messages: Vec<DockMessage>) {
        let Some(outermost) = &mut self.outermost else {
            return;
        };
        let instance = outermost.instance;
        let mut said = Vec::new();
        let mut edits = Vec::new();
        for message in messages {
            said.push(match message {
                DockMessage::Host(host) => {
                    let hosted = match host.hold {
                        DockHold::Hosted(hosted) => Some(hosted),
                        DockHold::Placing | DockHold::Released => None,
                    };
                    let visible = hosted.as_ref().map(|hosted| hosted.visible.clone());
                    outermost.visible = visible.unwrap_or_default();
                    DockUpdate::Hosted(hosted)
                }
                DockMessage::Event(told) => DockUpdate::Event(told.event),
                DockMessage::ChildEdit(edited) => {
                    edits.push(edited);
                    continue;
                }
                DockMessage::Declare(_) | DockMessage::Edit(_) | DockMessage::Request(_) => {
                    continue;
                }
            });
        }
        for edited in edits {
            self.change(edited.tree, &edited.edit);
        }
        for update in said {
            self.send(instance, update);
        }
    }

    /// Passes on what the outermost instance declares once that changed.
    fn declare_outermost(&mut self) {
        let Some(instance) = self.outermost.as_ref().map(|held| held.instance) else {
            return;
        };
        let declared = self.declared.get(&instance);
        let declared = declared.map(|declared| self.with_menus(instance, declared));
        let Some(outermost) = &mut self.outermost else {
            return;
        };
        if outermost.declared == declared {
            return;
        }
        outermost.declared.clone_from(&declared);
        let joins = declared.is_some();
        outermost.updates.push(DockUpdate::Child(DockDeclaredChild {
            child: OUTERMOST,
            declaration: declared,
        }));
        let there = self.sent.values().find(|sent| sent.is_outermost());
        match there.map(|sent| sent.joined.tree) {
            Some(tree) if !joins => self.leave(tree),
            None if joins => self.join(Joint {
                root: instance,
                child: OUTERMOST,
                owner: Vec::new(),
                instance,
                tab: 0,
            }),
            _ => {}
        }
    }

    /// Has a root hold a layout tree, joined there.
    fn join(&mut self, joint: Joint) {
        let Joint {
            root,
            child,
            owner,
            instance,
            tab,
        } = joint;
        self.numbered += 1;
        let placed = self.placer_of(instance);
        let joined = DockJoined {
            child,
            tree: self.numbered,
            owner,
            tab,
            block: placed.map_or(Uuid::nil(), |(_, _, record)| record.block),
        };
        self.tell_root(root, instance, DockUpdate::Joined(joined.clone()));
        let tree = joined.tree;
        let sent = Sent {
            root,
            instance,
            joined,
            tree: OwnedTree::default(),
        };
        self.sent.insert(tree, sent);
        let held = self.trees.get(&instance);
        let whole = held.map(|held| held.nodes().cloned().collect());
        self.forward(tree, whole.unwrap_or_default(), Vec::new());
    }

    /// Takes the layout tree `tree` from its root.
    fn leave(&mut self, tree: u64) {
        if let Some(sent) = self.sent.remove(&tree) {
            let child = sent.joined.child;
            let left = DockUpdate::Left(DockLeft { child, tree });
            self.tell_root(sent.root, sent.instance, left);
        }
    }

    /// Changes the layout tree `tree` as its owner did.
    fn forward(
        &mut self,
        tree: u64,
        put: Vec<be_sdk_api::DockTreeNode>,
        gone: Vec<be_sdk_api::DockNodeId>,
    ) {
        let Some(sent) = self.sent.get_mut(&tree) else {
            return;
        };
        match sent.tree.change(put, gone) {
            Ok(Some(edit)) => {
                let child = sent.joined.child;
                let (root, instance) = (sent.root, sent.instance);
                let edited = DockJoinedEdit { child, tree, edit };
                self.tell_root(root, instance, DockUpdate::ChildEdit(edited));
            }
            Ok(None) => {}
            Err(why) => unreachable!("a tree its holder has is one for its root: {why:?}"),
        }
    }

    /// Tells `root`, or whoever holds these docks where that is the outermost instance itself.
    fn tell_root(&mut self, root: EditorInstanceId, of: EditorInstanceId, update: DockUpdate) {
        match &mut self.outermost {
            Some(outermost) if root == of => outermost.updates.push(update),
            _ => self.send(root, update),
        }
    }

    /// Changes `instance`'s layout tree as it did.
    fn edit(&mut self, instance: EditorInstanceId, edit: &DockEdit) {
        let held = self.trees.entry(instance).or_default();
        let taken = held.take(edit);
        if let Some(heard) = held.acknowledge() {
            self.send(instance, DockUpdate::Edit(heard));
        }
        match taken {
            Ok(()) => {
                let of = self.sent.iter().find(|(_, sent)| sent.instance == instance);
                if let Some(tree) = of.map(|(tree, _)| *tree) {
                    self.forward(tree, edit.put.clone(), edit.gone.clone());
                }
            }
            // The instance knows, and makes it again.
            Err(DockRefusal::Overtaken) => {}
            Err(why) => {
                if self.refused.insert(instance) {
                    let app = self.apps.get(&instance).map_or("", String::as_str);
                    eprintln!("the dock of an editor of {app} was not changed: {why:?}");
                }
            }
        }
    }

    /// Changes the layout tree `tree` as the root showing it did.
    fn change(&mut self, tree: u64, edit: &DockEdit) {
        let Some(sent) = self.sent.get_mut(&tree) else {
            return;
        };
        let instance = sent.instance;
        let Ok(changed) = sent.tree.hear(edit) else {
            if self.refused.insert(instance) {
                eprintln!("a dock was not changed as its root did: it is no tree");
            }
            return;
        };
        let held = self.trees.entry(instance).or_default();
        let edit = held.change(changed.put, changed.gone);
        if let Some(edit) = edit.expect("what the root holds is a tree here too") {
            self.send(instance, DockUpdate::Edit(edit));
        }
    }

    /// `declaration`, which `instance` made, each of its tabs with the menu its view has.
    fn with_menus(
        &self,
        instance: EditorInstanceId,
        declaration: &DockDeclaration,
    ) -> DockDeclaration {
        let mut declaration = declaration.clone();
        for tab in declaration.tabs.iter_mut().filter(|tab| tab.tab.is_own()) {
            let menu = self.menus.get(&(instance, ViewId(tab.tab.tab)));
            tab.view = menu.cloned().unwrap_or_default();
        }
        declaration
    }

    pub fn forget(&mut self, instance: EditorInstanceId) {
        self.outermost.take_if(|held| held.instance == instance);
        self.menus.retain(|(held, _), _| *held != instance);
        if let Some(of) = self.places.remove(&instance) {
            self.editors.remove(&of);
        }
        self.children.remove(&instance);
        self.offscreen.remove(&instance);
        self.declared.remove(&instance);
        self.hosted.remove(&instance);
        self.hosting.retain(|(root, _), _| *root != instance);
        self.held.retain(|(placer, _)| *placer != instance);
        self.delivered.retain(|(root, _), _| *root != instance);
        self.trees.remove(&instance);
        self.refused.remove(&instance);
        self.sent.retain(|_, sent| sent.root != instance);
        self.outbox.retain(|(to, _)| *to != instance);
        self.parked.retain(|(held, _), _| *held != instance);
        self.shown_bars.retain(|(held, _)| *held != instance);
        self.refresh();
        self.apps.remove(&instance);
    }

    pub fn placed(
        &mut self,
        placer: EditorInstanceId,
        placed: &[DockedChild],
        framed: Option<DockedChild>,
    ) {
        let mut changed = self.offscreen.remove(&placer);
        let held = self.children.entry(placer).or_default();
        let before = held.len();
        held.retain(|child, record| {
            !record.frame || framed.is_some_and(|framed| framed.child == *child)
        });
        changed |= held.len() != before;
        for (child, record) in held.iter_mut().filter(|(_, record)| !record.frame) {
            let now = placed.iter().any(|docked| docked.child == *child);
            changed |= record.placed != now;
            record.placed = now;
        }
        for docked in placed {
            let record = Placed {
                tab: docked.tab,
                block: docked.block,
                placed: true,
                let_go: false,
                frame: false,
            };
            if held.insert(docked.child, record) != Some(record) {
                changed = true;
            }
        }
        if let Some(framed) = framed {
            let record = Placed {
                tab: framed.tab,
                block: framed.block,
                placed: true,
                let_go: false,
                frame: true,
            };
            if held.insert(framed.child, record) != Some(record) {
                changed = true;
            }
        }
        if held.is_empty() {
            self.children.remove(&placer);
        }
        if changed {
            self.refresh();
        }
    }

    pub fn offscreen(&mut self, placer: EditorInstanceId) {
        if self.offscreen.insert(placer) {
            self.refresh();
        }
    }

    pub fn heard(&mut self, app: &str, messages: Vec<DockMessage>) {
        if messages.is_empty() {
            return;
        }
        for message in messages {
            match message {
                DockMessage::Declare(declare) => {
                    let instance = declare.instance;
                    if !self.owns(app, instance) {
                        continue;
                    }
                    let before = self.declared.get(&instance);
                    match declare.declaration.map(|now| now.heard_after(before)) {
                        Some(declaration) => self.declared.insert(instance, declaration),
                        None => self.declared.remove(&instance),
                    };
                    self.refresh();
                }
                DockMessage::Edit(edited) => {
                    if self.owns(app, edited.instance) {
                        self.edit(edited.instance, &edited.edit);
                    }
                }
                DockMessage::ChildEdit(edited) => {
                    let DockChildEdit { child, tree, edit } = edited;
                    let of = self.sent.get(&tree);
                    if self.owns(app, child.instance)
                        && of.is_some_and(|sent| sent.root == child.instance)
                    {
                        self.change(tree, &edit);
                    }
                }
                DockMessage::Request(request) => {
                    let instance = request.instance;
                    if self.owns(app, instance) {
                        if let Some(outermost) = &mut self.outermost
                            && outermost.instance == instance
                        {
                            let asked = DockChildRequest {
                                child: OUTERMOST,
                                request: request.request,
                            };
                            outermost.updates.push(DockUpdate::ChildRequest(asked));
                            continue;
                        }
                        self.request(instance, request.request);
                    }
                }
                DockMessage::Host(host) => {
                    if self.owns(app, host.child.instance) {
                        self.host(host.child, host.hold, host.tree);
                    }
                }
                DockMessage::Event(told) => {
                    if self.owns(app, told.child.instance)
                        && let Some((owner, tab)) = self.owner(told.child, told.event.tab().clone())
                    {
                        self.send(owner, DockUpdate::Event(told.event.at(tab)));
                    }
                }
            }
        }
    }

    pub fn docked(&self, instance: EditorInstanceId) -> bool {
        self.docked.contains(&instance)
    }

    /// Whether a tab of `instance`'s own dock shows, or one of a dock joined in it, which may stand
    /// for all that shows of it. Without a dock, whether the tab it is docked in does, though it may
    /// have no room yet, as in a pane that opens.
    pub fn shown(&self, instance: EditorInstanceId) -> bool {
        match self.hosted.get(&instance) {
            Some(hosted) => {
                let children = self.children.get(&instance).into_iter().flatten();
                let mut within =
                    children.filter_map(|(child, _)| self.instance_of(instance, *child));
                !hosted.visible.is_empty()
                    || within.any(|child| self.joined(child) && self.shown(child))
            }
            None => (self.placer_of(instance))
                .is_some_and(|(placer, _, record)| self.shows_tab(placer, record.tab)),
        }
    }

    /// Whether the tab `tab` of `placer`'s dock shows its body.
    fn shows_tab(&self, placer: EditorInstanceId, tab: u64) -> bool {
        let outermost = self.outermost.as_ref();
        let tab = DockTabPath::own(tab);
        match outermost.filter(|held| held.instance == placer) {
            Some(outermost) => outermost.shows(&tab),
            None => (self.hosted.get(&placer)).is_some_and(|hosted| hosted.visible.contains(&tab)),
        }
    }

    /// Whether `instance`'s dock is spliced into its placer's, whose tabs show its menu.
    pub fn joined(&self, instance: EditorInstanceId) -> bool {
        self.docked(instance) && self.declared.contains_key(&instance)
    }

    pub fn resolve(&self, placer: EditorInstanceId, path: &DockTabPath) -> Option<(Uuid, u64)> {
        if path.via.is_empty() || self.docked(placer) {
            return None;
        }
        let mut owner = placer;
        let mut block = None;
        for child in &path.via {
            let record = self.children.get(&owner)?.get(child)?;
            owner = self.instance_of(owner, *child)?;
            block = Some(record.block);
        }
        let own = DockTabPath::own(path.tab);
        let shown = self
            .hosted
            .get(&owner)
            .is_some_and(|hosted| hosted.visible.contains(&own))
            || self
                .declared
                .get(&owner)
                .is_some_and(|declaration| declaration.shows_body(&own))
            || self
                .trees
                .get(&owner)
                .is_some_and(|tree| tree.is_of_empty(path.tab));
        shown.then_some((block?, path.tab))
    }

    /// Whether the dock hosting the outermost instance's shows `view`, a tab of it: a body placed
    /// there that does not `resolve` yet is about to, once that instance's app has said so of its
    /// child.
    pub fn shows_soon(&self, placer: EditorInstanceId, view: ViewId) -> bool {
        let outermost = self.outermost.as_ref();
        outermost.is_some_and(|outermost| {
            outermost.instance == placer && outermost.shows(&DockTabPath::own(view.0))
        })
    }

    pub fn take(&mut self, app: &str) -> Vec<(EditorInstanceId, DockUpdate)> {
        let apps = &self.apps;
        let (taken, kept) = std::mem::take(&mut self.outbox)
            .into_iter()
            .partition(|(to, _)| apps.get(to).is_some_and(|held| held == app));
        self.outbox = kept;
        taken
    }

    /// Passes a docked child's ask for its details to its placer when the host
    /// spliced its dock, so no frame of its shows a bar; whether it did.
    pub fn details(&mut self, instance: EditorInstanceId) -> bool {
        if !self.docked(instance) || !self.declared.contains_key(&instance) {
            return false;
        }
        let Some((placer, child, _)) = self.placer_of(instance) else {
            return false;
        };
        if let Some(app) = self.apps.get(&placer) {
            self.changed.insert(app.clone());
        }
        self.details.push((placer, child));
        true
    }

    pub fn take_details(&mut self, app: &str) -> Vec<(EditorInstanceId, ChildId)> {
        let apps = &self.apps;
        let (taken, kept) = std::mem::take(&mut self.details)
            .into_iter()
            .partition(|(to, _)| apps.get(to).is_some_and(|held| held == app));
        self.details = kept;
        taken
    }

    /// What the editor `instance` says of its view `view`, whose menu a joined dock's tab shows.
    pub fn set_view(&mut self, instance: EditorInstanceId, view: ViewId, state: &ViewState) {
        let key = (instance, view);
        let menu = state.of_menu();
        let held = self.menus.get(&key);
        if held.map_or(menu.menu.is_empty(), |held| *held == menu) {
            return;
        }
        match menu.menu.is_empty() {
            true => self.menus.remove(&key),
            false => self.menus.insert(key, menu),
        };
        if self.declared.contains_key(&instance) {
            self.refresh();
        }
    }

    /// The view shown as the tab `tab` of the dock of `placer`'s child, and the app of its editor.
    pub fn tab_view(&self, placer: EditorInstanceId, tab: DockedTab) -> Option<(&str, ViewRef)> {
        let child = DockChild {
            instance: placer,
            child: tab.child,
        };
        let (instance, tab) = self.owner(child, tab.tab)?;
        self.view_of(instance, tab)
    }

    /// The view shown as the tab `tab` of the outermost instance's dock, and the app of its
    /// editor.
    pub fn outermost_view(&self, tab: DockTabPath) -> Option<(&str, ViewRef)> {
        let outermost = self.outermost.as_ref()?.instance;
        let (instance, tab) = self.owner_from(outermost, tab)?;
        self.view_of(instance, tab)
    }

    fn view_of(&self, instance: EditorInstanceId, tab: DockTabPath) -> Option<(&str, ViewRef)> {
        let app = self.apps.get(&instance)?;
        let view = ViewId(tab.tab);
        Some((app, ViewRef { instance, view }))
    }

    /// The apps whose instances have dock updates to take since the last call.
    pub fn take_changed(&mut self) -> Vec<String> {
        self.changed.drain().collect()
    }

    /// Whether the instance's view `view` is one of the bars its dock declares.
    pub fn is_bar(&self, instance: EditorInstanceId, view: u64) -> bool {
        self.bar(instance, view).is_some()
    }

    /// The bar that is the instance's view `view`, as its dock declares it.
    pub fn bar(&self, instance: EditorInstanceId, view: u64) -> Option<&DockBar> {
        self.declared.get(&instance)?.bar(&DockTabPath::own(view))
    }

    /// Whether the instance's dock declares its view `view`, as a tab, a dialog, a bar or what an
    /// empty pane shows: one it no longer does has closed.
    pub fn declares(&self, instance: EditorInstanceId, view: u64) -> bool {
        let declared = self.declared.get(&instance);
        let view = DockTabPath::own(view);
        declared.is_some_and(|declared| declared.tab(&view).is_some() || declared.shows_body(&view))
    }

    fn owns(&self, app: &str, instance: EditorInstanceId) -> bool {
        self.apps.get(&instance).is_some_and(|held| held == app)
    }

    /// The editor of `child` of `placer`, while that is placed.
    fn instance_of(&self, placer: EditorInstanceId, child: ChildId) -> Option<EditorInstanceId> {
        self.children.get(&placer)?.get(&child)?;
        let instance = placer;
        self.editors.get(&DockChild { instance, child }).copied()
    }

    fn placer_of(&self, instance: EditorInstanceId) -> Option<(EditorInstanceId, ChildId, Placed)> {
        let of = *self.places.get(&instance)?;
        let record = self.children.get(&of.instance)?.get(&of.child)?;
        Some((of.instance, of.child, *record))
    }

    fn prefix(&self, placer: EditorInstanceId, record: &Placed) -> Option<String> {
        if record.frame && record.tab == ViewId::MAIN.0 {
            return Some(dock_prefix("frame", record.block));
        }
        let declaration = self.declared.get(&placer)?;
        let tab = declaration.tab(&DockTabPath::own(record.tab))?;
        Some(dock_prefix(&tab.key, record.block))
    }

    fn send(&mut self, to: EditorInstanceId, update: DockUpdate) {
        if let Some(app) = self.apps.get(&to) {
            self.changed.insert(app.clone());
        }
        self.outbox.push((to, update));
    }

    fn docked_set(&self) -> HashSet<EditorInstanceId> {
        self.children
            .iter()
            .flat_map(|(placer, children)| {
                children
                    .iter()
                    .filter(|(_, record)| !record.frame)
                    .filter_map(|(child, _)| self.instance_of(*placer, *child))
            })
            .collect()
    }

    fn framed_set(&self, docked: &HashSet<EditorInstanceId>) -> HashSet<EditorInstanceId> {
        let mut framed = HashSet::default();
        for _ in 0..=MAX_DOCK_NESTING {
            let next: HashSet<EditorInstanceId> = self
                .children
                .iter()
                .filter(|(placer, _)| docked.contains(placer) || framed.contains(*placer))
                .flat_map(|(placer, children)| {
                    let within = framed.contains(placer);
                    children
                        .iter()
                        .filter(move |(_, record)| {
                            record.frame && (within || record.tab != ViewId::MAIN.0)
                        })
                        .filter_map(|(child, _)| self.instance_of(*placer, *child))
                })
                .filter(|instance| !docked.contains(instance))
                .collect();
            if next == framed {
                break;
            }
            framed = next;
        }
        framed
    }

    fn frame_record(&self, instance: EditorInstanceId) -> Option<(ChildId, Placed)> {
        if !self.joins(instance) {
            return None;
        }
        let framed = self.framed.contains(&instance);
        self.children
            .get(&instance)?
            .iter()
            .find(|(_, record)| record.frame && (framed || record.tab != ViewId::MAIN.0))
            .map(|(child, record)| (*child, *record))
    }

    fn joins(&self, instance: EditorInstanceId) -> bool {
        self.docked.contains(&instance) || self.framed.contains(&instance)
    }

    fn alive(
        &self,
        docked: &HashSet<EditorInstanceId>,
        placer: EditorInstanceId,
        child: ChildId,
        record: &Placed,
    ) -> bool {
        if record.placed || self.offscreen.contains(&placer) {
            return true;
        }
        // The outermost's dock is hosted beside it, as a docked child's is.
        let beside = self
            .outermost
            .as_ref()
            .is_some_and(|held| held.instance == placer && held.declared.is_some());
        match beside || docked.contains(&placer) {
            // The root holds its tabs, so its own declaration says whether it still has this one,
            // unless the tab shows another child by now.
            true => {
                let shows_another = self.children.get(&placer).is_some_and(|children| {
                    children
                        .values()
                        .any(|other| other.placed && !other.frame && other.tab == record.tab)
                });
                !shows_another
                    && !record.let_go
                    && self.declared.get(&placer).is_some_and(|declaration| {
                        declaration.tab(&DockTabPath::own(record.tab)).is_some()
                    })
            }
            false => {
                self.held.contains(&(placer, child)) || self.hosting.contains_key(&(placer, child))
            }
        }
    }

    fn refresh(&mut self) {
        self.declare_outermost();
        let mut docked = self.docked_set();
        loop {
            let dead: Vec<(EditorInstanceId, ChildId)> = self
                .children
                .iter()
                .flat_map(|(placer, children)| {
                    children
                        .iter()
                        .filter(|(child, record)| !self.alive(&docked, *placer, **child, record))
                        .map(|(child, _)| (*placer, *child))
                })
                .collect();
            if dead.is_empty() {
                break;
            }
            for (placer, child) in dead {
                if let Some(children) = self.children.get_mut(&placer) {
                    children.remove(&child);
                    if children.is_empty() {
                        self.children.remove(&placer);
                    }
                }
                self.hosting.remove(&(placer, child));
                self.held.remove(&(placer, child));
            }
            docked = self.docked_set();
        }
        let framed = self.framed_set(&docked);
        for instance in docked
            .symmetric_difference(&self.docked)
            .chain(framed.symmetric_difference(&self.framed))
        {
            if let Some(app) = self.apps.get(instance) {
                self.changed.insert(app.clone());
            }
        }
        self.docked = docked;
        self.framed = framed;
        let released: Vec<EditorInstanceId> = self
            .hosted
            .keys()
            .filter(|instance| !self.joins(**instance))
            .copied()
            .collect();
        for instance in released {
            self.hosted.remove(&instance);
            self.shown_bars.retain(|(held, _)| *held != instance);
            self.send(instance, DockUpdate::Hosted(None));
        }
        let mut wanted: HashMap<(EditorInstanceId, ChildId), DockDeclaration> = HashMap::default();
        for (placer, children) in &self.children {
            if self.joins(*placer) {
                continue;
            }
            for (child, _) in children.iter().filter(|(_, record)| !record.frame) {
                if let Some(spliced) = self
                    .instance_of(*placer, *child)
                    .and_then(|instance| self.spliced(instance, 0))
                {
                    wanted.insert((*placer, *child), spliced);
                }
            }
        }
        let withdrawn: Vec<(EditorInstanceId, ChildId)> = self
            .delivered
            .keys()
            .filter(|key| !wanted.contains_key(key))
            .copied()
            .collect();
        for (root, child) in withdrawn {
            self.delivered.remove(&(root, child));
            if self.hosting.get(&(root, child)) == Some(&Hosting::Awaited) {
                self.hosting.remove(&(root, child));
            }
            let declaration = None;
            self.send(
                root,
                DockUpdate::Child(DockDeclaredChild { child, declaration }),
            );
        }
        let mut wanted: Vec<_> = wanted.into_iter().collect();
        wanted.sort_by_key(|((root, child), _)| (*root, *child));
        for ((root, child), declaration) in wanted {
            if self.delivered.get(&(root, child)) == Some(&declaration) {
                continue;
            }
            let before = (self.delivered).insert((root, child), declaration.clone());
            self.hosting
                .entry((root, child))
                .or_insert(Hosting::Awaited);
            self.send(
                root,
                DockUpdate::Child(DockDeclaredChild {
                    child,
                    declaration: Some(declaration.sent_after(before.as_ref())),
                }),
            );
        }
        self.refresh_trees();
    }

    /// Has each root hold the layout trees of the docks it was told of, and no other.
    fn refresh_trees(&mut self) {
        let mut wanted: Vec<Joint> = Vec::new();
        for (root, child) in self.delivered.keys() {
            let record = self.children.get(root).and_then(|held| held.get(child));
            let instance = self.instance_of(*root, *child);
            if let (Some(record), Some(instance)) = (record, instance) {
                wanted.push(Joint {
                    root: *root,
                    child: *child,
                    owner: Vec::new(),
                    instance,
                    tab: record.tab,
                });
            }
        }
        wanted.sort();
        let mut next = 0;
        while let Some(placer) = wanted.get(next).cloned() {
            next += 1;
            if placer.owner.len() >= MAX_DOCK_NESTING {
                continue;
            }
            for (within, record) in self.children.get(&placer.instance).into_iter().flatten() {
                let instance = self.instance_of(placer.instance, *within);
                let instance = instance.filter(|inner| self.declared.contains_key(inner));
                let Some(instance) = instance
                    .filter(|_| !record.frame && self.prefix(placer.instance, record).is_some())
                else {
                    continue;
                };
                let mut joint = Joint {
                    instance,
                    tab: record.tab,
                    ..placer.clone()
                };
                joint.owner.push(*within);
                wanted.push(joint);
            }
        }
        let left: Vec<u64> = self
            .sent
            .iter()
            .filter(|(_, sent)| !sent.is_outermost())
            .filter(|(_, sent)| !wanted.contains(&sent.joint()))
            .map(|(tree, _)| *tree)
            .collect();
        for tree in left {
            self.leave(tree);
        }
        for joint in wanted {
            if !self.sent.values().any(|sent| sent.joint() == joint) {
                self.join(joint);
            }
        }
    }

    fn spliced(&self, instance: EditorInstanceId, depth: usize) -> Option<DockDeclaration> {
        if depth > MAX_DOCK_NESTING {
            return None;
        }
        let mut declaration = self.with_menus(instance, self.declared.get(&instance)?);
        for bar in &mut declaration.bars {
            if bar.tab.is_own() && !self.shown_bars.contains(&(instance, bar.tab.tab)) {
                bar.placement = self.lands(instance, bar);
            }
        }
        for (child, record) in self.children.get(&instance).into_iter().flatten() {
            if record.frame {
                continue;
            }
            let Some((of, inner)) = self
                .instance_of(instance, *child)
                .and_then(|inner| Some((inner, self.spliced(inner, depth + 1)?)))
            else {
                continue;
            };
            let Some(prefix) = self.prefix(instance, record) else {
                continue;
            };
            let lent = self.first_tab(of, depth + 1);
            declaration.splice(record.tab, *child, &prefix, &inner, lent);
        }
        if let Some((child, record)) = self.frame_record(instance)
            && let Some(prefix) = self.prefix(instance, &record)
        {
            let inner = (self.instance_of(instance, child))
                .and_then(|inner| self.spliced(inner, depth + 1))
                .unwrap_or_else(empty_declaration);
            let host = (record.tab != ViewId::MAIN.0).then_some(record.tab);
            // A phone's stacked dock has no bands.
            let hosted = self.hosted.get(&instance);
            let bands = hosted.is_none_or(|hosted| hosted.mode != DockMode::Stacked);
            let stays = |bar: &DockBar| {
                let banded =
                    bands && matches!(self.lands(instance, bar), DockBarPlacement::Beside(_));
                banded && !inner.bars.iter().any(|taking| taking.key == bar.key)
            };
            declaration.splice_bars(host, child, &prefix, &inner, stays);
        }
        Some(declaration)
    }

    /// The first tab of `instance`'s dock, of the one joined in its place where there is one.
    fn first_tab(&self, instance: EditorInstanceId, depth: usize) -> Option<DockTabPath> {
        let first = self.trees.get(&instance)?.first_view()?;
        let mut children = self.children.get(&instance).into_iter().flatten();
        let within = children
            .find(|(_, record)| !record.frame && record.tab == first)
            .filter(|_| depth < MAX_DOCK_NESTING)
            .and_then(|(child, _)| {
                let inner = self.instance_of(instance, *child)?;
                self.declared.get(&inner)?;
                Some(self.first_tab(inner, depth + 1)?.through(*child))
            });
        Some(within.unwrap_or(DockTabPath::own(first)))
    }

    /// Where `instance`'s own bar `bar` last was, or was declared.
    fn last(&self, instance: EditorInstanceId, bar: &DockBar) -> DockBarPlacement {
        let parked = (bar.tab.is_own())
            .then(|| self.parked.get(&(instance, bar.tab.tab)))
            .flatten();
        parked
            .map_or(&bar.placement, |held| &held.placement)
            .clone()
    }

    /// Where `instance`'s own bar `bar` lies, or comes to lie as the root takes it in: where it last
    /// was. One that yet has to show and takes its placer's frame lies where the placer's of the same key was, or else over the
    /// page: a band of its own would move what the placer shows, in the middle of the press that
    /// took the frame. The placer's own bands stay beside it for the same reason.
    fn lands(&self, instance: EditorInstanceId, bar: &DockBar) -> DockBarPlacement {
        if self.shown_bars.contains(&(instance, bar.tab.tab)) {
            return self.last(instance, bar);
        }
        let placer = self.placer_of(instance).filter(|(placer, child, _)| {
            let of = self.frame_record(*placer);
            of.is_some_and(|(of, _)| of == *child)
        });
        let Some((placer, ..)) = placer else {
            return self.last(instance, bar);
        };
        let mut bars = (self.declared.get(&placer).into_iter()).flat_map(|placer| &placer.bars);
        if let Some(same) = bars.find(|held| held.tab.is_own() && held.key == bar.key) {
            return self.lands(placer, same);
        }
        match self.last(instance, bar) {
            DockBarPlacement::Beside(at) => DockBarPlacement::Over(at),
            at => at,
        }
    }

    /// Passes `asker`'s request up to the root.
    fn request(&mut self, asker: EditorInstanceId, request: DockRequest) {
        let mut request = request;
        let mut instance = asker;
        for _ in 0..=MAX_DOCK_NESTING {
            let Some((placer, child, record)) = self.placer_of(instance) else {
                return;
            };
            let bar = matches!(
                request,
                DockRequest::PlaceBar(_) | DockRequest::MoveBar(_) | DockRequest::HideBar(_)
            );
            if record.frame && !bar {
                return;
            }
            if !self.joins(placer) {
                let asked = DockChildRequest { child, request };
                self.send(placer, DockUpdate::ChildRequest(asked));
                return;
            }
            request = request.through(child);
            instance = placer;
        }
    }

    fn host(&mut self, child: DockChild, hold: DockHold, heard: u64) {
        let DockChild {
            instance: root,
            child,
        } = child;
        match hold {
            DockHold::Released => self.held.remove(&(root, child)),
            DockHold::Hosted(_) | DockHold::Placing => self.held.insert((root, child)),
        };
        if matches!(hold, DockHold::Released) {
            self.let_go(root, child);
        }
        if self.joins(root) {
            return;
        }
        let there = self.children.get(&root);
        if !there.is_some_and(|children| children.contains_key(&child)) {
            return;
        }
        // Awaited is answered only by a hold sent after the root heard of that dock: one
        // sent before it says nothing of it, and taking it (a `Placing` while the child was
        // still placed, say) would leave a child the root is about to host unawaited, dropped
        // before its answer lands.
        if self.hosting.get(&(root, child)) == Some(&Hosting::Awaited)
            && !(self.sent.get(&heard))
                .is_some_and(|sent| sent.root == root && sent.joined.child == child)
        {
            return;
        }
        let hosted = match hold {
            DockHold::Hosted(hosted) => {
                self.hosting.insert((root, child), Hosting::Hosted);
                Some(hosted)
            }
            DockHold::Placing => {
                self.hosting.remove(&(root, child));
                None
            }
            DockHold::Released => {
                self.hosting.remove(&(root, child));
                None
            }
        };
        if let Some(instance) = self.instance_of(root, child) {
            self.split(instance, hosted, 0);
        }
        self.refresh();
    }

    /// `placer`, whose dock another holds, let `child` go while the tab it was placed in shows, or
    /// `child`'s own dock in place of that:
    /// the tab stays without it. One let go as its tab is hidden, whose body goes with it, stays
    /// open for when the tab shows again.
    fn let_go(&mut self, placer: EditorInstanceId, child: ChildId) {
        let children = self.children.get(&placer);
        let tab = children.and_then(|children| Some(children.get(&child)?.tab));
        let in_its_place = || {
            let joined = self.instance_of(placer, child);
            joined.is_some_and(|joined| self.shown(joined))
        };
        if !tab.is_some_and(|tab| self.shows_tab(placer, tab) || in_its_place()) {
            return;
        }
        let children = self.children.get_mut(&placer);
        if let Some(record) = children.and_then(|children| children.get_mut(&child)) {
            record.placed = false;
            record.let_go = true;
            self.refresh();
        }
    }

    fn split(&mut self, instance: EditorInstanceId, hosted: Option<DockHosted>, depth: usize) {
        if depth > MAX_DOCK_NESTING || !self.joins(instance) {
            return;
        }
        let children: Vec<(ChildId, Placed)> = self
            .children
            .get(&instance)
            .map(|children| {
                children
                    .iter()
                    .map(|(child, record)| (*child, *record))
                    .collect()
            })
            .unwrap_or_default();
        let hosts: Vec<(ChildId, u64)> = children
            .iter()
            .filter(|(_, record)| !record.frame)
            .map(|(child, record)| (*child, record.tab))
            .collect();
        let mut own = hosted.as_ref().map(|hosted| hosted.own(&hosts));
        self.shown_bars.retain(|(held, _)| *held != instance);
        if let Some(own) = &mut own {
            self.park(instance, own);
        }
        if self.hosted.get(&instance) != own.as_ref() {
            match &own {
                Some(own) => self.hosted.insert(instance, own.clone()),
                None => self.hosted.remove(&instance),
            };
            self.send(instance, DockUpdate::Hosted(own));
        }
        for (child, record) in children {
            let Some(inner) = self.instance_of(instance, child) else {
                continue;
            };
            if record.frame && !self.framed.contains(&inner) {
                continue;
            }
            let declaration = hosted.as_ref().and_then(|_| self.spliced(inner, depth + 1));
            let part = match (&hosted, record.frame) {
                (Some(hosted), true) => {
                    let host = (record.tab != ViewId::MAIN.0).then_some(record.tab);
                    Some(hosted.frame_child(child, host, &|bar| {
                        declaration.as_ref()?.bar(bar).map(|bar| bar.owner.clone())
                    }))
                }
                (Some(hosted), false) => hosted.child(child).map(|mut part| {
                    if let Some(declaration) = &declaration {
                        part.own_dock_bars(declaration);
                    }
                    part
                }),
                (None, _) => None,
            };
            self.split(inner, part, depth + 1);
        }
    }

    /// Keeps where `own` has `instance`'s bars, and adds to it, where they last were, those it
    /// lacks: a child took the frame they show in, or the root has yet to hear of them.
    fn park(&mut self, instance: EditorInstanceId, own: &mut DockHosted) {
        for bar in &own.arranged.bars {
            self.shown_bars.insert((instance, bar.bar.tab));
            self.parked.insert(
                (instance, bar.bar.tab),
                Parked {
                    placement: bar.placement.clone(),
                    hidden: bar.hidden,
                    display: bar.display.clone(),
                },
            );
        }
        let Some(declaration) = self.declared.get(&instance) else {
            return;
        };
        let hidden: Vec<DockPlacedBar> = declaration
            .bars
            .iter()
            .filter(|bar| bar.tab.is_own())
            .filter(|bar| !self.shown_bars.contains(&(instance, bar.tab.tab)))
            .map(|bar| {
                let parked = self.parked.get(&(instance, bar.tab.tab));
                DockPlacedBar {
                    bar: bar.tab.clone(),
                    owner: bar.owner.clone(),
                    placement: self.lands(instance, bar),
                    hidden: parked.is_some_and(|held| held.hidden),
                    home: bar.display.clone(),
                    display: parked.and_then(|held| held.display.clone()),
                }
            })
            .collect();
        own.arranged.bars.extend(hidden);
        if let Some(previous) = self.hosted.get(&instance) {
            let order = |bar: &DockPlacedBar| {
                previous
                    .arranged
                    .bars
                    .iter()
                    .position(|held| held.bar == bar.bar)
                    .unwrap_or(usize::MAX)
            };
            own.arranged.bars.sort_by_key(order);
        }
    }

    fn owner(&self, child: DockChild, tab: DockTabPath) -> Option<(EditorInstanceId, DockTabPath)> {
        let DockChild {
            instance: root,
            child,
        } = child;
        if self.joins(root) {
            return None;
        }
        let (owner, path) = self.owner_from(root, tab.through(child))?;
        (owner != root).then_some((owner, path))
    }

    /// The instance declaring the tab `path` of `placer`'s dock leads to, and the tab there.
    fn owner_from(
        &self,
        mut placer: EditorInstanceId,
        mut path: DockTabPath,
    ) -> Option<(EditorInstanceId, DockTabPath)> {
        while let Some(first) = path.via.first().copied() {
            let instance = self.instance_of(placer, first)?;
            let within = path.within(first)?;
            placer = instance;
            path = within;
        }
        Some((placer, path))
    }
}

fn empty_declaration() -> DockDeclaration {
    DockDeclaration {
        closed: Vec::new(),
        lifted: Vec::new(),
        tabs: Vec::new(),
        focus: None,
        groups: Vec::new(),
        dialogs: Vec::new(),
        bars: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
