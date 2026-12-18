use accesskit::{Node, Role};
use beui_view::types::icons::Glyph;

use beui_view::escape::beui_html::{Node as HtmlNode, elements as html};
use beui_view::escape::html_escape;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{CursorIcon, Key, KeyPress};
use beui_view::{CORE, Core};

/// What a link's face is drawn from.
#[derive(Clone, Copy)]
pub struct LinkHandle {
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
    pub label: Memo<String>,
    pub glyph: Memo<Option<Glyph>>,
}

/// A link: read as a `Link` with its URL, activated by a press or Enter (not Space), which
/// reports `on_click`. Given `href`, on the HTML core it is an `<a>` the browser follows (with no `href`
/// while disabled); natively the URL is only read out, and `on_click` acts.
#[component]
pub fn Link(
    #[prop(default = ComponentRef::new())] api: ComponentRef<LinkApi>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] href: Prop<Option<String>>,
    #[prop(default = false)] disabled: Prop<bool>,
    on_click: Callback<()>,
    #[prop(children)] content: Render<LinkHandle, NodeId>,
) -> NodeId {
    let hovered = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let (by_pointer, by_key) = crate::press::pressed_by_either(active);
    let disabled = create_memo(move || disabled.get());
    let label = create_memo(move || label.get());
    let glyph = create_memo(move || glyph.get());
    let href = create_memo(move || href.get());
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Link);
        label.with(|label| {
            if !label.is_empty() {
                node.set_label(label.clone());
            }
        });
        if let Some(url) = href.get() {
            node.set_url(url);
        }
        if disabled.get() {
            node.set_disabled();
        }
        node
    }));
    api.fill(LinkApi {
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
    });
    let face = content.call(LinkHandle {
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
        disabled,
        label,
        glyph,
    });
    let click = move || {
        if !disabled.get_untracked() {
            on_click.call(());
        }
    };
    // On the HTML core a link with a URL is the browser's `<a>`, which it activates itself.
    let browser = CORE == Core::Html && untrack(|| href.with(Option::is_some));
    let face = match browser {
        true => html_escape(move |escape| {
            crate::form::fill_cell(escape);
            let inner: Children<HtmlNode> = std::iter::once(escape.embed(face)).collect();
            view! {
                <html::A href={move || href.get().filter(|_| !disabled.get())}>{inner}</html::A>
            }
        }),
        false => face,
    };
    // Enter follows a link; Space does not (it scrolls the page, as in a browser).
    let entered = StoredCell::new(false);
    let keys = move |press: KeyPress| {
        if press.pressed && matches!(press.key, Key::Enter | Key::Space) {
            entered.set(press.key == Key::Enter);
        }
        false
    };
    let (key_active_change, key_click): (Callback<bool>, Callback<()>) = match browser {
        true => (Callback::empty(), Callback::empty()),
        false => (
            Callback::new(move |down: bool| by_key.call(down && entered.get())),
            Callback::new(move |()| {
                if entered.get() {
                    click();
                }
            }),
        ),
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
            on_activate_change={key_active_change}
            on_activate={key_click}
            on_key={keys}
            on_hover_change={hovered}
        >
            {face}
        </Interactive>
    }
}

/// A `Link`'s state, for tests (`document.api`).
#[derive(Clone, Copy)]
pub struct LinkApi {
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
}

impl LinkApi {
    pub fn hovered(&self) -> ReadSignal<bool> {
        self.hovered
    }

    pub fn active(&self) -> ReadSignal<bool> {
        self.active
    }

    pub fn focused(&self) -> ReadSignal<bool> {
        self.focused
    }
}
