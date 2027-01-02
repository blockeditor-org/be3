use std::cell::{Cell, RefCell};
use std::time::Instant;

use beui_types::{JUMP_LEAST, Jump, Key, KeyPress};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use super::picture::{BEYOND, Picture};
use crate::dom::{Listener, listen};

/// Of a box that lies over another and takes nothing of its room.
const OVER: [(&str, &str); 8] = [
    ("position", "absolute"),
    ("inset", "0"),
    ("width", "100%"),
    ("height", "100%"),
    ("margin", "0"),
    ("overflow", "hidden"),
    ("max-width", "none"),
    ("max-height", "none"),
];

thread_local! {
    /// Whether a key held repeats, or a pointer that is down moves, which a scroll keeps up with.
    static HELD: Cell<bool> = const { Cell::new(false) };
    /// The scrolls around what the keyboard went to since the last frame, each from where it was.
    static FOCUSED: RefCell<Vec<Around>> = RefCell::default();
    static RUNNING: RefCell<Vec<Running>> = RefCell::default();
    /// When each scroll was first laid out, in seconds since `EPOCH`.
    static STANDS: js_sys::WeakMap = js_sys::WeakMap::new();
    /// Where each scroll was when it was first laid out or last said that it moved, across and down.
    static SCROLLED: js_sys::WeakMap = js_sys::WeakMap::new();
    static EPOCH: Instant = crate::frame::now();
}

struct Running {
    scroll: web_sys::Element,
    live: web_sys::Element,
    horizontal: bool,
    jump: Jump,
    began: Instant,
    /// The offset that the old picture is of, and the one that was gone to.
    from: f32,
    to: f32,
    old: Picture,
    /// From its first frame on.
    shown: Option<Shown>,
}

/// What lies over what a scroll shows, and holds the two pictures.
struct Shown {
    over: web_sys::HtmlElement,
    live: web_sys::Element,
    new: Picture,
    /// The offset the new picture was made at.
    at: f32,
    changes: Option<web_sys::MutationObserver>,
    _changed: Closure<dyn FnMut()>,
    written: String,
}

pub(super) fn taken(press: KeyPress) -> bool {
    // The browser carries a selection on by them, or leaves them be.
    if press.modifiers.shift && press.key != Key::Space {
        return true;
    }
    let takes = match press.key {
        Key::Space => "input, textarea, select, button, summary, audio, video, [contenteditable]",
        _ => "input, textarea, select, audio, video, [contenteditable]",
    };
    crate::dom::document()
        .and_then(|document| document.active_element())
        .is_some_and(|focused| focused.matches(takes).unwrap_or(false))
}

fn seconds(at: Instant) -> f64 {
    EPOCH.with(|epoch| at.saturating_duration_since(*epoch).as_secs_f64())
}

pub(super) fn stands(scroll: &web_sys::Element) {
    STANDS.with(|stands| {
        if !stands.has(scroll) {
            stands.set(scroll, &JsValue::from_f64(seconds(crate::frame::now())));
            note(scroll);
        }
    });
}

/// Whether `scroll` was drawn before this frame, so that there is something to show the way from.
fn stood(scroll: &web_sys::Element) -> bool {
    let since = STANDS.with(|stands| stands.get(scroll)).as_f64();
    since.is_some_and(|since| seconds(crate::frame::now()) > since)
}

fn offset(scroll: &web_sys::Element, horizontal: bool) -> f32 {
    match horizontal {
        true => scroll.scroll_left() as f32,
        false => scroll.scroll_top() as f32,
    }
}

fn set_offset(scroll: &web_sys::Element, horizontal: bool, offset: f32) {
    match horizontal {
        true => scroll.set_scroll_left(offset.round() as i32),
        false => scroll.set_scroll_top(offset.round() as i32),
    }
}

fn view(scroll: &web_sys::Element, horizontal: bool) -> f32 {
    match horizontal {
        true => scroll.client_width() as f32,
        false => scroll.client_height() as f32,
    }
}

