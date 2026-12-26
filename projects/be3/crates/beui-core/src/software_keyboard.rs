use std::any::Any;

use crate::context::Context;
use crate::document::{Document, trim_bottom};
use crate::input::InputState;
use beui_types::{Event, Input, PenPhase, PointerId, PointerPhase, TouchPhase};
use beui_types::{ImeArea, Keyboard};
use beui_types::{Pos2, Rect, pos2};
use beui_types::{WindowId, WindowRequest};

pub const MAX_SHARE: f32 = 0.5;
pub const DEFAULT_SHARE: f32 = 0.35;

pub trait KeyboardHost: Any {
    fn show(&mut self, ctx: &Context, rect: Rect, window: Option<WindowId>);

    fn closed(&mut self) {}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Opened {
    #[default]
    Closed,
    Asked,
    Manual,
}

pub(crate) struct KeyboardState {
    enabled: bool,
    attached: bool,
    share: f32,
    opened: Opened,
    toggles: u32,
    applied_toggles: u32,
    asks: Option<u32>,
    area: Option<ImeArea>,
    rect: Option<Rect>,
    window: WindowId,
    pressed: Vec<PointerId>,
    elsewhere: Vec<PointerId>,
    owns: bool,
    typed: Vec<beui_types::Input>,
    own: Option<WindowId>,
    shown_in: Option<WindowId>,
    /// Whose each pressed pointer of the platform's is, once per button held, and which pointers
    /// hover the keyboard (`route`).
    presses: Vec<(PointerId, bool)>,
    hovering: Vec<PointerId>,
}

/// Who hears an input of the platform's while the keyboard shows over a program that takes its
/// windows' input itself (`Program::input`), which would otherwise take the keyboard's too.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    Program,
    Keyboard,
    /// The keyboard hears it, and the program that the pointer left.
    Entered,
    /// The program hears it, and the keyboard too, as what ends its hover or press.
    Both,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Screen(Rect),
    Window(WindowId),
}

impl Spot {
    fn takes(self, pos: Pos2) -> bool {
        match self {
            Self::Screen(rect) => rect.contains(pos),
            Self::Window(_) => true,
        }
    }
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self {
            enabled: false,
            attached: true,
            share: DEFAULT_SHARE,
            opened: Opened::Closed,
            toggles: 0,
            applied_toggles: 0,
            asks: None,
            area: None,
            rect: None,
            window: WindowId::MAIN,
            pressed: Vec::new(),
            elsewhere: Vec::new(),
            owns: false,
            typed: Vec::new(),
            own: None,
            shown_in: None,
            presses: Vec::new(),
            hovering: Vec::new(),
        }
    }
}

impl KeyboardState {
    pub(crate) fn enable(&mut self) {
        self.enabled = true;
    }

