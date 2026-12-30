use std::collections::VecDeque;
use std::time::{Duration, Instant};

use beui_types::{Pos2, Vec2};

use beui_types::{Modifiers, Pen, PenPhase, PointerButton, TouchId, TouchPhase, WindowId};

pub use beui_types::input::LONG_PRESS_DELAY;
const WHEEL_VELOCITY_WINDOW: Duration = Duration::from_millis(100);
const SYNTHESIZED_SLOP: f32 = 2.0;

use beui_types::{PointerId, input::ClickCounter};

use beui_types::{Event, PointerEvent, PointerPhase};

/// A finger that is down.
#[derive(Clone, Copy, Debug)]
struct Finger {
    id: TouchId,
    /// The window it touched: a gesture is only ever the fingers of one window.
    touched: beui_types::WindowId,
    /// The window `pos` is in.
    over: beui_types::WindowId,
    pos: Pos2,
    /// Whether its landing was counted as a press, as the first in its window is.
    counted: bool,
}

/// When each of a frame's `events` happened: by the next `Event::Time` after it, else `now`, and
/// never later than the frame.
pub(crate) fn event_times(events: &[Event], now: Instant) -> Vec<Instant> {
    let mut next = now;
    let mut times: Vec<Instant> = events
        .iter()
        .rev()
        .map(|event| {
            if let Event::Time(at) = event {
                next = (*at).min(now);
            }
            next
        })
        .collect();
    times.reverse();
    times
}

#[derive(Clone, Debug)]
pub struct InputState {
    pub events: Vec<Event>,
    pub pointer_events: Vec<PointerEvent>,
    pub pointer: Pointer,
    pub modifiers: Modifiers,
    pub window: beui_types::WindowId,
    touches: Vec<Finger>,
    touched: Vec<Pos2>,
    source: usize,
    time: Option<Instant>,
    force: Option<f32>,
    pen: Option<Pen>,
    /// The window the pen was last over, and where in it.
    pen_at: Option<(WindowId, Pos2)>,
    /// The window the event being read is over, where it is told in another's points.
    over: Option<(WindowId, Pos2)>,
    scroll_samples: VecDeque<(Instant, Vec2)>,
    /// The window whose fingers the host says tapped together this frame, if any did, and how many.
    pub(crate) finger_tap: Option<(WindowId, usize)>,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            pointer_events: Vec::new(),
            pointer: Pointer::default(),
            modifiers: Modifiers::default(),
            window: beui_types::WindowId::MAIN,
            touches: Vec::new(),
            touched: Vec::new(),
            source: 0,
            time: None,
            force: None,
            pen: None,
            pen_at: None,
            over: None,
            scroll_samples: VecDeque::new(),
            finger_tap: None,
        }
    }
}

impl InputState {
    pub fn scaled(&self, factor: f32) -> Self {
        let scale = |pos: Pos2| Pos2::new(pos.x * factor, pos.y * factor);
        let mut input = self.clone();
        for event in &mut input.events {
            match event {
                Event::PointerMoved(pos)
                | Event::PointerRested(pos)
                | Event::PointerButton { pos, .. }
                | Event::Touch { pos, .. }
                | Event::Pen { pos, .. }
                | Event::PointerOver { pos, .. }
                | Event::Predicted(pos) => *pos = scale(*pos),
                Event::Scroll { delta, .. } => *delta *= factor,
                Event::Touchpad(gesture) => *gesture = gesture.scaled(factor),
                _ => {}
            }
        }
        for event in &mut input.pointer_events {
            event.pos = scale(event.pos);
            event.over = event.over.map(|(window, pos)| (window, scale(pos)));
            event.predicted = event.predicted.map(scale);
            match &mut event.phase {
                PointerPhase::Scroll { delta, .. } | PointerPhase::ScrollEnded { fling: delta } => {
                    *delta *= factor;
                }
                PointerPhase::Touchpad(gesture) => *gesture = gesture.scaled(factor),
                _ => {}
            }
        }
        for finger in &mut input.touches {
            finger.pos = scale(finger.pos);
        }
        for pos in &mut input.touched {
            *pos = scale(*pos);
        }
        input.pointer.pos = input.pointer.pos.map(scale);
        input.pointer.motion *= factor;
        input.pointer.clicks.scale(scale);
        input
    }

