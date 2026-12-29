//! The windows an app opens from a view the root asks with windows (`screen-request.windows`),
//! which the root floats over that view as be-host's desktop floats them
//! (be-sdk-window-stack): each is a view of the instance it opened from, asked for at its size
//! (`HostView::Window`) once it opens (`window-request.open`), where its placement says (at the
//! pointer, or over its opener), above its opener in the stack, until it closes.

use std::cell::RefCell;
use std::time::Duration;

use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};
use be_lib_motion::Spring;
use be_lib_motion::rubber_band::Band;
use be_lib_ui_types::input::{Input, PenPhase, TouchId, TouchPhase};
use be_sdk_api::{
    AnchorSpace, EditorInstanceId, HostTransform, HostView, ScreenId, ScreenRequest, ViewId,
    ViewPlacement, ViewRef, ViewportMetrics, WindowLevel, WindowOpen, WindowRequest,
};
use be_sdk_window_stack::{Gesture, Host, Stacked};

/// A window an app opened that the root floats.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Floating {
    /// The instance it is a view of, the one it opened from, and its view.
    pub instance: EditorInstanceId,
    pub view: ViewId,
    /// The screen the app opened it with, which the root asks for.
    pub screen: ScreenId,
    /// Where it shows, in the root's points.
    pub rect: Rect,
    /// Where it was last put, which keeping it on the window leaves alone.
    wanted: Rect,
    /// The view it opened from, whose request its pixels per point and bounds follow in the
    /// host's window, as they do its display's on a desktop.
    opener: ViewRef,
    /// The window it opened over, if it opened from one.
    parent: Option<ViewId>,
    level: WindowLevel,
    /// The pixels per point it is laid out at: its opener's.
    raster: f32,
    /// Where it may anchor views, in the root's points: its opener's bounds.
    bounds: Rect,
    /// Whether the person moved it, which in the host window keeps only its grip within reach
    /// rather than all of it (`WindowRoom::HostWindow`).
    moved: bool,
}

impl Floating {
    /// Follows its opener's request, as it is asked for now: it is laid out at the same pixels
    /// per point, and anchors views within the same bounds.
    fn follow(&mut self, opener: &ScreenRequest) {
        self.raster = opener.metrics.raster.max(f32::EPSILON);
        if let Some(space) = opener.anchor_space {
            self.bounds = space.bounds;
        }
    }

    /// Follows the display of the desktop it is mostly on, if the root keeps its windows on one:
    /// it is laid out at that display's pixels per point, and anchors views within it, whichever
    /// display it opened from.
    fn follow_display(&mut self) {
        ROOM.with_borrow(|room| {
            let WindowRoom::Displays(displays) = room else {
                return;
            };
            let areas: Vec<Rect> = displays.iter().map(|display| display.area).collect();
            if let Some(at) = be_sdk_window_stack::home(&areas, self.wanted) {
                self.raster = displays[at].pixels_per_point.max(f32::EPSILON);
                self.bounds = displays[at].area;
            }
        });
    }

    /// The screen it is asked for: a window (`HostView::Window`) of its size, which opens
    /// windows of its own, anchoring views anywhere its opener may.
    pub(crate) fn request(&self) -> ScreenRequest {
        let size = self.rect.size();
        ScreenRequest {
            screen: self.screen,
            instance: self.instance,
            view: self.view,
            placement: ViewPlacement::Host(HostView::Window),
            frame: None,
            metrics: ViewportMetrics {
                logical: size,
                visible: Pos2::ZERO,
                pixel_width: crate::pixels_over(size.x, self.raster),
                pixel_height: crate::pixels_over(size.y, self.raster),
                scale_factor: self.raster,
                raster: self.raster,
            },
            windows: true,
            // Where it was put, which the app may open it at again (`window-placement.host`).
            host_place: Some(be_sdk_window_stack::placement(self.wanted.min)),
            docked: false,
            anchor_space: Some(AnchorSpace {
                to_host: HostTransform {
                    origin: self.rect.min,
                    scale: vec2(1.0, 1.0),
                },
                bounds: self.bounds,
                insets: Default::default(),
            }),
            fit: false,
            // Where it is among its opener's windows, as be-host tells a window it floats: in the
            // root's points, the desktop's, which be-root tells the session's views theirs in.
            origin: Some(self.rect.min),
            shown: be_sdk_api::EditorShown::default(),
            insets: Default::default(),
            effects: Default::default(),
        }
    }
}

