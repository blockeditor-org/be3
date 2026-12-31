use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::place::{AtPlace, Place};

use crate::button::{Button, ButtonRole};
use crate::list::List;
use crate::picture::Picture;
use crate::scroll::Scroll;
use crate::text::{Icon, Text, TextColor, TextSize, Weight};
use crate::tokens::{Movement, Padding, Size, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{Edge, Toast, ToastAction, ToastHandle, ToastsHandle};
use beui_view::primitives::Interactive;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Extent;
use beui_view::types::Justify;
use beui_view::types::TextAlign;
use beui_view::types::icons::{ICON_CIRCLE_ALERT, ICON_INFO, ICON_X};
use beui_view::types::{Align, Direction};
use beui_view::types::{Overflow, WrapAt};

const MARGIN: Space = Space::Xl;
const WIDTH: Size = Size::Dialog;
const SPACING: Space = Space::Md;
const PADDING: Padding = Padding::symmetric(Space::Lg, Space::Md);
const PICTURE_SIZE: Size = Size::Lg;
const TEXT_SPACING: Space = Space::Xs2;
const SOURCE_LINES: u32 = 1;
const TITLE_LINES: u32 = 2;
const MESSAGE_LINES: u32 = 4;

fn clamped(lines: u32) -> Overflow {
    Overflow::Wrap {
        at: WrapAt::Words,
        max_lines: Some(lines),
    }
}

#[component]
pub fn Toasts(
    anchor: Prop<OverlayAnchor>,
    toasts: Prop<Vec<Toast>>,
    #[prop(default = Edge::BottomEnd)] edge: Prop<Edge>,
    on_dismiss: Callback<u64>,
    on_action: Callback<(u64, String)>,
    on_activate: Callback<u64>,
    on_more: Callback<()>,
) -> NodeId {
    unstyled::provide_settle(Movement::Settle.spring());
    view! {
        <unstyled::Toasts anchor toasts edge on_dismiss on_action on_activate>|stack: ToastsHandle|
            <ToastStack stack on_more />
        </unstyled::Toasts>
    }
}

#[component]
fn ToastStack(stack: ToastsHandle, on_more: Callback<()>) -> NodeId {
    let ToastsHandle {
        shown,
        hidden,
        from_bottom,
    } = stack;
    view! {
        <Frame width={Extent::at_most(WIDTH.px() + 2.0 * MARGIN.px())}>
            <Scroll fit=true follow_end={from_bottom}>
                <Frame padding=MARGIN>
                    <unstyled::ToastLog>
                        <List spacing=SPACING>
                            <Show value={move || hidden.get() > 0}>||
                                <ToastsHidden hidden on_more />
                            </Show>
                            <ForEach
                                value={shown}
                                key={|toast: &Toast| toast.id}
                            >|toast: ReadSignal<Toast>|
                                <unstyled::ToastEntry toast>|handle: ToastHandle|
                                    <ToastCard handle />
                                </unstyled::ToastEntry>
                            </ForEach>
                        </List>
                    </unstyled::ToastLog>
                </Frame>
            </Scroll>
        </Frame>
    }
}

#[component]
fn ToastsHidden(hidden: Memo<usize>, on_more: Callback<()>) -> NodeId {
    let label = create_memo(move || format!("{} more", hidden.get()));
    let card = view! {
        <Frame
            @test_id="toasts.more"
            fill=ColorRole::Surface
            border=Border::EDGE
            radius=Radius::Card
            padding=PADDING
        >
            <Text size=TextSize::Detail color=TextColor::Muted align=TextAlign::Center>
                {label}
            </Text>
        </Frame>
    };
    match on_more.is_empty() {
        true => card,
        false => view! {
            <unstyled::Button @test_id="toasts.more.open" on_click={on_more}>
                {card}
            </unstyled::Button>
        },
    }
}

#[component]
fn ToastCard(handle: ToastHandle) -> NodeId {
    let ToastHandle {
        toast,
        dismissable,
        dismiss,
        activate,
        act,
    } = handle;
    let id = toast.with_untracked(|toast| toast.id);
    let titled = create_memo(move || toast.with(|toast| !toast.title.is_empty()));
    let activates = create_memo(move || toast.with(|toast| toast.activates));
    let actions = create_memo(move || toast.with(|toast| toast.actions.clone()));
    let title = create_memo(move || toast.with(|toast| toast.title.clone()));
    let message = create_memo(move || toast.with(|toast| toast.message.clone()));
    view! {
        <Frame
            @test_id={format!("toast.{id}")}
            fill=ColorRole::Surface
            border=Border::EDGE
            radius=Radius::Card
            padding=PADDING
        >
            <List spacing=SPACING>
                <List direction=Direction::Horizontal align=Align::Start spacing=SPACING>
                    <ListItem grow=1.0>
                        <Show
                            value={activates}
                            fallback={move || view! {
                                <Frame>
                                    <ToastContent toast />
                                </Frame>
                            }}
                        >
                            <Frame>
                                <unstyled::Button
                                    @test_id={format!("toast.{id}.activate")}
                                    label={move || match titled.get() {
                                        true => title.get(),
                                        false => message.get(),
                                    }}
                                    description={move || match titled.get() {
                                        true => message.get(),
                                        false => String::new(),
                                    }}
                                    on_click={activate}
                                >
                                    <ToastContent toast />
                                </unstyled::Button>
                            </Frame>
                        </Show>
                    </ListItem>
                    {dismissable.then(|| view! {
                        <Interactive press_focus=false>
                            <AtPlace place=Place::Row>||
                                <Button
                                    icon_only=true
                                    @test_id={format!("toast.{id}.dismiss")}
                                    glyph=ICON_X
                                    label="Dismiss"
                                    on_click={dismiss}
                                />
                            </AtPlace>
                        </Interactive>
                    })}
                </List>
                <Show value={move || !actions.with(Vec::is_empty)}>
                    <ToastActions id actions asks={!dismissable} act />
                </Show>
            </List>
        </Frame>
    }
}

/// What a toast says, beside its picture or a mark of its kind.
#[component]
fn ToastContent(toast: ReadSignal<Toast>) -> NodeId {
    let source = create_memo(move || toast.with(|toast| toast.source.clone()));
    let title = create_memo(move || toast.with(|toast| toast.title.clone()));
    let message = create_memo(move || toast.with(|toast| toast.message.clone()));
    let danger = create_memo(move || toast.with(|toast| toast.danger));
    let image = create_memo(move || toast.with(|toast| toast.image.clone()));
    let titled = create_memo(move || !title.with(String::is_empty));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            <Show
                value={move || image.with(Option::is_some)}
                fallback={move || view! {
                    <Frame width=PICTURE_SIZE>
                        <Text
                            color={move || match danger.get() {
                                true => TextColor::Danger,
                                false => TextColor::Accent,
                            }}
                            align=TextAlign::Center
                        >
                            <Icon
                                glyph={move || Some(match danger.get() {
                                    true => ICON_CIRCLE_ALERT,
                                    false => ICON_INFO,
                                })}
                            />
                        </Text>
                    </Frame>
                }}
            >
                <Frame width=PICTURE_SIZE height=PICTURE_SIZE>
                    <Picture image />
                </Frame>
            </Show>
            <ListItem grow=1.0>
                <List spacing=TEXT_SPACING>
                    <Show value={move || !source.with(String::is_empty)}>
                        <Text
                            size=TextSize::Small
                            color=TextColor::Muted
                            overflow={clamped(SOURCE_LINES)}
                        >
                            {source}
                        </Text>
                    </Show>
                    <Show value={titled}>
                        <Text weight=Weight::Semibold overflow={clamped(TITLE_LINES)}>{title}</Text>
                    </Show>
                    <Show value={move || !message.with(String::is_empty)}>
                        <Text
                            size={move || match titled.get() {
                                true => TextSize::Detail,
                                false => TextSize::Body,
                            }}
                            color={move || match titled.get() {
                                true => TextColor::Muted,
                                false => TextColor::Default,
                            }}
                            overflow={clamped(MESSAGE_LINES)}
                        >
                            {message}
                        </Text>
                    </Show>
                </List>
            </ListItem>
        </List>
    }
}

#[component]
fn ToastActions(
    id: u64,
    actions: Memo<Vec<ToastAction>>,
    asks: bool,
    act: Callback<String>,
) -> NodeId {
    let last = create_memo(move || {
        actions.with(|actions| actions.last().map(|action| action.key.clone()))
    });
    view! {
        <List
            direction=Direction::Horizontal
            align=Align::Center
            justify=Justify::End
            spacing=SPACING
        >
            <ForEach value={actions}>|action: ToastAction| {
                let key = action.key.clone();
                let answer = action.key.clone();
                view! {
                    <Interactive press_focus=false>
                        <Button
                            @test_id={format!("toast.{id}.action.{}", action.key)}
                            label={action.label}
                            role={move || {
                                let primary = asks
                                    && last.with(|last| last.as_ref() == Some(&answer));
                                match primary {
                                    true => ButtonRole::Primary,
                                    false => ButtonRole::Secondary,
                                }
                            }}
                            on_click={move || act.call(key.clone())}
                        />
                    </Interactive>
                }
            }</ForEach>
        </List>
    }
}
