use std::time::Instant;

use be_lib_window_system::event::FileDrag;
use beui_types::HostTransform;
use beui_types::ScrollDelta;
use beui_types::input::enqueue;
use beui_types::{BackGesture, Event, PenPhase};
use beui_types::{Input, Key, KeyPress, Keystroke, Modifiers, PointerButton, TouchId, TouchPhase};
use beui_types::{Pos2, Vec2};
use beui_types::{WindowId, WindowReport};

use beui_core::software_keyboard::Route;

use be_lib_ui_types::input::scrolled;

/// The units an `Incoming` input is in. Logical input is converted by how much a simulated
/// screen's density scales the window's; physical with the frame's whole scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
    Physical,
    Logical,
    Points,
}

/// A place the host tells beside the input's own: where, in the points of what it is over, a
/// pointer is that pressed elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// In the units of the input, logical for a layer's.
    Window(WindowId, Pos2),
    /// In the points of the layer's host.
    Layer(u64, Pos2),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    Input {
        units: Units,
        window: WindowId,
        input: Input,
        /// What a pointer that pressed in `window` is over instead, by the places the host shows
        /// both at as it aims the input, which the app may have others of by the time it reads it.
        over: Option<Place>,
        /// When it happened, which becomes `PointerEvent::time` and drives fling velocity. Input
        /// without one happens at the frame clock's `now`, so tests step time by stepping
        /// frames.
        at: Option<Instant>,
    },
    Layer {
        layer: u64,
        input: Input,
        /// As `Input`'s.
        over: Option<Place>,
        /// When it happened, as `Input`'s.
        at: Option<Instant>,
    },
    /// Files dragged over `window` from outside the windows.
    FileDrag {
        window: WindowId,
        drag: FileDrag,
    },
    Window(WindowReport),
    Controller(be_lib_window_system::controller::Controller),
}

impl Incoming {
    pub fn new(units: Units, input: Input) -> Self {
        Self::Input {
            units,
            window: WindowId::MAIN,
            input,
            over: None,
            at: None,
        }
    }

    /// The same input, happened at `happened`, if known.
    pub fn at(mut self, happened: Option<Instant>) -> Self {
        if let Self::Input { at, .. } | Self::Layer { at, .. } = &mut self {
            *at = happened;
        }
        self
    }

    /// The same input, of a pointer that is over `place` while a press made here holds it.
    pub fn over(mut self, place: Option<Place>) -> Self {
        if let Self::Input { over, .. } | Self::Layer { over, .. } = &mut self {
            *over = place;
        }
        self
    }

    pub fn logical(input: Input) -> Self {
        Self::new(Units::Logical, input)
    }

    pub fn points(input: Input) -> Self {
        Self::new(Units::Points, input)
    }

    pub fn layer(layer: u64, input: Input) -> Self {
        Self::Layer {
            layer,
            input,
            over: None,
            at: None,
        }
    }

    /// Whether this is pointer input, which only means something in a window. Keys, text and
    /// modifiers change state every window shares.
    pub fn points_into_window(&self) -> bool {
        matches!(self, Self::Input { input, .. } if points_into_window(input))
    }

    pub fn in_window(mut self, id: WindowId) -> Self {
        if let Self::Input { window, .. } | Self::FileDrag { window, .. } = &mut self {
            *window = id;
        }
        self
    }
}

fn from_host(input: Input, to_host: HostTransform) -> Input {
    let at = |pos: Pos2| to_host.inverse_point(pos);
    match input {
        Input::PointerMoved(pos) => Input::PointerMoved(at(pos)),
        Input::PointerRested(pos) => Input::PointerRested(at(pos)),
        Input::PointerButton {
            pos,
            button,
            pressed,
        } => Input::PointerButton {
            pos: at(pos),
            button,
            pressed,
        },
        Input::PointerMotion(delta) => Input::PointerMotion(to_host.inverse_vec(delta)),
        Input::Touch {
            id,
            phase,
            pos,
            force,
        } => Input::Touch {
            id,
            phase,
            pos: at(pos),
            force,
        },
        Input::Pen { phase, pos, pen } => Input::Pen {
            phase,
            pos: at(pos),
            pen,
        },
        Input::Predicted(pos) => Input::Predicted(at(pos)),
        other => other,
    }
}

