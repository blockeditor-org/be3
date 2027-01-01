use std::cell::{Cell, RefCell};
use std::hash::BuildHasher;
use std::rc::{Rc, Weak};

use std::any::Any;

use be_lib_stable_hash::State;
use beui_view::measure::window_rect;
use beui_view::reactive::{
    Get, IntoPropValue, KeyAt, KeyEvent, KeyInput, Memo, NodeId, NodeRef, OwnedTrigger, Prop,
    create_effect, create_memo, on_cleanup, provide_context, untrack, use_context, window_of,
};
use beui_view::types::icons::Glyph;
use beui_view::types::input::KeyChord;
use beui_view::types::{
    ActionGroup, ActionInfo, Key, KeyPhase, KeyPress, Modifiers, Rect, WindowId,
};

type KeyHandler = dyn Fn(KeyEvent) -> bool;

use beui_view::actions_host::RunRequested;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub logo: bool,
    pub tap: bool,
}

impl Chord {
    pub const fn key(key: Key) -> Self {
        Self {
            key,
            ctrl: false,
            shift: false,
            alt: false,
            logo: false,
            tap: false,
        }
    }

    pub const fn tap(key: Key) -> Self {
        Self {
            tap: true,
            ..Self::key(key)
        }
    }

    pub const fn logo(key: Key) -> Self {
        Self {
            logo: true,
            ..Self::key(key)
        }
    }

    pub const fn ctrl(key: Key) -> Self {
        Self {
            ctrl: true,
            ..Self::key(key)
        }
    }

    pub const fn shift(self) -> Self {
        Self {
            shift: true,
            ..self
        }
    }

    pub const fn alt(self) -> Self {
        Self { alt: true, ..self }
    }

    pub fn matches(self, press: KeyPress) -> bool {
        !self.tap
            && press.pressed
            && press.key == self.key
            && press.modifiers.ctrl == self.ctrl
            && press.modifiers.shift == self.shift
            && press.modifiers.alt == self.alt
            && press.modifiers.logo == self.logo
    }

    pub fn label(self) -> String {
        self.key_chord().label()
    }

    fn typed(self) -> bool {
        !self.tap && !self.ctrl && !self.alt && !self.logo && !self.key.is_media()
    }

    fn heard(self, event: KeyEvent) -> bool {
        match event.input {
            KeyInput::Tap(key) => self.tap && key == self.key,
            KeyInput::Press(press) => {
                let target = event.target;
                let typed = target.typing && self.typed();
                let by_word = target.caret && press.moves_by_word();
                self.matches(press) && !typed && !by_word
            }
        }
    }

    pub fn key_chord(self) -> KeyChord {
        KeyChord {
            key: self.key,
            modifiers: Modifiers {
                alt: self.alt,
                ctrl: self.ctrl,
                shift: self.shift,
                logo: self.logo,
            },
            tap: self.tap,
        }
    }
}

impl From<KeyChord> for Chord {
    fn from(chord: KeyChord) -> Self {
        Self {
            key: chord.key,
            ctrl: chord.modifiers.ctrl,
            shift: chord.modifiers.shift,
            alt: chord.modifiers.alt,
            logo: chord.modifiers.logo,
            tap: chord.tap,
        }
    }
}

thread_local! {
    static DETACHED: Cell<u64> = const { Cell::new(1 << 63) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Icon,
    Label,
}

struct ActionData {
    key: Cell<u64>,
    id: String,
    label: Prop<String>,
    glyph: Prop<Option<Glyph>>,
    shortcuts: Vec<Chord>,
    enabled: Prop<bool>,
    /// Why it can't run now.
    why: Prop<String>,
    checked: Option<Prop<bool>>,
    marked: Prop<bool>,
    radio: bool,
    danger: bool,
    pin: Option<Pin>,
    at: Option<KeyAt>,
    capture: bool,
    run: Rc<dyn Fn()>,
    window: Cell<Option<WindowId>>,
}

/// What stays in sight as it is pressed to run an action: a bar's button, not a menu's row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    /// In the points of `window`, past its edges where whoever shows that has the control.
    pub rect: Rect,
    pub window: WindowId,
    /// The id of the action it runs, hashed.
    action: u64,
}