pub(super) fn show(scroll: &web_sys::Element, horizontal: bool, from: f32) {
    note(scroll);
    if !crate::page::motion().animates() || !stood(scroll) || HELD.with(Cell::get) {
        drop(take(scroll));
        return;
    }
    let to = offset(scroll, horizontal);
    // One under way is at its place, which this one goes on from, and one yet to show goes on.
    let (from, old) = match take(scroll) {
        Some(held) if held.shown.is_none() && held.horizontal == horizontal => {
            (held.from, Some(held.old))
        }
        _ => (from, None),
    };
    let by = to - from;
    if by.abs() < JUMP_LEAST {
        return;
    }
    let Some(live) = scroll.first_element_child() else {
        return;
    };
    let old = old.or_else(|| {
        // What sticks is where it was only while what it is in is there.
        set_offset(scroll, horizontal, from);
        let old = Picture::of(scroll, &live);
        set_offset(scroll, horizontal, to);
        old
    });
    let Some(old) = old else {
        return;
    };
    let running = Running {
        scroll: scroll.clone(),
        live,
        horizontal,
        jump: Jump::new(by, view(scroll, horizontal), BEYOND),
        began: crate::frame::now(),
        from,
        to,
        old,
        shown: None,
    };
    RUNNING.with(|held| held.borrow_mut().push(running));
    crate::frame::request_frame();
}

fn take(scroll: &web_sys::Element) -> Option<Running> {
    RUNNING.with(|running| {
        let mut running = running.borrow_mut();
        let at = running.iter().position(|held| held.scroll == *scroll)?;
        Some(running.swap_remove(at))
    })
}

/// Moves the pictures of the scrolls on their way, and says whether any still is.
pub(crate) fn step() -> bool {
    for around in FOCUSED.with(RefCell::take) {
        around.show();
    }
    let now = crate::frame::now();
    let mut running = RUNNING.with(RefCell::take);
    running.retain_mut(|held| held.step(now).is_some());
    RUNNING.with(|held| {
        let mut held = held.borrow_mut();
        held.extend(running);
        !held.is_empty()
    })
}

fn style(element: &web_sys::HtmlElement, properties: &[(&str, &str)]) {
    for (property, value) in properties {
        let _ = element.style().set_property(property, value);
    }
}

/// Makes `over` as large as what a scroll shows, without taking room from what that holds.
fn size_over(over: &web_sys::HtmlElement, (wide, high): (i32, i32)) {
    for (property, length) in [
        ("width", wide),
        ("height", high),
        ("margin-right", -wide),
        ("margin-bottom", -high),
    ] {
        style(over, &[(property, &format!("{length}px"))]);
    }
}

impl Shown {
    fn start(scroll: &web_sys::Element, live: &web_sys::Element, old: &Picture) -> Option<Self> {
        let new = Picture::of(scroll, live)?;
        let over: web_sys::HtmlElement = crate::dom::document()?
            .create_element("div")
            .ok()?
            .dyn_into()
            .ok()?;
        for (name, value) in [("inert", ""), ("aria-hidden", "true")] {
            let _ = over.set_attribute(name, value);
        }
        style(
            &over,
            &[
                ("position", "sticky"),
                ("top", "0"),
                ("left", "0"),
                ("grid-area", "1 / 1"),
                ("place-self", "start"),
                ("overflow", "hidden"),
                ("overflow-anchor", "none"),
                ("pointer-events", "none"),
            ],
        );
        size_over(&over, (scroll.client_width(), scroll.client_height()));
        for picture in [old, &new] {
            style(&picture.element, &OVER);
            let _ = over.append_child(&picture.element);
        }
        let _ = scroll.append_child(&over);
        let _ = live.set_attribute("data-beui-lent", "");
        let changed = Closure::<dyn FnMut()>::new(|| {});
        let shown = Self {
            over,
            live: live.clone(),
            new,
            at: 0.0,
            changes: changes(live, &changed),
            _changed: changed,
            written: String::new(),
        };
        Some(shown)
    }

