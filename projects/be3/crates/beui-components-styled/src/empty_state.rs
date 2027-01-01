use beui_components_unstyled::settle::LOADING_GRACE;
use beui_view::reactive::*;
use beui_view::types::{Align, TextAlign};

use crate::frame::Frame;
use crate::list::List;
use crate::progress::{HEIGHT, INLINE_PROGRESS_WIDTH, Progress};
use crate::text::{Text, TextColor, TextStyle};
use crate::tokens::{Padding, Space};

const PADDING: Padding = Padding::all(Space::Lg);
const SPACING: Space = Space::Md;
const TEXT_SPACING: Space = Space::Xs;

/// What a place that has nothing to show says instead: `title` that there is nothing, `message`
/// what would be there or how to get it, and a button for that, if one does it. A whole page or
/// pane of a kind shows that kind over it, its icon in an `IconTile` as the `tile`; a part of one
/// does not. In the middle of the room it is given. While it is not known yet whether there is
/// anything, `LoadingState`.
#[component]
pub fn EmptyState(
    title: Prop<String>,
    #[prop(default = String::new())] message: Prop<String>,
    tile: Option<Child>,
    action: Option<Child>,
) -> NodeId {
    let headed = tile.is_some();
    let message = message.memo();
    let explained = create_memo(move || !message.with(String::is_empty));
    let style = create_memo(move || match headed || explained.get() {
        true => TextStyle::HEADING,
        false => TextStyle::BODY.color(TextColor::Muted),
    });
    view! {
        <Frame align=Align::Center padding=PADDING>
            <List align=Align::Center spacing=SPACING>
                {tile}
                <List align=Align::Center spacing=TEXT_SPACING>
                    <Text style={style} align=TextAlign::Center>{title}</Text>
                    <Show value={explained}>
                        <Text style=TextStyle::CAPTION align=TextAlign::Center>{message}</Text>
                    </Show>
                </List>
                {action}
            </List>
        </Frame>
    }
}

/// What a place shows while what goes there is on its way: a moving bar in the middle of the room
/// it is given, after a moment, so that what comes quickly has nothing flash up before it. The
/// room is kept from the start. `label` says what is loading to a screen reader.
#[component]
pub fn LoadingState(label: Prop<String>) -> NodeId {
    let label = label.memo();
    let late = create_signal(false);
    let grace = create_timer(move || {
        late.set(true);
        None
    });
    grace.start(LOADING_GRACE);
    view! {
        <LoadingRoom>
            <List spacing=Space::None>
                <Show value={late}>
                    <Progress label={label} />
                </Show>
            </List>
        </LoadingRoom>
    }
}

/// `LoadingState` from the first, for a place that was held back that moment already.
#[component]
pub fn LoadingLate(label: Prop<String>) -> NodeId {
    view! {
        <LoadingRoom>
            <Progress label />
        </LoadingRoom>
    }
}

#[component]
fn LoadingRoom(children: Child) -> NodeId {
    view! {
        <Frame align=Align::Center padding=PADDING>
            <Frame width=INLINE_PROGRESS_WIDTH height=HEIGHT>{children}</Frame>
        </Frame>
    }
}
