//! The chords the editors around the focus intercept (`window-requests.intercepted-keys`), which
//! each takes ahead of it while it is on what one of its children shows, any number of levels
//! deep, the innermost of those that ask for a chord first and the session's editor last: the
//! workspace's Ctrl+K from a text open in one of its tabs. The router hands them to the root's own
//! layer with the root's own chords (`Windows::intercept`), and the root's layer hands them on: to
//! a screen of that editor's as intercepted keys (`input.intercepted-key`), with the modifiers
//! held until each is let go; or, while the focus is on that screen itself or a surface of the
//! root's own (its palette, a dialog), to the focus, as if no one had intercepted them. The surface
//! the root draws its dock on (`Embedding::intercept_by`) takes its chords so too, ahead of the
//! editors, and they take theirs while the focus is there.
//!
//! A program window, and a view that takes the clipboard's keys itself
//! (`window-requests.clipboard-keys`, a terminal's), keep the chords a program in them can be sent
//! (Ctrl+K cuts the rest of a shell's line, Ctrl+Left goes back a word, F10 ends htop): an editor
//! takes only Ctrl+Tab, those with Super and the media keys from them. The root's dock takes its other
//! chords too (Ctrl+PageDown, a window's Alt+F4), but none that types, such as its Ctrl+W
//! (`Hearer::keeps`).
//!
//! What has the keyboard may ask for every key (`window-requests.every-key`): each chord then
//! goes to it as if no one had intercepted it, but for the root's own Super chords, and
//! Super+Escape, which takes its keys and the pointer it holds back, until it is pressed or given
//! the keyboard again. A program window hears that a
//! chord was taken from it (`input.intercepted-key`), so the release of the modifiers it saw
//! pressed is no lone tap there.
//!
//! A tap it intercepts (`key-chord.tap`: a modifier pressed and let go alone, the desktop's
//! Super) reaches it as `input.intercepted-tap` beside the key's own press and release, which go
//! where they would, as be-host's `intercept_keys` hears beui's taps, but not while another view of
//! its app has the keyboard, which hears the tap in those; it is a tap as beui counts
//! one (beui-core's `taps`): no other key, press, scroll, touch or pen between.

use be_lib_layers::{LayerId, Surface};
use be_lib_ui_types::KeyChord;
use be_lib_ui_types::input::{Input, Key, KeyPress, Modifiers, Timed};
use be_sdk_api::EditorInstanceId;

use crate::{Delivery, Embedded, Embedding, app_surface, asks};

/// Takes the keys and the pointer back from what has the keyboard. Where it holds neither,
/// the chord is the focus's.
const TAKE_BACK: KeyChord = KeyChord::new(Key::Escape, Modifiers::LOGO);

/// Puts down what is carried in the root's own surface (`Interceptor::carries`). Even what hears every key loses it then: the drag is not its own.
const PUT_DOWN: KeyChord = KeyChord::new(Key::Escape, Modifiers::NONE);

/// What has the keyboard, as a key is handed on.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Hearer {
    pub(crate) at: Option<(LayerId, Surface)>,
    /// It hears every key (`window-requests.every-key`).
    pub(crate) every_key: bool,
    /// It keeps some chords from what is around it (`Hearer::keeps`).
    pub(crate) keeps_chords: bool,
    /// Text is typed into it.
    pub(crate) types: bool,
    /// It holds the pointer, locked or within it.
    pub(crate) holds_pointer: bool,
}

/// What the root's own layer takes ahead of the focus, and what it hands on.
#[derive(Debug, Default)]
pub(crate) struct Intercepting {
    /// The root's own chords (`Embedding::intercept`).
    pub(crate) own: Vec<KeyChord>,
    /// The editors that take their chords ahead of the focus, the innermost first.
    pub(crate) editors: Vec<Taking>,
    /// The surface of the root's own that takes its chords ahead of the focus
    /// (`Embedding::intercept_by`).
    pub(crate) by: Option<Interceptor>,
    /// The modifier pressed alone in each window that a release would make a tap of.
    tapping: Vec<(Option<u64>, Key)>,
    /// The keys the root's layer handed on, in each window, and where: their repeats and
    /// releases go there too.
    handed: Vec<(Option<u64>, Key, Handed)>,
    /// The modifiers still held of those held as a screen took a chord, in its window, which
    /// it hears let go one by one.
    held: Option<(Option<u64>, LayerId, Surface, Modifiers)>,
    /// How many times the requests of the windows of each editor's app had changed when they were
    /// last read (`Embedded::window_changes`).
    seen: Vec<Option<u64>>,
    /// The layer whose keys and pointer were taken back in its window (`TAKE_BACK`), until it is
    /// pressed or loses the keyboard.
    pub(crate) taken_back: Option<(Option<u64>, LayerId)>,
}

