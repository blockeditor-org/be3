//! Docks that join across apps (projects/be3/guides/apps/children.md): each instance's declaration, spliced
//! into the root's, and what the root hosts split back into each instance's own tabs. The host
//! holds one `Docks` for every app it runs and tells it what each placer placed and what each app
//! said.

use be_lib_stable_hash::{HashMap, HashSet};
use std::collections::{BTreeMap, BTreeSet};

use be_sdk_api::{
    ChildId, DockBarPlacement, DockChild, DockChildRequest, DockClosedTab, DockDeclaration,
    DockDeclaredChild, DockHold, DockHosted, DockHostedView, DockMessage, DockPlacedBar,
    DockRequest, DockTabPath, DockTree, DockUpdate, EditorInstanceId, MAX_DOCK_NESTING, ViewId,
    ViewRef, ViewState, dock_prefix, shell_types::DockedTab,
};
use uuid::Uuid;

/// The child the outermost instance (`Docks::set_outermost`) is to the dock hosting its dock.
pub const OUTERMOST: ChildId = outermost_in(ViewId::MAIN);

/// The child the outermost instance's view `view` (its view of a further display) is to the dock
/// hosting the one declared there.
pub const fn outermost_in(view: ViewId) -> ChildId {
    ChildId(view.0)
}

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
    pane: Option<DockTabPath>,
}

/// A restore an instance asked for, forwarded to the root as the `seq`th of `child`'s.
struct Restoring {
    asker: EditorInstanceId,
    root: EditorInstanceId,
    child: ChildId,
    seq: u64,
}

#[derive(Default)]
pub struct Docks {
    apps: HashMap<EditorInstanceId, String>,
    blocks: HashMap<Uuid, EditorInstanceId>,
    children: HashMap<EditorInstanceId, BTreeMap<ChildId, Placed>>,
    declared: HashMap<EditorInstanceId, DockDeclaration>,
    /// The docks instances declare in views of theirs besides their main one: heard only of the
    /// outermost, in its views of further displays, as no other's joins one.
    beside: HashMap<(EditorInstanceId, ViewId), DockDeclaration>,
    hosting: HashMap<(EditorInstanceId, ChildId), Hosting>,
    /// The children whose placer holds the tab they are placed in (`DockHold`, until `Released`):
    /// each stays open while that tab is hidden. A placer that joins another dock holds none of
    /// its tabs itself: its declaration says which it has (`alive`).
    held: HashSet<(EditorInstanceId, ChildId)>,
    delivered: HashMap<(EditorInstanceId, ChildId), DockDeclaration>,
    /// The `epoch` of the last declaration or withdrawal sent for each docked child, from one
    /// count that only grows, so a child placed again never repeats an earlier one.
    epochs: HashMap<(EditorInstanceId, ChildId), u64>,
    epoch: u64,
    hosted: HashMap<EditorInstanceId, DockHosted>,
    /// How many of each instance's restores the root has taken, or the host dropped: each
    /// `DockHosted` it sends the instance carries the count.
    restored: HashMap<EditorInstanceId, u64>,
    /// How many restores the host has forwarded to each root for each child.
    forwarded: HashMap<(EditorInstanceId, ChildId), u64>,
    restoring: Vec<Restoring>,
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
/// and what that is yet to hear: updates of its child `OUTERMOST` and those of the instance's
/// further views (`outermost_in`), as a placer hears its children's.
struct Outermost {
    instance: EditorInstanceId,
    declared: BTreeMap<ViewId, DockDeclaration>,
    updates: Vec<DockUpdate>,
    /// The tabs of its main view's dock whose bodies show.
    visible: Vec<DockTabPath>,
}

impl Docks {
    pub fn register(&mut self, instance: EditorInstanceId, app: &str, block: Option<Uuid>) {
        self.apps.insert(instance, app.to_owned());
        if let Some(block) = block
            && self.blocks.insert(block, instance) != Some(instance)
        {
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
                declared: BTreeMap::new(),
                updates: Vec::new(),
                visible: Vec::new(),
            });
            self.declare_outermost();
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
        for message in &messages {
            if let DockMessage::Host(host) = message
                && host.child.child == OUTERMOST
            {
                outermost.visible = match &host.hold {
                    DockHold::Hosted(hosted) => hosted.visible.clone(),
                    DockHold::Placing | DockHold::Released => Vec::new(),
                };
            }
        }
        for message in messages {
            let update = match message {
                DockMessage::Host(host) => DockUpdate::Hosted(DockHostedView {
                    view: ViewId(host.child.child.0),
                    hosted: match host.hold {
                        DockHold::Hosted(hosted) => Some(hosted),
                        DockHold::Placing | DockHold::Released => None,
                    },
                }),
                DockMessage::Close(close) => DockUpdate::Close(DockClosedTab {
                    view: ViewId(close.child.child.0),
                    tab: close.tab,
                }),
                DockMessage::Declare(_) | DockMessage::Request(_) => continue,
            };
            self.send(instance, update);
        }
    }