/// What a platform hands the app arrives as the runner's own `Incoming`.
impl From<be_lib_window_system::event::Event> for Incoming {
    fn from(event: be_lib_window_system::event::Event) -> Self {
        use be_lib_window_system::event::Event;
        match event {
            // In logical pixels by the scale it came at, which the frame then zooms.
            Event::Input {
                window,
                input,
                at,
                scale,
            } => Self::Input {
                units: Units::Logical,
                window,
                input: match scale {
                    1.0 => input,
                    scale => input.scaled(1.0 / scale),
                },
                over: None,
                at: Some(at),
            },
            Event::FileDrag { window, drag } => Self::FileDrag { window, drag },
            Event::Window(report) => Self::Window(report),
            Event::Controller(controller) => Self::Controller(controller),
        }
    }
}

impl From<WindowReport> for Incoming {
    fn from(report: WindowReport) -> Self {
        Self::Window(report)
    }
}

impl From<be_lib_window_system::controller::Controller> for Incoming {
    fn from(controller: be_lib_window_system::controller::Controller) -> Self {
        Self::Controller(controller)
    }
}

impl From<Input> for Incoming {
    fn from(input: Input) -> Self {
        Self::new(Units::Physical, input)
    }
}

pub(crate) struct Intake {
    pub(crate) incoming: Vec<Incoming>,
    pub(crate) reports: Vec<WindowReport>,
    pub(crate) every_sample: Vec<WindowId>,
    modifiers: Modifiers,
    pointer: Pos2,
    window: WindowId,
    /// The layer last heard of, and where it showed, as a pointer's press outlives its layer.
    last_layer: Option<(u64, WindowId, HostTransform)>,
    held: u8,
    left: bool,
    emulated_touch: bool,
    paste_pieces: Vec<u8>,
    /// Whether each window that said so has the system's focus.
    focus: std::collections::BTreeMap<WindowId, bool>,
}

impl Default for Intake {
    fn default() -> Self {
        Self {
            incoming: Vec::new(),
            reports: Vec::new(),
            every_sample: Vec::new(),
            modifiers: Modifiers::NONE,
            pointer: Pos2::ZERO,
            window: WindowId::MAIN,
            last_layer: None,
            held: 0,
            left: false,
            emulated_touch: false,
            paste_pieces: Vec::new(),
            focus: std::collections::BTreeMap::new(),
        }
    }
}

pub(crate) struct Drain<'a> {
    pub pixels_per_point: f32,
    pub native_pixels_per_point: f32,
    pub touch_emulation: bool,
    pub window_size: &'a dyn Fn(WindowId) -> Option<Vec2>,
    pub layer_target: &'a dyn Fn(u64) -> Option<(WindowId, HostTransform)>,
    /// Whether the program takes an input itself (`Program::input`), in its window's physical
    /// pixels at the scale it is handed with, with when the platform sampled it, if it said.
    pub take: &'a mut dyn FnMut(Taken<'_>) -> bool,
    /// Who hears an input in a window's points (`SoftwareKeyboard::route`).
    pub route: &'a dyn Fn(WindowId, &Input) -> Route,
}