/// An editor that takes chords ahead of the focus.
#[derive(Debug)]
pub(crate) struct Taking {
    /// The handle of its app, and the editor.
    pub(crate) editor: (u64, EditorInstanceId),
    /// The chords it intercepts, as its last layout said: those with a command modifier
    /// (Ctrl, Alt or Super), and media keys, as be-host takes them.
    pub(crate) chords: Vec<KeyChord>,
    /// The keys it intercepts the taps of, as its last layout said.
    pub(crate) taps: Vec<Key>,
}

/// A surface of the root's own that takes chords ahead of the focus, and the system's back where
/// no app does.
#[derive(Clone, Debug, PartialEq)]
pub struct Interceptor {
    /// The layer showing it, and its surface.
    pub layer: LayerId,
    pub surface: Surface,
    pub chords: Vec<KeyChord>,
    pub handles_back: bool,
    /// Whether something is carried in it, which Escape and the system's back put down.
    pub carries: bool,
    /// Whether a back gesture holds a page of it, or one called off still brings it back, over an
    /// app that may go back too: the next gesture catches the page. Or whether something open in it
    /// (a sheet, a menu) shuts out the apps beneath.
    pub holds_back: bool,
}

/// Where the chords of each that takes some ahead of the focus go.
#[derive(Clone, Debug, Default)]
pub(crate) struct HandsTo {
    /// Of each of `Intercepting::editors`.
    pub(crate) editors: Vec<Option<Handed>>,
    pub(crate) by: Option<Handed>,
}

impl HandsTo {
    /// Where a tap the editor `at` intercepts goes while `focus` has the keyboard: to its screen,
    /// unless another view of its app is what heard the tap's own keys.
    fn tapped(&self, at: usize, focus: &Hearer) -> Option<(LayerId, Surface)> {
        let Some(Handed::Screen(layer, surface)) = self.editors[at] else {
            return None;
        };
        let app = |surface| app_surface(surface).map(|(instance, _)| instance);
        let heard = focus.at.and_then(|(_, surface)| app(surface));
        (heard.is_none() || app(surface) != heard).then_some((layer, surface))
    }
}

/// Where the root's layer handed a key on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Handed {
    /// To the intercepting screen or surface, as an intercepted key.
    Screen(LayerId, Surface),
    /// To the focus, as the key it is.
    Focus(LayerId, Surface),
}

impl Embedding {
    /// Has `editors`, each with the handle of its app, take the chords they intercept ahead of the
    /// focus: those around it, the innermost first and the session's last.
    pub fn intercept_for(&mut self, editors: &[(u64, EditorInstanceId)]) {
        let held = self.intercepting.editors.iter().map(|taking| taking.editor);
        if held.eq(editors.iter().copied()) {
            return;
        }
        let editors = editors.iter().map(|editor| Taking {
            editor: *editor,
            chords: Vec::new(),
            taps: Vec::new(),
        });
        self.intercepting.editors = editors.collect();
        self.intercepting.seen.clear();
        self.follow_interceptors();
        self.reintercept();
    }

    /// Has the surface of the root's own `by` take its chords ahead of the focus, and of the
    /// editors, and the system's back after the apps; none for none.
    pub fn intercept_by(&mut self, by: Option<Interceptor>) {
        if self.intercepting.by != by {
            self.intercepting.by = by;
            self.reintercept();
        }
    }

    /// Presses `chord` in the session's screen, which does not have the focus: a surface of
    /// the root's own that shows a part of what the screen's app does (its dock) had it and
    /// nothing there took it.
    pub fn press_in_screen(&mut self, chord: KeyChord) {
        let Some((layer, surface)) = self.session_screen(None) else {
            return;
        };
        let Some((instance, surface)) = app_surface(surface) else {
            return;
        };
        if let Some(app) = self.apps.iter().find(|app| app.instance() == instance)
            && let Some((editor, _)) = app.screen_at(layer)
        {
            app.press_chord(surface, editor, chord);
        }
    }