impl Control {
    /// Whether it is `other`, which may have moved since.
    pub fn is(self, other: Self) -> bool {
        self.window == other.window && self.action == other.action
    }
}

/// Where `node` is as a control, for [`Action::run_from`].
pub(crate) fn control_place(node: &NodeRef) -> Option<(Rect, WindowId)> {
    let node = node.try_get()?;
    Some((window_rect(node)?, window_of(node)))
}

thread_local! {
    static RUN_BY: Cell<Option<Control>> = const { Cell::new(None) };
}

/// The control pressed to run the action that is running, if one was: none for one run from a
/// menu, the palette or by its keys. What the action opens hangs from it, and a press on it again
/// closes that (`OverlayAnchor::Control`).
pub fn run_by() -> Option<Control> {
    RUN_BY.get()
}

#[derive(Clone)]
pub struct Action(Rc<ActionData>);

impl PartialEq for Action {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Action {
    #[allow(clippy::new_ret_no_self)]
    pub fn new<M1>(
        id: impl Into<String>,
        label: impl IntoPropValue<Prop<String>, M1>,
        run: impl Fn() + 'static,
    ) -> ActionBuilder {
        ActionBuilder {
            id: id.into(),
            label: label.into_prop_value(),
            glyph: Prop::Static(None),
            shortcuts: Vec::new(),
            enabled: Prop::Static(true),
            why: Prop::Static(String::new()),
            checked: None,
            marked: Prop::Static(false),
            radio: false,
            danger: false,
            pin: None,
            at: None,
            capture: false,
            run: Rc::new(run),
        }
    }

    pub fn key(&self) -> u64 {
        self.0.key.get()
    }

    pub fn id(&self) -> &str {
        &self.0.id
    }

    pub fn label(&self) -> Prop<String> {
        self.0.label.clone()
    }

    pub fn glyph(&self) -> Prop<Option<Glyph>> {
        self.0.glyph.clone()
    }

    pub fn shortcuts(&self) -> &[Chord] {
        &self.0.shortcuts
    }

    pub fn shortcut_label(&self) -> Option<String> {
        self.0.shortcuts.first().map(|chord| chord.label())
    }

    pub fn enabled(&self) -> Prop<bool> {
        self.0.enabled
    }

    /// Why it can't run now, if it can't and that is known.
    pub fn why(&self) -> Prop<String> {
        self.0.why.clone()
    }

    pub fn disabled(&self) -> Prop<bool> {
        self.0.enabled.map(|enabled| !enabled)
    }

    pub fn checked(&self) -> Option<Prop<bool>> {
        self.0.checked
    }

    /// Whether something behind it waits to be looked at (`ActionBuilder::marked`).
    pub fn marked(&self) -> Prop<bool> {
        self.0.marked
    }

    pub fn is_danger(&self) -> bool {
        self.0.danger
    }

    pub fn is_radio(&self) -> bool {
        self.0.radio
    }

    pub fn is_alive(&self) -> bool {
        self.0.label.is_alive()
            && self.0.glyph.is_alive()
            && self.0.enabled.is_alive()
            && self.0.why.is_alive()
            && self.0.marked.is_alive()
            && self.0.checked.is_none_or(|checked| checked.is_alive())
    }

    pub fn pinned(&self) -> Option<Pin> {
        self.0.pin
    }

    pub fn is_global(&self) -> bool {
        matches!(self.0.at, Some(KeyAt::Window | KeyAt::Host))
    }

    pub fn intercepts(&self) -> bool {
        self.is_global() && self.0.capture
    }

    fn listens(&self, at: &KeyAt, phase: KeyPhase) -> bool {
        let same = matches!(
            (&self.0.at, at),
            (Some(KeyAt::Window), KeyAt::Window)
                | (Some(KeyAt::Host), KeyAt::Host)
                | (None, KeyAt::Root)
        );
        same && self.hears(phase)
    }

