use accesskit::HasPopup;
use beui_view::types::icons::Glyph;

use crate::menu_popup::MenuRoot;
use crate::popup_trigger::{PopupTrigger, PopupTriggerHandle};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{PointerPress, ScrollGesture};

/// The button of the `Menu` it is placed in, before its `MenuPopup`: a press opens and closes
/// the menu, unless `click_opens` leaves it to `on_click`; so does a secondary press if
/// `secondary_opens`.
#[component]
pub fn MenuTrigger(
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = true)] click_opens: Prop<bool>,
    #[prop(default = false)] secondary_opens: Prop<bool>,
    #[prop(default = true)] tab_stop: Prop<bool>,
    #[prop(default = false)] capture_presses: Prop<bool>,
    on_click: Callback<()>,
    on_secondary_click: Callback<()>,
    on_middle_click: Callback<()>,
    on_scroll: Callback<ScrollGesture>,
    #[prop(children)] content: Render<PopupTriggerHandle, NodeId>,
) -> NodeId {
    let MenuRoot {
        open,
        anchor: button,
        triggered,
        ..
    } = MenuRoot::of("MenuTrigger");
    triggered.set(true);
    let disabled = create_memo(move || disabled.get());
    let mut trigger_node = view! {
        <PopupTrigger
            @node_ref=&button
            open
            popup=HasPopup::Menu
            label
            glyph
            icon_only
            disabled={disabled}
            click_opens
            tab_stop
            capture_presses
            on_click={on_click}
            content
        />
    };
    if !on_secondary_click.is_empty() || !matches!(secondary_opens, Prop::Static(false)) {
        let press = crate::Press::new().on_secondary_press(move |_: PointerPress| {
            if disabled.get_untracked() {
                return;
            }
            match secondary_opens.get_untracked() {
                true => open.set(true),
                false => on_secondary_click.call(()),
            }
        });
        trigger_node = view! {
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                {trigger_node}
            </Interactive>
        };
    }
    if !on_middle_click.is_empty() {
        let press = crate::Press::new().on_middle_click(move || {
            if !disabled.get_untracked() {
                on_middle_click.call(());
            }
        });
        trigger_node = view! {
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                {trigger_node}
            </Interactive>
        };
    }
    if !on_scroll.is_empty() {
        trigger_node = view! {
            <Interactive
                on_wheel={crate::gestures::scroll_wheel(None, move |gesture: ScrollGesture| {
                    if !disabled.get_untracked() {
                        on_scroll.call(gesture);
                    }
                })}
            >
                {trigger_node}
            </Interactive>
        };
    }
    trigger_node
}