impl Stacked for Floating {
    fn view(&self) -> ViewId {
        self.view
    }

    fn rect(&self) -> Rect {
        self.rect
    }

    fn set_rect(&mut self, rect: Rect) {
        self.rect = rect;
        self.wanted = rect;
    }

    fn wanted(&self) -> Rect {
        self.wanted
    }

    fn show_at(&mut self, rect: Rect) {
        self.rect = rect;
    }

    fn opened_over(&self, other: &Self) -> bool {
        self.instance == other.instance && self.parent == Some(other.view)
    }

    fn above(&self) -> bool {
        self.level == WindowLevel::Above
    }

    fn fullscreen(&self) -> bool {
        self.level == WindowLevel::Fullscreen
    }
}

/// Opens an app's windows: from the screens it is asked for, which name where its views are.
struct Opener<'a> {
    screens: &'a [ScreenRequest],
    /// Where the pointer is, in the root's points: on the desktop, whichever window it is in.
    pointer: Pos2,
}

impl Opener<'_> {
    fn screen(&self, view: ViewRef) -> Option<&ScreenRequest> {
        self.screens
            .iter()
            .find(|request| (request.instance, request.view) == (view.instance, view.view))
    }
}

impl Host<Floating> for Opener<'_> {
    fn mine(&self, _window: &Floating) -> bool {
        true
    }

    fn pointer(&self) -> Pos2 {
        self.pointer
    }

    /// Where `at` in `view`'s points is in the window's: through the space it anchors views
    /// in, which is where it shows.
    fn over(&self, view: ViewRef, at: Pos2) -> Pos2 {
        match self.screen(view).and_then(|request| request.anchor_space) {
            Some(space) => pos2(
                space.to_host.origin.x + at.x * space.to_host.scale.x,
                space.to_host.origin.y + at.y * space.to_host.scale.y,
            ),
            None => at,
        }
    }

    fn open(
        &mut self,
        open: &WindowOpen,
        rect: Rect,
        held: Option<&Floating>,
        opener: Option<&Floating>,
    ) -> Floating {
        let from = self.screen(open.opener);
        let raster = from
            .map(|request| request.metrics.raster)
            .or(held.map(|held| held.raster))
            .unwrap_or(1.0);
        let bounds = from
            .and_then(|request| request.anchor_space)
            .map(|space| space.bounds)
            .or(held.map(|held| held.bounds))
            .unwrap_or(rect);
        Floating {
            instance: open.opener.instance,
            view: open.view,
            screen: open.screen,
            rect,
            wanted: rect,
            opener: open.opener,
            parent: opener.map(|opener| opener.view),
            level: open.level,
            raster: raster.max(f32::EPSILON),
            bounds,
            moved: false,
        }
    }
}

/// The pointer a press came from: the mouse, a finger, or a pen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pointer {
    Mouse,
    Finger(TouchId),
    Pen,
}

impl Pointer {
    /// The pointer `input` comes from, if it comes from one.
    pub(crate) fn of(input: &Input) -> Option<Self> {
        match input {
            Input::PointerMoved(_) | Input::PointerButton { .. } => Some(Self::Mouse),
            Input::Touch { id, .. } => Some(Self::Finger(*id)),
            Input::Pen { .. } => Some(Self::Pen),
            _ => None,
        }
    }
}