    fn hears(&self, phase: KeyPhase) -> bool {
        self.0.capture == (phase != KeyPhase::Bubble)
    }

    pub fn window(&self) -> Option<WindowId> {
        self.0.window.get()
    }

    fn in_key_view(&self) -> bool {
        self.window()
            .is_none_or(beui_view::actions_host::in_key_view)
    }

    /// Whether an action asked for in `window` may be this one: one in no window answers in
    /// every one.
    fn answers_in(&self, window: Option<WindowId>) -> bool {
        match (self.window(), window) {
            (Some(own), Some(asked)) => beui_view::actions_host::in_one_view(own, asked),
            _ => true,
        }
    }

    fn rooted(&self, phase: KeyPhase) -> bool {
        self.0.at.is_none() && self.hears(phase)
    }

    pub fn is_enabled(&self) -> bool {
        self.0.enabled.get_untracked()
    }

    pub fn run(&self) -> bool {
        self.run_from(None)
    }

    /// Runs it by a press on the control at `place`, a rect in the points of its window, which what
    /// it opens may hang from ([`run_by`]).
    pub fn run_from(&self, place: Option<(Rect, WindowId)>) -> bool {
        if !self.is_enabled() {
            return false;
        }
        let control = place.map(|(rect, window)| Control {
            rect,
            window,
            action: State::default().hash_one(self.id()),
        });
        let before = RUN_BY.replace(control);
        (self.0.run)();
        RUN_BY.set(before);
        true
    }
}

pub struct ActionBuilder {
    id: String,
    label: Prop<String>,
    glyph: Prop<Option<Glyph>>,
    shortcuts: Vec<Chord>,
    enabled: Prop<bool>,
    why: Prop<String>,
    checked: Option<Prop<bool>>,
    marked: Prop<bool>,
    radio: bool,
    danger: bool,
    pin: Option<Pin>,
    at: Option<KeyAt>,
    capture: bool,
    run: Rc<dyn Fn()>,
}

impl ActionBuilder {
    pub fn glyph<M>(mut self, glyph: impl IntoPropValue<Prop<Option<Glyph>>, M>) -> Self {
        self.glyph = glyph.into_prop_value();
        self
    }

    pub fn shortcut(mut self, chord: Chord) -> Self {
        self.shortcuts.push(chord);
        self
    }

    pub fn enabled<M>(mut self, enabled: impl IntoPropValue<Prop<bool>, M>) -> Self {
        self.enabled = enabled.into_prop_value();
        self
    }

    /// Why it can't run now, which a menu says on its row while it isn't `enabled`.
    pub fn why<M>(mut self, why: impl IntoPropValue<Prop<String>, M>) -> Self {
        self.why = why.into_prop_value();
        self
    }

    pub fn checked<M>(mut self, checked: impl IntoPropValue<Prop<bool>, M>) -> Self {
        self.checked = Some(checked.into_prop_value());
        self.radio = false;
        self
    }

    /// Shows a dot on its button while something behind it waits to be looked at, which its label
    /// says too.
    pub fn marked<M>(mut self, marked: impl IntoPropValue<Prop<bool>, M>) -> Self {
        self.marked = marked.into_prop_value();
        self
    }

    pub fn radio<M1>(mut self, chosen: impl IntoPropValue<Prop<bool>, M1>) -> Self {
        self.checked = Some(chosen.into_prop_value());
        self.radio = true;
        self
    }

    /// It loses something that cannot be brought back, so menus mark it as dangerous.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn pin(mut self, pin: Pin) -> Self {
        self.pin = Some(pin);
        self
    }

    pub fn at(mut self, at: KeyAt) -> Self {
        self.at = match at {
            KeyAt::Root => None,
            at => Some(at),
        };
        self
    }

    pub fn capture(mut self) -> Self {
        self.capture = true;
        self
    }

