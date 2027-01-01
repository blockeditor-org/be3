use accesskit::{Node, Role};

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::value_drag::{DragReport, ValueDrag};
use beui_view::reactive::{KeyAt, KeyEvent};
use beui_view::types::KeyPhase;
use beui_view::types::Pos2;
use beui_view::types::{CursorIcon, Key, PointerPress};

#[derive(Clone, Copy, PartialEq)]
pub enum NumberDrag {
    Off,
    Linear { speed: f64 },
    Logarithmic { factor: f64 },
}

/// How a number is written and read where that is not as plain digits, such as `7%` for 0.07.
#[derive(Clone, Copy)]
pub struct NumberWords {
    pub write: Func<f64, String>,
    /// None where the text is no number.
    pub read: Func<String, Option<f64>>,
    /// Hears a text that reads as a number as it is kept, in place of `value`, for what it says
    /// besides the number.
    pub on_keep: Callback<String>,
}

impl NumberDrag {
    fn applied(self, start: f64, points: f64) -> Option<f64> {
        match self {
            NumberDrag::Off => None,
            NumberDrag::Linear { speed } => Some(tidied(start + points * speed, [start, speed])),
            NumberDrag::Logarithmic { factor } if factor > 1.0 => {
                let base = factor.ln();
                let exponent = start.max(f64::MIN_POSITIVE).ln() / base;
                Some(factor.powf(exponent + points))
            }
            NumberDrag::Logarithmic { .. } => None,
        }
    }
}

pub struct NumberInputScrubberHandle {
    pub text: ReadSignal<String>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
}

pub struct NumberInputFieldHandle {
    pub text: Binding<String>,
    pub editing: ReadSignal<bool>,
    pub disabled: Memo<bool>,
    pub on_submit: Callback<String>,
    pub on_focus_change: Callback<bool>,
}

/// What the parts of a number input share, found through context.
#[derive(Clone, Copy)]
struct NumberInputRoot {
    value: Binding<f64>,
    min: f64,
    max: f64,
    decimals: Memo<Option<u32>>,
    words: Option<NumberWords>,
    drag: Memo<NumberDrag>,
    disabled: Memo<bool>,
    text: Signal<String>,
    editing: Signal<bool>,
    /// Whether the number takes the focus back from the field.
    refocus: Signal<bool>,
    scrub: DragReport,
    on_preview: Callback<Option<f64>>,
}

impl NumberInputRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `NumberInput`"))
    }

    fn show(&self, value: f64) {
        let text = untrack(|| written(value, self.decimals.get(), self.words));
        self.text.set(text);
    }

    fn open(&self) {
        if !self.disabled.get_untracked() {
            self.editing.set(true);
        }
    }

    fn typed(&self) -> Option<f64> {
        let typed = self.text.with_untracked(|text| read(text, self.words));
        typed.map(|typed| typed.clamp(self.min, self.max))
    }

    fn finish(&self, keep: bool) {
        if !self.editing.get_untracked() {
            return;
        }
        self.editing.set(false);
        match self.typed().filter(|_| keep) {
            Some(typed) => {
                let text = self.text.get_untracked();
                self.show(typed);
                match self.words {
                    Some(words) => words.on_keep.call(text),
                    None => self.value.update(|held| *held = typed),
                }
            }
            None => self.show(self.value.get_untracked()),
        }
        self.on_preview.call(None);
    }
}

/// The root of a number shown as a [`NumberInputScrubber`] that a horizontal drag scrubs and a
/// click or Space/Enter turns into a [`NumberInputField`]; it lays out nothing itself. In the
/// field, Enter or losing the focus keeps the typed number, clamped to `min` and `max`; Escape
/// reverts it and returns the focus to the value. A scrub writes `value` on every move and
/// reports itself around those writes through `on_scrub` (`ValueDrag`).
#[component]
pub fn NumberInput(
    value: Binding<f64>,
    #[prop(default = f64::NEG_INFINITY)] min: f64,
    #[prop(default = f64::INFINITY)] max: f64,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = NumberDrag::Linear { speed: 1.0 })] drag: Prop<NumberDrag>,
    #[prop(default = None)] decimals: Prop<Option<u32>>,
    #[prop(default = None)] words: Option<NumberWords>,
    on_preview: Callback<Option<f64>>,
    on_scrub: Callback<ValueDrag>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let decimals = decimals.memo();
    let disabled = disabled.memo();
    let drag = drag.memo();
    let editing = create_signal(false);
    let text = create_linked_signal(move |typed: Option<&String>| {
        let next = value.get();
        let written = written(next, decimals.get_untracked(), words);
        // What says more than its number is as it was typed only while it is typed.
        let stays = words.is_none() || editing.get_untracked();
        match typed.filter(|typed| stays && untrack(|| read(typed, words)) == Some(next)) {
            Some(typed) => typed.clone(),
            None => written,
        }
    });
    let label = label.memo();
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::SpinButton);
        let label = label.get();
        if !label.is_empty() {
            node.set_label(label);
        }
        node.set_value(text.get());
        if disabled.get() {
            node.set_disabled();
        }
        node
    }));
    let root = NumberInputRoot {
        value,
        min,
        max,
        decimals,
        words,
        drag,
        disabled,
        text,
        editing,
        refocus: create_signal(false),
        scrub: DragReport::new(on_scrub),
        on_preview,
    };
    on_key(
        KeyAt::Node(component_node()),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event: KeyEvent| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            if !escaped || !root.editing.get_untracked() {
                return false;
            }
            root.refocus.set(true);
            root.finish(false);
            true
        },
    );
    provide_context(root);
    content.call()
}