    /// Makes the new picture again if what it is of changed, or went out of it.
    fn follow(&mut self, scroll: &web_sys::Element, at: f32) -> Option<()> {
        let changed = (self.changes.as_ref()).is_some_and(|held| held.take_records().length() > 0);
        if !changed && (at - self.at).abs() < BEYOND / 2.0 {
            return Some(());
        }
        let new = Picture::of(scroll, &self.live)?;
        style(&new.element, &OVER);
        let _ = self.new.element.replace_with_with_node_1(&new.element);
        self.new = new;
        self.at = at;
        self.written.clear();
        self.new.settle().then_some(())
    }
}

/// Hears of whatever changes within `source`.
fn changes(
    source: &web_sys::Element,
    changed: &Closure<dyn FnMut()>,
) -> Option<web_sys::MutationObserver> {
    let observer = web_sys::MutationObserver::new(changed.as_ref().unchecked_ref()).ok()?;
    let options = web_sys::MutationObserverInit::new();
    options.set_subtree(true);
    options.set_child_list(true);
    options.set_attributes(true);
    options.set_character_data(true);
    observer.observe_with_options(source, &options).ok()?;
    Some(observer)
}

impl Drop for Shown {
    fn drop(&mut self) {
        if let Some(changes) = &self.changes {
            changes.disconnect();
        }
        self.over.remove();
        let _ = self.live.remove_attribute("data-beui-lent");
    }
}

impl Running {
    /// `None` once what is shown is at its place.
    fn step(&mut self, now: Instant) -> Option<()> {
        let elapsed = now.saturating_duration_since(self.began);
        let moved = self.jump.at(elapsed)?;
        if !self.scroll.is_connected() || !crate::page::motion().animates() {
            return None;
        }
        let at = offset(&self.scroll, self.horizontal);
        let shown = match &mut self.shown {
            Some(shown) => {
                shown.follow(&self.scroll, at)?;
                shown
            }
            None => {
                let mut shown = Shown::start(&self.scroll, &self.live, &self.old)?;
                shown.at = at;
                let settled = self.old.settle() && shown.new.settle();
                let shown = self.shown.insert(shown);
                if !settled {
                    return None;
                }
                shown
            }
        };
        let size = (self.scroll.client_width(), self.scroll.client_height());
        let view = view(&self.scroll, self.horizontal);
        let old = moved.old - (at - self.to);
        let apart = moved.new - old;
        if !self.jump.fades() && apart.abs() > view + BEYOND {
            return None;
        }
        let written = format!("{size:?} {at} {old} {moved:?}");
        // A page whose clock stands still is to come to rest: nothing is written twice.
        if shown.written == written {
            return Some(());
        }
        shown.written = written;
        set_offset(&shown.new.element, self.horizontal, at);
        size_over(&shown.over, size);
        // What the new picture shows too, the old one doesn't: drawn twice it would be bolder. What
        // lies between them, the one before shows at its end.
        let (hidden, between) = match self.jump.fades() {
            true => (0.0, 0.0),
            false => ((view - apart.abs()).max(0.0), (apart.abs() - view).max(0.0)),
        };
        let clip = match (self.horizontal, apart >= 0.0) {
            (true, true) => format!("inset(0 {hidden}px 0 0)"),
            (true, false) => format!("inset(0 0 0 {hidden}px)"),
            (false, true) => format!("inset(0 0 {hidden}px 0)"),
            (false, false) => format!("inset({hidden}px 0 0 0)"),
        };
        let reaches = |more: bool| {
            let length = format!("calc(100% + {}px)", if more { between } else { 0.0 });
            match self.horizontal {
                true => [("width", length), ("height", "100%".to_owned())],
                false => [("width", "100%".to_owned()), ("height", length)],
            }
        };
        let moves = |by: f32| match self.horizontal {
            true => format!("translate({by}px, 0)"),
            false => format!("translate(0, {by}px)"),
        };
        for (picture, by, opacity, clip, first) in [
            (&self.old, old, moved.old_opacity, clip.as_str(), apart >= 0.0),
            (&shown.new, moved.new, moved.new_opacity, "none", apart < 0.0),
        ] {
            for (property, value) in &reaches(first) {
                style(&picture.element, &[(property, value)]);
            }
            style(
                &picture.element,
                &[
                    ("transform", &moves(by)),
                    ("opacity", &opacity.to_string()),
                    ("clip-path", clip),
                ],
            );
        }
        Some(())
    }
}

