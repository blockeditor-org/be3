//! A simulated screen reader. It never reads the beui tree: it walks the
//! AccessKit tree the document publishes, in reading order, and acts only through
//! `Context::accessibility().action`, the path a platform screen reader takes, so it
//! finds what a real one would miss. A control announced as a bare role ("button")
//! has no name.

pub mod readout;
pub mod speech;

use std::time::{Duration, Instant};

use accesskit::{Action, ActionRequest, Node as AccessNode, NodeId as AccessNodeId, TreeId};

use beui_core::context::Context;
use beui_core::document::Document;
use beui_core::painter::Painter;
use beui_types::Event;
use beui_types::{Key, TouchId, TouchPhase};
use beui_types::{Pos2, Rect};

use speech::Nodes;

const LIVE_INTERVAL: Duration = Duration::from_millis(400);
const SWIPE_TIME: Duration = Duration::from_millis(400);
const SWIPE_DISTANCE: f32 = 28.0;
const TAP_DISTANCE: f32 = 10.0;
const DOUBLE_TAP_TIME: Duration = Duration::from_millis(400);
const SCROLL_STEP: f32 = 48.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Command {
    First,
    Previous,
    Next,
    Last,
    PreviousControl,
    NextControl,
    Activate,
    Repeat,
    Decrement,
    Increment,
    ScrollUp,
    ScrollDown,
}

struct Item {
    access: AccessNodeId,
    rect: Rect,
    phrase: String,
    control: bool,
    adjustable: bool,
    scrolls: Option<(Action, Action)>,
}

struct Finger {
    origin: Pos2,
    last: Pos2,
    started: Instant,
    moved: bool,
    cursor: Option<AccessNodeId>,
}

pub struct ScreenReader {
    enabled: bool,
    active: bool,
    items: Vec<Item>,
    cursor: Option<AccessNodeId>,
    focus: Option<AccessNodeId>,
    spoken: Option<String>,
    reported: Option<(AccessNodeId, String)>,
    live: bool,
    now: Instant,
    last_spoke: Option<Instant>,
    fingers: Vec<(TouchId, Finger)>,
    finger_at: Option<Pos2>,
    multi: bool,
    scrolled: bool,
    scroll_travel: f32,
    last_tap: Option<Instant>,
    focus_painted: Rect,
    painted: Rect,
    bar: Rect,
}

impl ScreenReader {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            enabled: false,
            active: false,
            items: Vec::new(),
            cursor: None,
            focus: None,
            spoken: None,
            reported: None,
            live: false,
            now,
            last_spoke: None,
            fingers: Vec::new(),
            finger_at: None,
            multi: false,
            scrolled: false,
            scroll_travel: 0.0,
            last_tap: None,
            focus_painted: Rect::NOTHING,
            painted: Rect::NOTHING,
            bar: Rect::NOTHING,
        }
    }
}

