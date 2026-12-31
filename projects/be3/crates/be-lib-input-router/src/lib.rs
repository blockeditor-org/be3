//! The forwarding router (projects/be3/plans/host_as_platform_adapter.md, Input): the rules beui applies to
//! its forwarding catchers (projects/be3/guides/beui_keyboard.md, One input path), for surfaces rather than
//! nodes. Given a hit test, it routes a window's raw input to the surface each event is for, in
//! that surface's own coordinates: a press captures the pointer until every button lifts, hover
//! follows the surface under the pointer, wheel and pinch go to the outermost placer whose
//! surface grants it the gesture there, a press goes to the outermost placer that claims it
//! while the modifiers held are (`HitTest::claims`, the desktop's Super+drag), a surface hears
//! the modifiers held before a press, a release, a pen's touch or a wheel reaches it when they
//! are not what it last heard, and as they change while it holds a press, a finger landing for an outer claim takes the earlier fingers
//! with it, unless one of them drags on a surface that keeps it (`HitTest::keeps_finger`), when
//! it goes to no surface, keys go to the focus except the chords the compositor intercepts (a key's
//! release going where its press went), and the
//! pointer lock and a drag between surfaces follow the focus and the pointer.
//!
//! It knows nothing of how surfaces are found: the host hands it a 2D test over its layer list
//! (be-lib-layers), Space a ray test, and an app routing to children it places a test of its
//! own. beui-core's routing inside a document stays its own.

use std::cell::Cell;
use std::fmt::Debug;
use std::rc::Rc;

use be_lib_geometry::Pos2;
use be_lib_ui_types::input::{
    Input, Key, KeyChord, KeyPress, Keystroke, Modifiers, Pen, PenPhase, PointerButton,
    ScrollDelta, TouchId, TouchPhase,
};

pub use be_lib_ui_types::input::{TOUCH_DRAG_THRESHOLD, WHEEL_LATCH_SLOP};

/// What the router asks of the surfaces of one window, however they are found.
pub trait HitTest {
    type Target: Copy + Eq + Debug;

    /// The surface a pointer at `at`, in the window's points, lands on: the topmost that takes
    /// it there. A surface that captures presses (a scrim, a popup) and does not take this point
    /// hands it to its placer, which dismisses it, and nothing under it gets it.
    fn hit(&self, at: Pos2) -> Option<Self::Target>;

    /// `at` in `target`'s own coordinates, wherever `target` is (a captured pointer leaves it).
    /// `None` where `target` is gone.
    fn local(&self, target: Self::Target, at: Pos2) -> Option<Pos2>;

    /// The surface that placed `target`, whose camera takes gestures over it first.
    fn placer(&self, target: Self::Target) -> Option<Self::Target>;

    /// Whether `target` grants its placer wheel, pinch and pan-drag at `at`: its gesture area.
    fn grants_gestures(&self, target: Self::Target, at: Pos2) -> bool;

    /// Whether `target` claims a press of `button` at `at` while `held` are held, ahead of every surface it
    /// places (the desktop's Super+drag over a window's content): presses claims go outermost
    /// first, as gestures do.
    fn claims(
        &self,
        _target: Self::Target,
        _at: Pos2,
        _held: Modifiers,
        _button: PointerButton,
    ) -> bool {
        false
    }

    /// Whether a drag under way on `target` keeps its finger once another lands, which does nothing
    /// until it lifts rather than joining it in a gesture.
    fn keeps_finger(&self, _target: Self::Target) -> bool {
        false
    }

    /// Whether a press on `target` at `at` gives it the keyboard, which `focused` has now (popups
    /// and the on-screen keyboard never take it, and a tool bar leaves it with what it is of).
    fn takes_focus(&self, target: Self::Target, at: Pos2, focused: Option<Self::Target>) -> bool;

    /// Whether a press at `at` pans the camera there rather than pressing anything: it goes to
    /// no surface, even one the pointer holds. beui answers it for a middle press over a gesture
    /// area; the layer list's test will answer it from its layers' gesture areas
    /// (projects/be3/plans/host_as_platform_adapter.md, Input).
    fn pans(&self, _at: Pos2) -> bool {
        false
    }

    /// How many of `target`'s own units a point of the window is: its deltas (a wheel's or a
    /// touchpad's pixels, a locked pointer's motion) are scaled by it, as its positions are
    /// mapped into it (`local`), so a zoomed surface scrolls in its own pixels.
    fn scale(&self, _target: Self::Target) -> f32 {
        1.0
    }
}

/// `input` with its deltas in units `scale` times the window's points (`HitTest::scale`): a
/// wheel's or a touchpad's pixels and a locked pointer's motion. Positions are mapped apart.
fn scaled_deltas(mut input: Input, scale: f32) -> Input {
    match &mut input {
        Input::PointerMotion(by) | Input::Scroll(ScrollDelta::Pixels(by)) => *by *= scale,
        Input::Touchpad(gesture) => *gesture = gesture.scaled(scale),
        _ => {}
    }
    input
}

/// What the router delivers.
#[derive(Clone, Debug, PartialEq)]
pub enum Routed<T> {
    /// Input for `target`, with its positions in `target`'s own coordinates.
    Input { target: T, input: Input },
    /// A drag the host carries between surfaces (`Router::start_drag`, `Router::carry_in`).
    Drag { target: T, drag: Drag },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// The carry is over `target` at this point, in its coordinates.
    Over(Pos2),
    /// The carry left `target`, or ended elsewhere.
    Left,
    /// The carry was let go over `target` at this point: the host hands it what was carried.
    Dropped(Pos2),
}

/// Which pointer an event is of: each holds its own presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Mouse,
    Pen,
    Touch(TouchId),
    /// The keyboard carrying a dragged item, which no platform reports as a pointer.
    Keyboard,
    /// A pointer another program or window relays as points (a dock bar an app's grip
    /// carries), which no platform reports either.
    Relayed,
}

impl Pointer {
    /// Whether a press of this pointer holds the surface it began on for the pointer's other
    /// buttons, and keeps the surface from hearing it left while it is pressed: a mouse's and a
    /// pen's do; each finger is a pointer of its own.
    fn holds(self) -> bool {
        !matches!(self, Self::Touch(_))
    }

    /// Whether a surface it is pressed on keeps hearing it as over it.
    fn keeps_hover(self) -> bool {
        matches!(self, Self::Mouse | Self::Pen)
    }
}

/// Whether a gesture (a held scroll, a touchpad swipe or pinch) begins, goes on or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Began,
    Moved,
    Ended,
}