/// What the intake offers the program to take itself (`Drain::take`).
pub(crate) enum Taken<'a> {
    /// An input in `window`, in physical pixels at the scale after it (physical pixels per
    /// point), with when it was sampled (`Program::input`).
    Input(WindowId, &'a Input, f32, Option<Instant>),
    /// Files dragged over a window from outside it (`Program::file_drag`).
    Files(WindowId, &'a FileDrag),
}

/// Offers the program `input`, in `window`'s points, as the window's physical pixels at their
/// scale: what a program that routes input itself takes is in the window contract's terms
/// (be_lib_window_system::event::Event::Input), whether the platform or a layer made it.
///
/// What lands on the on-screen keyboard is the keyboard's, which shows over the program.
fn take(drain: &mut Drain<'_>, window: WindowId, input: &Input, time: Option<Instant>) -> bool {
    let route = (drain.route)(window, input);
    let input = match (route, input) {
        (Route::Keyboard, _) => return false,
        (Route::Entered, Input::Pen { pos, pen, .. }) => Input::Pen {
            phase: PenPhase::Gone,
            pos: *pos,
            pen: *pen,
        },
        (Route::Entered, _) => Input::PointerLeft,
        (Route::Program | Route::Both, input) => input.clone(),
    };
    let scale = drain.pixels_per_point;
    let physical = match scale {
        1.0 => input,
        scale => input.scaled(scale),
    };
    (drain.take)(Taken::Input(window, &physical, scale, time)) && route == Route::Program
}

/// How much `units` are to a point of a window.
fn scale_of(drain: &Drain<'_>, units: Units) -> f32 {
    match units {
        Units::Physical => drain.pixels_per_point,
        Units::Logical => drain.pixels_per_point / drain.native_pixels_per_point,
        Units::Points => 1.0,
    }
}

/// The window `place` is in, and where in its points, with a window's in `units`.
fn placed(drain: &Drain<'_>, units: Units, place: Place) -> Option<(WindowId, Pos2)> {
    match place {
        Place::Window(window, pos) => {
            let scale = scale_of(drain, units);
            Some((window, Pos2::new(pos.x / scale, pos.y / scale)))
        }
        Place::Layer(layer, pos) => {
            let (window, to_host) = (drain.layer_target)(layer)?;
            Some((window, to_host.inverse_point(pos)))
        }
    }
}

impl Intake {
    pub(crate) fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// Whether the system took the focus from the program, whose windows it left all without: to
    /// another program, or to a prompt of the system's own.
    pub(crate) fn away(&self) -> bool {
        !self.focus.is_empty() && !self.focus.values().any(|focused| *focused)
    }

    pub(crate) fn drain(&mut self, drain: &mut Drain<'_>, events: &mut Vec<Event>) {
        if !drain.touch_emulation && std::mem::take(&mut self.emulated_touch) {
            events.push(self.touch(TouchPhase::Cancel));
        }
        let mut queue = Vec::new();
        for incoming in std::mem::take(&mut self.incoming) {
            match incoming {
                Incoming::FileDrag { window, drag } => queue.push(Queued {
                    entry: Entry::FileDrag { window, drag },
                    time: None,
                }),
                Incoming::Window(WindowReport::Focused { window, focused }) => {
                    self.focus.insert(window, focused);
                    queue.push(Queued {
                        entry: Entry::Focused { window, focused },
                        time: None,
                    });
                }
                Incoming::Window(report) => self.reports.push(report),
                Incoming::Controller(_) => {}
                Incoming::Layer {
                    layer,
                    input,
                    over,
                    at,
                } => {
                    let over = over.and_then(|over| placed(drain, Units::Logical, over));
                    // One pressed in a layer that has closed since goes on where that showed, or
                    // else in what it is over: its press is let go of in any case.
                    let shown = (drain.layer_target)(layer).or_else(|| {
                        let last = self.last_layer.filter(|(last, ..)| *last == layer);
                        last.filter(|_| points_into_window(&input))
                            .map(|(_, window, to_host)| (window, to_host))
                    });
                    let (window, input) = match (shown, over) {
                        (Some((window, to_host)), _) => {
                            self.last_layer = Some((layer, window, to_host));
                            (window, from_host(input, to_host))
                        }
                        (None, Some((window, pos))) if points_into_window(&input) => {
                            (window, input.moved_to(pos))
                        }
                        (None, _) => continue,
                    };
                    enqueue(
                        &mut queue,
                        Queued {
                            entry: Entry::Layer {
                                layer,
                                window,
                                input,
                                over,
                            },
                            time: at,
                        },
                        self.every_sample.contains(&window),
                    );
                }
                Incoming::Input {
                    units,
                    window,
                    input,
                    over,
                    at,
                } => {
                    let over = over.and_then(|over| placed(drain, units, over));
                    let queued = |input| Queued {
                        entry: Entry::Input {
                            units,
                            window,
                            input,
                            over,
                        },
                        time: at,
                    };
                    let every_sample = self.every_sample.contains(&window);
                    if let Input::Focus(focused) = input {
                        self.focus.insert(window, focused);
                    }
                    // A key held as its window loses the keyboard is let go of where nobody here
                    // hears it, so whoever takes the input hears that nothing is held.
                    if input == Input::Focus(false) {
                        let none = queued(Input::Modifiers(Modifiers::NONE));
                        enqueue(&mut queue, none, every_sample);
                    }
                    enqueue(&mut queue, queued(input), every_sample);
                }
            }
        }
        for Queued { entry, time } in queue {
            let before = events.len();
            match entry {
                Entry::FileDrag { window, drag } => {
                    if (drain.take)(Taken::Files(window, &drag)) {
                        continue;
                    }
                    events.push(match drag {
                        FileDrag::Hovered => Event::FileHovered,
                        FileDrag::Cancelled => Event::FileHoverCancelled,
                        FileDrag::Dropped(file) => Event::FileDropped(file),
                    });
                }
                Entry::Focused { window, focused } => {
                    events.push(Event::WindowFocused(window, focused));
                }
                Entry::Input {
                    units,
                    window,
                    input,
                    over,
                } => {
                    let scale = scale_of(drain, units);
                    // The intake's own conversion, so taken and kept input are in the same points.
                    let input = match scale {
                        1.0 => input,
                        scale => input.scaled(1.0 / scale),
                    };
                    if take(drain, window, &input, time) {
                        self.taken(&input, drain);
                        continue;
                    }
                    if window != self.window && points_into_window(&input) {
                        self.window = window;
                        events.push(Event::PointerWindow(window));
                    }
                    self.over(&input, over, events);
                    self.input(input, window, drain, events);
                }
                Entry::Layer {
                    window,
                    input,
                    over,
                    ..
                } => {
                    if take(drain, window, &input, time) {
                        self.taken(&input, drain);
                        continue;
                    }
                    if window != self.window && points_into_window(&input) {
                        self.window = window;
                        events.push(Event::PointerWindow(window));
                    }
                    self.over(&input, over, events);
                    self.input(input, window, drain, events);
                }
            }
            if let Some(at) = time
                && events.len() > before
            {
                events.push(Event::Time(at));
            }
        }
    }

    /// Keeps what the intake tracks across inputs (where the pointer is, the buttons held, the
    /// modifiers) as `input`, which the program took, says, so the input it leaves after it is
    /// read the same, though the document hears no events of it. The window the document last
    /// heard the pointer in stays as it was, so the next pointer input it hears from another
    /// window still comes with a `PointerWindow`.
    fn taken(&mut self, input: &Input, drain: &Drain<'_>) {
        let mut unheard = Vec::new();
        // A press the program took is no emulated finger the document must later see lifted.
        let mut take = |_: Taken<'_>| false;
        let drain = Drain {
            touch_emulation: false,
            take: &mut take,
            ..*drain
        };
        let drain = &drain;
        match input {
            Input::Modifiers(_)
            | Input::PointerMoved(_)
            | Input::PointerRested(_)
            | Input::PointerButton { .. }
            | Input::PointerLeft
            | Input::PointersCancelled => {
                self.input(input.clone(), self.window, drain, &mut unheard)
            }
            _ => {}
        }
    }

    /// Says what the pointer of `input` is over instead of its window.
    fn over(&mut self, input: &Input, over: Option<(WindowId, Pos2)>, events: &mut Vec<Event>) {
        if let Some((window, pos)) = over
            && points_into_window(input)
        {
            self.left = false;
            events.push(Event::PointerOver { window, pos });
        }
    }

    /// Turns `input`, in the points of `window`, which it came in, into the document's events.
    fn input(
        &mut self,
        input: Input,
        window: WindowId,
        drain: &Drain<'_>,
        events: &mut Vec<Event>,
    ) {
        match input {
            Input::Key(stroke) => self.key(stroke, events),
            Input::Scroll(scroll) => {
                let delta = scrolled(scroll, 1.0);
                let notches = match scroll {
                    ScrollDelta::Lines(lines) => Some(lines),
                    ScrollDelta::Pixels(_) | ScrollDelta::Pages(_) => None,
                };
                if delta != Vec2::ZERO {
                    events.push(Event::Scroll { delta, notches });
                }
            }
            Input::Modifiers(modifiers) => self.set_modifiers(modifiers, events),
            Input::PointerMoved(pos) | Input::PointerRested(pos) => {
                self.pointer = pos;
                self.back_inside(drain);
                if !drain.touch_emulation {
                    events.push(match input {
                        Input::PointerRested(_) => Event::PointerRested(self.pointer),
                        _ => Event::PointerMoved(self.pointer),
                    });
                } else if self.emulated_touch {
                    events.push(self.touch(TouchPhase::Move));
                }
            }
            Input::PointerButton {
                pos,
                button,
                pressed,
            } => {
                self.pointer = pos;
                let bit = button_bit(button);
                match pressed {
                    true => self.held |= bit,
                    false => self.held &= !bit,
                }
                let released_outside = !pressed && self.left && self.held == 0;
                if drain.touch_emulation {
                    if button == PointerButton::Primary && pressed != self.emulated_touch {
                        self.emulated_touch = pressed;
                        events.push(self.touch(match pressed {
                            true => TouchPhase::Start,
                            false => TouchPhase::End,
                        }));
                    }
                } else {
                    events.push(Event::PointerButton {
                        pos: self.pointer,
                        button,
                        pressed,
                        modifiers: self.modifiers,
                    });
                }
                if released_outside && !self.emulated_touch {
                    self.left = false;
                    events.push(Event::PointerGone);
                }
            }
            Input::PointerLeft => match self.emulated_touch || self.held != 0 {
                true => {
                    self.left = true;
                    events.push(Event::PointerOutside);
                }
                false => events.push(Event::PointerGone),
            },
            Input::PointerMotion(delta) => events.push(Event::PointerMotion(delta)),
            Input::Touch {
                id,
                phase,
                pos,
                force,
            } => events.push(Event::Touch {
                id,
                phase,
                pos,
                force,
            }),
            Input::Pen { phase, pos, pen } => events.push(Event::Pen { phase, pos, pen }),
            Input::Predicted(pos) => events.push(Event::Predicted(pos)),
            Input::PointersCancelled => {
                self.held = 0;
                self.left = false;
                if std::mem::take(&mut self.emulated_touch) {
                    events.push(self.touch(TouchPhase::Cancel));
                }
                events.push(Event::PointersCancelled);
            }
            Input::Focus(focused) => events.push(Event::Focus(focused)),
            Input::FocusVisible(visible) => events.push(Event::FocusVisible(visible)),
            Input::PointerUnlocked => events.push(Event::PointerUnlocked),
            Input::InterceptedKey {
                key,
                pressed,
                repeat,
            } => events.push(Event::InterceptedKey {
                window,
                press: KeyPress {
                    key,
                    pressed,
                    repeat,
                    modifiers: self.modifiers,
                },
            }),
            Input::InterceptedTap(key) => events.push(Event::InterceptedTap { window, key }),
            Input::Text(text) => events.push(Event::Text(text)),
            Input::PastePiece(piece) => self.paste_pieces.extend(piece.data),
            Input::Paste(mut pasted) => {
                if !self.paste_pieces.is_empty() {
                    let mut joined = std::mem::take(&mut self.paste_pieces);
                    joined.append(&mut pasted.data);
                    pasted.data = joined;
                }
                events.push(Event::Paste(pasted));
            }
            Input::Ime(ime) => events.push(Event::Ime(ime)),
            Input::ScrollStarted => events.push(Event::ScrollStarted),
            Input::ScrollEnded => events.push(Event::ScrollEnded),
            Input::Zoom(factor) => events.push(Event::Zoom(factor)),
            Input::Touchpad(gesture) => events.push(Event::Touchpad(gesture)),
            Input::FingerTap(fingers) => events.push(Event::FingerTap(fingers)),
            Input::Back(gesture) => events.push(Event::Back(gesture)),
        }
    }

    fn back_inside(&mut self, drain: &Drain<'_>) {
        if self.left
            && (drain.window_size)(self.window).is_some_and(|size| {
                let pos = self.pointer;
                pos.x >= 0.0 && pos.y >= 0.0 && pos.x < size.x && pos.y < size.y
            })
        {
            self.left = false;
        }
    }

    fn key(&mut self, stroke: Keystroke, events: &mut Vec<Event>) {
        let Keystroke {
            key,
            pressed,
            repeat,
            evdev,
            text,
        } = stroke;
        let modifiers = self.modifiers;
        let text = text.filter(|text| {
            pressed
                && !modifiers.command()
                && !text.is_empty()
                && !text.chars().any(char::is_control)
        });
        let Some(key) = key.or(evdev.map(|_| Key::Unidentified)) else {
            events.extend(text.map(Event::Text));
            return;
        };
        if repeat && key.is_modifier() {
            return;
        }
        events.push(Event::Key {
            press: KeyPress {
                key,
                pressed,
                repeat,
                modifiers,
            },
            evdev,
            text,
        });
    }

    fn set_modifiers(&mut self, modifiers: Modifiers, events: &mut Vec<Event>) {
        if modifiers != self.modifiers {
            self.modifiers = modifiers;
            events.push(Event::Modifiers(modifiers));
        }
    }

    fn touch(&self, phase: TouchPhase) -> Event {
        Event::Touch {
            id: TouchId {
                device: 0,
                finger: 0,
            },
            phase,
            pos: self.pointer,
            force: None,
        }
    }
}

struct Queued {
    entry: Entry,
    time: Option<Instant>,
}

enum Entry {
    Input {
        units: Units,
        window: WindowId,
        input: Input,
        over: Option<(WindowId, Pos2)>,
    },
    Layer {
        layer: u64,
        window: WindowId,
        input: Input,
        over: Option<(WindowId, Pos2)>,
    },
    FileDrag {
        window: WindowId,
        drag: FileDrag,
    },
    /// A window given the keyboard or left by it, which the keys around it are typed by.
    Focused {
        window: WindowId,
        focused: bool,
    },
}

impl beui_types::input::Queued for Queued {
    fn input(&self) -> Option<&Input> {
        match &self.entry {
            Entry::Input { input, .. } | Entry::Layer { input, .. } => Some(input),
            Entry::FileDrag { .. } | Entry::Focused { .. } => None,
        }
    }

    fn input_mut(&mut self) -> Option<&mut Input> {
        match &mut self.entry {
            Entry::Input { input, .. } | Entry::Layer { input, .. } => Some(input),
            Entry::FileDrag { .. } | Entry::Focused { .. } => None,
        }
    }

    fn joins(&self, later: &Self) -> bool {
        match (&self.entry, &later.entry) {
            (
                Entry::Input { units, window, .. },
                Entry::Input {
                    units: later_units,
                    window: later_window,
                    ..
                },
            ) => units == later_units && window == later_window,
            (Entry::Layer { layer, .. }, Entry::Layer { layer: later, .. }) => layer == later,
            _ => false,
        }
    }
}

/// Whether an input ends something the program may be in the middle of: a
/// press, a drag, a gesture, focus or a composition, short of acting on
/// what the person cannot see. While the window has no
/// surface its frames do not run; these wait for the next frame that does, and
/// everything else is dropped (`Runner::frame`).
pub(crate) fn ends_something(incoming: &Incoming) -> bool {
    match incoming {
        Incoming::Input { input, .. } | Incoming::Layer { input, .. } => input_ends(input),
        Incoming::FileDrag { drag, .. } => !matches!(drag, FileDrag::Hovered),
        Incoming::Window(_) => true,
        Incoming::Controller(_) => false,
    }
}

fn input_ends(input: &Input) -> bool {
    match input {
        Input::Focus(_)
        | Input::FocusVisible(_)
        | Input::Modifiers(_)
        | Input::Text(_)
        | Input::Paste(_)
        | Input::PastePiece(_)
        | Input::Ime(_)
        | Input::PointerLeft
        | Input::PointersCancelled
        | Input::PointerUnlocked
        | Input::ScrollEnded => true,
        Input::Key(keystroke) => !keystroke.pressed,
        Input::PointerButton { pressed, .. } => !pressed,
        Input::Touch { phase, .. } => matches!(phase, TouchPhase::End | TouchPhase::Cancel),
        Input::Pen { phase, .. } => matches!(phase, PenPhase::Up(_) | PenPhase::Gone),
        // A back gesture invoked while nothing was shown could act on a page the
        // person never saw it start over, so only a cancel waits.
        Input::Back(gesture) => matches!(gesture, BackGesture::Cancelled),
        _ => false,
    }
}

/// `ends_something` for input already read into events.
pub(crate) fn event_ends_something(event: &Event) -> bool {
    match event {
        Event::Focus(_)
        | Event::FocusVisible(_)
        | Event::WindowFocused(..)
        | Event::Modifiers(_)
        | Event::Text(_)
        | Event::Paste(_)
        | Event::Ime(_)
        | Event::PointerGone
        | Event::PointersCancelled
        | Event::PointerUnlocked
        | Event::PointerOutside
        | Event::ScrollEnded
        | Event::FileHoverCancelled
        | Event::FileDropped(_) => true,
        Event::Key { press, .. } => !press.pressed,
        Event::PointerButton { pressed, .. } => !pressed,
        Event::Touch { phase, .. } => matches!(phase, TouchPhase::End | TouchPhase::Cancel),
        Event::Pen { phase, .. } => matches!(phase, PenPhase::Up(_) | PenPhase::Gone),
        Event::Back(gesture) => matches!(gesture, BackGesture::Cancelled),
        _ => false,
    }
}

fn points_into_window(input: &Input) -> bool {
    matches!(
        input,
        Input::PointerMoved(_)
            | Input::PointerRested(_)
            | Input::PointerButton { .. }
            | Input::PointerLeft
            | Input::Touch { .. }
            | Input::FingerTap(_)
            | Input::Pen { .. }
            | Input::Predicted(_)
            | Input::Scroll(_)
            | Input::ScrollStarted
            | Input::ScrollEnded
            | Input::Zoom(_)
            | Input::Touchpad(_)
    )
}

fn button_bit(button: PointerButton) -> u8 {
    match button {
        PointerButton::Primary => 1,
        PointerButton::Secondary => 2,
        PointerButton::Middle => 4,
        PointerButton::Back => 8,
        PointerButton::Forward => 16,
        PointerButton::Other(_) => 32,
    }
}
