use crate::actions::{Action, action_disabled, action_glyph, action_label, action_tooltip};
use accesskit::{HasPopup, Node, Role, Toggled};
use beui_view::types::icons::Glyph;

use beui_view::types::{CursorIcon, KeyPress, PointerPress};

use beui_view::escape::beui_html::{Node as HtmlNode, elements as html};
use beui_view::escape::html_escape;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::{CORE, Core};

/// The least an icon-only button's face measures each way, so it can be hit.
pub const ICON_BUTTON_HIT: f32 = 24.0;

#[derive(Clone, Copy)]
pub struct ButtonHandle {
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

#[derive(Clone, Copy)]
struct State {
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
}

#[component]
pub fn Button(
    #[prop(default = ComponentRef::new())] api: ComponentRef<ButtonApi>,
    #[prop(children)] content: Option<Render<ButtonHandle, NodeId>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = Role::Button)] role: Role,
    action: Option<Action>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] capture_presses: Prop<bool>,
    #[prop(default = true)] tab_stop: Prop<bool>,
    #[prop(default = true)] press_focus: Prop<bool>,
    /// Takes the focus when it becomes true (or starts true), and gives it up when it
    /// becomes false while the button holds it. Only a change acts: a `true` held
    /// while the person moves the focus away does not take it back, provided the prop
    /// notifies only on a change (a signal or memo does; a closure reading other signals
    /// re-runs on theirs).
    #[prop(default = false)]
    focus_request: Prop<bool>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] submit: bool,
    #[prop(default = CursorIcon::PointingHand)] cursor: CursorIcon,
    expanded: Option<Prop<bool>>,
    toggled: Option<Prop<bool>>,
    /// What the button opens (a menu, a dialog), as `PopupTrigger` says it.
    has_popup: Option<HasPopup>,
    /// A state read out after the button's name ("Not running"), which no tooltip shows,
    /// unlike `description`.
    #[prop(default = String::new())]
    status: Prop<String>,
    on_click: Callback<()>,
    on_click_at: Callback<PointerPress>,
    on_hover_move: Callback<PointerPress>,
    on_key: Callback<KeyPress, bool>,
    on_text: Callback<String>,
    on_focus_change: Callback<bool>,
) -> NodeId {
    let hovered = create_signal(false);
    let pointed = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let (by_pointer, by_key) = crate::press::pressed_by_either(active);
    let label = action_label(action.as_ref(), label);
    let glyph = action_glyph(action.as_ref(), glyph);
    let tooltip = action_tooltip(action.as_ref(), label.clone());
    let disabled = action_disabled(action.as_ref(), disabled);
    let disabled = create_memo(move || disabled.get());
    let label = create_memo(move || label.get());
    let glyph = create_memo(move || glyph.get());
    let icon_only = create_memo(move || icon_only.get());
    let expanded = expanded.map(|expanded| create_memo(move || expanded.get()));
    let toggled = toggled.map(|toggled| create_memo(move || toggled.get()));
    let description = create_memo(move || description.get());
    let tooltip = create_memo(move || {
        let quiet = !icon_only.get() || expanded.is_some_and(|expanded| expanded.get());
        let named = match quiet {
            true => String::new(),
            false => tooltip.get(),
        };
        description.with(
            |description| match (named.is_empty(), description.is_empty()) {
                (_, true) => named,
                (true, false) => description.clone(),
                (false, false) => format!("{named}\n{description}"),
            },
        )
    });
    debug_assert!(
        matches!(
            role,
            Role::Button | Role::DisclosureTriangle | Role::RadioButton | Role::Switch
        ),
        "a Button is a button, a disclosure triangle, a radio button or a switch; other roles \
         have components of their own (Link, CompositeItem, ComboBoxTrigger)"
    );
    let status = create_memo(move || status.get());
    component_accessibility(create_memo(move || {
        let mut node = Node::new(role);
        if !label.with(String::is_empty) {
            node.set_label(label.get());
        }
        let said = status.with(|status| {
            description.with(
                |description| match (description.is_empty(), status.is_empty()) {
                    (true, true) => String::new(),
                    (false, true) => description.clone(),
                    (true, false) => status.clone(),
                    (false, false) => format!("{description}, {status}"),
                },
            )
        });
        if !said.is_empty() {
            node.set_description(said);
        }
        if let Some(popup) = has_popup {
            node.set_has_popup(popup);
        }
        if let Some(expanded) = expanded {
            node.set_expanded(expanded.get());
        }
        if let Some(toggled) = toggled {
            node.set_toggled(Toggled::from(toggled.get()));
        }
        if disabled.get() {
            node.set_disabled();
        } else {
            node.clear_disabled();
        }
        node
    }));

    let content_node = content.map(|build| {
        build.call(ButtonHandle {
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

    let form = crate::form::form_submit().filter(|_| submit && CORE != Core::Html);
    let click = move || {
        if disabled.get_untracked() {
            return;
        }
        if let Some(action) = &action {
            action.run();
        }
        on_click.call(());
        if let Some(form) = form {
            form.call(());
        }
    };
    let key_click = click.clone();
    let click_at = move |press: PointerPress| {
        if disabled.get_untracked() {
            return;
        }
        on_click_at.call(press);
    };
    let tab_stop = Prop::dynamic(move || tab_stop.get() && !disabled.get());

    api.fill(ButtonApi(State {
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
    }));

    // A submit button on the HTML core is the browser's, which submits its form itself.
    let browser_activates = CORE == Core::Html && submit;
    let content_node = match browser_activates {
        true => Some(html_escape(move |escape| {
            crate::form::fill_cell(escape);
            let inner: Children<HtmlNode> = content_node
                .map(|child| escape.embed(child))
                .into_iter()
                .collect();
            view! {
                <html::Button r#type="submit" disabled={disabled}>{inner}</html::Button>
            }
        })),
        false => content_node,
    };
    let (key_active_change, key_click): (Callback<bool>, Callback<()>) = match browser_activates {
        true => (Callback::empty(), Callback::empty()),
        false => (by_key, Callback::new(move |()| key_click())),
    };
    let press = crate::Press::new().on_click(click).on_click_at(click_at);

    let gesture = press.on_pressed_change(by_pointer);
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            focusable=true
            tab_stop
            press_focus
            focused={focus_request}
            on_key={on_key}
            on_text={on_text}
            on_focus_change={move |has_focus: bool| {
                focused.set(has_focus);
                on_focus_change.call(has_focus);
            }}
            on_activate_change={key_active_change}
            on_activate={key_click}
            cursor
            capture_presses
            on_hover_change={hovered}
            on_hover_move={on_hover_move}
            on_pointed_change={pointed}
            children={content_node}
        />
    }
}

#[derive(Clone, Copy)]
pub struct ButtonApi(State);

impl ButtonApi {
    pub fn hovered(&self) -> ReadSignal<bool> {
        self.0.hovered
    }

    pub fn active(&self) -> ReadSignal<bool> {
        self.0.active
    }

    pub fn focused(&self) -> ReadSignal<bool> {
        self.0.focused
    }
}