/// One button of one pointer held down, and the surface it was pressed for (`None`: the press
/// landed on no surface, so the pointer goes to none until it lifts).
#[derive(Clone, Copy, Debug)]
struct Press<T> {
    pointer: Pointer,
    button: PointerButton,
    target: Option<T>,
    /// Where it went down, and where its pointer is.
    began: Pos2,
    at: Pos2,
    /// Where on `target` a finger went down, until it moves `TOUCH_DRAG_THRESHOLD` in the window.
    landed: Option<Pos2>,
}

#[derive(Clone, Copy, Debug)]
struct Carry<T> {
    /// The pointer that carries, whose moves and release are the carry's.
    pointer: Pointer,
    /// Whether a press of the window's holds it, whose release drops it: not what came from outside
    /// the window.
    held: bool,
    /// The surface it was held in, until that went (`went`).
    from: Option<T>,
    over: Option<T>,
}

/// The state of one window's routing: who holds each pointer's presses, what is under the
/// pointer and what heard it, the focus, the lock, a latched gesture and a drag.
///
/// Its rules come in two layers. `route` takes a window's raw `Input` and routes all of it,
/// as the host routes between surfaces. The steps it is built from (`press`, `moved`, `release`,
/// `cancel`, `gesture`, `entered`, `hover`, `focus`) are public too, for a caller that turns
/// raw input into its own pointer events first and asks only who each is for: beui-core
/// routing to its forwarding catchers (projects/be3/guides/beui_keyboard.md, One input path).
#[derive(Debug)]
pub struct Router<T> {
    compositor: Option<T>,
    intercepted: Vec<KeyChord>,
    modifiers: Modifiers,
    pointer: Option<Pos2>,
    /// Where the mouse is, unless a pen or a finger came since.
    mouse: Option<Pos2>,
    /// The surface that heard the mouse over it last, and where in it (`rest`).
    rests: Option<(T, Pos2)>,
    under: Option<T>,
    entered: Vec<T>,
    /// Those of `entered` that the event routed last brought in (`unheard`).
    entering: Vec<T>,
    presses: Vec<Press<T>>,
    /// A held gesture's surface (`None`: no surface's), and where the pointer was when it began.
    gesture: Option<(Option<T>, Pos2)>,
    /// What ends that gesture where it is cancelled (`let_go`).
    gesture_end: Option<Input>,
    focused: Option<T>,
    locked: Option<T>,
    /// Each key held down, and the surface its press went to (`None`: none), which hears its
    /// release wherever the focus has gone since.
    keys: Vec<(Keystroke, Option<T>)>,
    carry: Option<Carry<T>>,
    /// The modifiers each surface last heard held, as beui's `Replay` keeps them for a program
    /// (`Heard`): one not listed heard none, and one listed with `None` forgot them as it lost
    /// the keyboard. A surface that takes the keyboard, or is pressed or scrolled, while it
    /// heard others than those held or forgot them hears the ones held first (`restate`),
    /// whether or not it has the keyboard: one that lost the keyboard with Ctrl held hears Ctrl
    /// let go before its next press, and a window that lost it with Super held hears Super again
    /// as a second Super+drag gives it back. Forgotten only with the surface.
    heard: Vec<(T, Option<Modifiers>)>,
    /// Whether the last key or press was a key: what is given the keyboard is told
    /// (`Input::FocusVisible`), as it saw nothing of what others heard.
    by_key: Rc<Cell<Option<bool>>>,
}

/// Whether `input` is a key pressed, or a press of a pointer; none for what is neither.
fn by_key(input: &Input) -> Option<bool> {
    match input {
        Input::Key(stroke) => {
            let key = stroke.key.filter(|key| !key.is_modifier());
            (stroke.pressed && key.is_some()).then_some(true)
        }
        Input::FocusVisible(visible) => Some(*visible),
        Input::PointerButton { pressed: true, .. }
        | Input::Touch {
            phase: TouchPhase::Start,
            ..
        }
        | Input::Pen {
            phase: PenPhase::Down(_),
            ..
        } => Some(false),
        _ => None,
    }
}

impl<T> Default for Router<T> {
    /// A router with no compositor of its own: intercepted chords and system gestures go
    /// nowhere, for a caller that handles them before routing (beui-core).
    fn default() -> Self {
        Self {
            compositor: None,
            intercepted: Vec::new(),
            modifiers: Modifiers::NONE,
            pointer: None,
            mouse: None,
            rests: None,
            under: None,
            entered: Vec::new(),
            entering: Vec::new(),
            presses: Vec::new(),
            gesture: None,
            gesture_end: None,
            focused: None,
            locked: None,
            keys: Vec::new(),
            carry: None,
            heard: Vec::new(),
            by_key: Rc::default(),
        }
    }
}

impl<T: Copy + Eq + Debug> Router<T> {
    /// A router whose intercepted chords and system gestures (back) go to `compositor`.
    pub fn new(compositor: T) -> Self {
        Self {
            compositor: Some(compositor),
            ..Self::default()
        }
    }

    /// The chords the compositor takes before the focus hears them
    /// (`WindowRequests::intercepted_keys`).
    pub fn intercept(&mut self, chords: Vec<KeyChord>) {
        self.intercepted = chords;
    }

    pub fn focused(&self) -> Option<T> {
        self.focused
    }

    /// The surface under the pointer, whose cursor shape the window shows.
    pub fn hovered(&self) -> Option<T> {
        self.under
    }

    /// The modifier keys held, as the window last said: what a drop of a carry does.
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// Whether something is carried between surfaces (`start_drag`), until it is dropped or
    /// put down.
    pub fn carrying(&self) -> bool {
        self.carry.is_some()
    }