    pub fn only(&self, keep: impl Fn(&Event) -> bool) -> Self {
        let mut input = self.clone();
        let mut moved = Vec::with_capacity(self.events.len());
        input.events.clear();
        for event in &self.events {
            match keep(event) {
                true => {
                    moved.push(Some(input.events.len()));
                    input.events.push(event.clone());
                }
                false => moved.push(None),
            }
        }
        input.pointer_events = self
            .pointer_events
            .iter()
            .filter_map(|event| {
                let source = moved.get(event.source).copied().flatten()?;
                Some(PointerEvent { source, ..*event })
            })
            .collect();
        input
    }

    pub fn with_event(&self, event: Event) -> Self {
        let mut input = self.clone();
        input.events.push(event);
        input
    }

    pub fn seen_from(&self, window: beui_types::WindowId) -> Self {
        if window.is_main() {
            return self.clone();
        }
        let mut input = self.only(|event| !matches!(event, Event::PointerWindow(_)));
        input.pointer_events.retain(|event| event.window == window);
        for event in &mut input.pointer_events {
            event.window = beui_types::WindowId::MAIN;
            event.over = event.over.map(|(over, pos)| match over == window {
                true => (beui_types::WindowId::MAIN, pos),
                false => (over, pos),
            });
        }
        match input.pointer.window == window {
            true => input.pointer.window = beui_types::WindowId::MAIN,
            false => {
                input.pointer.pos = None;
                input.pointer.motion = Vec2::ZERO;
            }
        }
        input.window = beui_types::WindowId::MAIN;
        input
    }

    pub fn without_pointer(&self, leaving: bool) -> Self {
        let mut input = self.only(|event| !event.is_pointer());
        input.pointer_events.clear();
        if leaving {
            let source = 0;
            if let Some(pos) = self.pointer.mouse() {
                input.emit_at(
                    source,
                    self.pointer.window,
                    PointerId::Mouse,
                    PointerPhase::Gone,
                    pos,
                );
            }
            for finger in &self.touches {
                let touch = PointerId::Touch(finger.id);
                input.emit_at(source, finger.over, touch, PointerPhase::Cancel, finger.pos);
            }
            if let Some((window, pos)) = self.pen_at {
                input.emit_at(source, window, PointerId::Pen, PointerPhase::Gone, pos);
            }
        }
        input.pen_at = None;
        input.pointer.pos = None;
        input.pointer.motion = Vec2::ZERO;
        input.touches.clear();
        input
    }

    fn emit_at(
        &mut self,
        source: usize,
        window: beui_types::WindowId,
        pointer: PointerId,
        phase: PointerPhase,
        pos: Pos2,
    ) {
        self.source = source;
        self.force = None;
        self.pen = None;
        self.in_window(window, pointer, phase, pos);
    }

    /// When the first of the frame's input happened, `now` with none: `None` if it is a pointer's
    /// move, since a frame hears only where a pointer last moved, not when it set off.
    pub(crate) fn first_happened(&self, now: Instant) -> Option<Instant> {
        let first = event_times(&self.events, now).first().copied();
        let moved = self
            .pointer_events
            .first()
            .is_some_and(|event| event.phase == PointerPhase::Move && Some(event.time) == first);
        (!moved).then(|| first.unwrap_or(now))
    }

    pub fn touching(&self) -> bool {
        !self.touches.is_empty()
    }

