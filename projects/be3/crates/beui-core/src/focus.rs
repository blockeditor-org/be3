use crate::base::interactive::InteractiveNode;
use crate::base::overlay::OverlayNode;
use beui_types::SoftKeyboard;
use beui_types::{ImeArea, ImeEvent, ImeText, Key, KeyPress, Keyboard};
use beui_types::{Rect, Vec2};

use crate::current::with_document;
use crate::document::{Acted, Document};
use crate::node::{Element, FocusChild, NodeOf, Rects};
use beui_tree::callback::Callback;
use beui_types::NodeId;
use std::ops::Range;

pub type KeyCallback = Callback<KeyPress, bool>;

const TAB_BUILD_LIMIT: usize = 4096;

#[derive(Clone)]
enum TabStop {
    Node(NodeId),
    Yielded(NodeId),
    Unbuilt(NodeId, Range<usize>),
}

use beui_types::ImeCursor;

pub struct Focus {
    pub tab_stop: bool,
    pub yields_tab_stop: bool,
    pub ime: bool,
    /// It is a text with a caret, which keys move whether it may be typed into or not.
    pub caret: bool,
    /// Its text is hidden (`ImeArea::masked`).
    pub masked: bool,
    pub keyboard: SoftKeyboard,
    pub ime_cursor: Option<ImeCursor>,
    pub ime_text: Option<ImeText>,
    pub on_focus_change: Callback<bool>,
    pub on_activate_change: Callback<bool>,
    pub on_activate: Callback<()>,
    pub on_step: Callback<f32>,
    pub on_text: Callback<String>,
    pub on_ime: Callback<ImeEvent>,
    pub on_key: KeyCallback,
    pub on_motion: Callback<Vec2>,
}

impl Default for Focus {
    fn default() -> Self {
        Self::new()
    }
}

impl Focus {
    pub fn new() -> Self {
        Self {
            tab_stop: true,
            yields_tab_stop: false,
            ime: false,
            caret: false,
            masked: false,
            keyboard: SoftKeyboard::OnFocus,
            ime_cursor: None,
            ime_text: None,
            on_focus_change: Callback::empty(),
            on_activate_change: Callback::empty(),
            on_activate: Callback::empty(),
            on_step: Callback::empty(),
            on_text: Callback::empty(),
            on_ime: Callback::empty(),
            on_key: Callback::empty(),
            on_motion: Callback::empty(),
        }
    }
}

pub fn focus_of(element: &dyn Element) -> Option<&Focus> {
    element
        .as_any()
        .downcast_ref::<InteractiveNode>()?
        .focus
        .as_ref()
}

impl Document {
    pub fn set_focusable_tab_stop(&mut self, focusable: NodeOf<InteractiveNode>, tab_stop: bool) {
        if !self.contains(focusable) {
            return;
        }
        if focus_of(self.arena.get(focusable)).is_some_and(|focus| focus.tab_stop != tab_stop) {
            self.focus_mut(focusable).tab_stop = tab_stop;
        }
    }

    pub(crate) fn focus_mut(&mut self, id: NodeOf<InteractiveNode>) -> &mut Focus {
        self.arena
            .state_mut_as::<InteractiveNode>(id)
            .focus
            .as_mut()
            .expect("the node is focusable")
    }

    pub(crate) fn text_focused(&mut self, text: &str) {
        if let Some(focused) = self.input.focused {
            self.call_focusable_handler(focused, text.to_owned(), |node| &node.on_text);
        }
    }

    pub(crate) fn ime_focused(&mut self, event: ImeEvent) {
        let Some(focused) = self.input.focused else {
            return;
        };
        if focus_of(self.arena.get(focused)).is_some_and(|node| !node.on_ime.is_empty()) {
            self.call_focusable_handler(focused, event, |node| &node.on_ime);
            return;
        }
        let typed = match event {
            ImeEvent::SetComposingText(text) => {
                self.input.composed = text;
                return;
            }
            ImeEvent::CommitText(text) => {
                self.input.composed.clear();
                text
            }
            ImeEvent::FinishComposing | ImeEvent::Disabled => {
                std::mem::take(&mut self.input.composed)
            }
            _ => return,
        };
        if !typed.is_empty() {
            self.text_focused(&typed);
        }
    }