    /// With nothing focused in `window`, as once the view that had the keyboard is gone, Tab
    /// begins at the root's own surface that shows the session's (`Embedding::intercept_by`),
    /// which takes the keyboard to hear it: what that tells it.
    pub(crate) fn keyboard_home(&mut self, window: Option<u64>, input: &Input) -> Vec<Delivery> {
        let home = self.intercepting.by.as_ref().map(|by| by.layer);
        match self.pressed_unfocused(window, input) {
            Some(press) if press.key == Key::Tab && !press.modifiers.command() => {
                self.windows.focus(window, home)
            }
            _ => Vec::new(),
        }
    }

    /// Presses the chord `input` presses in the session's screen while nothing in `window` is
    /// focused, and so nothing heard it. The focus stays nowhere: what waits for the keyboard (a
    /// tab's content that shows in another view) still gets it.
    pub(crate) fn hand_unfocused(&mut self, window: Option<u64>, input: &Input) {
        if let Some(press) = self.pressed_unfocused(window, input)
            && press.modifiers.command()
        {
            self.press_in_screen(KeyChord::new(press.key, press.modifiers));
        }
    }

    /// The key `input` presses while nothing in `window` is focused.
    fn pressed_unfocused(&self, window: Option<u64>, input: &Input) -> Option<KeyPress> {
        let Input::Key(stroke) = input else {
            return None;
        };
        let key = stroke
            .key
            .filter(|key| stroke.pressed && !stroke.repeat && !key.is_modifier())?;
        self.windows.focused(window).is_none().then(|| KeyPress {
            key,
            pressed: true,
            repeat: false,
            modifiers: self.windows.modifiers(window),
        })
    }

    /// The layer whose app acts for `focused`, which has the keyboard in `window`: the
    /// session's screen's for the root's own dock, which shows that screen's.
    pub(crate) fn acting_for(&self, window: Option<u64>, focused: LayerId) -> LayerId {
        let docks = self.intercepting.by.as_ref();
        match docks.is_some_and(|by| by.layer == focused) {
            true => self
                .session_screen(window)
                .map_or(focused, |(layer, _)| layer),
            false => focused,
        }
    }

    /// Takes the chords the intercepting editors ask for, read again once their apps' layouts
    /// changed what their screens ask of their windows (`Embedded::window_changes`).
    pub(crate) fn follow_interceptors(&mut self) {
        let of = |(instance, _)| self.apps.iter().find(|app| app.instance() == instance);
        let editors = self.intercepting.editors.iter().map(|taking| taking.editor);
        let seen = editors.map(|editor| of(editor).map(Embedded::window_changes));
        let seen: Vec<Option<u64>> = seen.collect();
        if seen == self.intercepting.seen {
            return;
        }
        let mut changes = false;
        for taking in &mut self.intercepting.editors {
            let asked = of(taking.editor).map(|app| app.intercepted_keys(taking.editor.1));
            let asked = asked.unwrap_or_default();
            let (taps, chords): (Vec<_>, Vec<_>) = asked.into_iter().partition(|chord| chord.tap);
            let taps = taps.into_iter().map(|chord| chord.key);
            taking.taps = taps.filter(|key| key.is_modifier()).collect();
            let chords = chords.into_iter();
            let chords = chords
                .filter(|chord| chord.modifiers.command() || chord.key.is_media())
                .collect();
            changes |= taking.chords != chords;
            taking.chords = chords;
        }
        self.intercepting.seen = seen;
        if changes {
            self.reintercept();
        }
    }

    /// Has every window's router hand the root's layer its own chords and the editors'.
    pub(crate) fn reintercept(&mut self) {
        let mut chords = self.intercepting.own.clone();
        chords.push(TAKE_BACK);
        let by = self.intercepting.by.iter().flat_map(|by| &by.chords);
        let editors = self.intercepting.editors.iter();
        for chord in by.chain(editors.flat_map(|taking| &taking.chords)) {
            if !chords.contains(chord) {
                chords.push(*chord);
            }
        }
        self.windows.intercept(chords);
    }

    /// The layer and surface showing the session's screen in `window`, if it shows there.
    pub(crate) fn session_screen(&self, window: Option<u64>) -> Option<(LayerId, Surface)> {
        let session = self.intercepting.editors.last()?;
        self.screen_showing(window, session.editor)
    }

