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

impl NumberDrag {
    fn applied(self, start: f64, points: f64) -> Option<f64> {
        match self {
            NumberDrag::Off => None,
            NumberDrag::Linear { speed } => Some(start + points * speed),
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
    drag: NumberDrag,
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
        self.text
            .set(format_number(value, self.decimals.get_untracked()));
    }

    fn open(&self) {
        if !self.disabled.get_untracked() {
            self.editing.set(true);
        }
    }

    fn typed(&self) -> Option<f64> {
        let typed = self.text.with_untracked(|text| parse(text));
        typed.map(|typed| typed.clamp(self.min, self.max))
    }

    fn finish(&self, keep: bool) {
        if !self.editing.get_untracked() {
            return;
        }
        self.editing.set(false);
        match self.typed().filter(|_| keep) {
            Some(typed) => {
                self.show(typed);
                self.value.update(|held| *held = typed);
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
    #[prop(default = NumberDrag::Linear { speed: 1.0 })] drag: NumberDrag,
    #[prop(default = None)] decimals: Prop<Option<u32>>,
    on_preview: Callback<Option<f64>>,
    on_scrub: Callback<ValueDrag>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let decimals = create_memo(move || decimals.get());
    let disabled = create_memo(move || disabled.get());
    let text = create_linked_signal(move |typed: Option<&String>| {
        let next = value.get();
        match typed {
            Some(typed) if parse(typed) == Some(next) => typed.clone(),
            _ => format_number(next, decimals.get_untracked()),
        }
    });
    let label = create_memo(move || label.get());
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
        drag,
        disabled,
        text,
        editing: create_signal(false),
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
        let Some(next) = drag.applied(start, f64::from(points)) else {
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
                        cursor={move || match drag != NumberDrag::Off && !disabled.get() {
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