    pub(crate) fn motion_focused(&mut self, motion: Vec2) {
        if let Some(focused) = self.input.focused {
            self.call_focusable_handler(focused, motion, |node| &node.on_motion);
        }
    }

    pub fn blur(&mut self) {
        self.input.focus_into = None;
        if self.input.focused.is_none() {
            return;
        }
        crate::current::with_reactive_scope(self, || {
            crate::current::with_document(|document| document.update_focus(None));
        });
    }

    pub fn set_focusable_ime(&mut self, focusable: NodeOf<InteractiveNode>, ime: bool) {
        if self.contains(focusable)
            && focus_of(self.arena.get(focusable)).is_some_and(|focus| focus.ime != ime)
        {
            self.focus_mut(focusable).ime = ime;
        }
    }

    pub fn set_focusable_masked(&mut self, focusable: NodeOf<InteractiveNode>, masked: bool) {
        if self.contains(focusable)
            && focus_of(self.arena.get(focusable)).is_some_and(|focus| focus.masked != masked)
        {
            self.focus_mut(focusable).masked = masked;
        }
    }

    pub fn set_focusable_keyboard(
        &mut self,
        focusable: NodeOf<InteractiveNode>,
        keyboard: SoftKeyboard,
    ) {
        if self.contains(focusable)
            && focus_of(self.arena.get(focusable)).is_some_and(|focus| focus.keyboard != keyboard)
        {
            self.focus_mut(focusable).keyboard = keyboard;
        }
    }

    pub fn set_focusable_ime_cursor(
        &mut self,
        focusable: NodeOf<InteractiveNode>,
        cursor: Option<ImeCursor>,
    ) {
        if self.contains(focusable) {
            self.focus_mut(focusable).ime_cursor = cursor;
        }
    }

    pub fn set_focusable_ime_text(
        &mut self,
        focusable: NodeOf<InteractiveNode>,
        text: Option<ImeText>,
    ) {
        if self.contains(focusable) {
            self.focus_mut(focusable).ime_text = text;
        }
    }

    pub(crate) fn ime_cursor_in(&self, rects: &Rects, node: NodeId) -> Option<Rect> {
        let cursor = focus_of(self.arena.get(node))?.ime_cursor?;
        match cursor.rect {
            Some(rect) => rects.local_to_window(&cursor.node, rect),
            None => rects.get(&cursor.node),
        }
    }

    pub fn focused_ime_area(&self) -> Option<ImeArea> {
        let focused = self.input.focused?;
        let node = focus_of(self.arena.get(focused))?;
        if !node.ime {
            return None;
        }
        let rect = self.node_rect(focused)?;
        let cursor = node
            .ime_cursor
            .filter(|cursor| self.contains(cursor.node))
            .and_then(|_| self.ime_cursor_in(&self.rects, focused))
            .unwrap_or(rect);
        Some(ImeArea {
            rect,
            cursor,
            text: node.ime_text.clone(),
            masked: node.masked,
            keyboard: match node.keyboard {
                SoftKeyboard::Held => Keyboard::Held,
                _ if self.input.keyboard_held => Keyboard::Held,
                SoftKeyboard::Shown { asks } => Keyboard::Shown { asks },
                SoftKeyboard::OnFocus | SoftKeyboard::OnPress => Keyboard::Shown {
                    asks: self.input.keyboard_asks,
                },
            },
        })
    }

    pub(crate) fn focus_types(&self) -> bool {
        self.input.focused.is_some_and(|focused| {
            focus_of(self.arena.get(focused))
                .is_some_and(|node| node.ime && !node.on_text.is_empty())
        })
    }

    pub(crate) fn focus_has_caret(&self) -> bool {
        let focused = self.input.focused;
        focused
            .is_some_and(|focused| focus_of(self.arena.get(focused)).is_some_and(|node| node.caret))
    }

    pub fn focus_takes_text(&self) -> bool {
        self.input.focused.is_some_and(|focused| {
            focus_of(self.arena.get(focused)).is_some_and(|node| !node.on_text.is_empty())
        })
    }

