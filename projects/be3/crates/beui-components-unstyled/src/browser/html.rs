use beui_view::escape::beui_html::{Event, Node, attr, elements as html, flag, on};
use beui_view::escape::{Escape, html_escape};
pub(crate) use beui_view::escape::jump::{show as jumped, stands, typed_in};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::insets::{CLEAR_LEFT, CLEAR_TOP};
use beui_view::types::{Direction, FontId, Sides};

use super::HeldElement;
use crate::{InputKind, TextAreaGeometry};

pub(crate) type Element = Node;

fn fill_cell(escape: &Escape) {
    escape.style("display", "grid".to_owned());
    escape.style(
        "grid-template",
        "minmax(0, 1fr) / minmax(0, 1fr)".to_owned(),
    );
}

fn present(text: String) -> Option<String> {
    Some(text).filter(|text| !text.is_empty())
}

/// `children` with a hidden input that posts `value` under `name`.
#[component]
pub(crate) fn Post(
    name: Prop<String>,
    value: Memo<Option<String>>,
    disabled: Memo<bool>,
    children: Child,
) -> NodeId {
    html_escape(move |escape| {
        fill_cell(escape);
        let children = escape.embed(children);
        view! {
            <html::Div>
                <html::Input
                    r#type="hidden"
                    name={move || present(name.get())}
                    value={move || value.get()}
                    disabled={move || disabled.get() || value.with(Option::is_none)}
                />
                {children}
            </html::Div>
        }
    })
}

