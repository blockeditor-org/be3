use crate::actions::{Action, action_disabled, action_glyph, action_label, action_tooltip};
use crate::form::Posted;
use accesskit::{Node, Role, Toggled};
use beui_view::types::icons::Glyph;

use beui_view::types::CursorIcon;

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

pub struct ToggleHandle {
    pub checked: Binding<bool>,
    pub mixed: Memo<bool>,
    pub hovered: ReadSignal<bool>,
    pub pointed: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
    pub label: Memo<String>,
    pub glyph: Memo<Option<Glyph>>,
    pub icon_only: Memo<bool>,
    pub tooltip: Memo<String>,
}

#[component]
pub fn Toggle(
    #[prop(default = ComponentRef::new())] api: ComponentRef<ToggleApi>,
    checked: Binding<bool>,
    #[prop(default = false)] mixed: Prop<bool>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = Role::CheckBox)] role: Role,
    action: Option<Action>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] capture_presses: Prop<bool>,
    #[prop(default = true)] tab_stop: Prop<bool>,
    #[prop(default = true)] press_focus: Prop<bool>,
    #[prop(default = String::new())] name: Prop<String>,
    #[prop(children)] content: Option<Render<ToggleHandle, NodeId>>,
    accessibility: Option<Prop<Node>>,
) -> NodeId {
    let label = action_label(action.as_ref(), label);
    let glyph = action_glyph(action.as_ref(), glyph);
    let tooltip = action_tooltip(action.as_ref(), label.clone());
    let checked = match action.as_ref().and_then(Action::checked) {
        Some(pressed) => Binding::new(pressed, Callback::empty()),
        None => checked,
    };
    let disabled = action_disabled(action.as_ref(), disabled);
    let label = create_memo(move || label.get());
    let glyph = create_memo(move || glyph.get());
    let icon_only = create_memo(move || icon_only.get());
    let tooltip = create_memo(move || match icon_only.get() {
        true => tooltip.get(),
        false => String::new(),
    });
    let hovered = create_signal(false);
    let pointed = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let (by_pointer, by_key) = crate::press::pressed_by_either(active);
    let disabled = create_memo(move || disabled.get());
    let mixed = create_memo(move || mixed.get());

    let accessibility = accessibility.unwrap_or_else(|| Prop::Static(Node::new(role)));
    component_accessibility(create_memo(move || {
        let mut node = accessibility.get();
        if node.label().is_none() && !label.with(String::is_empty) {
            node.set_label(label.get());
        }
        node.set_toggled(match mixed.get() {
            true => Toggled::Mixed,
            false => Toggled::from(checked.get()),
        });
        if disabled.get() {
            node.set_disabled();
        } else {
            node.clear_disabled();
        }
        node
    }));

    let content_node = content.map(|build| {
        build.call(ToggleHandle {
            checked,
            mixed,
            hovered: hovered.read_only(),
            pointed: pointed.read_only(),
            active: active.read_only(),
            focused: focused.read_only(),
            disabled,
            label,
            glyph,
            icon_only,
            tooltip,
        })
    });

    let toggle_checked = move || {
        if disabled.get() {
            return;
        }
        let next = mixed.get() || !checked.get();
        checked.set(next);
        if let Some(action) = &action {
            action.run();
        }
    };
    let key_toggle = toggle_checked.clone();
    let tab_stop = Prop::dynamic(move || tab_stop.get() && !disabled.get());

    api.fill(ToggleApi(checked));

    let press = crate::Press::new().on_click(toggle_checked);
    let gesture = press.on_pressed_change(by_pointer);
    let toggle = view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            focusable=true
            tab_stop
            press_focus
            capture_presses
            on_focus_change={focused}
            on_activate_change={by_key}
            on_activate={key_toggle}
            cursor={move || match disabled.get() {
                true => CursorIcon::Default,
                false => CursorIcon::PointingHand,
            }}
            on_hover_change={hovered}
            on_pointed_change={pointed}
            children={content_node}
        />
    };
    let posted = create_memo(move || checked.get().then(|| "on".to_owned()));
    view! {
        <Posted name value={posted} disabled content={toggle} />
    }
}

#[derive(Clone, Copy)]
pub struct ToggleApi(Binding<bool>);

impl ToggleApi {
    pub fn checked(&self) -> Binding<bool> {
        self.0
    }
}