    /// The layer and surface showing a view of the editor `.1` of the app `.0` in `window`: its
    /// main view, else, where a dock its own joined shows its content, another.
    fn screen_showing(
        &self,
        window: Option<u64>,
        (instance, editor): (u64, EditorInstanceId),
    ) -> Option<(LayerId, Surface)> {
        let app = self.apps.iter().find(|app| app.instance() == instance)?;
        let layers = self.windows.layers(window).iter();
        let mut shown = layers.filter_map(|layer| {
            match layer.surface {
                Surface::Screen { instance: of, .. } if of == instance => {}
                _ => return None,
            }
            let (of, screen) = app.screen_at(layer.id)?;
            (of == editor).then_some((screen, (layer.id, layer.surface)))
        });
        let first = shown.next()?;
        let main = std::iter::once(first)
            .chain(shown)
            .find(|(screen, _)| *screen == crate::main_screen(editor));
        Some(main.unwrap_or(first).1)
    }

    /// What `routed`, the deliveries one event of `window`'s made, become: what reached the
    /// root's own layer that an intercepting editor took and the root did not is handed on in
    /// its place. An event that changed the `modifiers` (with when) tells the screen holding a
    /// chord those it let go of after it. A tap that `event` ends is the screen's whatever else has the
    /// keyboard, or nothing.
    pub(crate) fn hand_intercepted(
        &mut self,
        window: Option<u64>,
        event: &Timed,
        routed: Vec<Delivery>,
    ) -> Vec<Delivery> {
        let Timed { input, time } = event;
        let modifiers = match input {
            Input::Modifiers(modifiers) => Some((*modifiers, *time)),
            _ => None,
        };
        let compositor = self.windows.compositor();
        if let Some((at, layer)) = self.intercepting.taken_back
            && at == window
            && (self
                .windows
                .focused(window)
                .is_none_or(|focused| focused.id != layer)
                || (routed.iter()).any(|delivery| {
                    delivery.target == layer && crate::presses(&delivery.input) == Some(false)
                }))
        {
            self.intercepting.taken_back = None;
        }
        // Only a key's press or a tap, which one ends too, is handed on.
        let (to, focus) = match input {
            Input::Key(_) => (self.hand_to(window), self.hearer(window)),
            _ => Default::default(),
        };
        let held = self.windows.modifiers(window);
        let tap = self.intercepting.tap(window, input, held);
        let tap = tap.filter(|_| !focus.every_key && self.own_capturing(window).is_none());
        let before = self.intercepting.taken_back.take();
        let mut handed = Vec::new();
        let tapped = tap.and_then(|(at, tap)| Some((tap, to.tapped(at, &focus)?)));
        if let Some((tap, (target, surface))) = tapped {
            handed.push(Delivery {
                target,
                surface,
                input: Input::InterceptedTap(tap),
                time: *time,
                modifiers: held,
                over: None,
            });
        }
        handed.extend(
            self.intercepting
                .hand(window, compositor, to, focus, routed, modifiers),
        );
        match self.intercepting.taken_back {
            Some(_) => handed.extend(self.windows.take_back(window)),
            None => self.intercepting.taken_back = before,
        }
        handed
    }

    /// What has the keyboard in `window`, and what it asks of the keys and the pointer.
    fn hearer(&self, window: Option<u64>) -> Hearer {
        let Some(layer) = self.windows.focused(window) else {
            return Hearer::default();
        };
        let taken_back = self.intercepting.taken_back == Some((window, layer.id));
        let asks = asks(&self.apps, layer.surface).filter(|_| !taken_back);
        Hearer {
            at: Some((layer.id, layer.surface)),
            every_key: asks.as_ref().is_some_and(|asks| asks.every_key),
            keeps_chords: matches!(layer.surface, Surface::Host(_))
                || asks.as_ref().is_some_and(|asks| asks.clipboard_keys),
            types: asks.as_ref().is_some_and(|asks| asks.ime.is_some()),
            holds_pointer: self.windows.locked(window).is_some()
                || asks.is_some_and(|asks| asks.pointer_confined),
        }
    }