    /// Puts down what is carried between surfaces, as Escape does: what carried it lets go of
    /// it (it is gone where it came from), and the surface it was over hears it left.
    pub fn put_down(&mut self) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        self.end_carry(&mut out);
        out
    }

    /// Whether `pointer` carries something between surfaces.
    fn carries(&self, pointer: Pointer) -> bool {
        self.carry.is_some_and(|carry| carry.pointer == pointer)
    }

    /// Where the pointer that carries something between surfaces was last, in the window.
    pub fn carried_at(&self) -> Option<Pos2> {
        let pointer = self.carry?.pointer;
        match pointer {
            Pointer::Touch(_) => self
                .presses
                .iter()
                .find(|press| press.pointer == pointer)
                .map(|press| press.at),
            _ => self.pointer,
        }
    }

    /// The surface the mouse's press is held for, until every button lifts.
    pub fn pressed(&self) -> Option<T> {
        self.held(Pointer::Mouse)
    }

    pub fn locked(&self) -> Option<T> {
        self.locked
    }

    /// The surface `pointer`'s presses are held for: the first of them that landed on one.
    pub fn held(&self, pointer: Pointer) -> Option<T> {
        self.presses
            .iter()
            .filter(|press| press.pointer == pointer)
            .find_map(|press| press.target)
    }

    /// Where `pointer`, which has a button down, last was.
    pub fn pressed_at(&self, pointer: Pointer) -> Option<Pos2> {
        let press = self.presses.iter().find(|press| press.pointer == pointer)?;
        Some(press.at)
    }

    /// Whether `pointer` has a button down, whether or not its press landed on a surface.
    pub fn pressing(&self, pointer: Pointer) -> bool {
        self.presses.iter().any(|press| press.pointer == pointer)
    }

    /// Whether any pointer has a button down or a finger on, whether or not it landed on a
    /// surface: its release has yet to come.
    pub fn holding(&self) -> bool {
        !self.presses.is_empty()
    }

    /// The surface a press of `pointer`'s `button` at `at` would be for now, as `press` would answer,
    /// changing nothing: the one a mouse or pen already holds, the outermost placer claiming it
    /// with the modifiers held, or the one under it; none where the camera pans (drive's `hit`).
    pub fn reaches<H: HitTest<Target = T>>(
        &self,
        test: &H,
        pointer: Pointer,
        button: PointerButton,
        at: Pos2,
    ) -> Option<T> {
        match test.pans(at) {
            true => None,
            false => self
                .held(pointer)
                .filter(|_| pointer.holds())
                .or_else(|| Some(claimed(test, test.hit(at)?, at, self.modifiers, button))),
        }
    }

    /// `pointer` presses `button` at `at`: the surface the press is for, held until the button
    /// lifts. A mouse or pen already holding a surface keeps it for its other buttons; a press
    /// that pans the camera under it (`HitTest::pans`) is no surface's, even one already held.
    pub fn press<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        pointer: Pointer,
        button: PointerButton,
        at: Pos2,
    ) -> Option<T> {
        let target = self.reaches(test, pointer, button, at);
        self.presses
            .retain(|press| !(press.pointer == pointer && press.button == button));
        self.presses.push(Press {
            pointer,
            button,
            target,
            began: at,
            at,
            landed: None,
        });
        target
    }

    /// `pointer` moved to `at`: the surface holding its press while it is pressed (none, if
    /// the press landed on none), else the one under it.
    pub fn moved<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        pointer: Pointer,
        at: Pos2,
    ) -> Option<T> {
        // A held gesture whose end never came lets go once the pointer moves past the slop: a
        // touchpad holds it nearly still while it scrolls, and a pointer that rests where it
        // was moves nothing.
        let moved_off = |(_, began): (Option<T>, Pos2)| began.distance(at) > WHEEL_LATCH_SLOP;
        if pointer.keeps_hover() && self.gesture.is_some_and(moved_off) {
            self.gesture = None;
        }
        for press in &mut self.presses {
            if press.pointer == pointer {
                press.at = at;
                if press.began.distance(at) >= TOUCH_DRAG_THRESHOLD {
                    press.landed = None;
                }
            }
        }
        match self.pressing(pointer) {
            true => self.held(pointer),
            false => test.hit(at),
        }
    }

    /// `pointer` lifts `button`: the surface the release is for, the one the pointer's other
    /// buttons still hold or else the one this button held. A button it never pressed goes to
    /// what the others hold.
    pub fn release(&mut self, pointer: Pointer, button: PointerButton) -> Option<T> {
        let held = |router: &Self| router.held(pointer).filter(|_| pointer.holds());
        let Some(index) = self
            .presses
            .iter()
            .position(|press| press.pointer == pointer && press.button == button)
        else {
            return held(self);
        };
        let press = self.presses.remove(index);
        held(self).or(press.target)
    }

    /// `pointer`'s presses end unreleased: the surface they were held for, which hears the
    /// cancel. A held gesture ends with them.
    pub fn cancel(&mut self, pointer: Pointer) -> Option<T> {
        self.gesture = None;
        let held = self.held(pointer);
        self.presses.retain(|press| press.pointer != pointer);
        held
    }

    /// A wheel, pinch or touchpad gesture at `at`: the surface it is for. One that begins held
    /// (a touchpad's scroll or swipe) stays with the surface it began on until it ends, the
    /// pointer moves or leaves, a press is cancelled, the window loses the keyboard or the
    /// surface goes (`end_gesture`, `forget`); any other goes to whichever takes it where it is
    /// (`claimant`).
    pub fn gesture<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        at: Pos2,
        phase: Phase,
    ) -> Option<T> {
        match phase {
            Phase::Began => {
                let target = claimant(test, at);
                self.gesture = Some((target, at));
                target
            }
            Phase::Moved => match self.gesture {
                Some((latched, _)) => latched,
                None => claimant(test, at),
            },
            Phase::Ended => match self.gesture.take() {
                Some((latched, _)) => latched,
                None => claimant(test, at),
            },
        }
    }

    /// The surface a held gesture is latched to (`None` inside: to no surface), if one is held.
    pub fn latched(&self) -> Option<Option<T>> {
        self.gesture.map(|(latched, _)| latched)
    }

    /// Ends a held gesture whose end will not come: the window lost the keyboard or the
    /// pointer, or the surface it is latched to went.
    pub fn end_gesture(&mut self) {
        self.gesture = None;
    }

    /// A pointer that shows hover was delivered to `target`: it hears `PointerLeft` once the
    /// pointer is neither over it nor pressed on it (`hover`).
    pub fn entered(&mut self, target: T) {
        if !self.entered.contains(&target) {
            self.entered.push(target);
            self.entering.push(target);
        }
    }

    /// The surface under the pointer is now `under`. The surfaces the pointer was delivered to
    /// that it is no longer over, and no mouse or pen press holds, which hear `PointerLeft`.
    pub fn hover(&mut self, under: Option<T>) -> Vec<T> {
        self.under = under;
        let presses = &self.presses;
        let mut left = Vec::new();
        self.entered.retain(|target| {
            let stays = under == Some(*target)
                || presses
                    .iter()
                    .any(|press| press.pointer.keeps_hover() && press.target == Some(*target));
            if !stays {
                left.push(*target);
            }
            stays
        });
        self.entering.retain(|target| !left.contains(target));
        left
    }

    /// Routes one event of the window's raw input.
    pub fn route<H: HitTest<Target = T>>(&mut self, test: &H, input: Input) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        self.entering.clear();
        self.by_key.set(by_key(&input).or(self.by_key.get()));
        match input {
            Input::Focus(focused) => {
                if !focused {
                    if let Some(had) = self.focused {
                        self.forget_heard(had);
                    }
                    self.unlock_into(&mut out);
                    self.end_gesture();
                    // Every surface lets go of the keys it held when the window loses the
                    // keyboard, so a release that comes after goes nowhere.
                    for (_, holder) in &mut self.keys {
                        *holder = None;
                    }
                }
                self.to_focus(Input::Focus(focused), &mut out);
            }
            Input::Modifiers(modifiers) => {
                self.modifiers = modifiers;
                self.to_focus(Input::Modifiers(modifiers), &mut out);
                if let Some(focused) = self.focused {
                    self.note_heard(focused, modifiers);
                }
                // A surface holding a press without the keyboard (a window under Super+drag)
                // hears the change at once too, as the drag it holds goes on: Super let go
                // mid-drag, or Shift pressed to constrain it, reaches it before the pointer
                // next moves or lifts.
                let holders: Vec<T> = self
                    .presses
                    .iter()
                    .filter_map(|press| press.target)
                    .filter(|target| Some(*target) != self.focused)
                    .collect();
                for target in holders {
                    self.restate(target, &mut out);
                }
            }
            // Escape puts a carry down where it was picked up, as a drag board's cancel does: the
            // surface it was over hears it left, the press that carried it ends nowhere, and the
            // key goes to nothing else.
            Input::Key(stroke)
                if self.carry.is_some()
                    && stroke.pressed
                    && !stroke.repeat
                    && stroke.key == Some(Key::Escape) =>
            {
                self.end_carry(&mut out);
                // Its release goes nowhere either.
                self.keys.retain(|(held, _)| held.key != stroke.key);
                self.keys.push((stroke, None));
            }
            Input::Key(stroke) => {
                let target = match (stroke.key, stroke.pressed) {
                    (Some(key), true) => {
                        let press = KeyPress {
                            key,
                            pressed: true,
                            repeat: stroke.repeat,
                            modifiers: self.modifiers,
                        };
                        let held = self.keys.iter().find(|(held, _)| held.key == stroke.key);
                        match (stroke.repeat, held) {
                            // A repeat goes where its press went, which keeps holding the key,
                            // wherever the focus has moved since.
                            (true, Some((_, holder))) => *holder,
                            _ => {
                                let target =
                                    match self.intercepted.iter().any(|chord| chord.matches(press))
                                    {
                                        true => self.compositor,
                                        false => self.focused,
                                    };
                                self.keys.retain(|(held, _)| held.key != stroke.key);
                                self.keys.push((stroke.clone(), target));
                                target
                            }
                        }
                    }
                    // A release goes where its press went, the compositor for a chord it took, so
                    // the release of a key that moved the focus (an Escape that closed a dialog,
                    // a Tab) never reaches the surface the focus went to. A release whose press
                    // the router never saw goes to the focus.
                    (Some(_), false) => match self
                        .keys
                        .iter()
                        .position(|(held, _)| held.key == stroke.key)
                    {
                        Some(index) => self.keys.remove(index).1,
                        None => self.focused,
                    },
                    (None, _) => self.focused,
                };
                if let Some(target) = target {
                    out.push(Routed::Input {
                        target,
                        input: Input::Key(stroke),
                    });
                }
            }
            Input::Text(_)
            | Input::Paste(_)
            | Input::PastePiece(_)
            | Input::Ime(_)
            | Input::FocusVisible(_) => {
                self.to_focus(input, &mut out);
            }
            Input::Back(_) | Input::InterceptedKey { .. } | Input::InterceptedTap(_) => {
                if let Some(target) = self.compositor {
                    out.push(Routed::Input { target, input });
                }
            }
            Input::PointerMoved(at) | Input::PointerRested(at) | Input::Predicted(at) => {
                self.pointer = Some(at);
                // One predicted may be a finger's or a pen's, and is no place the mouse is yet.
                let mouse = !matches!(input, Input::Predicted(_));
                if mouse {
                    self.mouse = Some(at);
                }
                if self.carries(Pointer::Mouse) {
                    self.carry_over(test, at, &mut out);
                    return out;
                }
                let under = test.hit(at);
                self.left_into(under, &mut out);
                let target = self.moved(test, Pointer::Mouse, at);
                if mouse {
                    self.rests = target
                        .filter(|_| target == under)
                        .and_then(|target| Some((target, test.local(target, at)?)));
                }
                if let Some(target) = target {
                    self.entered(target);
                    deliver(test, target, input, at, &mut out);
                }
            }
            Input::PointerMotion(_) | Input::PointerUnlocked => {
                let unlocked = matches!(input, Input::PointerUnlocked);
                if let Some(target) = self.locked {
                    let input = scaled_deltas(input, test.scale(target));
                    out.push(Routed::Input { target, input });
                }
                if unlocked {
                    self.locked = None;
                }
            }
            Input::PointerLeft => {
                self.pointer = None;
                self.mouse = None;
                self.rests = None;
                self.end_gesture();
                if self.carries(Pointer::Mouse)
                    && let Some(over) = self.carry.as_mut().and_then(|carry| carry.over.take())
                {
                    out.push(Routed::Drag {
                        target: over,
                        drag: Drag::Left,
                    });
                }
                self.left_into(None, &mut out);
            }
            Input::PointerButton {
                pos,
                button,
                pressed,
            } => {
                self.pointer = Some(pos);
                self.mouse = Some(pos);
                self.button(test, pos, button, pressed, input, &mut out);
            }
            Input::PointersCancelled => {
                self.end_gesture();
                let mut told = Vec::new();
                let mut pointers: Vec<Pointer> =
                    self.presses.iter().map(|press| press.pointer).collect();
                // The mouse's press, then the pen's, then the fingers', each told once.
                pointers.sort_by_key(|pointer| match pointer {
                    Pointer::Mouse => 0,
                    Pointer::Pen => 1,
                    Pointer::Keyboard | Pointer::Relayed => 2,
                    Pointer::Touch(_) => 3,
                });
                pointers.dedup();
                for pointer in pointers {
                    if let Some(target) = self.cancel(pointer)
                        && !told.contains(&target)
                    {
                        told.push(target);
                        out.push(Routed::Input {
                            target,
                            input: Input::PointersCancelled,
                        });
                    }
                }
                self.end_carry(&mut out);
            }
            Input::ScrollStarted | Input::ScrollEnded | Input::Scroll(_) | Input::Zoom(_) => {
                let phase = match input {
                    Input::ScrollStarted => Phase::Began,
                    Input::ScrollEnded => Phase::Ended,
                    _ => Phase::Moved,
                };
                if phase == Phase::Began {
                    self.gesture_end = Some(Input::ScrollEnded);
                }
                let target = match self.pointer {
                    Some(at) => self.gesture(test, at, phase),
                    None => match phase {
                        Phase::Began => None,
                        Phase::Moved => self.latched().flatten(),
                        Phase::Ended => self.gesture.take().and_then(|(latched, _)| latched),
                    },
                };
                if let Some(target) = target {
                    self.restate(target, &mut out);
                    let input = scaled_deltas(input, test.scale(target));
                    out.push(Routed::Input { target, input });
                }
            }
            Input::Touchpad(gesture) => {
                let phase = match gesture.cancelled() {
                    Some(end) => {
                        self.gesture_end = Some(Input::Touchpad(end));
                        Phase::Began
                    }
                    None if gesture.ends() => Phase::Ended,
                    None => Phase::Moved,
                };
                let target = self.pointer.and_then(|at| self.gesture(test, at, phase));
                if let Some(target) = target {
                    out.push(Routed::Input {
                        target,
                        input: scaled_deltas(Input::Touchpad(gesture), test.scale(target)),
                    });
                }
            }
            Input::Touch {
                id,
                phase,
                pos,
                force,
            } => {
                self.mouse = None;
                self.touch(test, id, phase, pos, force, &mut out);
            }
            // Told past the router, to the editor whose camera has the fingers.
            Input::FingerTap(_) => {}
            Input::Pen { phase, pos, pen } => {
                self.pointer = Some(pos);
                self.mouse = None;
                if self.carries(Pointer::Pen) {
                    match phase {
                        PenPhase::Up(button) => {
                            self.release(Pointer::Pen, button);
                            if !self.pressing(Pointer::Pen) {
                                self.drop_carry(test, pos, &mut out);
                            }
                        }
                        PenPhase::Gone => {
                            self.cancel(Pointer::Pen);
                            self.end_carry(&mut out);
                        }
                        PenPhase::Move => self.carry_over(test, pos, &mut out),
                        PenPhase::Down(_) => {}
                    }
                    return out;
                }
                let target = match phase {
                    PenPhase::Down(button) => {
                        let target = self.press(test, Pointer::Pen, button, pos);
                        if let Some(target) = target {
                            self.press_focus(test, target, pos, &mut out);
                        }
                        target
                    }
                    PenPhase::Up(button) => {
                        self.release(Pointer::Pen, button).or_else(|| test.hit(pos))
                    }
                    PenPhase::Gone => self.cancel(Pointer::Pen).or_else(|| test.hit(pos)),
                    PenPhase::Move => self.moved(test, Pointer::Pen, pos),
                };
                if let Some(target) = target {
                    if matches!(phase, PenPhase::Down(_) | PenPhase::Up(_)) {
                        self.restate(target, &mut out);
                    }
                    deliver(test, target, Input::Pen { phase, pos, pen }, pos, &mut out);
                }
            }
        }
        out
    }

    /// The surfaces changed under a mouse that may rest: the one under it now hears where it is
    /// (`PointerRested`), if it came there or moved under it, and those it is no longer over that
    /// it left. A surface in `shut` hears no mouse, as if none were there. Nothing while a button
    /// is held, which holds its surface, or the pointer is locked; what is carried is over what is
    /// under it now.
    pub fn rest<H: HitTest<Target = T>>(&mut self, test: &H, shut: &[T]) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        let Some(at) = self.mouse else {
            return out;
        };
        let under = test.hit(at);
        if let Some(carry) = self.carry.filter(|carry| carry.pointer == Pointer::Mouse) {
            if carry.over != under {
                self.carry_over(test, at, &mut out);
            }
            return out;
        }
        let under = under.filter(|target| !shut.contains(target));
        if self.pressing(Pointer::Mouse) || self.locked.is_some() {
            return out;
        }
        self.left_into(under, &mut out);
        let rests = under.and_then(|target| Some((target, test.local(target, at)?)));
        if self.rests != rests
            && let Some((target, local)) = rests
        {
            self.entered(target);
            out.push(Routed::Input {
                target,
                input: Input::PointerRested(local),
            });
        }
        self.rests = rests;
        out
    }

    /// `target` did not hear the event routed last (`rest`'s `shut`): if that brought the mouse
    /// into it, no mouse came. One that heard the mouse before still hears that it left.
    pub fn unheard(&mut self, target: T) {
        if self.entering.contains(&target) {
            self.entered.retain(|entered| *entered != target);
        }
        if self.rests.is_some_and(|(rested, _)| rested == target) {
            self.rests = None;
        }
    }

    /// Moves the keyboard to `target` (Tab leaving an app's last field, the palette closing),
    /// telling the surface that had it and the one that gets it.
    pub fn focus(&mut self, target: Option<T>) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        let had = self.focused;
        self.move_focus(target, &mut out);
        if let (Some(target), Some(visible)) = (target.filter(|_| target != had), self.by_key.get())
        {
            out.push(Routed::Input {
                target,
                input: Input::FocusVisible(visible),
            });
        }
        out
    }

    /// Whether the last key or press was a key, for the routers of other windows to share.
    pub fn share_by_key(&mut self, by_key: &Rc<Cell<Option<bool>>>) {
        self.by_key = Rc::clone(by_key);
    }

    /// Grants `target` the pointer lock, which only the focused surface may hold. Whether it was
    /// granted.
    pub fn lock(&mut self, target: T) -> bool {
        let granted = self.focused == Some(target);
        if granted {
            self.locked = Some(target);
        }
        granted
    }

    /// Releases the pointer lock, telling the surface that held it.
    pub fn unlock(&mut self) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        self.unlock_into(&mut out);
        out
    }

    /// `from`, holding a primary press, hands it to `to`, its placer or one that placer is in:
    /// every press ends cancelled in `from`, and the primary ones go on in `to` from where they
    /// went down, fingers and the pen too.
    pub fn hand_over<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        from: T,
        to: T,
    ) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        let handed =
            |press: &Press<T>| press.target == Some(from) && press.button == PointerButton::Primary;
        if !self.presses.iter().any(handed) {
            return out;
        }
        out.push(Routed::Input {
            target: from,
            input: Input::PointersCancelled,
        });
        for press in &mut self.presses {
            if !handed(press) {
                continue;
            }
            press.target = Some(to);
            press.landed = None;
            let (began, at) = (press.began, press.at);
            let (down, moved) = match press.pointer {
                Pointer::Mouse => (
                    Input::PointerButton {
                        pos: began,
                        button: press.button,
                        pressed: true,
                    },
                    Input::PointerMoved(at),
                ),
                Pointer::Touch(id) => {
                    let touch = |phase, pos| Input::Touch {
                        id,
                        phase,
                        pos,
                        force: None,
                    };
                    (touch(TouchPhase::Start, began), touch(TouchPhase::Move, at))
                }
                Pointer::Pen => {
                    let pen = Pen::default();
                    (
                        Input::Pen {
                            phase: PenPhase::Down(press.button),
                            pos: began,
                            pen,
                        },
                        Input::Pen {
                            phase: PenPhase::Move,
                            pos: at,
                            pen,
                        },
                    )
                }
                Pointer::Keyboard | Pointer::Relayed => continue,
            };
            deliver(test, to, down, began, &mut out);
            if at != began {
                deliver(test, to, moved, at, &mut out);
            }
        }
        out
    }

    /// The presses `from` holds go to `to` from now on: a child its placer promoted during the
    /// press, which hears it replayed from where it went down (projects/be3/guides/apps/children.md, Modes).
    /// `from` hears them cancelled.
    pub fn hand_down(&mut self, from: T, to: T) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        if from == to || !self.presses.iter().any(|press| press.target == Some(from)) {
            return out;
        }
        out.push(Routed::Input {
            target: from,
            input: Input::PointersCancelled,
        });
        for press in &mut self.presses {
            if press.target == Some(from) {
                press.target = Some(to);
                press.landed = None;
            }
        }
        out
    }

    /// `pointer`, which holds a press, starts carrying something between surfaces: its press
    /// ends cancelled where it is held, and until it lifts the surface under it hears the carry over it, and the
    /// one under the release hears the drop. A finger that carries leaves the others to their
    /// gesture. Nothing where no surface holds its press, or something is carried already.
    pub fn start_drag<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        pointer: Pointer,
    ) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        let Some(from) = self.held(pointer).filter(|_| self.carry.is_none()) else {
            return out;
        };
        match pointer {
            Pointer::Touch(id) => {
                let press = self.presses.iter().find(|press| press.pointer == pointer);
                let at = press.map_or(Pos2::ZERO, |press| press.at);
                let cancel = Input::Touch {
                    id,
                    phase: TouchPhase::Cancel,
                    pos: at,
                    force: None,
                };
                deliver(test, from, cancel, at, &mut out);
            }
            _ => out.push(Routed::Input {
                target: from,
                input: Input::PointersCancelled,
            }),
        }
        for press in &mut self.presses {
            if press.pointer == pointer {
                press.target = None;
            }
        }
        self.carry = Some(Carry {
            pointer,
            held: true,
            from: Some(from),
            over: None,
        });
        out.extend(self.hear_carry(test));
        out
    }

    /// The surface under what is carried hears it over it, once more where nothing moved: it may
    /// take it only now.
    pub fn hear_carry<H: HitTest<Target = T>>(&mut self, test: &H) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        if let Some(at) = self.carried_at() {
            self.carry_over(test, at, &mut out);
        }
        out
    }

    /// Something is carried over the window from outside it, where the mouse is: until it is
    /// let go of (`drop_carried`) or put down, the surface under the mouse hears it over it and
    /// no surface the mouse. Nothing while something is carried already.
    pub fn carry_in<H: HitTest<Target = T>>(&mut self, test: &H) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        if self.carry.is_none() {
            self.carry = Some(Carry {
                pointer: Pointer::Mouse,
                held: false,
                from: None,
                over: None,
            });
            out.extend(self.hear_carry(test));
        }
        out
    }

    /// What is carried is let go of where its pointer is: the surface there hears the drop.
    pub fn drop_carried<H: HitTest<Target = T>>(&mut self, test: &H) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        match self.carried_at() {
            Some(at) => self.drop_carry(test, at, &mut out),
            None => self.end_carry(&mut out),
        }
        out
    }

    /// Something opened over the surfaces `keeps` refuses: what they hold ends, a key as though
    /// it was let go, a gesture as though it was over and a press or a carry cancelled, and until
    /// it lifts it reaches no surface.
    pub fn let_go(&mut self, keeps: impl Fn(T) -> bool) -> Vec<Routed<T>> {
        let mut out = Vec::new();
        let covered = |target: &T| !keeps(*target);
        for (stroke, holder) in &mut self.keys {
            if holder.as_ref().is_some_and(covered)
                && let Some(target) = holder.take()
            {
                out.push(Routed::Input {
                    target,
                    input: Input::Key(Keystroke {
                        pressed: false,
                        repeat: false,
                        text: None,
                        ..stroke.clone()
                    }),
                });
            }
        }
        if self
            .carry
            .is_some_and(|carry| carry.from.as_ref().is_some_and(covered))
        {
            self.end_carry(&mut out);
        }
        let mut told = Vec::new();
        for press in &mut self.presses {
            if press.target.as_ref().is_some_and(covered)
                && let Some(target) = press.target.take()
                && !told.contains(&target)
            {
                told.push(target);
                out.push(Routed::Input {
                    target,
                    input: Input::PointersCancelled,
                });
            }
        }
        if let Some((latched, _)) = &mut self.gesture
            && latched.as_ref().is_some_and(covered)
            && let (Some(target), Some(input)) = (latched.take(), self.gesture_end.take())
        {
            out.push(Routed::Input { target, input });
        }
        out
    }

    /// A surface went while its window stays: as `forget`, but each press it held still holds
    /// its pointer, for no surface, until it lifts, so the release goes nowhere rather than to
    /// whatever lies under it, which never heard the press (a dialog or toast that closed on a
    /// press). What was lifted from it is carried on, as nothing of that was the surface's any more.
    pub fn went(&mut self, target: T) {
        if let Some(carry) = &mut self.carry {
            carry.from = carry.from.filter(|from| *from != target);
        }
        for press in &mut self.presses {
            if press.target == Some(target) {
                press.target = None;
            }
        }
        self.forget(target);
    }

    /// Forgets a surface that went: it holds nothing any more, and nothing is sent to it. The
    /// pointers it held are free again.
    pub fn forget(&mut self, target: T) {
        let gone = |held: &mut Option<T>| {
            if *held == Some(target) {
                *held = None;
            }
        };
        self.entered.retain(|entered| *entered != target);
        if self.rests.is_some_and(|(rested, _)| rested == target) {
            self.rests = None;
        }
        gone(&mut self.under);
        gone(&mut self.focused);
        gone(&mut self.locked);
        if self.latched() == Some(Some(target)) {
            self.end_gesture();
        }
        self.heard.retain(|(held, _)| *held != target);
        self.presses.retain(|press| press.target != Some(target));
        for (_, holder) in &mut self.keys {
            if *holder == Some(target) {
                *holder = None;
            }
        }
        if let Some(carry) = &mut self.carry {
            if carry.from == Some(target) {
                let pointer = carry.pointer;
                self.carry = None;
                self.presses.retain(|press| press.pointer != pointer);
            } else if carry.over == Some(target) {
                carry.over = None;
            }
        }
    }

    fn button<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        at: Pos2,
        button: PointerButton,
        pressed: bool,
        input: Input,
        out: &mut Vec<Routed<T>>,
    ) {
        if pressed {
            if self.carries(Pointer::Mouse) {
                self.presses
                    .retain(|press| !(press.pointer == Pointer::Mouse && press.button == button));
                self.presses.push(Press {
                    pointer: Pointer::Mouse,
                    button,
                    target: None,
                    began: at,
                    at,
                    landed: None,
                });
                return;
            }
            let fresh = !self.pressing(Pointer::Mouse);
            if fresh {
                self.left_into(test.hit(at), out);
            }
            let target = self.press(test, Pointer::Mouse, button, at);
            if let Some(target) = target {
                if fresh {
                    self.press_focus(test, target, at, out);
                }
                self.entered(target);
                self.restate(target, out);
                deliver(test, target, input, at, out);
            }
            return;
        }
        if self.carries(Pointer::Mouse) {
            self.release(Pointer::Mouse, button);
            let held = self.carry.is_some_and(|carry| carry.held);
            if held && !self.pressing(Pointer::Mouse) {
                self.drop_carry(test, at, out);
                self.left_into(test.hit(at), out);
            }
            return;
        }
        let pressing = self.pressing(Pointer::Mouse);
        let target = match pressing {
            true => self.release(Pointer::Mouse, button),
            false => test.hit(at),
        };
        if let Some(target) = target {
            self.restate(target, out);
            deliver(test, target, input, at, out);
        }
        if !self.pressing(Pointer::Mouse) {
            self.left_into(test.hit(at), out);
        }
    }

    fn touch<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        id: TouchId,
        phase: TouchPhase,
        at: Pos2,
        force: Option<f32>,
        out: &mut Vec<Routed<T>>,
    ) {
        let input = Input::Touch {
            id,
            phase,
            pos: at,
            force,
        };
        let finger = Pointer::Touch(id);
        if self.carries(finger) {
            self.moved(test, finger, at);
            match phase {
                TouchPhase::Start => {}
                TouchPhase::Move => self.carry_over(test, at, out),
                TouchPhase::End => {
                    self.cancel(finger);
                    self.drop_carry(test, at, out);
                }
                TouchPhase::Cancel => {
                    self.cancel(finger);
                    self.end_carry(out);
                }
            }
            return;
        }
        // The fingers of a gesture: one that carries something is on its own, and one that landed
        // beside a drag that kept its finger is of none until it lifts.
        let carrying = self.carry.map(|carry| carry.pointer);
        let gestures = |press: &Press<T>| {
            matches!(press.pointer, Pointer::Touch(_))
                && Some(press.pointer) != carrying
                && press.target.is_some()
        };
        let fingers = |router: &Self| -> Vec<Press<T>> {
            router
                .presses
                .iter()
                .copied()
                .filter(|press| gestures(press))
                .collect()
        };
        match phase {
            TouchPhase::Start => {
                let Some(landed) = test.hit(at) else {
                    return;
                };
                let earlier = fingers(self);
                let drags = |press: &Press<T>| {
                    press.landed.is_none()
                        && press.target.is_some_and(|target| test.keeps_finger(target))
                };
                self.presses.retain(|press| press.pointer != finger);
                if earlier.iter().any(drags) {
                    self.presses.push(Press {
                        pointer: finger,
                        button: PointerButton::Primary,
                        target: None,
                        began: at,
                        at,
                        landed: None,
                    });
                    return;
                }
                let target = match earlier.first() {
                    None => landed,
                    // A finger landing while others are held joins them in one gesture: it goes
                    // to the innermost surface placing all of them, or further out where that
                    // surface grants its placer the gesture here.
                    Some(_) => {
                        let mut shared = landed;
                        for press in &earlier {
                            if let Some(held) = press.target {
                                shared = common(test, shared, held).unwrap_or(shared);
                            }
                        }
                        raised(test, shared, at)
                    }
                };
                for press in earlier.iter().filter(|press| press.target != Some(target)) {
                    if let (Pointer::Touch(id), Some(held)) = (press.pointer, press.target) {
                        let cancel = Input::Touch {
                            id,
                            phase: TouchPhase::Cancel,
                            pos: press.at,
                            force: None,
                        };
                        deliver(test, held, cancel, press.at, out);
                    }
                }
                for press in self.presses.iter_mut().filter(|press| gestures(press)) {
                    if let Pointer::Touch(id) = press.pointer
                        && press.target != Some(target)
                    {
                        press.target = Some(target);
                        press.landed = press.landed.and_then(|_| test.local(target, press.began));
                        let start = Input::Touch {
                            id,
                            phase: TouchPhase::Start,
                            pos: press.at,
                            force: None,
                        };
                        deliver(test, target, start, press.at, out);
                    }
                }
                if earlier.is_empty() {
                    self.press_focus(test, target, at, out);
                }
                self.presses.push(Press {
                    pointer: finger,
                    button: PointerButton::Primary,
                    target: Some(target),
                    began: at,
                    at,
                    landed: test.local(target, at),
                });
                deliver(test, target, input, at, out);
            }
            TouchPhase::Move => {
                if self.pressing(finger)
                    && let Some(target) = self.moved(test, finger, at)
                {
                    self.deliver_finger(test, target, input, finger, at, out);
                }
            }
            TouchPhase::End | TouchPhase::Cancel => {
                if self.pressing(finger) {
                    if let Some(target) = self.moved(test, finger, at) {
                        self.deliver_finger(test, target, input, finger, at, out);
                    }
                    self.cancel(finger);
                }
            }
        }
    }

    /// `deliver`, for a finger that holds `target`. Until it moves in the window it stays where it
    /// went down on `target`, however `target` moves under it (a page still sliding in), so a tap
    /// is one there too.
    fn deliver_finger<H: HitTest<Target = T>>(
        &self,
        test: &H,
        target: T,
        input: Input,
        finger: Pointer,
        at: Pos2,
        out: &mut Vec<Routed<T>>,
    ) {
        let press = self.presses.iter().find(|press| press.pointer == finger);
        let still = press.and_then(|press| {
            let moved = test.local(target, at)? - test.local(target, press.began)?;
            Some(press.landed? + moved)
        });
        match still {
            Some(local) => out.push(Routed::Input {
                target,
                input: placed(input, local),
            }),
            None => deliver(test, target, input, at, out),
        }
    }

    /// Tells the surfaces the pointer left, now that `under` is under it.
    fn left_into(&mut self, under: Option<T>, out: &mut Vec<Routed<T>>) {
        for target in self.hover(under) {
            out.push(Routed::Input {
                target,
                input: Input::PointerLeft,
            });
        }
    }

    fn press_focus<H: HitTest<Target = T>>(
        &mut self,
        test: &H,
        target: T,
        at: Pos2,
        out: &mut Vec<Routed<T>>,
    ) {
        if test.takes_focus(target, at, self.focused) {
            self.move_focus(Some(target), out);
        }
    }

    fn move_focus(&mut self, target: Option<T>, out: &mut Vec<Routed<T>>) {
        if self.focused == target {
            return;
        }
        if self.locked.is_some() && self.locked != target {
            self.unlock_into(out);
        }
        if let Some(had) = std::mem::replace(&mut self.focused, target) {
            out.push(Routed::Input {
                target: had,
                input: Input::Focus(false),
            });
            self.forget_heard(had);
        }
        if let Some(target) = target {
            out.push(Routed::Input {
                target,
                input: Input::Focus(true),
            });
            // It hears the modifiers held as it takes the keyboard, as beui's `Replay` tells a
            // view gaining it.
            self.restate(target, out);
        }
    }

    fn unlock_into(&mut self, out: &mut Vec<Routed<T>>) {
        if let Some(target) = self.locked.take() {
            out.push(Routed::Input {
                target,
                input: Input::PointerUnlocked,
            });
        }
    }

    /// Notes that `target` heard `modifiers` held.
    fn note_heard(&mut self, target: T, modifiers: Modifiers) {
        self.heard.retain(|(held, _)| *held != target);
        if modifiers.any() {
            self.heard.push((target, Some(modifiers)));
        }
    }

    /// Notes that `target` lost the keyboard, and with it what it heard held, as a program does
    /// (beui's `Heard::forget`).
    fn forget_heard(&mut self, target: T) {
        self.heard.retain(|(held, _)| *held != target);
        self.heard.push((target, None));
    }

    /// Tells `target` the modifiers held now unless they are what it last heard, before a
    /// press, a release, a pen's touch or a wheel reaches it: a surface without the keyboard (a
    /// popup, the on-screen keyboard, a window claiming Super+drag) hears them as be-host's
    /// `Replay` tells a view. One that forgot what it heard hears them whatever they are.
    fn restate(&mut self, target: T, out: &mut Vec<Routed<T>>) {
        let heard = self
            .heard
            .iter()
            .find(|(held, _)| *held == target)
            .map_or(Some(Modifiers::NONE), |(_, heard)| *heard);
        if heard != Some(self.modifiers) {
            out.push(Routed::Input {
                target,
                input: Input::Modifiers(self.modifiers),
            });
        }
        self.note_heard(target, self.modifiers);
    }

    fn to_focus(&self, input: Input, out: &mut Vec<Routed<T>>) {
        if let Some(target) = self.focused {
            out.push(Routed::Input { target, input });
        }
    }

    fn carry_over<H: HitTest<Target = T>>(&mut self, test: &H, at: Pos2, out: &mut Vec<Routed<T>>) {
        let Some(carry) = &mut self.carry else {
            return;
        };
        let under = test.hit(at);
        if carry.over != under
            && let Some(left) = std::mem::replace(&mut carry.over, under)
        {
            out.push(Routed::Drag {
                target: left,
                drag: Drag::Left,
            });
        }
        if let Some(target) = under
            && let Some(local) = test.local(target, at)
        {
            out.push(Routed::Drag {
                target,
                drag: Drag::Over(local),
            });
        }
    }

    /// The pointer that carries something let go at `at`: the surface there hears the drop, and
    /// another it was over last that it left.
    fn drop_carry<H: HitTest<Target = T>>(&mut self, test: &H, at: Pos2, out: &mut Vec<Routed<T>>) {
        let Some(carry) = self.carry.take() else {
            return;
        };
        let under = test.hit(at);
        if let Some(over) = carry.over.filter(|over| Some(*over) != under) {
            out.push(Routed::Drag {
                target: over,
                drag: Drag::Left,
            });
        }
        if let Some(target) = under
            && let Some(local) = test.local(target, at)
        {
            out.push(Routed::Drag {
                target,
                drag: Drag::Dropped(local),
            });
        }
    }

    fn end_carry(&mut self, out: &mut Vec<Routed<T>>) {
        if let Some(Carry {
            over: Some(over), ..
        }) = self.carry.take()
        {
            out.push(Routed::Drag {
                target: over,
                drag: Drag::Left,
            });
        }
    }
}