    /// Passes on what the outermost instance declares once that changed.
    fn declare_outermost(&mut self) {
        let Some(instance) = self.outermost.as_ref().map(|held| held.instance) else {
            return;
        };
        let beside = self.beside.iter().filter(|((of, _), _)| *of == instance);
        let declared: BTreeMap<ViewId, DockDeclaration> = beside
            .map(|((_, view), declaration)| (*view, declaration))
            .chain(
                self.declared
                    .get(&instance)
                    .map(|main| (ViewId::MAIN, main)),
            )
            .map(|(view, declaration)| (view, self.with_menus(instance, declaration)))
            .collect();
        let Some(outermost) = &mut self.outermost else {
            return;
        };
        let held = std::mem::replace(&mut outermost.declared, declared);
        let views: BTreeSet<ViewId> = held
            .keys()
            .chain(outermost.declared.keys())
            .copied()
            .collect();
        for view in views {
            let declaration = outermost.declared.get(&view);
            if held.get(&view) != declaration {
                self.epoch += 1;
                outermost.updates.push(DockUpdate::Child(DockDeclaredChild {
                    child: outermost_in(view),
                    declaration: declaration.cloned(),
                    epoch: self.epoch,
                }));
            }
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

    /// The editor registered for `block`, if one is (`register`): the docks know one editor of
    /// each block.
    pub fn block_editor(&self, block: Uuid) -> Option<EditorInstanceId> {
        self.blocks.get(&block).copied()
    }

    pub fn forget(&mut self, instance: EditorInstanceId) {
        self.outermost.take_if(|held| held.instance == instance);
        self.menus.retain(|(held, _), _| *held != instance);
        self.blocks.retain(|_, held| *held != instance);
        self.children.remove(&instance);
        self.offscreen.remove(&instance);
        self.declared.remove(&instance);
        self.beside.retain(|(held, _), _| *held != instance);
        self.hosted.remove(&instance);
        self.hosting.retain(|(root, _), _| *root != instance);
        self.held.retain(|(placer, _)| *placer != instance);
        self.delivered.retain(|(root, _), _| *root != instance);
        self.epochs.retain(|(root, _), _| *root != instance);
        self.forget_restores(instance);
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
                    let instance = declare.view.instance;
                    if !self.owns(app, instance) {
                        continue;
                    }
                    let further = (instance, declare.view.view);
                    let before = match declare.view.view.is_main() {
                        true => self.declared.get(&instance),
                        false => self.beside.get(&further),
                    };
                    let declaration = declare.declaration.map(|now| now.heard_after(before));
                    match (declare.view.view.is_main(), declaration) {
                        (true, Some(declaration)) => self.declared.insert(instance, declaration),
                        (true, None) => self.declared.remove(&instance),
                        (false, Some(declaration)) => self.beside.insert(further, declaration),
                        (false, None) => self.beside.remove(&further),
                    };
                    self.refresh();
                }
                DockMessage::Request(request) => {
                    let instance = request.view.instance;
                    if self.owns(app, instance) {
                        if let Some(outermost) = &mut self.outermost
                            && outermost.instance == instance
                        {
                            let asked = DockChildRequest {
                                child: outermost_in(request.view.view),
                                owner: Vec::new(),
                                request: request.request,
                            };
                            outermost.updates.push(DockUpdate::ChildRequest(asked));
                            continue;
                        }
                        if !request.view.view.is_main() {
                            continue;
                        }
                        let restore = matches!(request.request, DockRequest::Restore(_));
                        let to = self.request(instance, request.request);
                        match to {
                            Some((root, child)) if restore => {
                                let forwarded = self.forwarded.entry((root, child)).or_default();
                                *forwarded += 1;
                                let seq = *forwarded;
                                self.restoring.push(Restoring {
                                    asker: instance,
                                    root,
                                    child,
                                    seq,
                                });
                            }
                            _ if restore => self.dropped_restore(instance),
                            _ => {}
                        }
                    }
                }
                DockMessage::Host(host) => {
                    if self.owns(app, host.child.instance) {
                        self.host(host.child, host.hold, host.seen);
                    }
                }
                DockMessage::Close(close) => {
                    if self.owns(app, close.child.instance)
                        && let Some((owner, tab)) = self.owner(close.child, close.tab)
                    {
                        self.send(
                            owner,
                            DockUpdate::Close(DockClosedTab {
                                view: ViewId::MAIN,
                                tab,
                            }),
                        );
                    }
                }
            }
        }
    }

    pub fn docked(&self, instance: EditorInstanceId) -> bool {
        self.docked.contains(&instance)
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
            owner = self.instance_of(owner, record)?;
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
                .is_some_and(|declaration| declaration.shows_body(&own));
        shown.then_some((block?, path.tab))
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
        let further = self.beside.iter().filter(|((of, _), _)| *of == instance);
        let mut declared = self
            .declared
            .get(&instance)
            .into_iter()
            .chain(further.map(|(_, declaration)| declaration));
        declared.any(|declaration| declaration.bar(&DockTabPath::own(view)).is_some())
    }

    fn owns(&self, app: &str, instance: EditorInstanceId) -> bool {
        self.apps.get(&instance).is_some_and(|held| held == app)
    }

    fn instance_of(&self, placer: EditorInstanceId, record: &Placed) -> Option<EditorInstanceId> {
        self.blocks
            .get(&record.block)
            .copied()
            .filter(|instance| *instance != placer)
    }

    fn placer_of(&self, instance: EditorInstanceId) -> Option<(EditorInstanceId, ChildId, Placed)> {
        self.children.iter().find_map(|(placer, children)| {
            children.iter().find_map(|(child, record)| {
                (self.instance_of(*placer, record) == Some(instance))
                    .then_some((*placer, *child, *record))
            })
        })
    }

    fn prefix(&self, placer: EditorInstanceId, record: &Placed) -> Option<String> {
        if record.frame && record.tab == ViewId::MAIN.0 {
            return Some(dock_prefix("frame", record.block.into_bytes()));
        }
        let declaration = self.declared.get(&placer)?;
        let tab = declaration.tab(&DockTabPath::own(record.tab))?;
        Some(dock_prefix(&tab.key, record.block.into_bytes()))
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
                    .values()
                    .filter(|record| !record.frame)
                    .filter_map(|record| self.instance_of(*placer, record))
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
                        .values()
                        .filter(move |record| {
                            record.frame && (within || record.tab != ViewId::MAIN.0)
                        })
                        .filter_map(|record| self.instance_of(*placer, record))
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
        let beside = self.outermost.as_ref().is_some_and(|held| {
            held.instance == placer && held.declared.contains_key(&ViewId::MAIN)
        });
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
                self.epochs.remove(&(placer, child));
                self.answer_restores(placer, child, None);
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
            self.send(
                instance,
                DockUpdate::Hosted(DockHostedView {
                    view: ViewId::MAIN,
                    hosted: None,
                }),
            );
        }
        let mut wanted: HashMap<(EditorInstanceId, ChildId), DockDeclaration> = HashMap::default();
        for (placer, children) in &self.children {
            if self.joins(*placer) {
                continue;
            }
            for (child, record) in children.iter().filter(|(_, record)| !record.frame) {
                if let Some(spliced) = self
                    .instance_of(*placer, record)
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
            self.answer_restores(root, child, None);
            if self.hosting.get(&(root, child)) == Some(&Hosting::Awaited) {
                self.hosting.remove(&(root, child));
            }
            let epoch = self.next_epoch(root, child);
            self.send(
                root,
                DockUpdate::Child(DockDeclaredChild {
                    child,
                    declaration: None,
                    epoch,
                }),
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
            let epoch = self.next_epoch(root, child);
            self.send(
                root,
                DockUpdate::Child(DockDeclaredChild {
                    child,
                    declaration: Some(declaration.sent_after(before.as_ref())),
                    epoch,
                }),
            );
        }
    }

    fn next_epoch(&mut self, root: EditorInstanceId, child: ChildId) -> u64 {
        self.epoch += 1;
        self.epochs.insert((root, child), self.epoch);
        self.epoch
    }

    fn spliced(&self, instance: EditorInstanceId, depth: usize) -> Option<DockDeclaration> {
        if depth > MAX_DOCK_NESTING {
            return None;
        }
        let mut declaration = self.with_menus(instance, self.declared.get(&instance)?);
        for bar in &mut declaration.bars {
            if let Some(parked) = self.returning(instance, &bar.tab) {
                bar.placement = parked.placement;
                bar.pane = parked.pane;
            }
        }
        let kept: HashMap<String, DockBarPlacement> = declaration
            .bars
            .iter()
            .filter(|bar| bar.tab.is_own())
            .map(|bar| {
                let placement = self.parked.get(&(instance, bar.tab.tab));
                (
                    bar.key.clone(),
                    placement.map_or_else(|| bar.placement.clone(), |held| held.placement.clone()),
                )
            })
            .collect();
        for (child, record) in self.children.get(&instance).into_iter().flatten() {
            if record.frame {
                continue;
            }
            let Some(inner) = self
                .instance_of(instance, record)
                .and_then(|inner| self.spliced(inner, depth + 1))
            else {
                continue;
            };
            let Some(prefix) = self.prefix(instance, record) else {
                continue;
            };
            let _ = declaration.splice(record.tab, *child, &prefix, &inner);
        }
        if let Some((child, record)) = self.frame_record(instance)
            && let Some(prefix) = self.prefix(instance, &record)
        {
            let framer = self.instance_of(instance, &record);
            let mut inner = framer
                .and_then(|inner| self.spliced(inner, depth + 1))
                .unwrap_or_else(empty_declaration);
            if let Some(framer) = framer {
                for bar in &mut inner.bars {
                    let entering =
                        bar.tab.is_own() && !self.shown_bars.contains(&(framer, bar.tab.tab));
                    if let Some(placement) = kept.get(&bar.key).filter(|_| entering) {
                        bar.placement = placement.clone();
                    }
                }
            }
            let host = (record.tab != ViewId::MAIN.0).then_some(record.tab);
            declaration.splice_bars(host, child, &prefix, &inner);
        }
        Some(declaration)
    }

    fn returning(&self, instance: EditorInstanceId, bar: &DockTabPath) -> Option<Parked> {
        if !bar.is_own() || self.shown_bars.contains(&(instance, bar.tab)) {
            return None;
        }
        self.parked.get(&(instance, bar.tab)).cloned()
    }

    /// Passes `asker`'s request up to the root, and says which root and child it went to.
    fn request(
        &mut self,
        asker: EditorInstanceId,
        request: DockRequest,
    ) -> Option<(EditorInstanceId, ChildId)> {
        let mut request = request;
        let mut instance = asker;
        let mut owner = Vec::new();
        for _ in 0..=MAX_DOCK_NESTING {
            let (placer, child, record) = self.placer_of(instance)?;
            let bar = matches!(
                request,
                DockRequest::PlaceBar(_) | DockRequest::MoveBar(_) | DockRequest::HideBar(_)
            );
            if record.frame && !bar {
                return None;
            }
            if !self.joins(placer) {
                owner.reverse();
                self.send(
                    placer,
                    DockUpdate::ChildRequest(DockChildRequest {
                        child,
                        owner,
                        request,
                    }),
                );
                return Some((placer, child));
            }
            let prefix = self.prefix(placer, &record)?;
            request = request.through(child, &prefix).ok()?;
            owner.push(child);
            instance = placer;
        }
        None
    }

    /// Counts a restore of `asker`'s that goes nowhere as done, and tells it so if the root
    /// hosts its dock.
    fn dropped_restore(&mut self, asker: EditorInstanceId) {
        *self.restored.entry(asker).or_default() += 1;
        if let Some(hosted) = self.hosted.get_mut(&asker) {
            hosted.restored = self.restored[&asker];
            let hosted = hosted.clone();
            self.send(
                asker,
                DockUpdate::Hosted(DockHostedView {
                    view: ViewId::MAIN,
                    hosted: Some(hosted),
                }),
            );
        }
    }

    /// Counts the restores forwarded to `root` for `child` that the root has taken as done, or
    /// every one when `taken` is `None`, as when the root lets the child go, so none waits for
    /// good. Each asker hears its count with what the root hosts next (`split`).
    fn answer_restores(&mut self, root: EditorInstanceId, child: ChildId, taken: Option<u64>) {
        let mut answered = Vec::new();
        self.restoring.retain(|restoring| {
            let done = restoring.root == root
                && restoring.child == child
                && taken.is_none_or(|taken| restoring.seq <= taken);
            if done {
                answered.push(restoring.asker);
            }
            !done
        });
        for asker in answered {
            *self.restored.entry(asker).or_default() += 1;
        }
    }

    fn forget_restores(&mut self, instance: EditorInstanceId) {
        self.restored.remove(&instance);
        self.forwarded.retain(|(root, _), _| *root != instance);
        self.restoring
            .retain(|restoring| restoring.asker != instance);
        let children: Vec<ChildId> = self
            .restoring
            .iter()
            .filter(|restoring| restoring.root == instance)
            .map(|restoring| restoring.child)
            .collect();
        for child in children {
            self.answer_restores(instance, child, None);
        }
    }

    fn host(&mut self, child: DockChild, hold: DockHold, seen: u64) {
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
        let Some(record) = self
            .children
            .get(&root)
            .and_then(|children| children.get(&child))
            .copied()
        else {
            return;
        };
        // Awaited is answered only by a hold sent after the root heard that declaration: one
        // sent before it says nothing of it, and taking it (a `Placing` while the child was
        // still placed, say) would leave a child the root is about to host unawaited, dropped
        // before its answer lands.
        if self.hosting.get(&(root, child)) == Some(&Hosting::Awaited)
            && self.epochs.get(&(root, child)).copied().unwrap_or(0) != seen
        {
            return;
        }
        let hosted = match hold {
            DockHold::Hosted(hosted) => {
                self.hosting.insert((root, child), Hosting::Hosted);
                self.answer_restores(root, child, Some(hosted.restored));
                Some(hosted)
            }
            DockHold::Placing => {
                self.hosting.remove(&(root, child));
                None
            }
            DockHold::Released => {
                self.hosting.remove(&(root, child));
                self.answer_restores(root, child, None);
                None
            }
        };
        if let Some(instance) = self.instance_of(root, &record) {
            self.split(instance, hosted, 0);
        }
        self.refresh();
    }

    /// `placer`, whose dock another holds, let `child` go while the tab it was placed in shows:
    /// the tab stays without it. One let go as its tab is hidden, whose body goes with it, stays
    /// open for when the tab shows again.
    fn let_go(&mut self, placer: EditorInstanceId, child: ChildId) {
        let children = self.children.get_mut(&placer);
        let Some(record) = children.and_then(|children| children.get_mut(&child)) else {
            return;
        };
        let tab = DockTabPath::own(record.tab);
        let outermost = self.outermost.as_ref();
        let visible = match outermost.filter(|held| held.instance == placer) {
            Some(outermost) => Some(&outermost.visible),
            None => self.hosted.get(&placer).map(|hosted| &hosted.visible),
        };
        if visible.is_some_and(|visible| visible.contains(&tab)) {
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
        let mut own = hosted.as_ref().and_then(|hosted| hosted.own(&hosts).ok());
        if let Some(own) = &mut own {
            self.park(instance, own);
            own.restored = self.restored.get(&instance).copied().unwrap_or(0);
        }
        if self.hosted.get(&instance) != own.as_ref() {
            match &own {
                Some(own) => self.hosted.insert(instance, own.clone()),
                None => self.hosted.remove(&instance),
            };
            self.send(
                instance,
                DockUpdate::Hosted(DockHostedView {
                    view: ViewId::MAIN,
                    hosted: own,
                }),
            );
        }
        for (child, record) in children {
            let Some(inner) = self.instance_of(instance, &record) else {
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
                (Some(hosted), false) => self
                    .prefix(instance, &record)
                    .and_then(|prefix| hosted.child(child, &prefix).ok().flatten())
                    .map(|mut part| {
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
        self.shown_bars.retain(|(held, _)| *held != instance);
        for bar in &own.layout.bars {
            self.shown_bars.insert((instance, bar.bar.tab));
            self.parked.insert(
                (instance, bar.bar.tab),
                Parked {
                    placement: bar.placement.clone(),
                    hidden: bar.hidden,
                    pane: bar.pane.clone(),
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
                    placement: parked
                        .map_or_else(|| bar.placement.clone(), |held| held.placement.clone()),
                    hidden: parked.is_some_and(|held| held.hidden),
                    pane: parked.map_or_else(|| bar.pane.clone(), |held| held.pane.clone()),
                }
            })
            .collect();
        own.layout.bars.extend(hidden);
        if let Some(previous) = self.hosted.get(&instance) {
            let order = |bar: &DockPlacedBar| {
                previous
                    .layout
                    .bars
                    .iter()
                    .position(|held| held.bar == bar.bar)
                    .unwrap_or(usize::MAX)
            };
            own.layout.bars.sort_by_key(order);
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
            let record = self.children.get(&placer)?.get(&first)?;
            let instance = self.instance_of(placer, record)?;
            let within = path.within(first)?;
            placer = instance;
            path = within;
        }
        Some((placer, path))
    }
}

fn empty_declaration() -> DockDeclaration {
    DockDeclaration {
        tree: DockTree::flatten(&Default::default(), None),
        tabs: Vec::new(),
        dialogs: Vec::new(),
        bars: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