    pub(crate) fn begin_frame(&mut self, events: Vec<Event>, now: Instant) {
        self.pointer.motion = Vec2::ZERO;
        if self.touches.is_empty() {
            self.pointer.lift_finger();
        }
        self.pointer_events.clear();
        self.finger_tap = None;
        self.touched = self.touches.iter().map(|finger| finger.pos).collect();
        self.touched
            .extend(events.iter().filter_map(|event| match event {
                Event::Touch { pos, .. } => Some(*pos),
                _ => None,
            }));
        for (source, (event, now)) in events.iter().zip(event_times(&events, now)).enumerate() {
            self.source = source;
            self.time = Some(now);
            self.force = None;
            self.pen = None;
            if let Some(modifiers) = event.modifiers() {
                self.modifiers = modifiers;
            }
            match event {
                Event::PointerWindow(window) => self.window = *window,
                Event::PointerOver { window, pos } => {
                    self.over = Some((*window, *pos));
                    continue;
                }
                Event::PointerOutside => self.pointer.outside = true,
                Event::PointerMoved(pos) if !self.on_finger(*pos) => {
                    self.place_mouse(*pos);
                    self.emit(PointerId::Mouse, PointerPhase::Move, *pos);
                }
                Event::PointerRested(pos) if !self.on_finger(*pos) => {
                    self.place_mouse(*pos);
                    self.pointer.rested = true;
                    self.emit(PointerId::Mouse, PointerPhase::Move, *pos);
                }
                Event::PointerMotion(delta) => {
                    self.pointer.motion += *delta;
                }
                Event::PointerGone if self.touched.is_empty() => self.mouse_gone(),
                Event::PointersCancelled => {
                    for finger in std::mem::take(&mut self.touches) {
                        let touch = PointerId::Touch(finger.id);
                        self.in_window(finger.over, touch, PointerPhase::Cancel, finger.pos);
                    }
                    self.pointer.lift_finger();
                    self.pen_event(PenPhase::Gone, Pos2::ZERO, now);
                    self.mouse_gone();
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } if !self.on_finger(*pos) => {
                    self.place_mouse(*pos);
                    if *pressed {
                        self.pointer.outside = false;
                    }
                    if *pressed && *button == PointerButton::Primary {
                        self.pointer.count_click(*pos, self.window, now);
                    }
                    let phase = match pressed {
                        true => PointerPhase::Down(*button),
                        false => PointerPhase::Up(*button),
                    };
                    self.emit(PointerId::Mouse, phase, *pos);
                }
                Event::ScrollStarted => {
                    self.scroll_samples.clear();
                    self.wheel(PointerPhase::ScrollStarted);
                }
                Event::Scroll { delta, notches } => {
                    match self.scroll_samples.back_mut() {
                        Some((when, sum)) if *when == now => *sum += *delta,
                        _ => self.scroll_samples.push_back((now, *delta)),
                    }
                    self.wheel(PointerPhase::Scroll {
                        delta: *delta,
                        notches: *notches,
                    });
                }
                Event::ScrollEnded => {
                    let fling = self.fling(now);
                    self.wheel(PointerPhase::ScrollEnded { fling });
                }
                Event::Zoom(factor) => self.wheel(PointerPhase::Zoom(*factor)),
                Event::Touchpad(gesture) => self.wheel(PointerPhase::Touchpad(*gesture)),
                Event::Touch {
                    id,
                    phase,
                    pos,
                    force,
                } => {
                    self.force = *force;
                    self.touch(*id, *phase, *pos, now);
                }
                Event::FingerTap(fingers) => {
                    self.finger_tap = Some((self.window, *fingers as usize));
                }
                Event::Pen { phase, pos, pen } => {
                    self.pen = Some(*pen);
                    self.pen_event(*phase, *pos, now);
                }
                Event::Predicted(pos) => {
                    let stamped = events[..source]
                        .iter()
                        .rev()
                        .take_while(|event| matches!(event, Event::Time(_)))
                        .count();
                    self.predict(source - stamped, *pos);
                }
                _ => {}
            }
            self.over = None;
        }
        self.events = events;
        let last = self.scroll_samples.back().map(|(when, _)| *when);
        while self.scroll_samples.front().is_some_and(|(when, _)| {
            last.is_some_and(|last| last.duration_since(*when) > WHEEL_VELOCITY_WINDOW)
        }) {
            self.scroll_samples.pop_front();
        }
    }