    /// Who hears `input`, in `window`'s points: a pointer pressed on the keyboard is its until let
    /// go, one pressed elsewhere is the program's, and one held nowhere is who it is over's.
    pub(crate) fn route(&mut self, window: WindowId, input: &Input) -> Route {
        let (pointer, pos, press) = match *input {
            Input::PointerMoved(pos) | Input::PointerRested(pos) | Input::Predicted(pos) => {
                (PointerId::Mouse, Some(pos), None)
            }
            Input::PointerButton { pos, pressed, .. } => {
                (PointerId::Mouse, Some(pos), Some(pressed))
            }
            Input::PointerLeft => (PointerId::Mouse, None, None),
            Input::Touch { id, phase, pos, .. } => (
                PointerId::Touch(id),
                Some(pos),
                match phase {
                    TouchPhase::Start => Some(true),
                    TouchPhase::Move => None,
                    TouchPhase::End | TouchPhase::Cancel => Some(false),
                },
            ),
            Input::Pen { phase, pos, .. } => match phase {
                PenPhase::Move => (PointerId::Pen, Some(pos), None),
                PenPhase::Down(_) => (PointerId::Pen, Some(pos), Some(true)),
                PenPhase::Up(_) => (PointerId::Pen, Some(pos), Some(false)),
                PenPhase::Gone => (PointerId::Pen, None, None),
            },
            Input::PointersCancelled => {
                self.hovering.clear();
                let presses = std::mem::take(&mut self.presses);
                return match presses.iter().any(|(_, keyboard)| *keyboard) {
                    true => Route::Both,
                    false => Route::Program,
                };
            }
            _ => return Route::Program,
        };
        let held = self.presses.iter().position(|(held, _)| *held == pointer);
        let over = pos.is_some_and(|pos| {
            self.shown_in == Some(window)
                || self.window == window && self.rect.is_some_and(|rect| rect.contains(pos))
        });
        let keyboard = held.map_or(over, |held| self.presses[held].1);
        match (press, held) {
            (Some(true), _) => self.presses.push((pointer, keyboard)),
            (Some(false), Some(held)) => {
                self.presses.remove(held);
            }
            _ => {}
        }
        if let PointerId::Touch(_) = pointer {
            return match keyboard {
                true => Route::Keyboard,
                false => Route::Program,
            };
        }
        let hovered = self.hovering.contains(&pointer);
        self.hovering.retain(|known| *known != pointer);
        if keyboard {
            self.hovering.push(pointer);
        }
        match (hovered, keyboard) {
            (false, false) => Route::Program,
            (true, true) => Route::Keyboard,
            (false, true) => Route::Entered,
            (true, false) => Route::Both,
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(crate) fn attached(&self) -> bool {
        self.attached
    }

    pub(crate) fn set_attached(&mut self, attached: bool) {
        self.attached = attached;
    }

    pub(crate) fn own_window(&self) -> Option<WindowId> {
        self.own
    }

    pub(crate) fn share(&self) -> f32 {
        self.share
    }

    pub(crate) fn set_share(&mut self, share: f32) -> bool {
        let share = match share.is_finite() && share > 0.0 {
            true => share.min(MAX_SHARE),
            false => DEFAULT_SHARE,
        };
        std::mem::replace(&mut self.share, share) != share
    }

    pub(crate) fn toggle(&mut self) {
        self.toggles = self.toggles.wrapping_add(1);
    }

    pub(crate) fn toggles(&self) -> u32 {
        self.toggles
    }

    pub(crate) fn close(&mut self) {
        self.opened = Opened::Closed;
    }

    pub(crate) fn rect(&self) -> Option<Rect> {
        self.rect
    }

    pub(crate) fn trimmed(&self, window: WindowId, rect: Rect) -> Rect {
        match self
            .rect
            .filter(|_| self.window == window && !window.is_main())
        {
            Some(keyboard) => trim_bottom(rect, keyboard.height()).0,
            None => rect,
        }
    }

    pub(crate) fn type_events(&mut self, events: impl IntoIterator<Item = beui_types::Input>) {
        self.typed.extend(events);
    }

    pub(crate) fn take_typed(&mut self) -> Vec<beui_types::Input> {
        std::mem::take(&mut self.typed)
    }

    /// What the keyboard leaves of `window`, whose content fills `rect`, showing in `document`'s
    /// windows as it is open now.
    pub(crate) fn room(
        &mut self,
        document: &Document,
        ctx: &Context,
        window: WindowId,
        rect: Rect,
    ) -> Rect {
        match self.place(document, ctx, rect) {
            Some((over, Spot::Screen(keyboard), _)) if over == window => {
                trim_bottom(rect, keyboard.height()).0
            }
            _ => rect,
        }
    }

    pub(crate) fn follow(&mut self, area: Option<ImeArea>, stays: bool) {
        self.area = area;
        self.decide(stays);
    }

    fn decide(&mut self, stays: bool) -> bool {
        let before = self.opened;
        if self.toggles != self.applied_toggles {
            self.applied_toggles = self.toggles;
            self.opened = match self.opened {
                Opened::Closed => Opened::Manual,
                _ => Opened::Closed,
            };
        }
        match self.area.as_ref().map(|area| area.keyboard) {
            Some(Keyboard::Shown { asks }) => {
                if !self.attached && self.asks != Some(asks) && self.opened == Opened::Closed {
                    self.opened = Opened::Asked;
                }
                self.asks = Some(asks);
            }
            _ => {
                self.asks = None;
                if self.opened == Opened::Asked && !stays {
                    self.opened = Opened::Closed;
                }
            }
        }
        self.opened != before
    }

    fn place(
        &mut self,
        document: &Document,
        ctx: &Context,
        rect: Rect,
    ) -> Option<(WindowId, Spot, Rect)> {
        if self.opened == Opened::Closed || !self.enabled || !document.has_keyboard_host() {
            return None;
        }
        if ctx.windows().keyboard_stays() {
            let window = *self.own.get_or_insert_with(WindowId::next);
            return Some((window, Spot::Window(window), rect));
        }
        let window = typing_window(document, ctx);
        let target = match window.is_main() {
            true => rect,
            false => document.window_rect(window)?,
        };
        let height = target.height() * self.share;
        let keyboard =
            Rect::from_min_max(pos2(target.left(), target.bottom() - height), target.max);
        let content = match window.is_main() {
            true => trim_bottom(rect, height).0,
            false => rect,
        };
        Some((window, Spot::Screen(keyboard), content))
    }

    fn track(&mut self, input: &InputState, keyboard: Spot) -> bool {
        let window = match keyboard {
            Spot::Window(own) => own,
            Spot::Screen(_) => self.window,
        };
        let mut held = !self.pressed.is_empty();
        let mut away = !self.elsewhere.is_empty();
        for event in input
            .pointer_events
            .iter()
            .filter(|event| event.window == window)
        {
            match event.phase {
                PointerPhase::Down(_) => {
                    let known = self.pressed.contains(&event.pointer)
                        || self.elsewhere.contains(&event.pointer);
                    if known {
                        continue;
                    }
                    match self.elsewhere.is_empty() && keyboard.takes(event.pos) {
                        true => {
                            held = true;
                            self.pressed.push(event.pointer);
                        }
                        false => {
                            away = true;
                            self.elsewhere.push(event.pointer);
                        }
                    }
                }
                PointerPhase::Up(_) | PointerPhase::Cancel | PointerPhase::Gone => {
                    self.pressed.retain(|pointer| *pointer != event.pointer);
                    self.elsewhere.retain(|pointer| *pointer != event.pointer);
                }
                _ => {}
            }
        }
        let over = input.pointer.window == window
            && input.pointer.pos.is_some_and(|pos| keyboard.takes(pos));
        held || (!away && over)
    }
}

pub fn typing_window(document: &Document, ctx: &Context) -> WindowId {
    let hosted = |window: &WindowId| !window.is_main() && document.window_rect(*window).is_some();
    document
        .key_window()
        .filter(hosted)
        .or_else(|| match ctx.windows().shows_main() {
            true => None,
            false => document.open_windows().into_iter().find(hosted),
        })
        .unwrap_or(WindowId::MAIN)
}

pub fn show_with_keyboard(
    document: &mut Document,
    ctx: &Context,
    rect: Rect,
    show: impl FnOnce(&mut Document, Rect),
) {
    let (placed, changed, moved, uncovered, left, hidden) = ctx.keyboard(|state| {
        let changed = state.decide(ctx.windows().keyboard_stays());
        let shown = state.rect.is_some() || state.shown_in.is_some();
        let placed = state.place(document, ctx, rect);
        let before = (state.window, state.rect);
        let (rect, window, own) = match placed {
            Some((window, Spot::Screen(keyboard), _)) => (Some(keyboard), window, None),
            Some((_, Spot::Window(own), _)) => (None, WindowId::MAIN, Some(own)),
            None => (None, WindowId::MAIN, None),
        };
        state.rect = rect;
        state.window = window;
        let after = (state.window, state.rect);
        let moved = (before != after).then_some([before.0, after.0]);
        let uncovered = before
            .1
            .filter(|_| before != after)
            .map(|rect| (before.0, rect));
        let left = std::mem::replace(&mut state.shown_in, own).filter(|_| own.is_none());
        (
            placed,
            changed,
            moved,
            uncovered,
            left,
            shown && placed.is_none(),
        )
    });
    let mut host = document.take_keyboard_host();
    for window in moved
        .into_iter()
        .flatten()
        .filter(|window| !window.is_main())
    {
        document.relayout_window(window);
    }
    if let Some(window) = left {
        ctx.windows().request(WindowRequest::Close(window));
    }
    if changed {
        ctx.request_repaint();
    }
    if hidden && let Some(host) = host.as_mut() {
        host.closed();
    }
    let Some((window, keyboard, content)) = placed else {
        ctx.keyboard(|state| {
            state.owns = false;
            state.pressed.clear();
            state.elsewhere.clear();
        });
        show(document, rect);
        damage_uncovered(ctx, uncovered);
        remember(ctx);
        if let Some(host) = host {
            document.set_keyboard_host(host);
        }
        return;
    };
    let (was, owns) = ctx.keyboard(|state| {
        let owns = ctx.input(|input| state.track(input, keyboard));
        (std::mem::replace(&mut state.owns, owns), owns)
    });
    ctx.with_input(
        |input| match owns {
            true => input.without_pointer(!was),
            false => input.clone(),
        },
        || show(document, content),
    );
    damage_uncovered(ctx, uncovered);
    remember(ctx);
    if let Some(mut host) = host {
        let typing_in = ctx.windows().keyboard_window();
        ctx.with_input(
            |input| {
                let input = match keyboard {
                    Spot::Screen(_) => input.seen_from(window),
                    Spot::Window(_) => input.clone(),
                };
                let input =
                    input.only(|event| !event.is_key() && !matches!(event, Event::Focus(_)));
                match owns {
                    true => input,
                    false => input.without_pointer(was),
                }
            },
            || match keyboard {
                Spot::Screen(keyboard) => ctx.draw_into(window, || host.show(ctx, keyboard, None)),
                Spot::Window(own) => host.show(ctx, content, Some(own)),
            },
        );
        ctx.set_keyboard_window(typing_in);
        document.set_keyboard_host(host);
    }
}

/// Where the keyboard was painted until this frame, it paints no more, and the
/// window's own content may not cover the spot (a window's clear colour shows
/// there), so nothing in the retained tree damages it. Runs after the window is
/// shown, so a hosted window has its frame to take the damage.
fn damage_uncovered(ctx: &Context, uncovered: Option<(WindowId, Rect)>) {
    if let Some((window, rect)) = uncovered {
        ctx.draw_into(window, || ctx.report_damage(rect));
    }
}

fn remember(ctx: &Context) {
    let area = ctx.text_input().ime_area();
    ctx.keyboard(|state| state.area = area);
}