#[component]
pub(crate) fn Form(
    action: Prop<String>,
    hidden: Vec<(&'static str, String)>,
    on_submit: Callback<()>,
    children: Child,
) -> NodeId {
    let action = match action {
        Prop::Static(action) => Prop::Static(present(action)),
        action => Prop::dynamic(move || present(action.get())),
    };
    html_escape(move |escape| {
        fill_cell(escape);
        let children = escape.embed(children);
        let fields: Children<Node> = hidden
            .into_iter()
            .map(|(name, value)| {
                view! {
                    <html::Input r#type="hidden" name={name.to_owned()} value={value} />
                }
            })
            .collect();
        view! {
            <html::Form
                @attr={("method", "post".to_owned())}
                @attr={("action", action)}
                @flag={("novalidate", true)}
                on_submit={move |event: Event| {
                    if !on_submit.is_empty() {
                        event.prevent_default();
                        on_submit.call(());
                    }
                }}
            >
                {fields}
                {children}
            </html::Form>
        }
    })
}

/// An `<a>` around `children`, with no `href` while `disabled`.
#[component]
pub(crate) fn Link(href: Memo<Option<String>>, disabled: Memo<bool>, children: Child) -> NodeId {
    html_escape(move |escape| {
        fill_cell(escape);
        let children = escape.embed(children);
        view! {
            <html::A href={move || href.get().filter(|_| !disabled.get())}>{children}</html::A>
        }
    })
}

#[component]
pub(crate) fn SubmitButton(disabled: Memo<bool>, content: Option<NodeId>) -> Option<NodeId> {
    Some(html_escape(move |escape| {
        fill_cell(escape);
        let content = content.map(|content| escape.embed(content));
        view! {
            <html::Button r#type="submit" disabled={disabled}>{content}</html::Button>
        }
    }))
}

/// An `<input>` bound to `value`.
#[component]
pub(crate) fn Field(
    element: HeldElement,
    value: Binding<String>,
    kind: Prop<InputKind>,
    name: Prop<String>,
    autocomplete: Prop<String>,
    placeholder: Prop<String>,
    label: Prop<Option<String>>,
    disabled: Memo<bool>,
    keyboard_on_focus: bool,
    geometry: Memo<TextAreaGeometry>,
    on_submit: Callback<String>,
) -> Option<NodeId> {
    Some(html_escape(move |escape| {
        escape.style("align-self", "stretch".to_owned());
        escape.style("width", "100%".to_owned());
        escape.style(
            "font",
            Prop::dynamic(move || {
                Some(Escape::font(FontId::proportional(geometry.get().font_size)))
            }),
        );
        escape.style(
            "padding",
            Prop::dynamic(move || {
                let Sides {
                    left,
                    top,
                    right,
                    bottom,
                } = geometry.get().padding;
                Some(format!("{top}px {right}px {bottom}px {left}px"))
            }),
        );
        let take = move |event: &Event| {
            if let Some(text) = event.target_value() {
                value.set(text);
            }
        };
        // Without `keyboard_on_focus` the browser's keyboard opens on a press, not when
        // focus arrives some other way: the policy is manual until a press lands.
        let pressed = create_signal(false);
        let input = view! {
            <html::Input
                r#type={move || Some(kind.get().html_type().to_owned())}
                value={move || Some(value.get())}
                name={move || present(name.get())}
                autocomplete={move || present(autocomplete.get())}
                placeholder={move || present(placeholder.get())}
                disabled={disabled}
                @attr={("spellcheck", "false".to_owned())}
                @attr={(
                    "virtualkeyboardpolicy",
                    Prop::dynamic(move || (!keyboard_on_focus && !pressed.get()).then(|| "manual".to_owned())),
                )}
                on_pointerdown={move |_: Event| pressed.set(true)}
                on_blur={move |_: Event| pressed.set(false)}
                @attr={("aria-label", label)}
                on_input={move |event: Event| take(&event)}
                on_change={move |event: Event| take(&event)}
                on_keydown={move |event: Event| {
                    if event.composing() {
                        return;
                    }
                    let key = event.key().unwrap_or_default();
                    if key == "Enter" {
                        take(&event);
                        if !on_submit.is_empty() {
                            on_submit.call(value.get_untracked());
                            event.stop_propagation();
                        }
                        return;
                    }
                    if edits(&key, event.holds("Control") || event.holds("Meta")) {
                        event.stop_propagation();
                    }
                }}
            />
        };
        element.with(|held| *held.borrow_mut() = Some(input.clone()));
        input
    }))
}

fn edits(key: &str, command: bool) -> bool {
    match command {
        true => matches!(
            key.to_ascii_lowercase().as_str(),
            "a" | "c" | "v" | "x" | "z" | "y" | "backspace" | "delete" | "arrowleft" | "arrowright"
        ),
        false => {
            key.chars().count() == 1
                || matches!(
                    key,
                    "Backspace" | "Delete" | "ArrowLeft" | "ArrowRight" | "Home" | "End"
                )
        }
    }
}

/// An `overflow: auto` element around `children`, whose bar the browser draws while `barred`.
#[component]
pub(crate) fn Scroller(
    element: HeldElement,
    direction: Prop<Direction>,
    insets: Memo<Sides>,
    barred: Prop<bool>,
    focused: Signal<bool>,
    on_scroll: Callback<()>,
    children: Child,
) -> NodeId {
    html_escape(move |escape| {
        escape.moves();
        escape.style("outline", "none".to_owned());
        escape.style("overflow-anchor", "auto".to_owned());
        // What is raised or sticks in it stays in it, as natively.
        escape.style("isolation", "isolate".to_owned());
        // The browser's own bar stands in for the one placed; its colours are inherited
        // (`scrollbar-color`).
        escape.style(
            "scrollbar-width",
            Prop::dynamic(move || {
                Some(
                    match barred.get() {
                        true => "thin",
                        false => "none",
                    }
                    .to_owned(),
                )
            }),
        );
        escape.style(
            "scroll-padding",
            Prop::dynamic(move || scroll_padding(insets.get())),
        );
        for (property, clear) in [
            (CLEAR_LEFT, create_memo(move || insets.get().left)),
            (CLEAR_TOP, create_memo(move || insets.get().top)),
        ] {
            escape.style(
                property,
                Prop::dynamic(move || Some(format!("{}px", clear.get()))),
            );
        }
        escape.style("display", "grid".to_owned());
        let track = "minmax(100%, max-content)";
        for (property, vertical, sideways) in [
            ("overflow-y", "auto", "hidden"),
            ("overflow-x", "hidden", "auto"),
            ("grid-template-columns", "minmax(0, 1fr)", "none"),
            ("grid-template-rows", "none", "minmax(0, 1fr)"),
            ("grid-auto-flow", "row", "column"),
            ("grid-auto-rows", track, "auto"),
            ("grid-auto-columns", "auto", track),
        ] {
            escape.style(
                property,
                Prop::dynamic(move || {
                    Some(
                        match direction.get() {
                            Direction::Vertical => vertical,
                            Direction::Horizontal => sideways,
                        }
                        .to_owned(),
                    )
                }),
            );
        }
        let children = escape.embed(children);
        let scroller = view! {
            <html::Div
                on_focus={move |_: Event| focused.set(true)}
                on_blur={move |_: Event| focused.set(false)}
                @on={("scroll", move |_: Event| on_scroll.call(()))}
            >
                <html::Div
                    @attr={("style", Prop::dynamic(move || Some(content_clip(direction.get()))))}
                >
                    {children}
                </html::Div>
            </html::Div>
        };
        element.with(|held| *held.borrow_mut() = Some(scroller.clone()));
        scroller
    })
}

fn scroll_padding(insets: Sides) -> Option<String> {
    let Sides {
        left,
        top,
        right,
        bottom,
    } = insets;
    (insets != Sides::ZERO).then(|| format!("{top}px {right}px {bottom}px {left}px"))
}

/// A browser scroll's content box, as long as what it holds along the scroll and at least
/// as long as the scroll, clips what is painted past it: a lifted or gliding item's
/// translation would otherwise add to what the browser lets the scroll reach. Its place is given, for
/// the pictures of a jump to lie over it (`beui_core_html::jump`).
fn content_clip(direction: Direction) -> String {
    let (length, least) = match direction {
        Direction::Vertical => ("height", "min-height"),
        Direction::Horizontal => ("width", "min-width"),
    };
    format!(
        "grid-area: 1 / 1; display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); \
         {length}: max-content; {least}: 100%; overflow: clip"
    )
}