    fn on_finger(&self, pos: Pos2) -> bool {
        self.touched
            .iter()
            .any(|touched| touched.distance(pos) <= SYNTHESIZED_SLOP)
    }

    fn wheel(&mut self, phase: PointerPhase) {
        if let Some(pos) = self.pointer.mouse() {
            self.in_window(self.pointer.window, PointerId::Mouse, phase, pos);
        }
    }

    /// The window the event being read at `pos` is over, and where in that one's points.
    fn under(&self, pos: Pos2) -> (WindowId, Pos2) {
        self.over.unwrap_or((self.window, pos))
    }

    fn place_mouse(&mut self, pos: Pos2) {
        let (window, pos) = self.under(pos);
        self.pointer.place_mouse(pos, window);
    }

    fn emit(&mut self, pointer: PointerId, phase: PointerPhase, pos: Pos2) {
        self.pointer_events.push(PointerEvent {
            pointer,
            window: self.window,
            phase,
            pos,
            over: self.over,
            modifiers: self.modifiers,
            clicks: self.pointer.clicks(),
            force: self.force,
            pen: self.pen,
            predicted: None,
            time: self.time.unwrap_or_else(crate::timer::now),
            source: self.source,
            rested: pointer == PointerId::Mouse
                && phase == PointerPhase::Move
                && self.pointer.rested,
        });
    }

    fn predict(&mut self, source: usize, pos: Pos2) {
        if let Some(moved) = self
            .pointer_events
            .last_mut()
            .filter(|moved| moved.phase == PointerPhase::Move && moved.source + 1 == source)
        {
            moved.predicted = Some(pos);
        }
    }

    fn pen_event(&mut self, phase: PenPhase, pos: Pos2, now: Instant) {
        let phase = match phase {
            PenPhase::Gone => {
                let Some((window, at)) = self.pen_at.take() else {
                    return;
                };
                if self.pointer.mouse() == Some(at) {
                    self.pointer.pos = None;
                }
                self.in_window(window, PointerId::Pen, PointerPhase::Gone, at);
                return;
            }
            PenPhase::Move => PointerPhase::Move,
            PenPhase::Down(button) => {
                if button == PointerButton::Primary {
                    self.pointer.count_click(pos, self.window, now);
                }
                PointerPhase::Down(button)
            }
            PenPhase::Up(button) => PointerPhase::Up(button),
        };
        self.pen_at = Some(self.under(pos));
        self.place_mouse(pos);
        self.pointer.pen = self.pen;
        self.emit(PointerId::Pen, phase, pos);
    }

    fn mouse_gone(&mut self) {
        if let Some(pos) = self.pointer.mouse() {
            let window = self.pointer.window;
            self.in_window(window, PointerId::Mouse, PointerPhase::Gone, pos);
            self.pointer.pos = None;
        }
    }

    fn touch(&mut self, id: TouchId, phase: TouchPhase, pos: Pos2, now: Instant) {
        let held = self.touches.iter().position(|finger| finger.id == id);
        let first = self.touches.first().map(|finger| finger.id);
        match (phase, held) {
            (TouchPhase::Start, None) => {
                let window = self.window;
                let counted = !self.touches.iter().any(|finger| finger.touched == window);
                if counted {
                    self.pointer.clicks.count_tap(pos, window, now);
                }
                if self.touches.is_empty() {
                    let pointer = &mut self.pointer;
                    pointer.pos = Some(pos);
                    pointer.window = window;
                    pointer.from_touch = true;
                }
                self.touches.push(Finger {
                    id,
                    touched: window,
                    over: window,
                    pos,
                    counted,
                });
                self.emit(
                    PointerId::Touch(id),
                    PointerPhase::Down(PointerButton::Primary),
                    pos,
                );
            }
            // Over another window than the one it touched, as a drag is, its place is in that one.
            (TouchPhase::Move, Some(index)) => {
                if self.touches[index].counted {
                    self.pointer.clicks.finger_moved(pos);
                }
                self.touches[index].over = self.window;
                self.touches[index].pos = pos;
                if first == Some(id) {
                    let (window, pos) = self.under(pos);
                    self.pointer.pos = Some(pos);
                    self.pointer.window = window;
                }
                self.emit(PointerId::Touch(id), PointerPhase::Move, pos);
            }
            (TouchPhase::End | TouchPhase::Cancel, Some(index)) => {
                if self.touches.remove(index).counted {
                    let cancelled = phase == TouchPhase::Cancel;
                    self.pointer.clicks.finger_lifted(cancelled, now);
                }
                if first == Some(id) {
                    let (window, pos) = self.under(pos);
                    self.pointer.pos = (phase != TouchPhase::Cancel).then_some(pos);
                    self.pointer.window = window;
                }
                let phase = match phase {
                    TouchPhase::End => PointerPhase::Up(PointerButton::Primary),
                    _ => PointerPhase::Cancel,
                };
                self.emit(PointerId::Touch(id), phase, pos);
            }
            _ => {}
        }
    }

