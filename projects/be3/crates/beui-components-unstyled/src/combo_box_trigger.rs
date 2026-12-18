use accesskit::{Node, Role};

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{CursorIcon, Key, KeyPress};

/// What a combo box trigger's face is drawn from.
#[derive(Clone, Copy)]
pub struct ComboBoxTriggerHandle {
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
}

/// The control that opens a combo box's list (a `Select`'s): read as a `ComboBox` with the
/// chosen option's `value` and whether its list is `expanded`. A press, Space or Enter reports
/// `on_click`, which opens or closes the list. While the list is closed, Up, Down, Home and
/// End report `on_step` with the key, to open it with the highlight moved that way
/// (projects/be3/guides/beui_keyboard.md, Control conventions); while it is open they are the list's.
#[component]
pub fn ComboBoxTrigger(
    #[prop(default = ComponentRef::new())] api: ComponentRef<ComboBoxTriggerApi>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = None)] value: Prop<Option<String>>,
    #[prop(default = false)] expanded: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    on_click: Callback<()>,
    on_step: Callback<Key>,
    #[prop(children)] content: Render<ComboBoxTriggerHandle, NodeId>,
) -> NodeId {
    let hovered = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let (by_pointer, by_key) = crate::press::pressed_by_either(active);
    let disabled = create_memo(move || disabled.get());
    let expanded = create_memo(move || expanded.get());
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::ComboBox);
        label.with(|label| {
            if !label.is_empty() {
                node.set_label(label.clone());
            }
        });
        if let Some(value) = value.get() {
            node.set_value(value);
        }
        node.set_expanded(expanded.get());
        if disabled.get() {
            node.set_disabled();
        }
        node
    }));
    api.fill(ComboBoxTriggerApi {
        hovered: hovered.read_only(),
        focused: focused.read_only(),
    });
    let face = content.call(ComboBoxTriggerHandle {
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
        disabled,
    });
    let click = move || {
        if !disabled.get_untracked() {
            on_click.call(());
        }
    };
    let keys = move |press: KeyPress| {
        let plain = !press.modifiers.ctrl && !press.modifiers.alt;
        let steps = matches!(
            press.key,
            Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End
        );
        if !plain || !steps || expanded.get_untracked() || disabled.get_untracked() {
            return false;
        }
        if press.pressed {
            on_step.call(press.key);
        }
        true
    };
    let press = crate::Press::new().on_click(click);
    let gesture = press.on_pressed_change(by_pointer);
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            focusable=true
            tab_stop={move || !disabled.get()}
            cursor=CursorIcon::PointingHand
            on_focus_change={focused}
            on_activate_change={by_key}
            on_activate={click.clone()}
            on_key={keys}
            on_hover_change={hovered}
        >
            {face}
        </Interactive>
    }
}

/// A `ComboBoxTrigger`'s state, for tests (`document.api`).
#[derive(Clone, Copy)]
pub struct ComboBoxTriggerApi {
    hovered: ReadSignal<bool>,
    focused: ReadSignal<bool>,
}

impl ComboBoxTriggerApi {
    pub fn hovered(&self) -> ReadSignal<bool> {
        self.hovered
    }

    pub fn focused(&self) -> ReadSignal<bool> {
        self.focused
    }
}