    /// Where a chord one that intercepts takes goes in `window`: to it, unless the focus is on it
    /// or on a surface of the root's own but its dock's, or it does not show there, where it goes
    /// to the focus, as if no one had intercepted it; nowhere with no focus then.
    fn hand_to(&self, window: Option<u64>) -> HandsTo {
        let focused = self.windows.focused(window);
        let by = self.intercepting.by.as_ref();
        let by = by.map(|by| (by.layer, by.surface));
        let to = |interceptor: Option<(LayerId, Surface)>| {
            let on = focused.map(|focused| (focused.id, focused.surface));
            let aside = on.is_some_and(|on| {
                Some(on) == interceptor || (matches!(on.1, Surface::Root(_)) && Some(on) != by)
            });
            match interceptor.filter(|_| !aside) {
                Some((target, surface)) => Some(Handed::Screen(target, surface)),
                None => on.map(|(target, surface)| Handed::Focus(target, surface)),
            }
        };
        let shows = |(layer, _): &(LayerId, Surface)| {
            let mut layers = self.windows.layers(window).iter();
            layers.any(|shown| shown.id == *layer)
        };
        let editors = self.intercepting.editors.iter();
        HandsTo {
            editors: editors
                .map(|taking| to(self.screen_showing(window, taking.editor)))
                .collect(),
            by: to(by.filter(shows)),
        }
    }
}

impl Hearer {
    /// Whether `press`, a chord the root's dock (`dock`) or an editor around it intercepts, is its own
    /// all the same: the one place that decides what a terminal or a program's window keeps, and
    /// what a text does.
    fn keeps(&self, press: KeyPress, dock: bool) -> bool {
        if press.moves_by_word() && (self.types || self.keeps_chords) {
            return true;
        }
        let Modifiers {
            ctrl, alt, logo, ..
        } = press.modifiers;
        let switches = ctrl && !alt && press.key == Key::Tab;
        if !self.keeps_chords || logo || press.key.is_media() || switches {
            return false;
        }
        let types = || (' '..='~').any(|typed| Key::unshifted(typed) == Some(press.key));
        !dock || (ctrl != alt && types())
    }
}