/// Delivers `input` to `target` with its position (`at`, in the window) in `target`'s own
/// coordinates; nothing where `target` is gone.
fn deliver<H: HitTest>(
    test: &H,
    target: H::Target,
    input: Input,
    at: Pos2,
    out: &mut Vec<Routed<H::Target>>,
) {
    let Some(local) = test.local(target, at) else {
        return;
    };
    out.push(Routed::Input {
        target,
        input: placed(input, local),
    });
}

/// `input` with its position moved to `at`.
fn placed(mut input: Input, at: Pos2) -> Input {
    match &mut input {
        Input::PointerMoved(pos)
        | Input::PointerRested(pos)
        | Input::Predicted(pos)
        | Input::PointerButton { pos, .. }
        | Input::Touch { pos, .. }
        | Input::Pen { pos, .. } => *pos = at,
        _ => {}
    }
    input
}

/// Who takes a wheel, pinch or pan-drag at `at`: the surface under it, or its outermost placer
/// that the surfaces between grant the gesture there.
fn claimant<H: HitTest>(test: &H, at: Pos2) -> Option<H::Target> {
    Some(raised(test, test.hit(at)?, at))
}

/// `target`, or the outermost of its placers whose direct child in the chain grants it the
/// gesture at `at` (its gesture area): gesture claims go outermost first
/// (projects/be3/guides/pan_and_zoom.md, Gestures), so that placer wins whether or not the surfaces between
/// grant theirs.
fn raised<H: HitTest>(test: &H, target: H::Target, at: Pos2) -> H::Target {
    let mut chain = vec![target];
    while let Some(placer) = test.placer(*chain.last().unwrap_or(&target)) {
        if chain.contains(&placer) {
            break;
        }
        chain.push(placer);
    }
    for index in (1..chain.len()).rev() {
        if test.grants_gestures(chain[index - 1], at) {
            return chain[index];
        }
    }
    target
}