/// A press on a window, which a move or resize it asks for next starts from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pressed {
    view: ViewId,
    /// Where the pointer pressed, in the window's points.
    at: Pos2,
    /// Where the window was then.
    rect: Rect,
    pointer: Option<Pointer>,
    /// Where the pointer let go again, if it did before its app asked.
    released: Option<Pos2>,
}

impl Pressed {
    /// Takes in that the pointer that pressed let go at `at`, if `input` says so. The window
    /// losing the pointer or the keyboard does not: the button may still be held.
    pub(crate) fn release(&mut self, input: &Input, at: Pos2) {
        let lets_go = match input {
            Input::PointersCancelled => true,
            Input::PointerButton { pressed: false, .. }
            | Input::Touch {
                phase: TouchPhase::End | TouchPhase::Cancel,
                ..
            }
            | Input::Pen {
                phase: PenPhase::Up(_) | PenPhase::Gone,
                ..
            } => Pointer::of(input) == self.pointer,
            _ => false,
        };
        if lets_go && self.released.is_none() {
            self.released = Some(at);
        }
    }

    /// Where it let go, if it did.
    pub(crate) fn released(&self) -> Option<Pos2> {
        self.released
    }
}

/// A move or resize of a window under way (`window-request.begin-move`, `begin-resize`), which
/// follows the pointer that pressed it until that pointer lets go, as be-host's desktop follows
/// a gesture's own pointer: another pointer's moves leave it alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held {
    view: ViewId,
    gesture: Gesture,
    /// Where the pointer began, and where the window was then.
    start: Pos2,
    from: Rect,
    /// The pointer that pressed it, if a press began it: any pointer's moves follow one begun
    /// with none.
    pointer: Option<Pointer>,
}

impl Held {
    /// The window being moved or resized.
    pub(crate) fn view(&self) -> ViewId {
        self.view
    }

    /// Whether `input` comes from the pointer the gesture follows, or from none (the window
    /// losing the pointer or the keyboard, which ends it too).
    pub(crate) fn follows(&self, input: &Input) -> bool {
        match (self.pointer, Pointer::of(input)) {
            (Some(held), Some(from)) => held == from,
            _ => true,
        }
    }
}

/// Takes in `requests`, the window requests a layout commit of the app made, over its `windows`,
/// bottom first, with the `screens` it was asked for: a window opens (only from a screen asked
/// with windows), is placed, resized, raised or closed, or begins to move or be resized with the
/// pointer from where it was last `pressed` (else from where the `pointer` is). Answers whether
/// any changed, and the move or resize begun.
pub(crate) fn hear(
    windows: &mut Vec<Floating>,
    screens: &[ScreenRequest],
    requests: Vec<WindowRequest>,
    pressed: Option<Pressed>,
    pointer: Pos2,
) -> (bool, Option<Held>) {
    if requests.is_empty() {
        return (false, None);
    }
    let before = windows.clone();
    let mut held = None;
    for request in requests {
        // A window opens from any of the screens asked for, its windows' among them.
        let asked: Vec<ScreenRequest> = screens
            .iter()
            .cloned()
            .chain(windows.iter().map(Floating::request))
            .collect();
        let mut opener = Opener {
            screens: &asked,
            pointer,
        };
        if let WindowRequest::Open(open) = &request {
            let windowed = opener
                .screen(open.opener)
                .is_some_and(|request| request.windows);
            if !windowed {
                continue;
            }
        }
        if let Some((index, gesture)) = be_sdk_window_stack::ask(windows, &mut opener, request) {
            let window = &windows[index];
            let pressed = pressed.filter(|pressed| pressed.view == window.view);
            let (start, from) =
                pressed.map_or((pointer, window.rect), |pressed| (pressed.at, pressed.rect));
            held = Some(Held {
                view: window.view,
                gesture,
                start,
                from,
                pointer: pressed.and_then(|pressed| pressed.pointer),
            });
        }
    }
    for window in windows.iter_mut() {
        keep_a_size(window);
    }
    (*windows != before, held)
}