    fn into_action(self) -> Action {
        Action(Rc::new(ActionData {
            key: Cell::new(0),
            id: self.id,
            label: self.label,
            glyph: self.glyph,
            shortcuts: self.shortcuts,
            enabled: self.enabled,
            why: self.why,
            checked: self.checked,
            marked: self.marked,
            radio: self.radio,
            danger: self.danger,
            pin: self.pin,
            at: self.at,
            capture: self.capture,
            run: self.run,
            window: Cell::new(None),
        }))
    }

    pub fn detached(self) -> Action {
        let action = self.into_action();
        let key = DETACHED.with(|next| next.replace(next.get() + 1));
        action.0.key.set(key);
        action
    }

    pub fn register(self) -> Action {
        let action = self.into_action();
        let registry = registry();
        let scope = use_context::<ActionScope>()
            .map_or_else(|| Rc::clone(&registry.0.global), |scope| scope.0);
        let key = registry.0.next.get();
        registry.0.next.set(key + 1);
        action.0.key.set(key);
        action
            .0
            .window
            .set(beui_view::window::use_opened_window().map(|window| window.id));
        scope.add(action.clone());
        if let Some(KeyAt::Node(node)) = &action.0.at {
            let phase = match action.0.capture {
                true => KeyPhase::Capture,
                false => KeyPhase::Bubble,
            };
            let listening = action.clone();
            beui_view::reactive::on_key(
                KeyAt::Node(*node),
                phase,
                beui_view::reactive::KeyReveal::Focus,
                move |event| run_matching(std::iter::once(&listening), event),
            );
        }
        registry.touch();
        on_cleanup(move || {
            scope.remove(key);
            registry.touch();
        });
        action
    }
}

struct ScopeData {
    node: Option<NodeRef>,
    actions: RefCell<Vec<Action>>,
}

impl ScopeData {
    fn add(&self, action: Action) {
        self.actions.borrow_mut().push(action);
    }

    fn remove(&self, key: u64) {
        self.actions
            .borrow_mut()
            .retain(|action| action.key() != key);
    }

    fn node(&self) -> Option<NodeId> {
        self.node.as_ref().and_then(NodeRef::try_get)
    }
}

#[derive(Clone)]
pub struct ActionScope(Rc<ScopeData>);

pub fn action_scope(node: &NodeRef) -> ActionScope {
    let registry = registry();
    let scope = ActionScope(Rc::new(ScopeData {
        node: Some(*node),
        actions: RefCell::new(Vec::new()),
    }));
    registry.0.scopes.borrow_mut().push(Rc::downgrade(&scope.0));
    provide_context(scope.clone());
    for phase in [KeyPhase::Capture, KeyPhase::Bubble] {
        let listening = Rc::downgrade(&scope.0);
        beui_view::reactive::on_key(
            KeyAt::Node(*node),
            phase,
            beui_view::reactive::KeyReveal::Focus,
            move |event| {
                listening.upgrade().is_some_and(|scope| {
                    let actions = scope.actions.borrow().clone();
                    run_matching(
                        actions.iter().filter(|action| action.rooted(event.phase)),
                        event,
                    )
                })
            },
        );
    }
    let held = Rc::clone(&scope.0);
    on_cleanup(move || {
        registry.0.scopes.borrow_mut().retain(|other| {
            other
                .upgrade()
                .is_some_and(|other| !Rc::ptr_eq(&other, &held))
        });
        registry.touch();
    });
    scope
}

struct RegistryData {
    global: Rc<ScopeData>,
    scopes: RefCell<Vec<Weak<ScopeData>>>,
    next: Cell<u64>,
    changed: OwnedTrigger,
    listeners: RefCell<Vec<Rc<KeyHandler>>>,
    described: RefCell<Option<Rc<dyn Any>>>,
}

#[derive(Clone)]
struct Registry(Rc<RegistryData>);

impl Registry {
    fn new() -> Self {
        Self(Rc::new(RegistryData {
            global: Rc::new(ScopeData {
                node: None,
                actions: RefCell::new(Vec::new()),
            }),
            scopes: RefCell::new(Vec::new()),
            next: Cell::new(1),
            changed: OwnedTrigger::new(),
            listeners: RefCell::new(Vec::new()),
            described: RefCell::new(None),
        }))
    }