/// `target`, or the outermost of it and its placers that claims a press of `button` at `at` while `held`
/// are held (`HitTest::claims`).
fn claimed<H: HitTest>(
    test: &H,
    target: H::Target,
    at: Pos2,
    held: Modifiers,
    button: PointerButton,
) -> H::Target {
    let mut chain = vec![target];
    while let Some(placer) = test.placer(*chain.last().unwrap_or(&target)) {
        if chain.contains(&placer) {
            break;
        }
        chain.push(placer);
    }
    chain
        .into_iter()
        .rev()
        .find(|surface| test.claims(*surface, at, held, button))
        .unwrap_or(target)
}

/// The innermost surface that is, or places, both `one` and `other`.
fn common<H: HitTest>(test: &H, one: H::Target, other: H::Target) -> Option<H::Target> {
    let mut placers = vec![one];
    while let Some(placer) = test.placer(*placers.last().unwrap_or(&one)) {
        if placers.contains(&placer) {
            break;
        }
        placers.push(placer);
    }
    let mut at = Some(other);
    let mut seen = Vec::new();
    while let Some(target) = at {
        if placers.contains(&target) {
            return Some(target);
        }
        if seen.contains(&target) {
            break;
        }
        seen.push(target);
        at = test.placer(target);
    }
    None
}

#[cfg(test)]
mod tests;