/// A press on the window showing `screen`, if one does: it comes in front, with the windows
/// opened over it, as be-host's desktop raises one pressed; a move or resize it asks for next
/// starts from where the pointer is now, at `pointer`.
pub(crate) fn press(
    windows: &mut Vec<Floating>,
    screen: ScreenId,
    at: Pos2,
    pointer: Option<Pointer>,
) -> Option<Pressed> {
    let index = windows.iter().position(|window| window.screen == screen)?;
    let pressed = Pressed {
        view: windows[index].view,
        at,
        rect: windows[index].rect,
        pointer,
        released: None,
    };
    be_sdk_window_stack::raise(windows, index);
    Some(pressed)
}

/// Follows `held` to the pointer at `at`: the window moves, with those opened over it, or is
/// resized, by as much as the pointer moved since it began. A window moved past where its grip
/// can be reached on `areas` (each window's, as `areas_of` gives them) follows on `spring`'s
/// band. Answers whether any changed.
pub(crate) fn drag(
    windows: &mut [Floating],
    held: Held,
    at: Pos2,
    spring: &mut Sprung,
    areas: &[Vec<(Rect, Rect)>],
    now: Duration,
) -> bool {
    let Some(index) = windows.iter().position(|window| window.view == held.view) else {
        return false;
    };
    let before: Vec<Rect> = windows.iter().map(|window| window.rect).collect();
    match held.gesture {
        Gesture::Move => {
            let to = spring.pull(
                &windows[index],
                &areas[index],
                held.from.min + (at - held.start),
                now,
            );
            be_sdk_window_stack::move_in(windows, index, to);
            windows[index].moved = true;
        }
        Gesture::Resize(_) => {
            be_sdk_window_stack::drag(windows, index, held.gesture, held.from, at - held.start);
        }
    }
    keep_a_size(&mut windows[index]);
    windows.iter().map(|window| window.rect).ne(before)
}

/// The curve a window pulled past where its grip can be reached springs back on: beui's
/// `Movement::Pull` (copied: the root runs no beui), critically damped, so it never passes its
/// rest.
const PULL: Spring = Spring {
    stiffness: 400.0,
    damping: 40.0,
};

/// The rubber band a window moved past where its grip can be reached follows the pointer on,
/// which springs it back once let go from where it was at the speed it was moving, as be-host's
/// desktop springs one. While it is pulled or springs back the window shows at its banded
/// place and is left out of keeping windows in their work areas. One window at a time: grabbing
/// another puts the one springing back where it comes to rest.
pub(crate) struct Sprung {
    band: Band,
    /// Where the window is on the near end of its band, which it comes to rest at.
    origin: Pos2,
    /// The window being pulled or springing back.
    settling: Option<ViewId>,
}

impl Default for Sprung {
    fn default() -> Self {
        Self {
            band: Band::new(PULL),
            origin: Pos2::ZERO,
            settling: None,
        }
    }
}

impl Sprung {
    /// The window being pulled or springing back, which keeping windows in their work areas
    /// leaves alone.
    pub(crate) fn settling(&self) -> Option<ViewId> {
        self.settling
    }

    /// Whether a window springs back, let go: the root steps it each frame (`step`).
    pub(crate) fn moving(&self) -> bool {
        self.settling.is_some() && self.band.moving()
    }

    /// A move begins on `held`: a window still springing back comes to rest, unless it is the
    /// one grabbed, which carries on from where it is drawn: the move starts that far along
    /// the band.
    pub(crate) fn grab(
        &mut self,
        windows: &mut [Floating],
        held: &mut Held,
        areas: &[Vec<(Rect, Rect)>],
    ) {
        if held.gesture != Gesture::Move {
            return;
        }
        if let Some(springing) = self.settling.filter(|view| *view != held.view) {
            self.band.settle();
            rest(windows, springing, areas);
        }
        self.settling = Some(held.view);
        let drawn = self.band.offset;
        let display = windows
            .iter()
            .find(|window| window.view == held.view)
            .map_or(Vec2::splat(1.0), |window| window.bounds.size());
        let along = self.band.grab(display) - drawn;
        held.from = held.from.translate(along);
    }

