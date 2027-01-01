use accesskit::{Node, Role};
use beui_view::types::icons::Glyph;

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::region::Area;
use beui_view::types::{CursorIcon, Key, KeyPress};
use beui_view::{CORE, Core};

use crate::browser;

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
/// reports `on_click`. Given `href`, it opens that too: on the HTML core it is an `<a>` the browser
/// follows (with no `href` while disabled), natively it opens in the person's browser.
#[component]
pub fn Link(
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] href: Prop<Option<String>>,
    #[prop(default = false)] disabled: Prop<bool>,
    on_click: Callback<()>,
    #[prop(children)] face: Render<LinkHandle, NodeId>,
) -> NodeId {
    let state = LinkState::new();
    let disabled = disabled.memo();
    let label = label.memo();
    let glyph = glyph.memo();
    let href = href.memo();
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
    let face = face.call(LinkHandle {
        hovered: state.hovered.read_only(),
        active: state.active.read_only(),
        focused: state.focused.read_only(),
        disabled,
        label,
        glyph,
    });
    // On the HTML core a link with a URL is the browser's `<a>`, which it activates itself.
    let browser = CORE == Core::Html && untrack(|| href.with(Option::is_some));
    let click = move || {
        if disabled.get_untracked() {
            return;
        }
        if !browser && let Some(url) = href.get_untracked() {
            open_link(url);
        }
        on_click.call(());
    };
    let face = match browser {
        true => view! {
            <browser::Link href disabled>{face}</browser::Link>
        },
        false => face,
    };
    view! {
        <Followed state on_follow={click} tab_stop={move || !disabled.get()} by_browser={browser}>
            {face}
        </Followed>
    }
}

/// How a [`SpanLink`] is pointed at, pressed and focused, for its look.
#[derive(Clone, Copy)]
pub struct SpanLinkHandle {
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
}

/// A `Span` of a text that is a link, named by the span's text: a press or Enter calls `on_press`.
/// A drag over it goes on selecting the text it is in, and is no press of it.
#[component]
pub fn SpanLink(
    on_press: Callback<()>,
    #[prop(children)] face: Render<SpanLinkHandle, Span>,
) -> Span {
    let state = LinkState::new();
    let span = face.call(SpanLinkHandle {
        hovered: state.hovered.read_only(),
        active: state.active.read_only(),
        focused: state.focused.read_only(),
    });
    span.controlled_by(move |label, span| {
        view! {
            <OverSpan label state on_press={on_press} span />
        }
    })
}

#[component]
fn OverSpan(
    label: Prop<String>,
    state: LinkState,
    on_press: Callback<()>,
    span: Option<NodeId>,
) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Link);
        node.set_label(label.get());
        node
    }));
    view! {
        <Followed state on_follow={on_press} over=Area::Span children={span} />
    }
}

#[derive(Clone, Copy)]
struct LinkState {
    hovered: Signal<bool>,
    active: Signal<bool>,
    focused: Signal<bool>,
}

impl LinkState {
    fn new() -> Self {
        Self {
            hovered: create_signal(false),
            active: create_signal(false),
            focused: create_signal(false),
        }
    }
}

/// What takes a link's input: a press or Enter calls `on_follow`, though not Enter where the
/// browser follows the link itself (`by_browser`).
#[component]
fn Followed(
    state: LinkState,
    on_follow: Callback<()>,
    #[prop(default = true)] tab_stop: Prop<bool>,
    #[prop(default = false)] by_browser: bool,
    #[prop(default = Area::Whole)] over: Area,
    children: Option<Child>,
) -> NodeId {
    let (by_pointer, by_key) = crate::press::pressed_by_either(state.active);
    // Enter follows a link; Space does not (it scrolls the page, as in a browser).
    let entered = StoredCell::new(false);
    let keys = move |press: KeyPress| {
        if press.pressed && matches!(press.key, Key::Enter | Key::Space) {
            entered.set(press.key == Key::Enter);
        }
        false
    };
    let (key_active_change, key_click): (Callback<bool>, Callback<()>) = match by_browser {
        true => (Callback::empty(), Callback::empty()),
        false => (
            Callback::new(move |down: bool| by_key.call(down && entered.get())),
            Callback::new(move |()| {
                if entered.get() {
                    on_follow.call(());
                }
            }),
        ),
    };
    let press = crate::Press::new().on_click(on_follow);
    let press = press.on_pressed_change(by_pointer);
    let gesture = match over == Area::Span {
        true => press.unless_dragged(),
        false => press,
    };
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            focusable=true
            tab_stop
            cursor=CursorIcon::PointingHand
            hit_area={over.clone()}
            touch_target={over}
            on_focus_change={state.focused}
            on_activate_change={key_active_change}
            on_activate={key_click}
            on_key={keys}
            on_hover_change={state.hovered}
            children={children}
        />
    }
}