fn note(scroll: &web_sys::Element) {
    let at = js_sys::Array::of2(&scroll.scroll_left().into(), &scroll.scroll_top().into());
    SCROLLED.with(|scrolled| scrolled.set(scroll, &at));
}

/// Hears where the scrolls are, and what the person holds that they keep up with.
pub(crate) fn watch_document(document: &web_sys::Document) -> Vec<Listener> {
    let target: &web_sys::EventTarget = document.as_ref();
    let pointer = |name, held: fn(&web_sys::PointerEvent) -> bool| {
        listen(target, name, true, move |event: web_sys::PointerEvent| {
            HELD.with(|holds| holds.set(held(&event)));
        })
    };
    let key = |name| {
        listen(target, name, true, |event: web_sys::KeyboardEvent| {
            HELD.with(|holds| holds.set(event.repeat()));
        })
    };
    vec![
        listen(target, "scroll", true, |event: web_sys::Event| {
            let scrolled = event.target().and_then(|target| target.dyn_into().ok());
            if let Some(scroll) = scrolled {
                note(&scroll);
            }
        }),
        key("keydown"),
        key("keyup"),
        pointer("pointerdown", |_| false),
        pointer("pointermove", |event| event.buttons() != 0),
        pointer("pointerup", |_| false),
        pointer("pointercancel", |_| false),
    ]
}

/// The keyboard went to `element`, which the browser brings into view before or after it says so.
pub(crate) fn focused(element: &web_sys::Element) {
    let around = Around::before(element);
    FOCUSED.with(|focused| focused.borrow_mut().push(around));
    crate::frame::request_frame();
}

/// The browser's own scrolls around an element, and where each was, before the browser brings that
/// into view.
pub(crate) struct Around(Vec<(web_sys::Element, f32, f32)>);

impl Around {
    pub(crate) fn scrolls(element: &web_sys::Element) -> impl Iterator<Item = web_sys::Element> + use<> {
        let above = std::iter::successors(element.parent_element(), |at| at.parent_element());
        above.filter(|above| STANDS.with(|stands| stands.has(above)))
    }

    pub(crate) fn of(element: &web_sys::Element) -> Self {
        let at = |scroll: web_sys::Element| {
            let (across, down) = (scroll.scroll_left() as f32, scroll.scroll_top() as f32);
            (scroll, across, down)
        };
        Self(Self::scrolls(element).map(at).collect())
    }

    /// As each last said it was, for an element that the browser brought into view already.
    pub(crate) fn before(element: &web_sys::Element) -> Self {
        let said = |scroll: web_sys::Element| {
            let at = SCROLLED.with(|scrolled| scrolled.get(&scroll));
            let at = at.dyn_into::<js_sys::Array>().unwrap_or_default();
            let along = |index: u32| at.get(index).as_f64().unwrap_or(0.0) as f32;
            (scroll, along(0), along(1))
        };
        Self(Self::scrolls(element).map(said).collect())
    }

    /// Shows how each went from there.
    pub(crate) fn show(self) {
        for (scroll, across, down) in self.0 {
            if (offset(&scroll, false) - down).abs() >= JUMP_LEAST {
                show(&scroll, false, down);
            } else if (offset(&scroll, true) - across).abs() >= JUMP_LEAST {
                show(&scroll, true, across);
            }
        }
    }
}