    fn touch(&self) {
        self.0.changed.notify();
    }

    fn scopes(&self) -> Vec<Rc<ScopeData>> {
        self.0
            .scopes
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect()
    }

    fn active(&self, focus_path: &[NodeId]) -> Vec<Rc<ScopeData>> {
        let scopes = self.scopes();
        let mut active: Vec<Rc<ScopeData>> = Vec::new();
        for node in focus_path {
            for scope in &scopes {
                if scope.node() == Some(*node) && !active.iter().any(|seen| Rc::ptr_eq(seen, scope))
                {
                    active.push(Rc::clone(scope));
                }
            }
        }
        if active.is_empty() {
            active.extend(scopes.into_iter().rev());
        }
        active.push(Rc::clone(&self.0.global));
        active
    }

    fn actions(&self, focus_path: &[NodeId]) -> Vec<Action> {
        let mut listed: Vec<Action> = Vec::new();
        let mut seen = be_lib_stable_hash::HashSet::default();
        let scoped = self
            .active(focus_path)
            .into_iter()
            .flat_map(|scope| scope.actions.borrow().clone());
        let global = self.all().into_iter().filter(Action::is_global);
        for action in scoped.chain(global) {
            if seen.insert(action.id().to_owned()) {
                listed.push(action);
            }
        }
        listed
    }

    fn root_key(&self, event: KeyEvent) -> bool {
        let path = beui_view::actions_host::focus_ancestry();
        let scopes = self.scopes();
        let scoped = path
            .iter()
            .any(|node| scopes.iter().any(|scope| scope.node() == Some(*node)));
        let mut actions: Vec<Action> = self.0.global.actions.borrow().clone();
        if !scoped && event.target.node.is_some() {
            for scope in scopes.iter().rev() {
                actions.extend(scope.actions.borrow().iter().cloned());
            }
        }
        run_matching(
            actions
                .iter()
                .filter(|action| action.rooted(event.phase) && action.in_key_view()),
            event,
        )
    }

    fn outer_key(&self, at: &KeyAt, event: KeyEvent) -> bool {
        let actions = self.all();
        run_matching(
            actions
                .iter()
                .filter(|action| action.listens(at, event.phase) && action.in_key_view()),
            event,
        )
    }

    fn intercepted(&self) -> Vec<KeyChord> {
        let mut chords: Vec<KeyChord> = Vec::new();
        for action in self.all() {
            if !action.intercepts() || !action.0.enabled.get() {
                continue;
            }
            for chord in action.shortcuts().iter().filter(|chord| !chord.typed()) {
                let chord = chord.key_chord();
                if !chords.contains(&chord) {
                    chords.push(chord);
                }
            }
        }
        chords
    }

    fn run_requested(
        &self,
        requests: &[(Option<WindowId>, String)],
        focus_path: &[NodeId],
    ) -> Vec<String> {
        let live = self.actions(focus_path);
        let all = self.all();
        let mut ran = Vec::new();
        for (window, requested) in requests {
            let asked = |action: &&Action| action.id() == requested && action.answers_in(*window);
            let found = live
                .iter()
                .chain(all.iter())
                .filter(asked)
                // Asked for in a window, one of its view's own before one in no window.
                .min_by_key(|action| window.is_some() && action.window().is_none());
            if let Some(action) = found {
                untrack(|| action.run());
                ran.push(requested.clone());
            }
        }
        ran
    }

