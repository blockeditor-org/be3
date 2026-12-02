use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::frame::{ColorRole, Frame};
use crate::list::List;
use crate::text::{Icon, Text, TextColor};
use crate::tokens::{Padding, Space};
use beui_view::types::icons::ICON_TRIANGLE_ALERT;
use beui_view::types::{Align, Direction};

/// What a banner says: that something failed (`Danger`), or a caution to read before going on
/// (`Warning`), which leads with a warning sign.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BannerTone {
    #[default]
    Danger,
    Warning,
}

/// An inline bar across an editor saying what failed, or (`tone`) a caution, until dismissed;
/// shows nothing while `message` is `None`. Its test ids are `{id}` and `{id}.dismiss`, and it
/// is an assertive live region (alert role) for screen readers.
#[component]
pub fn Banner(
    message: Prop<Option<String>>,
    #[prop(default = BannerTone::Danger)] tone: BannerTone,
    #[prop(default = String::from("banner"))] id: Prop<String>,
    #[prop(default = String::from("Dismiss"))] dismiss_label: Prop<String>,
    on_dismiss: Callback<()>,
) -> NodeId {
    let id = id.get_untracked();
    view! {
        <List spacing=Space::None>
            <Show value={message}>|text: ReadSignal<String>|
                <BannerBar
                    text
                    tone
                    id={id.clone()}
                    dismiss_label={dismiss_label.clone()}
                    on_dismiss={on_dismiss}
                />
            </Show>
        </List>
    }
}

#[component]
fn BannerBar(
    text: ReadSignal<String>,
    tone: BannerTone,
    id: String,
    dismiss_label: Prop<String>,
    on_dismiss: Callback<()>,
) -> NodeId {
    let dismissable = !on_dismiss.is_empty();
    let dismiss_id = format!("{id}.dismiss");
    let (fill, color) = match tone {
        BannerTone::Danger => (ColorRole::DangerSoft, TextColor::Danger),
        BannerTone::Warning => (ColorRole::Shade, TextColor::Default),
    };
    view! {
        <unstyled::Banner label={text} @test_id={id}>
            <Frame fill={fill} padding={Padding::symmetric(Space::Lg, Space::Sm)}>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    {(tone == BannerTone::Warning).then(|| view! {
                        <Text color=TextColor::Warning>
                            <Icon glyph={Some(ICON_TRIANGLE_ALERT)} />
                        </Text>
                    })}
                    <ListItem grow=1.0>
                        <Text color={color}>{text}</Text>
                    </ListItem>
                    {dismissable.then(|| view! {
                        <Button
                            label={dismiss_label}
                            size=ButtonSize::Compact
                            variant=ButtonVariant::Secondary
                            @test_id={dismiss_id}
                            on_click={on_dismiss}
                        />
                    })}
                </List>
            </Frame>
        </unstyled::Banner>
    }
}