impl ScreenReader {
    pub fn configure(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn height() -> f32 {
        readout::HEIGHT
    }

    pub fn painting(&self) -> bool {
        self.enabled || self.painted.is_positive()
    }

    pub fn show(
        &mut self,
        target: &Document,
        ctx: &Context,
        content: Rect,
        commands: Vec<Command>,
        keyboard: bool,
    ) {
        if !self.enabled {
            self.stop();
            return;
        }
        self.now = ctx.clock().now();
        let (items, focus) = collect(target);
        self.items = items;
        if !self.active {
            self.active = true;
            self.cursor = None;
            self.focus = focus;
            self.reported = None;
            self.spoken = None;
        }
        self.follow(ctx, focus);
        if self.index().is_none() {
            self.cursor = self.items.first().map(|item| item.access);
        }
        let mut commands = commands;
        if keyboard {
            commands.extend(keyboard_commands(ctx));
        }
        self.touch(ctx, content, &mut commands);
        for command in commands {
            self.run(ctx, command);
        }
        self.report();
    }

    fn stop(&mut self) {
        self.active = false;
        self.items.clear();
        self.cursor = None;
        self.focus = None;
        self.reported = None;
        self.spoken = None;
        self.release();
    }

    fn follow(&mut self, ctx: &Context, focus: Option<AccessNodeId>) {
        if focus == self.focus {
            return;
        }
        self.focus = focus;
        let Some(focus) = focus else {
            return;
        };
        if self.cursor != Some(focus) && self.items.iter().any(|item| item.access == focus) {
            self.cursor = Some(focus);
            ctx.request_repaint();
        }
    }

    fn release(&mut self) {
        self.fingers.clear();
        self.finger_at = None;
        self.multi = false;
        self.scrolled = false;
        self.scroll_travel = 0.0;
        self.last_tap = None;
    }

    fn index(&self) -> Option<usize> {
        let cursor = self.cursor?;
        self.items.iter().position(|item| item.access == cursor)
    }

    fn current(&self) -> Option<&Item> {
        self.items.get(self.index()?)
    }

    fn elapsed(&self, at: Instant) -> Duration {
        self.now.saturating_duration_since(at)
    }

    fn say(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        self.last_spoke = Some(self.now);
        self.spoken = Some(text);
    }

    fn report(&mut self) {
        let Some(item) = self.current() else {
            self.reported = None;
            return;
        };
        let (access, phrase) = (item.access, item.phrase.clone());
        let moved = self.reported.as_ref().is_none_or(|(id, _)| *id != access);
        let changed = self
            .reported
            .as_ref()
            .is_none_or(|(_, text)| *text != phrase);
        if !moved && !changed {
            return;
        }
        if !moved
            && self.live
            && self
                .last_spoke
                .is_some_and(|at| self.elapsed(at) < LIVE_INTERVAL)
        {
            return;
        }
        self.live = !moved;
        self.reported = Some((access, phrase.clone()));
        self.say(phrase);
    }

    fn run(&mut self, ctx: &Context, command: Command) {
        self.live = false;
        match command {
            Command::First => self.go(ctx, 0),
            Command::Last => self.go(ctx, self.items.len().saturating_sub(1)),
            Command::Next => self.step(ctx, true, false),
            Command::Previous => self.step(ctx, false, false),
            Command::NextControl => self.step(ctx, true, true),
            Command::PreviousControl => self.step(ctx, false, true),
            Command::Activate => self.act(ctx, Action::Click),
            Command::Increment => self.adjust(ctx, Action::Increment),
            Command::Decrement => self.adjust(ctx, Action::Decrement),
            Command::ScrollUp => self.scroll(ctx, false),
            Command::ScrollDown => self.scroll(ctx, true),
            Command::Repeat => {
                if let Some(phrase) = self.current().map(|item| item.phrase.clone()) {
                    self.say(phrase);
                }
            }
        }
    }

    fn step(&mut self, ctx: &Context, forward: bool, controls: bool) {
        if self.items.is_empty() {
            return;
        }
        let Some(current) = self.index() else {
            return self.go(ctx, 0);
        };
        let candidates: Vec<usize> = if forward {
            (current + 1..self.items.len()).collect()
        } else {
            (0..current).rev().collect()
        };
        match candidates
            .into_iter()
            .find(|index| !controls || self.items[*index].control)
        {
            Some(index) => self.go(ctx, index),
            None if forward => self.edge("End of the document"),
            None => self.edge("Start of the document"),
        }
    }

    fn edge(&mut self, message: &str) {
        self.say(match self.current() {
            Some(item) => format!("{message}. {}", item.phrase),
            None => message.to_owned(),
        });
    }

    fn go(&mut self, ctx: &Context, index: usize) {
        let Some(item) = self.items.get(index) else {
            return;
        };
        if self.cursor == Some(item.access) {
            return;
        }
        self.cursor = Some(item.access);
        self.live = false;
        if item.control {
            request(ctx, Action::Focus, item.access);
        }
        ctx.request_repaint();
    }

    fn act(&mut self, ctx: &Context, action: Action) {
        let Some(item) = self.current() else {
            return;
        };
        if !item.control {
            return self.say("No action here".to_owned());
        }
        request(ctx, action, item.access);
    }

    fn adjust(&mut self, ctx: &Context, action: Action) {
        let Some(item) = self.current() else {
            return;
        };
        if !item.adjustable {
            return self.say("Nothing to adjust here".to_owned());
        }
        request(ctx, action, item.access);
    }

    fn scroll(&mut self, ctx: &Context, forwards: bool) {
        let Some(index) = self.index() else {
            return;
        };
        let rect = self.items[index].rect;
        let target = (0..=index).rev().find_map(|candidate| {
            let item = &self.items[candidate];
            let (back, forth) = item
                .scrolls
                .filter(|_| candidate == index || item.rect.intersects(rect))?;
            Some((if forwards { forth } else { back }, item.access))
        });
        match target {
            Some((action, access)) => request(ctx, action, access),
            None => self.say("Nothing to scroll here".to_owned()),
        }
    }

    fn touch(&mut self, ctx: &Context, content: Rect, commands: &mut Vec<Command>) {
        for event in ctx.input(|input| input.events.clone()) {
            let Event::Touch { id, phase, pos, .. } = event else {
                continue;
            };
            match phase {
                TouchPhase::Start if content.contains(pos) => self.begin(id, pos),
                TouchPhase::Start => {}
                TouchPhase::Move => self.advance(ctx, id, pos, commands),
                TouchPhase::End => self.finish(ctx, id, pos, false, commands),
                TouchPhase::Cancel => self.finish(ctx, id, pos, true, commands),
            }
        }
        self.hold(ctx);
    }

    fn hold(&mut self, ctx: &Context) {
        if self.multi {
            return;
        }
        let Some((_, finger)) = self.fingers.first() else {
            return;
        };
        let (held, last) = (self.elapsed(finger.started), finger.last);
        match held > SWIPE_TIME {
            true => self.explore(ctx, last),
            false => ctx.request_repaint_after(SWIPE_TIME - held + Duration::from_millis(1)),
        }
    }

    fn begin(&mut self, id: TouchId, pos: Pos2) {
        self.fingers.push((
            id,
            Finger {
                origin: pos,
                last: pos,
                started: self.now,
                moved: false,
                cursor: self.cursor,
            },
        ));
        if self.fingers.len() > 1 {
            self.multi = true;
            self.finger_at = None;
            self.scroll_travel = 0.0;
            self.cursor = self.fingers[0].1.cursor;
            return;
        }
        self.finger_at = Some(pos);
    }

    fn advance(&mut self, ctx: &Context, id: TouchId, pos: Pos2, commands: &mut Vec<Command>) {
        let Some(index) = self.fingers.iter().position(|(other, _)| *other == id) else {
            return;
        };
        let leader = index == 0;
        let delta = {
            let finger = &mut self.fingers[index].1;
            let delta = pos - finger.last;
            finger.last = pos;
            if finger.origin.distance(pos) >= TAP_DISTANCE {
                finger.moved = true;
            }
            delta
        };
        if self.multi {
            if leader {
                self.scroll_travel += delta.y;
                while self.scroll_travel.abs() >= SCROLL_STEP {
                    let direction = self.scroll_travel.signum();
                    self.scroll_travel -= direction * SCROLL_STEP;
                    self.scrolled = true;
                    commands.push(match direction > 0.0 {
                        true => Command::ScrollUp,
                        false => Command::ScrollDown,
                    });
                }
            }
            return;
        }
        self.finger_at = Some(pos);
        if self.elapsed(self.fingers[index].1.started) > SWIPE_TIME {
            self.explore(ctx, pos);
        }
    }

    fn finish(
        &mut self,
        ctx: &Context,
        id: TouchId,
        pos: Pos2,
        cancelled: bool,
        commands: &mut Vec<Command>,
    ) {
        self.advance(ctx, id, pos, commands);
        let Some(index) = self.fingers.iter().position(|(other, _)| *other == id) else {
            return;
        };
        let (_, finger) = self.fingers.remove(index);
        self.finger_at = None;
        let quick = self.elapsed(finger.started) <= SWIPE_TIME;
        if cancelled {
            self.settle();
            return;
        }
        if self.multi {
            if self.fingers.is_empty() && !self.scrolled && !finger.moved && quick {
                commands.push(Command::Repeat);
            }
            self.settle();
            return;
        }
        let travel = pos - finger.origin;
        if quick && finger.origin.distance(pos) >= SWIPE_DISTANCE {
            commands.push(match travel.x.abs() >= travel.y.abs() {
                true if travel.x > 0.0 => Command::Next,
                true => Command::Previous,
                false if travel.y < 0.0 => Command::Increment,
                false => Command::Decrement,
            });
        } else {
            self.explore(ctx, pos);
        }
        if quick && !finger.moved {
            match self
                .last_tap
                .filter(|at| self.elapsed(*at) <= DOUBLE_TAP_TIME)
            {
                Some(_) => {
                    self.last_tap = None;
                    commands.push(Command::Activate);
                }
                None => self.last_tap = Some(self.now),
            }
        }
        self.settle();
    }

    fn settle(&mut self) {
        if !self.fingers.is_empty() {
            return;
        }
        self.multi = false;
        self.scrolled = false;
        self.scroll_travel = 0.0;
    }

    fn explore(&mut self, ctx: &Context, pos: Pos2) {
        let Some(index) = self.items.iter().rposition(|item| item.rect.contains(pos)) else {
            return;
        };
        self.go(ctx, index);
    }

    pub fn paint_focus(&mut self, painter: &Painter, scale: f32) {
        let focus = match self.enabled {
            true => self.current().map(|item| item.rect),
            false => None,
        };
        self.focus_painted = match focus {
            Some(rect) => readout::paint_focus(painter, scale, rect),
            None => Rect::NOTHING,
        };
    }

    pub fn paint_readout(&mut self, painter: &Painter, scale: f32, bar: Rect) -> Rect {
        self.bar = bar;
        if !self.enabled {
            let damage = self.painted;
            self.painted = Rect::NOTHING;
            self.focus_painted = Rect::NOTHING;
            self.bar = Rect::NOTHING;
            return damage;
        }
        let view = readout::View {
            bar,
            spoken: self.spoken.as_deref(),
            status: self.status(),
            finger: self.finger_at,
        };
        let painted = readout::paint(painter, scale, &view).union(self.focus_painted);
        let damage = painted.union(self.painted);
        self.painted = painted;
        damage
    }

    pub fn bar(&self) -> Rect {
        self.bar
    }

    pub fn spoken(&self) -> Option<String> {
        self.spoken.clone()
    }

    pub fn reading(&self) -> Option<String> {
        self.current().map(|item| item.phrase.clone())
    }

    pub fn item_center(&self, index: usize) -> Pos2 {
        self.items
            .get(index)
            .map(|item| item.rect.center())
            .expect("the screen reader has no item at that index")
    }

    pub fn items(&self) -> Vec<String> {
        self.items.iter().map(|item| item.phrase.clone()).collect()
    }

    fn status(&self) -> String {
        let total = self.items.len();
        match self.index() {
            Some(index) => format!("item {} of {}", index + 1, total),
            None => "nothing to read".to_owned(),
        }
    }
}

fn request(ctx: &Context, action: Action, target: AccessNodeId) {
    ctx.accessibility().action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: target,
        data: None,
    });
}