    /// Where the move of `window` to `to` shows it, on `areas`: on the band past where its grip
    /// can be reached.
    fn pull(&mut self, window: &Floating, areas: &[(Rect, Rect)], to: Pos2, now: Duration) -> Pos2 {
        let limit =
            be_sdk_window_stack::reachable(Rect::from_min_size(to, window.rect.size()), areas);
        self.origin = limit;
        self.band
            .stretch(limit, to - limit, window.bounds.size(), true, now);
        limit + self.band.offset
    }

    /// The window held is let go at `now`: it springs back from where it is.
    pub(crate) fn release(&mut self, now: Duration) {
        self.band.release(now);
    }

    /// Steps the window springing back on to `now`; answers whether it moved. Once it comes to
    /// rest it is put where its grip can be reached, and wanted there.
    pub(crate) fn step(
        &mut self,
        windows: &mut [Floating],
        areas: &[Vec<(Rect, Rect)>],
        now: Duration,
    ) -> bool {
        let Some(view) = self.settling else {
            return false;
        };
        let Some(index) = windows.iter().position(|window| window.view == view) else {
            self.band.settle();
            self.settling = None;
            return false;
        };
        let size = windows[index].rect.size();
        let limit = |origin: Pos2| {
            be_sdk_window_stack::reachable(Rect::from_min_size(origin, size), &areas[index])
        };
        let before = windows[index].rect;
        if self.band.step(now, &mut self.origin, limit, true) {
            be_sdk_window_stack::move_in(windows, index, self.origin + self.band.offset);
        }
        if !self.band.moving() {
            self.band.settle();
            self.settling = None;
            rest(windows, view, areas);
        }
        windows[index].rect != before
    }
}

/// Puts the window `view` where its grip can be reached on its `areas`, and wants it there.
fn rest(windows: &mut [Floating], view: ViewId, areas: &[Vec<(Rect, Rect)>]) {
    let Some(index) = windows.iter().position(|window| window.view == view) else {
        return;
    };
    let to = be_sdk_window_stack::reachable(windows[index].rect, &areas[index]);
    if to != windows[index].rect.min {
        be_sdk_window_stack::move_in(windows, index, to);
    }
}

/// The displays `window` may show on, each with its work area: the desktop's, or what it anchors
/// views within of the host's window.
pub(crate) fn areas_of(window: &Floating) -> Vec<(Rect, Rect)> {
    ROOM.with_borrow(|room| match room {
        WindowRoom::Displays(displays) => displays
            .iter()
            .map(|display| (display.area, display.work))
            .collect(),
        WindowRoom::HostWindow => vec![(window.bounds, window.bounds)],
    })
}

/// Each of `windows` follows its opener's request among `screens` (the screens asked for and
/// the other windows'), as asked for now (`Floating::follow`).
pub(crate) fn follow_openers(windows: &mut [Floating], screens: &[ScreenRequest]) {
    for index in 0..windows.len() {
        let opener = windows[index].opener;
        let request = screens
            .iter()
            .cloned()
            .chain(windows.iter().map(Floating::request))
            .find(|request| (request.instance, request.view) == (opener.instance, opener.view));
        if let Some(request) = request {
            windows[index].follow(&request);
        }
        windows[index].follow_display();
    }
}

/// Where a root keeps the windows it floats, which decides how one too big for it shrinks
/// (projects/be3/decisions/a_host_window_and_a_desktop_window_shrink_by_different_rules.md): the host's
/// window, with nothing past its edges, or the displays of a desktop, which a window may hang
/// off. The root says which (`set_window_room`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum WindowRoom {
    #[default]
    HostWindow,
    Displays(Vec<DisplayRoom>),
}

