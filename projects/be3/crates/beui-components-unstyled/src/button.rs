use crate::actions::{Action, action_disabled, action_glyph, action_label, action_tooltip};
use crate::collection::CollectionEntryRoot;
use crate::menu_popup::MenuRoot;
use crate::popover::PopoverRoot;
use accesskit::{HasPopup, Node, Role, Toggled};
use beui_view::types::icons::Glyph;

use beui_view::types::{CursorIcon, KeyPress, PointerPress};

use beui_view::escape::beui_html::{Node as HtmlNode, elements as html};
use beui_view::escape::html_escape;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::{CORE, Core};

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
    /// Whether what the button opens is open, for one that opens something.
    pub open: Option<Binding<bool>>,
}

impl ButtonHandle {
    pub fn is_open(&self) -> bool {
        self.open.is_some_and(|open| open.get())
    }
}

/// The root a button is placed in, before its popup, whose popup it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    Menu,
    Popover,
}

/// What a root tells the button that opens its popup.
#[derive(Clone, Copy)]
pub(crate) struct Trigger {
    pub(crate) open: Binding<bool>,
    /// Where the popup hangs from: filled with the button.
    pub(crate) node: NodeRef,
}

impl Opens {
    fn trigger(self) -> Trigger {
        match self {
            Opens::Menu => MenuRoot::of("Button").trigger(),
            Opens::Popover => PopoverRoot::of("Button").trigger(),
        }
    }

    fn popup(self) -> HasPopup {
        match self {
            Opens::Menu => HasPopup::Menu,
            Opens::Popover => HasPopup::Dialog,
        }
    }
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
    #[prop(children)] face: Option<Render<ButtonHandle, NodeId>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = Role::Button)] role: Role,
    action: Option<Action>,
    #[prop(default = false)] disabled: Prop<bool>,
    /// Keeps its presses from what it lies in. One in a `CollectionEntry` does so unasked.
    #[prop(default = false)]
    capture_presses: Prop<bool>,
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
    /// What a click opens and closes. A button that has an `on_click` or an `action` too does
    /// that on a click instead, and a secondary press or a finger held still opens it.
    opens: Option<Opens>,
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
    let capture_presses = match use_context::<CollectionEntryRoot>() {
        Some(_) => Prop::Static(true),
        None => capture_presses,
    };
    let trigger = opens.map(Opens::trigger);
    let expanded = expanded.or_else(|| trigger.map(|trigger| trigger.open.into_prop()));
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
         have components of their own (Link, CompositeEntry, ComboBoxTrigger)"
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
        if let Some(opens) = opens {
            node.set_has_popup(opens.popup());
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

    let content_node = face.map(|build| {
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
            open: trigger.map(|trigger| trigger.open),
        })
    });

    let form = crate::form::form_submit().filter(|_| submit && CORE != Core::Html);
    let acts = action.is_some() || !on_click.is_empty();
    let click = move || {
        if disabled.get_untracked() {
            return;
        }
        if let Some(trigger) = trigger.filter(|_| !acts) {
            trigger.open.update(|open| *open = !*open);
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
    let opened = match trigger.filter(|_| acts) {
        Some(trigger) => Callback::new(move |_: PointerPress| {
            if !disabled.get_untracked() {
                trigger.open.set(true);
            }
        }),
        None => Callback::empty(),
    };
    let press = crate::Press::new()
        .on_click(click)
        .on_click_at(click_at)
        .on_secondary_press(opened);

    let gesture = press.on_pressed_change(by_pointer);
    view! {
        <Interactive
            @node_ref={&trigger.map_or_else(NodeRef::new, |trigger| trigger.node)}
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