    /// Emits an event at `pos` in `window`, whichever the pointer was last heard in.
    fn in_window(
        &mut self,
        window: beui_types::WindowId,
        pointer: PointerId,
        phase: PointerPhase,
        pos: Pos2,
    ) {
        let current = std::mem::replace(&mut self.window, window);
        self.emit(pointer, phase, pos);
        self.window = current;
    }

    fn fling(&mut self, now: Instant) -> Vec2 {
        let samples = std::mem::take(&mut self.scroll_samples);
        let recent: Vec<(Instant, Vec2)> = samples
            .into_iter()
            .filter(|(when, _)| now.duration_since(*when) <= WHEEL_VELOCITY_WINDOW)
            .collect();
        let (Some((first, _)), Some((last, _))) = (recent.first(), recent.last()) else {
            return Vec2::ZERO;
        };
        let elapsed = last.duration_since(*first).as_secs_f32();
        if elapsed <= f32::EPSILON {
            return Vec2::ZERO;
        }
        let travelled = recent
            .iter()
            .skip(1)
            .fold(Vec2::ZERO, |sum, (_, delta)| sum + *delta);
        travelled * elapsed.recip()
    }
}

/// Where the pointer is. With fingers down, `pos` and `window` follow the first finger
/// of all, whichever window it touched; a finger in another window counts its own presses
/// there but does not move them.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pointer {
    pub pos: Option<Pos2>,
    pub window: beui_types::WindowId,
    pub outside: bool,
    pub motion: Vec2,
    clicks: ClickCounter,
    from_touch: bool,
    rested: bool,
    pen: Option<Pen>,
}

impl Pointer {
    /// Counts a press in `window`, the input's own (not where the pointer was last placed,
    /// which a press may count before it moves it).
    fn count_click(&mut self, pos: Pos2, window: beui_types::WindowId, now: Instant) {
        self.clicks.count(pos, window, now);
    }

    pub fn clicks(&self) -> u32 {
        self.clicks.clicks()
    }

    pub fn interact_pos(&self) -> Option<Pos2> {
        self.pos
    }

    pub fn from_touch(&self) -> bool {
        self.from_touch
    }

    pub fn mouse(&self) -> Option<Pos2> {
        self.pos.filter(|_| !self.from_touch)
    }

    /// The pen that is the pointer, if the mouse is not.
    pub fn pen(&self) -> Option<Pen> {
        self.pen
    }

    /// Whether the mouse came to where it is by resting while what is under it moved or
    /// appeared (`Event::PointerRested`), rather than by moving there.
    pub fn rested(&self) -> bool {
        self.rested
    }

    fn place_mouse(&mut self, pos: Pos2, window: beui_types::WindowId) {
        self.pos = Some(pos);
        self.window = window;
        self.from_touch = false;
        self.rested = false;
        self.pen = None;
    }

    fn lift_finger(&mut self) {
        if self.from_touch {
            self.pos = None;
            self.from_touch = false;
        }
    }
}

#[cfg(test)]
mod tests;