/// The number of the [`NumberInput`] it is placed in, while it is not being typed: what a drag
/// scrubs and a click opens.
#[component]
pub fn NumberInputScrubber(
    #[prop(children)] face: Render<NumberInputScrubberHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let root = NumberInputRoot::of("NumberInputScrubber");
    let NumberInputRoot {
        value,
        drag,
        disabled,
        scrub,
        ..
    } = root;
    let hovered = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let held = StoredCell::new(None::<(Pos2, f64, bool)>);
    let pressed = move |press: PointerPress| {
        if !disabled.get_untracked() {
            held.set(Some((press.pos, value.get_untracked(), false)));
        }
    };
    let dragged = move |at: PointerPress| {
        let Some((origin, start, moved)) = held.get() else {
            return;
        };
        let points = at.pos.x - origin.x;
        let Some(next) = drag.get_untracked().applied(start, f64::from(points)) else {
            return;
        };
        held.set(Some((origin, start, true)));
        if !moved {
            scrub.start();
        }
        let next = next.clamp(root.min, root.max);
        root.show(next);
        value.set(next);
    };
    let clicked = move || match held.take() {
        Some((_, _, false)) => root.open(),
        Some((_, _, true)) => scrub.end(true),
        None => {}
    };
    // A scrub ends when the press does, whether or not the release counts as a click.
    let press_change = move |pressed: bool| {
        active.set(pressed);
        if !pressed && let Some((_, _, true)) = held.get() {
            held.set(None);
            scrub.end(true);
        }
    };
    let cancelled = move || {
        if let Some((_, start, true)) = held.take() {
            root.show(start);
            value.set(start);
            scrub.end(false);
        }
    };
    let press = crate::Press::new().on_press(pressed).on_click(clicked);
    let gesture = crate::Drag::new()
        .on_drag(dragged)
        .press(press.on_pressed_change(press_change).on_cancel(cancelled));
    let face = face.call(NumberInputScrubberHandle {
        text: root.text.read_only(),
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
        disabled,
    });
    view! {
        <KeepAlive>
            <Show value={move || !root.editing.get()}>
                <Kept>
                    <Interactive
                        presses={gesture.presses()}
                        on_pointer={gesture.on_pointer()}
                        focusable=true
                        tab_stop={move || !disabled.get()}
                        focused={root.refocus}
                        on_focus_change={move |has_focus: bool| {
                            focused.set(has_focus);
                            if !has_focus {
                                root.refocus.set(false);
                            }
                        }}
                        on_activate={move || root.open()}
                        cursor={move || match drag.get() != NumberDrag::Off && !disabled.get() {
                            true => CursorIcon::ResizeHorizontal,
                            false => CursorIcon::Default,
                        }}
                        capture_presses=true
                        on_hover_change={hovered}
                        children={Some(face)}
                    />
                </Kept>
            </Show>
        </KeepAlive>
    }
}

/// Where the number of the [`NumberInput`] it is placed in is typed, while it is: its face
/// places a `TextInput` that takes the focus while `editing`.
#[component]
pub fn NumberInputField(
    #[prop(children)] face: Render<NumberInputFieldHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let root = NumberInputRoot::of("NumberInputField");
    let NumberInputRoot { text, editing, .. } = root;
    let edited = move |typed: String| {
        if !editing.get_untracked() {
            return;
        }
        text.set(typed);
        root.on_preview.call(root.typed());
    };
    let face = face.call(NumberInputFieldHandle {
        text: Binding::new(text, edited),
        editing: editing.read_only(),
        disabled: root.disabled,
        on_submit: Callback::new(move |_: String| {
            root.refocus.set(true);
            root.finish(true);
        }),
        on_focus_change: Callback::new(move |focused: bool| {
            if !focused {
                root.finish(true);
            }
        }),
    });
    view! {
        <KeepAlive>
            <Show value={editing}>
                <Kept>{face}</Kept>
            </Show>
        </KeepAlive>
    }
}

/// `number` without the digits that reckoning in binary leaves far behind those of what it came `of`.
fn tidied(number: f64, of: [f64; 2]) -> f64 {
    let digits = |number: f64| {
        let text = number.to_string();
        text.split_once('.').map_or(0, |(_, rest)| rest.len())
    };
    let [start, speed] = of.map(digits);
    // The two more are for the parts of a point that a pointer goes.
    let places = start.max(speed) + 2;
    match places <= MAX_DECIMALS as usize {
        true => format!("{number:.places$}").parse().unwrap_or(number),
        false => number,
    }
}

fn read(text: &str, words: Option<NumberWords>) -> Option<f64> {
    match words {
        Some(words) => words.read.call(text.to_owned()),
        None => parse(text),
    }
}

fn written(value: f64, decimals: Option<u32>, words: Option<NumberWords>) -> String {
    match words {
        Some(words) => words.write.call(value),
        None => format_number(value, decimals),
    }
}

fn parse(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    match trimmed.is_empty() {
        true => None,
        false => trimmed
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite()),
    }
}

const MAX_DECIMALS: u32 = 15;

fn format_number(value: f64, decimals: Option<u32>) -> String {
    if !value.is_finite() {
        return String::new();
    }
    let decimals = decimals
        .map(|decimals| decimals.min(MAX_DECIMALS))
        .filter(|decimals| (value * 10f64.powi(*decimals as i32)).is_finite());
    let value = match decimals {
        Some(decimals) => {
            let factor = 10f64.powi(decimals as i32);
            (value * factor).round() / factor + 0.0
        }
        None => value,
    };
    if value == value.trunc() && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    match decimals {
        Some(decimals) => {
            let fixed = format!("{value:.0$}", decimals as usize);
            fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
        None => format!("{value}"),
    }
}