impl Intercepting {
    /// What `routed`, the deliveries one event of `window`'s made, become
    /// (`Embedding::hand_intercepted`), with the root's layer `compositor` and where a chord the
    /// editor or surface that asked for it takes goes now (`to`).
    pub(crate) fn hand(
        &mut self,
        window: Option<u64>,
        compositor: LayerId,
        to: HandsTo,
        focus: Hearer,
        routed: Vec<Delivery>,
        modifiers: Option<(Modifiers, Option<u64>)>,
    ) -> Vec<Delivery> {
        let to_focus = focus.at.map(|(id, surface)| Handed::Focus(id, surface));
        let mut out = Vec::with_capacity(routed.len());
        for delivery in routed {
            let Input::Key(stroke) = &delivery.input else {
                out.push(delivery);
                continue;
            };
            let Some(key) = stroke.key.filter(|_| delivery.target == compositor) else {
                out.push(delivery);
                continue;
            };
            let held = self
                .handed
                .iter()
                .position(|(at, held, _)| *at == window && *held == key);
            let to = match (stroke.pressed && !stroke.repeat, held) {
                // A press the root's own chords do not take, that an editor's do.
                (true, _) => {
                    let press = KeyPress {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers: delivery.modifiers,
                    };
                    let own = self.own.iter().any(|chord| chord.matches(press));
                    let asks =
                        |chords: &[KeyChord]| chords.iter().any(|chord| chord.matches(press));
                    let by = self.by.as_ref().filter(|_| !focus.keeps(press, true));
                    let by_asks = by.is_some_and(|by| asks(&by.chords));
                    let by_carries = by_asks && by.is_some_and(|by| by.carries);
                    let mut editors = self.editors.iter().filter(|_| !focus.keeps(press, false));
                    let editor = editors.position(|taking| asks(&taking.chords));
                    let (asked, asked_by) = match by_asks {
                        true => (true, to.by),
                        false => (editor.is_some(), editor.and_then(|at| to.editors[at])),
                    };
                    if let Some(at) = held {
                        self.handed.remove(at);
                    }
                    let takes_back =
                        TAKE_BACK.matches(press) && (focus.every_key || focus.holds_pointer);
                    if takes_back {
                        self.taken_back = focus.at.map(|(layer, _)| (window, layer));
                    }
                    let to = match (takes_back, focus.every_key) {
                        (true, _) => None,
                        (false, true) if own && delivery.modifiers.logo => None,
                        (false, true) if by_carries && PUT_DOWN.matches(press) => asked_by,
                        (false, true) => to_focus,
                        (false, false) if own => None,
                        (false, false) if asked => asked_by,
                        // Super+Escape with nothing to take back.
                        (false, false) => to_focus,
                    };
                    if !matches!(to, Some(Handed::Focus(..)))
                        && let Some((target, surface @ Surface::Host(_))) = focus.at
                    {
                        out.push(Delivery {
                            target,
                            surface,
                            input: Input::InterceptedKey {
                                key,
                                pressed: true,
                                repeat: false,
                            },
                            ..delivery.clone()
                        });
                    }
                    match to {
                        Some(to) => {
                            self.handed.push((window, key, to));
                            to
                        }
                        None => {
                            out.push(delivery);
                            continue;
                        }
                    }
                }
                (false, Some(at)) if stroke.pressed => self.handed[at].2,
                (false, Some(at)) => self.handed.remove(at).2,
                (false, None) => {
                    out.push(delivery);
                    continue;
                }
            };
            match to {
                Handed::Screen(target, surface) => {
                    if stroke.pressed && !stroke.repeat {
                        self.held = Some((window, target, surface, delivery.modifiers));
                    }
                    for input in [
                        Input::Modifiers(delivery.modifiers),
                        Input::InterceptedKey {
                            key,
                            pressed: stroke.pressed,
                            repeat: stroke.repeat,
                        },
                    ] {
                        out.push(Delivery {
                            target,
                            surface,
                            input,
                            ..delivery.clone()
                        });
                    }
                }
                Handed::Focus(target, surface) => out.push(Delivery {
                    target,
                    surface,
                    ..delivery
                }),
            }
        }
        // The screen holding a chord hears its modifiers let go, as be-host's `intercept_keys`
        // tells it, until none of them is held: only changes after its press, in order.
        if let Some((now, time)) = modifiers
            && let Some((at, target, surface, was)) = self.held
            && at == window
        {
            let still = Modifiers {
                alt: was.alt && now.alt,
                ctrl: was.ctrl && now.ctrl,
                shift: was.shift && now.shift,
                logo: was.logo && now.logo,
            };
            self.held = (still != Modifiers::NONE).then_some((at, target, surface, still));
            if still != was {
                out.push(Delivery {
                    target,
                    surface,
                    input: Input::Modifiers(still),
                    time,
                    modifiers: now,
                    over: None,
                });
            }
        }
        out
    }
}

impl Intercepting {
    /// The key whose tap `event` ends in `window`, with `held` held, if it does and one of the
    /// editors intercepts its taps, and which: its release after it was pressed alone, with nothing pressed, scrolled or touched
    /// since, as beui-core counts a tap.
    fn tap(&mut self, window: Option<u64>, event: &Input, held: Modifiers) -> Option<(usize, Key)> {
        let tapping = self.tapping.iter().position(|(at, _)| *at == window);
        match event {
            Input::Key(stroke) if stroke.pressed && !stroke.repeat => {
                if let Some(at) = tapping {
                    self.tapping.remove(at);
                }
                let key = stroke.key?;
                if key.is_modifier() && alone(key, held) {
                    self.tapping.push((window, key));
                }
                None
            }
            Input::Key(stroke) if !stroke.pressed => {
                let at = tapping?;
                if Some(self.tapping[at].1) != stroke.key {
                    return None;
                }
                let (_, key) = self.tapping.remove(at);
                let mut editors = self.editors.iter();
                let at = editors.position(|taking| taking.taps.contains(&key))?;
                Some((at, key))
            }
            Input::PointerButton { pressed: true, .. }
            | Input::Scroll(_)
            | Input::Focus(false)
            | Input::Touch { .. }
            | Input::Pen { .. } => {
                self.tapping.retain(|(at, _)| *at != window);
                None
            }
            _ => None,
        }
    }
}

/// Whether `key` is pressed with no other modifier than itself held, `held`.
fn alone(key: Key, held: Modifiers) -> bool {
    Modifiers {
        alt: held.alt && key != Key::Alt,
        ctrl: held.ctrl && key != Key::Ctrl,
        shift: held.shift && key != Key::Shift,
        logo: held.logo && key != Key::Logo,
    } == Modifiers::NONE
}

#[cfg(test)]
mod tests;