    pub(crate) fn key_focused(&mut self, press: KeyPress) -> bool {
        let Some(focused) = self.input.focused else {
            return false;
        };
        let Some(on_key) = focus_of(self.arena.get(focused)).map(|node| node.on_key) else {
            return false;
        };
        self.lend(|| on_key.call(press))
    }

    pub(crate) fn target_key(&mut self, node: NodeId, press: KeyPress) -> bool {
        if self.key_focused(press) {
            return true;
        }
        let modifiers = press.modifiers;
        match press.key {
            Key::Enter | Key::Space if !press.pressed => {
                let releases = self.input.activation_key == Some(press.key);
                if releases {
                    self.set_focus_key_pressed(press.key, false, press.repeat);
                }
                releases
            }
            Key::Enter | Key::Space
                if !modifiers.ctrl && !modifiers.alt && self.activates(node) =>
            {
                self.set_focus_key_pressed(press.key, true, press.repeat);
                true
            }
            Key::ArrowLeft | Key::ArrowDown | Key::ArrowRight | Key::ArrowUp
                if press.pressed && !modifiers.ctrl && !modifiers.alt && self.steps(node) =>
            {
                let delta = match press.key {
                    Key::ArrowLeft | Key::ArrowDown => -1.0,
                    _ => 1.0,
                };
                self.step_focused(delta);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn step_focused(&mut self, delta: f32) {
        if let Some(focused) = self.input.focused {
            self.call_focusable_handler(focused, delta, |node| &node.on_step);
        }
    }

    pub(crate) fn activates(&self, node: NodeId) -> bool {
        self.contains(node)
            && focus_of(self.arena.get(node)).is_some_and(|focus| {
                !focus.on_activate.is_empty() || !focus.on_activate_change.is_empty()
            })
    }

    pub(crate) fn steps(&self, node: NodeId) -> bool {
        self.contains(node)
            && focus_of(self.arena.get(node)).is_some_and(|focus| !focus.on_step.is_empty())
    }

    pub(crate) fn step_focusable(&mut self, focusable: NodeId, delta: f32) {
        self.call_focusable_handler(focusable, delta, |node| &node.on_step);
    }

    pub(crate) fn activate_focusable(&mut self, focusable: NodeId) {
        self.call_focusable_activate(focusable, false, true);
    }

    pub fn focus_focusable(&mut self, focusable: NodeId) {
        self.update_focus(Some(focusable));
    }

    pub fn focus_into(&mut self, root: NodeId) {
        self.focus_into_nth(root, 0);
    }

    /// Moves the focus to the `nth` focusable within `root`, in order. A root with fewer yet
    /// waits for the layout pending, if one is (it is still being built), and then, as one with
    /// nothing pending does at once, focuses its first. A root with none at all waits a layout
    /// for them either way.
    pub(crate) fn focus_into_nth(&mut self, root: NodeId, nth: usize) {
        self.input.focus_into = None;
        let focusables = self.focusables_within(root);
        match (focusables.get(nth).copied(), focusables.first().copied()) {
            (Some(focusable), _) => self.update_focus(Some(focusable)),
            // Nothing left to lay out: its first.
            (None, Some(first)) if !self.needs_layout() => self.update_focus(Some(first)),
            // One with none yet waits a layout all the same: its content may be built by then
            // (a window whose app has yet to lay it out).
            _ => self.input.focus_into = Some((root, self.layout_pass(), Some(nth))),
        }
    }

    /// Gives a window that took the keyboard with nothing to give back, `root`, its first
    /// focusable the focus, unless a press there would leave the focus alone
    /// (`first_leaves_focus`). One with none yet waits a layout for them, as `focus_into_nth`
    /// does.
    pub(crate) fn focus_window(&mut self, root: NodeId) {
        self.input.focus_into = None;
        match self.focusables_within(root).first().copied() {
            Some(_) if self.first_leaves_focus(root) => {}
            Some(first) => self.update_focus(Some(first)),
            None => self.input.focus_into = Some((root, self.layout_pass(), None)),
        }
    }

    /// Whether the first focusable within `root` is in a node with `press_focus` off (a bar of
    /// tools, a dock's tabs). A window that starts so has the keyboard and nothing in it the
    /// focus, rather than what comes after the bar: that may be a text field, or a child that
    /// takes the keyboard on into one, which nobody asked to type in.
    fn first_leaves_focus(&self, root: NodeId) -> bool {
        let first = self.focusables_within(root).first().copied();
        std::iter::successors(first, |node| self.arena.parent(*node))
            .take(crate::node::ANCESTOR_LIMIT)
            .take_while(|node| *node != root)
            .any(|node| {
                crate::interact::hit::interactive(self, node).is_some_and(|node| !node.press_focus)
            })
    }

    pub fn focus_pending_within(&self, root: NodeId) -> bool {
        self.input
            .focus_into
            .is_some_and(|(into, _, _)| self.contains(into) && self.is_within(into, root))
    }

    fn settle_focus_into(&mut self) {
        let Some((root, pass, nth)) = self.input.focus_into else {
            return;
        };
        if !self.contains(root) {
            self.input.focus_into = None;
            return;
        }
        // Its `nth` once a layout built that many, else, a layout later, its first, if any.
        let focusables = self.focusables_within(root);
        if nth.is_none() && self.first_leaves_focus(root) {
            self.input.focus_into = None;
        } else if let Some(focusable) = focusables.get(nth.unwrap_or(0)).copied() {
            self.input.focus_into = None;
            self.update_focus(Some(focusable));
        } else if self.layout_pass() != pass {
            self.input.focus_into = None;
            match focusables.first().copied() {
                Some(first) => self.update_focus(Some(first)),
                None if !self.focus_is_within(root) => self.update_focus(None),
                None => {}
            }
        }
    }

    pub fn focusables_within(&self, root: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        if self.is_in_inert(root) {
            return out;
        }
        let blocked = self.blocked_roots(&self.layers());
        self.collect_focusables(root, &mut out, &blocked);
        out
    }

    pub fn focus_is_within(&self, root: NodeId) -> bool {
        self.input
            .focused
            .is_some_and(|focused| self.is_within(focused, root))
    }

    pub(crate) fn focus_next(&mut self) {
        self.move_focus(1);
    }

    /// Focuses the document's first Tab stop, or its last for `TabEnd::Last`, as Tab or
    /// Shift+Tab into it from another document its window shows does. Whether it has one.
    pub fn tab_into(&mut self, from: beui_types::window::TabEnd) -> bool {
        self.update_focus(None);
        match from {
            beui_types::window::TabEnd::First => self.move_focus(1),
            beui_types::window::TabEnd::Last => self.move_focus(-1),
        }
        self.tabbed_past = None;
        self.input.focused.is_some()
    }

    pub(crate) fn focus_previous(&mut self) {
        self.move_focus(-1);
    }

    fn move_focus(&mut self, step: isize) {
        let layers = self.layers();
        let blocked = self.blocked_roots(&layers);
        let mut order = Vec::new();
        if let Some(start) = layers[layers.keyboard()].content {
            self.collect_tab_stops(start, &mut order, &blocked);
        }
        // Tab stays in the view that has the keyboard, and with nothing focused starts in its
        // window that has it.
        let node_of = |stop: &TabStop| match stop {
            TabStop::Node(id) | TabStop::Yielded(id) | TabStop::Unbuilt(id, _) => *id,
        };
        if layers.keyboard() == 0 {
            order.retain(|stop| self.in_key_view(node_of(stop)));
        }
        let hands_on = self.input.tab_hands_on.get() && layers.keyboard() == 0;
        let past = match step >= 0 {
            true => beui_types::window::TabEnd::Last,
            false => beui_types::window::TabEnd::First,
        };
        if order.is_empty() {
            self.update_focus(None);
            if hands_on {
                self.tabbed_past = Some(past);
            }
            return;
        }
        let index = self.input.focused.and_then(|focused| {
            order.iter().position(
                |stop| matches!(stop, TabStop::Node(id) | TabStop::Yielded(id) if *id == focused),
            )
        });
        // In the base layer of a document that hands Tab on, only the stops past the focus
        // count: past the last, it hands on rather than wrapping.
        if let Some(index) = index
            && hands_on
        {
            let onward: Vec<TabStop> = match step >= 0 {
                true => order[index + 1..].to_vec(),
                false => order[..index].iter().rev().cloned().collect(),
            };
            for stop in &onward {
                if let Some(found) = self.tab_stop_at(stop, step, &blocked) {
                    self.update_focus(Some(found));
                    return;
                }
            }
            self.update_focus(None);
            self.tabbed_past = Some(past);
            return;
        }
        let start = index.map_or_else(
            || {
                let key = self.key_window();
                let mut inside = order
                    .iter()
                    .enumerate()
                    .filter(|(_, stop)| Some(self.window_of(node_of(stop))) == key)
                    .map(|(at, _)| at);
                match step >= 0 {
                    true => inside.next().unwrap_or(0),
                    false => inside.next_back().unwrap_or(order.len() - 1),
                }
            },
            |index| (index as isize + step).rem_euclid(order.len() as isize) as usize,
        );
        for offset in 0..order.len() {
            let stop = &order[(start as isize + offset as isize * step)
                .rem_euclid(order.len() as isize) as usize];
            if let Some(found) = self.tab_stop_at(stop, step, &blocked) {
                self.update_focus(Some(found));
                return;
            }
        }
        self.update_focus(None);
    }

    fn tab_stop_at(&mut self, stop: &TabStop, step: isize, blocked: &[NodeId]) -> Option<NodeId> {
        match stop {
            TabStop::Node(id) => focus_of(self.arena.get(*id))
                .is_none_or(|focus| focus.tab_stop)
                .then_some(*id),
            TabStop::Yielded(_) => None,
            TabStop::Unbuilt(list, rows) => self.build_tab_stop(*list, rows.clone(), step, blocked),
        }
    }

    fn build_tab_stop(
        &mut self,
        list: NodeId,
        rows: Range<usize>,
        step: isize,
        blocked: &[NodeId],
    ) -> Option<NodeId> {
        for at in 0..rows.len().min(TAB_BUILD_LIMIT) {
            let index = match step >= 0 {
                true => rows.start + at,
                false => rows.end - 1 - at,
            };
            let mut element = self.arena.take(list);
            let row = element.build_for_focus(self, list, index);
            self.arena.put_back(list, element);
            let row = row?;
            self.arena.invalidate_node(list);
            let mut stops = Vec::new();
            self.collect_tab_stops(row, &mut stops, blocked);
            if step < 0 {
                stops.reverse();
            }
            for stop in &stops {
                if let Some(found) = self.tab_stop_at(stop, step, blocked) {
                    return Some(found);
                }
            }
            if let Some(gone) = self.arena.get_mut(list).release_for_focus(row) {
                self.lend(gone);
            }
        }
        None
    }

    pub(crate) fn focusables(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        let layers = self.layers();
        let start = layers[layers.keyboard()].content;
        if let Some(start) = start {
            self.collect_focusables(start, &mut out, &self.blocked_roots(&layers));
        }
        out
    }

    pub(crate) fn collect_focusables(&self, id: NodeId, out: &mut Vec<NodeId>, blocked: &[NodeId]) {
        let mut stops = Vec::new();
        self.collect_tab_stops(id, &mut stops, blocked);
        out.extend(stops.into_iter().filter_map(|stop| match stop {
            TabStop::Node(id) | TabStop::Yielded(id) => Some(id),
            TabStop::Unbuilt(..) => None,
        }));
    }

    pub fn tab_stops_within(&self, root: NodeId) -> Vec<NodeId> {
        let mut stops = Vec::new();
        self.collect_tab_stops(root, &mut stops, &self.blocked_roots(&self.layers()));
        stops
            .into_iter()
            .filter_map(|stop| match stop {
                TabStop::Node(id) if self.is_tab_stop(id) => Some(id),
                _ => None,
            })
            .collect()
    }

    fn is_tab_stop(&self, id: NodeId) -> bool {
        focus_of(self.arena.get(id)).is_some_and(|focus| focus.tab_stop)
    }

    fn collect_tab_stops(&self, id: NodeId, out: &mut Vec<TabStop>, blocked: &[NodeId]) {
        if blocked.contains(&id) {
            return;
        }
        let Some(element) = self.arena.try_get(id) else {
            return;
        };
        if self.is_inert(id) {
            return;
        }
        if element
            .as_any()
            .downcast_ref::<OverlayNode>()
            .is_some_and(|node| !node.is_open())
        {
            return;
        }
        let own = focus_of(element).map(|focus| {
            out.push(TabStop::Node(id));
            (out.len(), focus.yields_tab_stop)
        });
        match element.focus_children() {
            Some(children) => {
                for child in children {
                    match child {
                        FocusChild::Node(child) => self.collect_tab_stops(child, out, blocked),
                        FocusChild::Unbuilt(rows) => out.push(TabStop::Unbuilt(id, rows)),
                    }
                }
            }
            None => {
                element.for_each_child(&mut |child| self.collect_tab_stops(child, out, blocked))
            }
        }
        if let Some((within, true)) = own
            && out[within..]
                .iter()
                .any(|stop| matches!(stop, TabStop::Node(stop) if self.is_tab_stop(*stop)))
        {
            out[within - 1] = TabStop::Yielded(id);
        }
    }

    pub(crate) fn validate_focus(&mut self) {
        let dirty = std::mem::take(&mut self.input.focus_dirty)
            | self.arena.take_reparented()
            | self.input.focus_into.is_some();
        if !dirty {
            return;
        }
        if let Some(wanted) = self.input.focus_wanted.take()
            && self.focus_valid(wanted)
        {
            self.update_focus(Some(wanted));
        }
        if let Some(focused) = self.input.focused
            && !self.focus_valid(focused)
        {
            self.update_focus(None);
        }
        self.settle_focus_into();
        self.watch_focus();
    }

    fn watch_focus(&mut self) {
        let mut path = Vec::new();
        let mut current = self.input.focused;
        while let Some(node) = current
            && path.len() < crate::node::ANCESTOR_LIMIT
        {
            path.push(node);
            if Some(node) == self.root {
                break;
            }
            current = self.arena.parent(node);
        }
        self.arena.watch(path);
    }

    pub(crate) fn focus_valid(&self, node: NodeId) -> bool {
        if !self.contains(node) || focus_of(self.arena.get(node)).is_none() {
            return false;
        }
        if !self.live(node) {
            return false;
        }
        let layers = self.layers();
        let Some(layer) = self.layer_of(&layers, node) else {
            return false;
        };
        layer >= layers.keyboard() && !self.focus_blocked(&layers, node)
    }

    pub fn update_focus(&mut self, new_focus: Option<NodeId>) {
        let new_focus = new_focus.map(|node| self.hosted(node));
        if new_focus == self.input.focused {
            return;
        }
        let layers = self.layers();
        let keyboard = layers.keyboard();
        if let Some(new) = new_focus {
            if self
                .layer_of(&layers, new)
                .is_some_and(|layer| layer < keyboard)
            {
                self.input.focus_wanted = Some(new);
                self.input.focus_dirty = true;
                return;
            }
            if let Some(redirect) = self.blocked_focus_redirect(&layers, new) {
                if redirect.is_some() && redirect != self.input.focused {
                    self.update_focus(redirect);
                }
                return;
            }
        }
        if new_focus.is_some() {
            self.input.focus_into = None;
        }
        let old = self.input.focused;
        self.input.composed.clear();
        self.cancel_focus_activation();
        self.set_focused(new_focus);
        self.input.focus_before = old;
        if let Some(new) = new_focus {
            self.note_focus_outside_scopes(new);
        }
        self.watch_focus();
        self.input.keyboard_held = (self.input().touched() || self.input.acted == Acted::Nothing)
            && new_focus.is_some_and(|focused| {
                self.contains(focused)
                    && focus_of(self.arena.get(focused))
                        .is_some_and(|node| node.keyboard == SoftKeyboard::OnPress)
            });
        if !self.input.keyboard_held
            && self.input.pressed_in == Some(self.now())
            && new_focus.is_some_and(|focused| self.opens_keyboard(focused))
        {
            self.ask_for_keyboard();
        }
        for id in [old, new_focus].into_iter().flatten() {
            self.arena.invalidate_node(id);
        }
        if let Some(culled) = new_focus.and_then(|id| self.culled_ancestor(id)) {
            self.arena.invalidate_node(culled);
        }
        if let Some(old) = old {
            self.set_focusable_focused(old, false);
        }
        if let Some(new) = self.input.focused {
            self.set_focusable_focused(new, true);
        }
    }

    pub(crate) fn press_focus(&mut self, target: Option<NodeId>) {
        let asks = self.input.keyboard_asks;
        self.update_focus(target);
        if let Some(target) = target
            && self.input.focused == Some(target)
            && self.contains(target)
            && crate::interact::hit::interactive(self, target).is_some_and(|node| node.press_focus)
            && focus_of(self.arena.get(target)).is_some()
        {
            // Unless taking the focus asked already.
            if self.opens_keyboard(target) && self.input.keyboard_asks == asks {
                self.ask_for_keyboard();
            }
            self.input.keyboard_held = false;
        }
    }

    /// As `press_focus`, of a node that is typed into; any other is left alone.
    pub(crate) fn press_typed(&mut self, target: NodeId) {
        if self.opens_keyboard(target) {
            self.press_focus(Some(target));
        }
    }

    /// Whether `node` is typed into, and has the on-screen keyboard open for itself.
    fn opens_keyboard(&self, node: NodeId) -> bool {
        self.contains(node)
            && focus_of(self.arena.get(node)).is_some_and(|node| {
                node.ime && matches!(node.keyboard, SoftKeyboard::OnFocus | SoftKeyboard::OnPress)
            })
    }

    /// Asks for the on-screen keyboard anew, which the person may have closed since the last time.
    fn ask_for_keyboard(&mut self) {
        self.input.keyboard_asks = self.input.keyboard_asks.wrapping_add(1);
    }

    pub(crate) fn cancel_focus_activation(&mut self) {
        self.input.activation_key = None;
        if let Some(activated) = self.input.activated.take() {
            self.call_focusable_activate(activated, false, false);
        }
    }

    pub(crate) fn set_focus_key_pressed(&mut self, key: Key, pressed: bool, repeat: bool) {
        if pressed {
            let Some(focused) = self.input.focused else {
                return;
            };
            if repeat || self.input.activated.is_some() {
                return;
            }
            self.input.activated = Some(focused);
            self.input.activation_key = Some(key);
            self.call_focusable_activate(focused, true, false);
        } else if self.input.activation_key == Some(key) {
            self.input.activation_key = None;
            if let Some(activated) = self.input.activated.take() {
                self.call_focusable_activate(
                    activated,
                    false,
                    self.input.focused == Some(activated),
                );
            }
        }
    }

    fn call_focusable_activate(&mut self, id: NodeId, pressed: bool, activate: bool) {
        self.call_focusable_handler(id, pressed, |node| &node.on_activate_change);
        if !activate || !self.contains(id) {
            return;
        }
        let on_activate = focus_of(self.arena.get(id)).map(|node| node.on_activate);
        if let Some(on_activate) = on_activate {
            self.lend(|| on_activate.call(()));
        }
    }

    pub(crate) fn set_focusable_focused(&mut self, id: NodeId, focused: bool) {
        if !self.contains(id) {
            return;
        }
        self.arena.describe_again(id);
        self.call_focusable_handler(id, focused, |node| &node.on_focus_change);
    }

    fn call_focusable_handler<V: 'static>(
        &mut self,
        id: NodeId,
        value: V,
        select: impl Fn(&Focus) -> &Callback<V>,
    ) {
        if !self.contains(id) {
            return;
        }
        let handler = focus_of(self.arena.get(id)).map(|node| *select(node));
        if let Some(handler) = handler {
            self.lend(|| handler.call(value));
        }
    }
}

pub fn focus_within(node: NodeId) -> bool {
    with_document(|document| {
        let Some(focusable) = document.focusables_within(node).first().copied() else {
            return false;
        };
        document.focus_focusable(focusable);
        true
    })
}