    /// What the document describes outside itself: the actions live where the focus is,
    /// innermost first, then every other one marked not live; and the actions of each window
    /// they were registered in. Reads each action's label, glyph, enabled and checked state tracked, so
    /// an effect around it follows them.
    fn groups(&self, focus_path: &[NodeId], hosts: &[(WindowId, WindowId)]) -> Vec<ActionGroup> {
        let live = self.actions(focus_path);
        let all: Vec<Action> = self.all().into_iter().filter(Action::is_alive).collect();
        let live: Vec<Action> = live.into_iter().filter(Action::is_alive).collect();
        let host = |own: WindowId| host_of(hosts, own);
        let hosted = |action: &Action| action.window().map(host);
        let info = |action: &Action, live: bool| ActionInfo {
            id: action.id().to_owned(),
            label: action.label().get(),
            glyph: action
                .glyph()
                .get()
                .and_then(|glyph| glyph.name())
                .map(str::to_owned),
            shortcut: action.shortcuts().first().map(|chord| chord.key_chord()),
            enabled: action.enabled().get(),
            why: action.why().get(),
            checked: action.checked().map(|checked| checked.get()),
            marked: action.marked().get(),
            live,
        };
        let live_keys: be_lib_stable_hash::HashSet<u64> = live.iter().map(Action::key).collect();
        let mut listed: be_lib_stable_hash::HashSet<&str> = live.iter().map(Action::id).collect();
        let mut actions: Vec<ActionInfo> = live.iter().map(|action| info(action, true)).collect();
        for action in &all {
            if listed.insert(action.id()) {
                actions.push(info(action, false));
            }
        }
        let mut groups = vec![ActionGroup {
            name: String::new(),
            window: None,
            actions,
        }];
        let mut windows: Vec<WindowId> = Vec::new();
        let mut seen_windows = be_lib_stable_hash::HashSet::default();
        for window in all.iter().filter_map(hosted) {
            if seen_windows.insert(window) {
                windows.push(window);
            }
        }
        for window in windows {
            let actions: Vec<ActionInfo> = all
                .iter()
                .filter(|action| hosted(action) == Some(window))
                .map(|action| info(action, live_keys.contains(&action.key())))
                .collect();
            groups.push(ActionGroup {
                name: String::new(),
                window: Some(window),
                actions,
            });
        }
        groups
    }

    fn all(&self) -> Vec<Action> {
        let mut all: Vec<Action> = self.0.global.actions.borrow().clone();
        for scope in self.scopes() {
            all.extend(scope.actions.borrow().iter().cloned());
        }
        all.sort_by_key(Action::key);
        all
    }
}

fn host_of(hosts: &[(WindowId, WindowId)], window: WindowId) -> WindowId {
    hosts
        .iter()
        .find(|(id, _)| *id == window)
        .map_or(WindowId::MAIN, |(_, host)| *host)
}

fn run_matching<'a>(actions: impl Iterator<Item = &'a Action>, event: KeyEvent) -> bool {
    for action in actions {
        let matched = action.shortcuts().iter().any(|chord| chord.heard(event));
        if matched && untrack(|| action.run()) {
            return true;
        }
    }
    false
}

fn registry() -> Registry {
    let mut fresh = false;
    let registry = beui_view::reactive::tree_local(|| {
        fresh = true;
        Registry::new()
    });
    if fresh {
        install(&registry);
    }
    registry
}