/// A display a window may show on, in the desktop's points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayRoom {
    pub area: Rect,
    /// The part of it its bars leave windows.
    pub work: Rect,
    pub pixels_per_point: f32,
}

thread_local! {
    static ROOM: RefCell<WindowRoom> = const { RefCell::new(WindowRoom::HostWindow) };
}

/// Tells the root's apps where the windows they open are kept: on the displays while the session
/// shows a desktop (its editor hosts windows), else in the host's window.
/// Says whether that changed.
pub(crate) fn set_window_room(room: WindowRoom) -> bool {
    ROOM.with_borrow_mut(|held| {
        let changed = *held != room;
        *held = room;
        changed
    })
}

/// The smallest a window shrinks to from below in the host's window before it moves up
/// instead (`clamped`).
const SHRINK_TO: f32 = 160.0;

/// `rect` kept wholly within `room`: as wide and as tall as it at most, and shrunk from below to
/// what is left under its top while that leaves at least `SHRINK_TO` of it, else moved up so
/// it does not cover the opener above it.
pub(crate) fn clamped(rect: Rect, room: Rect) -> Rect {
    let size = rect.size().min(room.size()).max(Vec2::ZERO);
    let x = rect.min.x.min(room.max.x - size.x).max(room.min.x);
    let below = room.max.y - rect.min.y.max(room.min.y);
    let (y, height) = match below >= size.y.min(SHRINK_TO) {
        true => (rect.min.y.max(room.min.y), size.y.min(below)),
        false => ((room.max.y - size.y).max(room.min.y), size.y),
    };
    Rect::from_min_size(pos2(x, y), vec2(size.x, height))
}

/// Shows each of `windows` but the one `moving` where it is wanted, kept where the root keeps its
/// windows (`set_window_room`). On the displays, within the work area of the one it is mostly
/// on (`DisplayRoom::work`), as be-host's desktop keeps one clear of its bars: fitted to it
/// where it is inset, its grip on it. In the host's window, one never moved wholly within it
/// (`clamped`), and one the person moved with its grip on it. `areas` gives each window's
/// displays with their work areas, in order (`areas_of`). Answers whether any moved.
pub(crate) fn keep_in_work_areas(
    windows: &mut [Floating],
    moving: Option<ViewId>,
    areas: &[Vec<(Rect, Rect)>],
) -> bool {
    let in_host_window = ROOM.with_borrow(|room| *room == WindowRoom::HostWindow);
    let of: Vec<(ViewId, Vec<(Rect, Rect)>)> = windows
        .iter()
        .map(|window| window.view)
        .zip(areas.iter().cloned())
        .collect();
    let moving_at = moving.and_then(|view| windows.iter().position(|window| window.view == view));
    let mut kept = false;
    if in_host_window {
        for (index, window) in windows.iter_mut().enumerate() {
            if window.moved || window.pinned() || window.fullscreen() || Some(index) == moving_at {
                continue;
            }
            let to = clamped(window.wanted, window.bounds);
            if to != window.rect {
                window.show_at(to);
                kept = true;
            }
        }
    }
    // One clamped is on no display of the stack's, which leaves it alone.
    let stacked = be_sdk_window_stack::keep_in_work_areas(windows, moving_at, |window| {
        if in_host_window && !window.moved {
            return Vec::new();
        }
        of.iter()
            .find(|(view, _)| *view == window.view)
            .map_or_else(|| areas_of(window), |(_, areas)| areas.clone())
    });
    kept || stacked
}

/// A window keeps a size it can be laid out at, where it is wanted too.
fn keep_a_size(window: &mut Floating) {
    let size = vec2(window.rect.width().max(1.0), window.rect.height().max(1.0));
    if size != window.rect.size() {
        window.set_rect(Rect::from_min_size(window.rect.min, size));
    }
}

#[cfg(test)]
mod tests;