fn keyboard_commands(ctx: &Context) -> Vec<Command> {
    ctx.input(|input| input.events.iter().filter_map(shortcut).collect())
}

pub fn claims(event: &Event) -> bool {
    shortcut(event).is_some()
}

fn shortcut(event: &Event) -> Option<Command> {
    let press = event.press().filter(|press| press.pressed)?;
    let (key, modifiers) = (&press.key, &press.modifiers);
    if modifiers.ctrl || !modifiers.alt {
        return None;
    }
    Some(match key {
        Key::ArrowRight | Key::ArrowDown if modifiers.shift => Command::NextControl,
        Key::ArrowLeft | Key::ArrowUp if modifiers.shift => Command::PreviousControl,
        Key::ArrowRight | Key::ArrowDown => Command::Next,
        Key::ArrowLeft | Key::ArrowUp => Command::Previous,
        Key::Enter | Key::Space => Command::Activate,
        Key::Home => Command::First,
        Key::End => Command::Last,
        Key::R => Command::Repeat,
        Key::Plus => Command::Increment,
        Key::Minus => Command::Decrement,
        Key::PageUp => Command::ScrollUp,
        Key::PageDown => Command::ScrollDown,
        _ => return None,
    })
}

fn collect(target: &Document) -> (Vec<Item>, Option<AccessNodeId>) {
    let Some(nodes) = target.accessibility_view() else {
        return (Vec::new(), None);
    };
    let mut items = Vec::new();
    gather(target, &nodes, nodes.root(), false, &mut items);
    (items, nodes.focus())
}

fn gather(
    target: &Document,
    nodes: &Nodes<'_>,
    access: AccessNodeId,
    inside: bool,
    items: &mut Vec<Item>,
) {
    let Some(node) = nodes.get(&access) else {
        return;
    };
    if node.is_hidden() {
        return;
    }
    let control = speech::control(node);
    if let Some(item) = item(target, nodes, access, node, control, inside) {
        items.push(item);
    }
    for child in node.children() {
        gather(target, nodes, *child, inside || control, items);
    }
}

fn item(
    target: &Document,
    nodes: &Nodes<'_>,
    access: AccessNodeId,
    node: &AccessNode,
    control: bool,
    inside: bool,
) -> Option<Item> {
    let scrolls = speech::scrolls(node);
    let named = speech::own_name(node).is_some();
    if !control && scrolls.is_none() && (inside || !named) {
        return None;
    }
    let local = target.local_node_id(access)?;
    Some(Item {
        access,
        rect: target.node_rect(local).unwrap_or(Rect::NOTHING),
        phrase: speech::phrase(nodes, node, control),
        control,
        adjustable: speech::adjustable(node),
        scrolls,
    })
}
