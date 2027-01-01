use crate::frame::{Frame, Radius};
use crate::material::PanelFace;
use crate::place::{AtPlace, Place};

use crate::button::{Button, ButtonRole};
use crate::list::List;
use crate::picture::Picture;
use crate::scroll::Scroll;
use crate::text::{Icon, Text, TextColor, TextSize, Weight};
use crate::tokens::{Length, Movement, Padding, Size, Space};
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
use beui_view::types::{Align, Align2, Direction};
use beui_view::types::{Overflow, WrapAt};

/// Around the toasts, in their area.
pub const TOAST_MARGIN: Space = Space::Xl;
/// How wide a toast gets before its text wraps, by the middle of an edge and in a corner.
const WIDTH: Size = Size::Custom(560.0);
const CORNER_WIDTH: Size = Size::Dialog;
const HEIGHT: Size = Size::Touch;
const SPACING: Space = Space::Md;
/// Around its text, and beside what is pressed in it, which has a margin of its own.
const PADDING: Padding = Padding::symmetric(Space::Xl, Space::Md);
const BESIDE: Padding = Padding::new(Space::None, Space::Xs, Space::Xs, Space::Xs);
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

/// What was just done or went wrong, each in one line by the middle of its area's foot, as wide as
/// its text with its button beside it: text wraps only where there is no room for it. In a
/// corner they are cards, as wide as each other. See `unstyled::Toasts`.
#[component]
pub fn Toasts(
    anchor: Prop<OverlayAnchor>,
    toasts: Prop<Vec<Toast>>,
    #[prop(default = Edge::Bottom)] edge: Prop<Edge>,
    on_dismiss: Callback<u64>,
    on_action: Callback<(u64, String)>,
    on_activate: Callback<u64>,
    on_more: Callback<()>,
) -> NodeId {
    unstyled::provide_settle(Movement::Settle.spring());
    let edge = edge.memo();
    let middle = create_memo(move || matches!(edge.get(), Edge::Top | Edge::Bottom));
    view! {
        <unstyled::Toasts anchor toasts edge on_dismiss on_action on_activate>|stack: ToastsHandle|
            <ToastStack stack middle on_more />
        </unstyled::Toasts>
    }
}

#[component]
fn ToastStack(stack: ToastsHandle, middle: Memo<bool>, on_more: Callback<()>) -> NodeId {
    let ToastsHandle {
        shown,
        hidden,
        from_bottom,
    } = stack;
    let width = create_memo(move || {
        let width = match middle.get() {
            true => WIDTH,
            false => CORNER_WIDTH,
        };
        Extent::at_most(width.px() + 2.0 * TOAST_MARGIN.px())
    });
    let align = create_memo(move || match middle.get() {
        true => Align::Center,
        false => Align::Stretch,
    });
    view! {
        <Frame width>
            <Scroll fit=true follow_end={from_bottom}>
                <Frame padding=TOAST_MARGIN>
                    <unstyled::ToastLog>
                        <List spacing=SPACING align>
                            <Show value={move || hidden.get() > 0}>||
                                <unstyled::ToastPiece>
                                    <ToastsHidden hidden on_more />
                                </unstyled::ToastPiece>
                            </Show>
                            <ForEach
                                value={shown}
                                key={|toast: &Toast| toast.id}
                            >|toast: ReadSignal<Toast>|
                                <unstyled::ToastEntry toast>|handle: ToastHandle|
                                    <ToastCard handle middle />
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
        <PanelFace @test_id="toasts.more" radius=Radius::Card padding=PADDING>
            <Text size=TextSize::Detail color=TextColor::Muted align=TextAlign::Center>
                {label}
            </Text>
        </PanelFace>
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
fn ToastCard(handle: ToastHandle, middle: Memo<bool>) -> NodeId {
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
    // A card in a corner has its X at its end, however short its text.
    let grow = create_memo(move || match middle.get() {
        true => 0.0,
        false => 1.0,
    });
    // One button is beside the text; more are in a line of their own beneath it.
    let beside = create_memo(move || actions.with(|actions| actions.len() == 1));
    let beneath = create_memo(move || actions.with(|actions| actions.len() > 1));
    view! {
        <PanelFace @test_id={format!("toast.{id}")} radius=Radius::Card>
            <List spacing=Space::None>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <ListItem grow shrink=1.0>
                        <Frame
                            height={Extent::at_least(HEIGHT.px())}
                            padding=PADDING
                            align={Align2::vertical(Align::Center)}
                        >
                            <Show
                                value={activates}
                                fallback={move || view! {
                                    <ToastContent toast middle />
                                }}
                            >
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
                                    <ToastContent toast middle />
                                </unstyled::Button>
                            </Show>
                        </Frame>
                    </ListItem>
                    <Show value={beside}>
                        <ToastActions id actions asks={!dismissable} act />
                    </Show>
                    {dismissable.then(|| view! {
                        <Frame padding=BESIDE>
                            <Interactive press_focus=false>
                                <AtPlace place=Place::Bar(Direction::Horizontal)>||
                                    <Button
                                        icon_only=true
                                        @test_id={format!("toast.{id}.dismiss")}
                                        glyph=ICON_X
                                        label="Dismiss"
                                        on_click={dismiss}
                                    />
                                </AtPlace>
                            </Interactive>
                        </Frame>
                    })}
                </List>
                <Show value={beneath}>
                    <ToastActions id actions asks={!dismissable} act />
                </Show>
            </List>
        </PanelFace>
    }
}

/// What a toast says, beside its picture or a mark of its kind: cards in a corner all have one,
/// so that their texts line up, and a line in the middle only where something went wrong.
#[component]
fn ToastContent(toast: ReadSignal<Toast>, middle: Memo<bool>) -> NodeId {
    let source = create_memo(move || toast.with(|toast| toast.source.clone()));
    let title = create_memo(move || toast.with(|toast| toast.title.clone()));
    let message = create_memo(move || toast.with(|toast| toast.message.clone()));
    let danger = create_memo(move || toast.with(|toast| toast.danger));
    let image = create_memo(move || toast.with(|toast| toast.image.clone()));
    let titled = create_memo(move || !title.with(String::is_empty));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            <Show value={move || image.with(Option::is_none) && (danger.get() || !middle.get())}>
                <Frame
                    width={move || match middle.get() {
                        true => Length::INTRINSIC,
                        false => Length::Size(PICTURE_SIZE),
                    }}
                >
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
            </Show>
            <Show value={move || image.with(Option::is_some)}>
                <Frame width=PICTURE_SIZE height=PICTURE_SIZE>
                    <Picture image />
                </Frame>
            </Show>
            <ListItem shrink=1.0>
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
        <Frame padding=BESIDE>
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
                            <AtPlace place=Place::Bar(Direction::Horizontal)>||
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
                            </AtPlace>
                        </Interactive>
                    }
                }</ForEach>
            </List>
        </Frame>
    }
}