fn install(registry: &Registry) {
    let listen = |at: KeyAt, phase: KeyPhase| {
        let weak = Rc::downgrade(&registry.0);
        let place = at.clone();
        let handler: Rc<KeyHandler> = Rc::new(move |event: KeyEvent| {
            weak.upgrade().is_some_and(|registry| {
                let registry = Registry(registry);
                match place {
                    KeyAt::Root => registry.root_key(event),
                    _ => registry.outer_key(&place, event),
                }
            })
        });
        beui_view::actions_host::listen_keys(at, phase, Rc::downgrade(&handler));
        registry.0.listeners.borrow_mut().push(handler);
    };
    for at in [KeyAt::Root, KeyAt::Window, KeyAt::Host] {
        listen(at.clone(), KeyPhase::Capture);
        listen(at, KeyPhase::Bubble);
    }
    let weak = Rc::downgrade(&registry.0);
    let run: Rc<RunRequested> = Rc::new(
        move |requests: &[(Option<WindowId>, String)], path: &[NodeId]| match weak.upgrade() {
            Some(registry) => Registry(registry).run_requested(requests, path),
            None => Vec::new(),
        },
    );
    *registry.0.described.borrow_mut() = Some(beui_view::actions_host::register(run));
    let intercepted = beui_view::actions_host::intercepted_keys();
    let publish = beui_view::actions_host::publish_actions();
    let weak = Rc::downgrade(&registry.0);
    let reported = RefCell::new(Vec::new());
    let published = RefCell::new(None::<Vec<ActionGroup>>);
    beui_view::actions_host::in_document_scope(Box::new(move || {
        let focused = beui_view::actions_host::watch_focused();
        let hosting = beui_view::actions_host::watch_window_hosts();
        let following = weak.clone();
        create_effect(move || {
            let Some(registry) = weak.upgrade() else {
                return;
            };
            let registry = Registry(registry);
            registry.0.changed.track();
            let chords = registry.intercepted();
            if *reported.borrow() != chords {
                reported.replace(chords.clone());
                intercepted(chords);
            }
        });
        create_effect(move || {
            let Some(registry) = following.upgrade() else {
                return;
            };
            let registry = Registry(registry);
            registry.0.changed.track();
            focused.track();
            let path = untrack(beui_view::actions_host::focus_ancestry);
            let hosts = match hosting {
                Some(hosting) => hosting.get(),
                None => untrack(beui_view::actions_host::window_hosts),
            };
            let groups = registry.groups(&path, &hosts);
            if published.borrow().as_ref() != Some(&groups) {
                published.replace(Some(groups.clone()));
                publish(groups);
            }
        });
    }));
}

pub fn active_actions() -> Vec<Action> {
    let registry = registry();
    let path = beui_view::actions_host::focus_ancestry();
    registry.actions(&path)
}

pub fn active_actions_from(focus_path: &[NodeId]) -> Vec<Action> {
    registry().actions(focus_path)
}

/// Adds `items` to the menu of the enclosing [`menu_scope`] for as long as the calling scope
/// lasts. Outside any menu scope it adds to nothing.
pub fn add_to_menu(items: Vec<MenuNode>) {
    let Some(MenuScope(scope)) = use_context::<MenuScope>() else {
        return;
    };
    let key = scope.next.get();
    scope.next.set(key + 1);
    scope.menus.borrow_mut().push((key, items));
    scope.changed.notify();
    on_cleanup(move || {
        scope.menus.borrow_mut().retain(|(held, _)| *held != key);
        scope.changed.notify();
    });
}

/// Gathers what [`add_to_menu`] adds beneath the calling scope into one menu, each part after a
/// separator, apart from any other menu scope: an editor frame keeps its own editor's commands,
/// though one document holds every editor an app shows.
pub fn menu_scope() -> Memo<Vec<MenuNode>> {
    let scope = Rc::new(MenuScopeData {
        next: Cell::new(1),
        changed: OwnedTrigger::new(),
        menus: RefCell::new(Vec::new()),
    });
    provide_context(MenuScope(Rc::clone(&scope)));
    create_memo(move || {
        scope.changed.track();
        let mut nodes = Vec::new();
        for (_, items) in scope.menus.borrow().iter() {
            nodes.push(MenuNode::Separator);
            nodes.extend(items.iter().cloned());
        }
        tidy_menu(nodes)
    })
}

#[derive(Clone)]
struct MenuScope(Rc<MenuScopeData>);

struct MenuScopeData {
    next: Cell<u64>,
    changed: OwnedTrigger,
    menus: RefCell<Vec<(u64, Vec<MenuNode>)>>,
}

#[derive(Clone, PartialEq)]
pub enum MenuNode {
    Action {
        action: Action,
        label: Option<String>,
    },
    Submenu(Submenu),
    Separator,
}

#[derive(Clone, PartialEq)]
pub struct Submenu {
    key: u64,
    pub id: String,
    pub label: String,
    pub glyph: Option<Glyph>,
    pub items: Vec<MenuNode>,
}

impl Submenu {
    pub fn key(&self) -> u64 {
        self.key
    }
}

