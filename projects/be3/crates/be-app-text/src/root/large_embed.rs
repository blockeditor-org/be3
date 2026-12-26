use be_sdk_beui::{
    ChildBlock, ChildMode, ChildState, ChildTarget, InteractionMode,
    be_sdk_ui::{EMBEDDED_EDITOR_PADDING, EMBEDDED_EDITOR_TITLE_GAP, EMBEDDED_EDITOR_TITLE_HEIGHT},
};
use beui::reactive::*;
use beui::styled::*;
use beui::{NodeId, Overflow, TextAlign};

use super::embeds::ResolvedEmbed;
use super::state::{FocusedEmbed, State};
use beui::{Align, Direction};

const TITLE_SPACING: Space = Space::Sm;
const TITLE_PADDING: Space = Space::Sm;

/// The block of one of the text's widgets, framed under its name. What it shows of the block (its
/// name, its type, whether it can be reached) may come after the embed does.
#[component]
pub(crate) fn LargeEmbed(state: State, widget: usize) -> NodeId {
    let embed = create_memo(move || state.embeds.with(|embeds| embeds.get(widget).cloned()));
    let of = move |read: fn(&ResolvedEmbed) -> bool| {
        create_memo(move || embed.with(|embed| embed.as_ref().is_some_and(read)))
    };
    let key = create_memo(move || {
        embed.with(|embed| {
            embed.as_ref().map(|embed| FocusedEmbed {
                id: embed.id,
                widget,
            })
        })
    });
    let available = of(|embed| embed.available);
    let target = create_memo(move || {
        embed.with(|embed| {
            let embed = embed.as_ref().filter(|embed| embed.available)?;
            Some(ChildTarget::new(embed.id, embed.block_type))
        })
    });
    let child = create_signal(ChildState::default());
    let focused_embed = state.focused_embed;
    let focused = create_memo(move || {
        key.get()
            .is_some_and(|key| focused_embed.get() == Some(key))
    });
    let mode = create_memo(move || match (focused.get(), child.get().interaction) {
        (true, _) => ChildMode::Active,
        (false, Some(InteractionMode::Preview)) => ChildMode::Preview,
        (false, _) => ChildMode::Passive,
    });
    let editable = create_memo(move || {
        available.get()
            && child.get().interaction == Some(InteractionMode::Preview)
            && !focused.get()
    });
    let icon = create_memo(move || embed.with(|embed| embed.as_ref()?.icon));
    let has_icon = create_memo(move || icon.get().is_some());
    let label = create_memo(move || {
        embed.with(|embed| match embed {
            Some(embed) => embed.label.clone(),
            None => String::new(),
        })
    });
    let automatic = of(|embed| embed.automatic);
    let deleted = of(|embed| embed.deleted);
    view! {
        <Frame
            fill=ColorRole::Surface
            border={Border::DEFAULT}
            radius=Radius::Md
            padding={Space::Custom(EMBEDDED_EDITOR_PADDING)}
        >
            <List spacing={Space::Custom(EMBEDDED_EDITOR_TITLE_GAP)}>
                <Frame
                    height={Size::Custom(EMBEDDED_EDITOR_TITLE_HEIGHT)}
                    fill=ColorRole::Shade
                    radius=Radius::Sm
                    padding={Padding::horizontal(TITLE_PADDING)}
                >
                    <List direction=Direction::Horizontal align=Align::Center spacing=TITLE_SPACING>
                        <Show value={has_icon}>
                            <Text align=TextAlign::Center>
                                <Icon glyph={icon} />
                            </Text>
                        </Show>
                        <ListItem grow=1.0>
                            <Text size=TextSize::Lg italic={automatic} overflow=Overflow::Ellipsis>
                                {label}
                            </Text>
                        </ListItem>
                        <Show value={deleted}>
                            <Text size=TextSize::Sm color=TextColor::Muted>
                                "In Recently Deleted"
                            </Text>
                        </Show>
                        <Show value={editable}>
                            <Button
                                label="Edit"
                                @test_id={format!("text.embed.{widget}.edit")}
                                on_click={move || {
                                    state.focused_embed.set(key.get_untracked());
                                    state.inner().focus_confirmed.set(false);
                                }}
                            />
                        </Show>
                    </List>
                </Frame>
                <Dynamic
                    value={target}
                    fallback={|| view! {
                        <ListItem>
                            <Text size=TextSize::Sm color=TextColor::Muted align=TextAlign::Center>
                                "Block unavailable"
                            </Text>
                        </ListItem>
                    }}
                >|target: ChildTarget| {
                    view! {
                        <ListItem grow=1.0>
                            <ChildBlock
                                editor={state.editor}
                                block={Some(target)}
                                mode={mode}
                                on_state={move |next: ChildState| {
                                    let Some(key) = key.get_untracked() else {
                                        return;
                                    };
                                    child.set(next.clone());
                                    state.inner().embed_children.borrow_mut().insert(key, next.clone());
                                    if let Some(size) = next.said.intrinsic
                                        && state
                                            .embed_sizes
                                            .with_untracked(|sizes| sizes.get(&key.id) != Some(&size))
                                    {
                                        state.embed_sizes.update(|sizes| {
                                            sizes.insert(key.id, size);
                                        });
                                    }
                                    confirm_focus(state, key, next.active);
                                }}
                            />
                        </ListItem>
                    }
                }</Dynamic>
            </List>
        </Frame>
    }
}

fn confirm_focus(state: State, key: FocusedEmbed, active: bool) {
    if state.focused_embed.get_untracked() != Some(key) {
        return;
    }
    if active {
        state.inner().focus_confirmed.set(true);
        return;
    }
    if state.inner().focus_confirmed.get() {
        state.focused_embed.set(None);
        state.inner().focus_confirmed.set(false);
    }
}

pub(crate) fn embed_is_live(state: State, key: FocusedEmbed) -> bool {
    state
        .inner()
        .embed_children
        .borrow()
        .get(&key)
        .is_some_and(|child| {
            matches!(child.interaction, Some(interaction) if interaction != InteractionMode::Preview)
        })
}
