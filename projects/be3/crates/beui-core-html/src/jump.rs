//! How a scroll that went somewhere someone asked to see shows it, as natively
//! (`beui_types::Jump`): two copies of what it holds, one scrolled as it was and one as it is, move over
//! it, while what it holds is drawn at opacity 0 (`[data-beui-lent]`), at its place, and keeps its
//! input, its focus and its measures.

use beui_types::Direction;

use crate::node::NodeId;

/// Whether what has the focus is typed in, and has the keys a scroll would take.
pub fn typed_in() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::dom::document()
        .and_then(|document| document.active_element())
        .is_some_and(|focused| {
            let fields = "input, textarea, select, [contenteditable]";
            focused.matches(fields).unwrap_or(false)
        });
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// The element of `scroll` is laid out: from a moment later on it shows how it goes anywhere.
pub fn stands(scroll: NodeId) {
    #[cfg(target_arch = "wasm32")]
    if let Some(element) = crate::dom::element(scroll) {
        web::stands(&element);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = scroll;
}

/// The element of `scroll`, which was at `from` along `direction`, was scrolled to somewhere someone
/// asked to see: shows how it went, unless it keeps up with a hand.
pub fn show(scroll: NodeId, direction: Direction, from: f32) {
    #[cfg(target_arch = "wasm32")]
    if let Some(element) = crate::dom::element(scroll) {
        web::show(&element, direction == Direction::Horizontal, from);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (scroll, direction, from);
}

#[cfg(target_arch = "wasm32")]
pub(crate) use web::{Around, focused, step, watch_document};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::time::Instant;

    use beui_types::{JUMP_LEAST, JUMP_SETTLES, Jump, KeepsUp};
    use wasm_bindgen::{JsCast, JsValue};

    use crate::dom::{Listener, listen};
    use crate::replica::Copied;

    /// How many pictures may be in one another where jumps come one on the other.
    const DEEPEST: u8 = 3;
    /// Of a box that lies over another and takes nothing of its room.
    const OVER: [(&str, &str); 6] = [
        ("position", "absolute"),
        ("inset", "0"),
        ("width", "100%"),
        ("height", "100%"),
        ("margin", "0"),
        ("overflow", "hidden"),
    ];

    thread_local! {
        static KEEPS_UP: Cell<KeepsUp> = const { Cell::new(KeepsUp::No) };
        /// The scrolls around what the keyboard went to since the last frame, each from where it was.
        static FOCUSED: RefCell<Vec<Around>> = RefCell::default();
        static RUNNING: RefCell<Vec<Running>> = RefCell::default();
        /// When each scroll was first laid out, in seconds since `EPOCH`.
        static STANDS: js_sys::WeakMap = js_sys::WeakMap::new();
        /// Where each scroll that moved was when it last said so, across and down.
        static SCROLLED: js_sys::WeakMap = js_sys::WeakMap::new();
        static EPOCH: Instant = crate::frame::now();
    }

    struct Running {
        scroll: web_sys::Element,
        horizontal: bool,
        jump: Jump,
        began: Instant,
        /// The offset that the old picture is of, and the one that was gone to.
        from: f32,
        to: f32,
        /// The box over what the scroll shows, which the two pictures are in.
        over: web_sys::HtmlElement,
        old: web_sys::HtmlElement,
        new: web_sys::HtmlElement,
        /// How many pictures are in the old one.
        depth: u8,
        live: web_sys::Element,
        copied: Copied,
        shown: String,
    }

    fn seconds(at: Instant) -> f64 {
        EPOCH.with(|epoch| at.saturating_duration_since(*epoch).as_secs_f64())
    }

    pub(super) fn stands(scroll: &web_sys::Element) {
        STANDS.with(|stands| {
            if !stands.has(scroll) {
                stands.set(scroll, &JsValue::from_f64(seconds(crate::frame::now())));
            }
        });
    }

    fn stood(scroll: &web_sys::Element) -> bool {
        let since = STANDS.with(|stands| stands.get(scroll)).as_f64();
        since.is_some_and(|since| {
            seconds(crate::frame::now()) - since >= JUMP_SETTLES.as_secs_f64()
        })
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

    fn keeps_up(scroll: &web_sys::Element) -> bool {
        match KEEPS_UP.with(Cell::get) {
            KeepsUp::No => false,
            KeepsUp::Held => true,
            KeepsUp::Typing => crate::dom::document()
                .and_then(|document| document.active_element())
                .is_some_and(|focused| scroll.contains(Some(focused.as_ref()))),
        }
    }

    pub(super) fn show(scroll: &web_sys::Element, horizontal: bool, from: f32) {
        note(scroll);
        if !crate::page::motion().animates() || !stood(scroll) || keeps_up(scroll) {
            return;
        }
        let now = crate::frame::now();
        let to = offset(scroll, horizontal);
        let view = match horizontal {
            true => scroll.client_width(),
            false => scroll.client_height(),
        } as f32;
        let held = take(scroll);
        let started = match held {
            Some(held) if now.saturating_duration_since(held.began) < JUMP_SETTLES => Some(held),
            held => {
                if (to - from).abs() < JUMP_LEAST {
                    RUNNING.with(|running| running.borrow_mut().extend(held));
                    return;
                }
                let elapsed = |held: &Running| now.saturating_duration_since(held.began);
                let off = (held.as_ref())
                    .filter(|held| !held.jump.fades())
                    .and_then(|held| held.jump.at(elapsed(held)))
                    .map_or(0.0, |shows| shows.new);
                let shown = held.map(|held| (held.over.clone(), held.depth));
                Running::start(scroll, horizontal, (from, off), shown, now)
            }
        };
        let Some(mut running) = started else {
            return;
        };
        running.to = to;
        running.jump = Jump::new(to - running.from, view);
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
        running.retain_mut(|held| held.step(now));
        RUNNING.with(|held| {
            let mut held = held.borrow_mut();
            held.extend(running);
            !held.is_empty()
        })
    }

    fn div(document: &web_sys::Document) -> Option<web_sys::HtmlElement> {
        document.create_element("div").ok()?.dyn_into().ok()
    }

    fn style(element: &web_sys::HtmlElement, properties: &[(&str, &str)]) {
        for (property, value) in properties {
            let _ = element.style().set_property(property, value);
        }
    }

    /// The scroll's own element, holding nothing, as large as what it shows.
    fn view(scroll: &web_sys::Element) -> Option<web_sys::HtmlElement> {
        let copied = scroll.clone_node_with_deep(false).ok()?;
        let copied: web_sys::HtmlElement = copied.dyn_into().ok()?;
        for name in ["id", "data-testid", "data-beui-lent", "tabindex", "role"] {
            let _ = copied.remove_attribute(name);
        }
        style(&copied, &OVER);
        style(&copied, &[("max-width", "none"), ("max-height", "none")]);
        Some(copied)
    }

    impl Running {
        /// With the old picture of what `scroll` held at the offset `from`, or of what it shows
        /// instead: the pictures of the jump under way, which moved that `off` from its place.
        fn start(
            scroll: &web_sys::Element,
            horizontal: bool,
            (from, off): (f32, f32),
            shows: Option<(web_sys::HtmlElement, u8)>,
            now: Instant,
        ) -> Option<Self> {
            let document = crate::dom::document()?;
            let live = scroll.first_element_child()?;
            let (over, new) = (div(&document)?, view(scroll)?);
            let (old, depth) = match &shows {
                Some((pictures, depth)) => {
                    if *depth >= DEEPEST && let Some(oldest) = pictures.first_element_child() {
                        oldest.remove();
                    }
                    style(pictures, &OVER);
                    (pictures.clone(), depth + 1)
                }
                None => (view(scroll)?, 0),
            };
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
            let _ = over.append_child(&old);
            let _ = over.append_child(&new);
            let _ = scroll.append_child(&over);
            if shows.is_none() {
                crate::replica::copy(&old, &live);
                set_offset(&old, horizontal, from);
            }
            let _ = live.set_attribute("data-beui-lent", "");
            let copied = Copied::new(&new, &live);
            Some(Self {
                scroll: scroll.clone(),
                horizontal,
                jump: Jump::new(0.0, 0.0),
                began: now,
                from: from - off,
                to: from,
                over,
                old,
                new,
                depth,
                live,
                copied,
                shown: String::new(),
            })
        }

        fn step(&mut self, now: Instant) -> bool {
            let elapsed = now.saturating_duration_since(self.began);
            let Some(shows) = self.jump.at(elapsed).filter(|_| {
                self.scroll.is_connected() && crate::page::motion().animates()
            }) else {
                return false;
            };
            self.copied.follow();
            let (wide, high) = (self.scroll.client_width(), self.scroll.client_height());
            let at = offset(&self.scroll, self.horizontal);
            let view = if self.horizontal { wide } else { high } as f32;
            let old = shows.old - (at - self.to);
            let shown = format!("{wide} {high} {old} {shows:?}");
            if offset(&self.new, self.horizontal) != at {
                set_offset(&self.new, self.horizontal, at);
            }
            // A page whose clock stands still is to come to rest: nothing is written twice.
            if std::mem::replace(&mut self.shown, shown.clone()) == shown {
                return true;
            }
            let pixels = |length: f32| format!("{length}px");
            let box_at = [
                ("width", pixels(wide as f32)),
                ("height", pixels(high as f32)),
                // It takes no room from what the scroll holds.
                ("margin-right", pixels(-wide as f32)),
                ("margin-bottom", pixels(-high as f32)),
            ];
            for (property, value) in &box_at {
                style(&self.over, &[(property, value)]);
            }
            // What the new picture shows too, the old one doesn't: drawn twice it would be bolder.
            let apart = shows.new - old;
            let hidden = match self.jump.fades() {
                true => 0.0,
                false => (view - apart.abs()).max(0.0),
            };
            let clip = match (self.horizontal, apart >= 0.0) {
                (true, true) => format!("inset(0 {hidden}px 0 0)"),
                (true, false) => format!("inset(0 0 0 {hidden}px)"),
                (false, true) => format!("inset(0 0 {hidden}px 0)"),
                (false, false) => format!("inset({hidden}px 0 0 0)"),
            };
            let moved = |by: f32| match self.horizontal {
                true => format!("translate({by}px, 0)"),
                false => format!("translate(0, {by}px)"),
            };
            style(
                &self.old,
                &[
                    ("transform", &moved(old)),
                    ("opacity", &shows.old_opacity.to_string()),
                    ("clip-path", &clip),
                ],
            );
            style(
                &self.new,
                &[
                    ("transform", &moved(shows.new)),
                    ("opacity", &shows.new_opacity.to_string()),
                ],
            );
            true
        }
    }

    impl Drop for Running {
        fn drop(&mut self) {
            self.over.remove();
            let _ = self.live.remove_attribute("data-beui-lent");
        }
    }

    fn note(scroll: &web_sys::Element) {
        let at = js_sys::Array::of2(&scroll.scroll_left().into(), &scroll.scroll_top().into());
        SCROLLED.with(|scrolled| scrolled.set(scroll, &at));
    }

    /// Hears where the scrolls are, and what the person does that they keep up with.
    pub(crate) fn watch_document(document: &web_sys::Document) -> Vec<Listener> {
        let target: &web_sys::EventTarget = document.as_ref();
        let keeps = |keeps| KEEPS_UP.with(|held| held.set(keeps));
        let typed = || {
            KEEPS_UP.with(|held| {
                if held.get() == KeepsUp::No {
                    held.set(KeepsUp::Typing);
                }
            });
        };
        let pointer = |name, held: fn(&web_sys::PointerEvent) -> bool| {
            listen(target, name, true, move |event: web_sys::PointerEvent| {
                keeps(match held(&event) {
                    true => KeepsUp::Held,
                    false => KeepsUp::No,
                });
            })
        };
        vec![
            listen(target, "scroll", true, |event: web_sys::Event| {
                let scrolled = event.target().and_then(|target| target.dyn_into().ok());
                if let Some(scroll) = scrolled {
                    note(&scroll);
                }
            }),
            listen(target, "keydown", true, move |event: web_sys::KeyboardEvent| {
                if let Some(key) = beui_web_input::keys::key(&event) {
                    keeps(KeepsUp::of_key(key, event.repeat(), super::typed_in()));
                }
            }),
            listen(target, "beforeinput", true, move |_: web_sys::Event| typed()),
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
        fn scrolls(element: &web_sys::Element) -> impl Iterator<Item = web_sys::Element> + use<> {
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
                let Ok(at) = at.dyn_into::<js_sys::Array>() else {
                    let (across, down) = (scroll.scroll_left() as f32, scroll.scroll_top() as f32);
                    return (scroll, across, down);
                };
                let along = |index: u32| at.get(index).as_f64().unwrap_or(0.0) as f32;
                (scroll, along(0), along(1))
            };
            Self(Self::scrolls(element).map(said).collect())
        }

        /// Shows how each went from there, but for what follows what someone types, as a list does
        /// whose field is typed in.
        pub(crate) fn show(self) {
            if KEEPS_UP.with(Cell::get) == KeepsUp::Typing {
                return;
            }
            for (scroll, across, down) in self.0 {
                if (offset(&scroll, false) - down).abs() >= JUMP_LEAST {
                    show(&scroll, false, down);
                } else if (offset(&scroll, true) - across).abs() >= JUMP_LEAST {
                    show(&scroll, true, across);
                }
            }
        }
    }
}