impl MenuNode {
    pub fn action(action: &Action) -> Self {
        Self::Action {
            action: action.clone(),
            label: None,
        }
    }

    pub fn labelled(action: &Action, label: impl Into<String>) -> Self {
        Self::Action {
            action: action.clone(),
            label: Some(label.into()),
        }
    }

    pub fn submenu(
        id: impl Into<String>,
        label: impl Into<String>,
        glyph: impl Into<Option<Glyph>>,
        items: Vec<MenuNode>,
    ) -> Self {
        let key = DETACHED.with(|next| next.replace(next.get() + 1));
        Self::Submenu(Submenu {
            key,
            id: id.into(),
            label: label.into(),
            glyph: glyph.into(),
            items,
        })
    }

    pub fn key(&self) -> Option<u64> {
        match self {
            Self::Action { action, .. } => Some(action.key()),
            Self::Submenu(submenu) => Some(submenu.key),
            Self::Separator => None,
        }
    }

    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Action { action, .. } => Some(action.id()),
            Self::Submenu(submenu) => Some(&submenu.id),
            Self::Separator => None,
        }
    }
}

pub fn menu_action(nodes: &[MenuNode], id: &str) -> Option<Action> {
    nodes.iter().find_map(|node| match node {
        MenuNode::Action { action, .. } => (action.id() == id).then(|| action.clone()),
        MenuNode::Submenu(submenu) => menu_action(&submenu.items, id),
        MenuNode::Separator => None,
    })
}

pub fn tidy_menu(nodes: Vec<MenuNode>) -> Vec<MenuNode> {
    let mut tidied: Vec<MenuNode> = Vec::new();
    let mut pending = false;
    for node in nodes {
        let node = match node {
            MenuNode::Separator => {
                pending = !tidied.is_empty();
                continue;
            }
            MenuNode::Submenu(mut submenu) => {
                submenu.items = tidy_menu(std::mem::take(&mut submenu.items));
                if submenu.items.is_empty() {
                    continue;
                }
                MenuNode::Submenu(submenu)
            }
            node => node,
        };
        if std::mem::take(&mut pending) {
            tidied.push(MenuNode::Separator);
        }
        tidied.push(node);
    }
    tidied
}

fn unset(text: &Prop<String>) -> bool {
    matches!(text, Prop::Static(text) if text.is_empty())
}

pub fn action_label(action: Option<&Action>, label: Prop<String>) -> Prop<String> {
    match action {
        Some(action) if unset(&label) => action.label(),
        _ => label,
    }
}

pub fn action_glyph(action: Option<&Action>, glyph: Prop<Option<Glyph>>) -> Prop<Option<Glyph>> {
    match action {
        Some(action) if matches!(glyph, Prop::Static(None)) => action.glyph(),
        _ => glyph,
    }
}

pub fn action_disabled(action: Option<&Action>, disabled: Prop<bool>) -> Prop<bool> {
    match action {
        Some(action) => {
            let enabled = action.enabled();
            Prop::dynamic(move || disabled.get() || !enabled.get())
        }
        None => disabled,
    }
}

/// A row's `detail`, or why the action can't run now.
pub fn action_detail(action: Option<&Action>, detail: Prop<String>) -> Prop<String> {
    match action {
        Some(action) if unset(&detail) && !unset(&action.why()) => {
            let (enabled, why) = (action.enabled(), action.why());
            Prop::dynamic(move || match enabled.get() {
                true => String::new(),
                false => why.get(),
            })
        }
        _ => detail,
    }
}

pub fn action_checked(action: Option<&Action>, checked: Prop<Option<bool>>) -> Prop<Option<bool>> {
    match action.and_then(Action::checked) {
        Some(ticked) if matches!(checked, Prop::Static(None)) => ticked.map(Some),
        _ => checked,
    }
}

pub fn action_tooltip(action: Option<&Action>, label: Prop<String>) -> Prop<String> {
    match action.and_then(Action::shortcut_label) {
        Some(shortcut) => label.map(move |label| format!("{label} ({shortcut})")),
        None => label,
    }
}
