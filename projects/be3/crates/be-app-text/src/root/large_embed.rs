use be_sdk_beui::{ChildBlock, ChildMode, ChildPreview, ChildState, ChildTarget, OpenRequest};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Align2, Direction, ImageFit, NodeId, Overflow, Vec2};

use super::embeds::{EmbedForm, ResolvedEmbed};
use super::state::State;

/// The size a block has until it says one.
const UNTOLD: Vec2 = Vec2::new(640.0, 480.0);
/// How low a block may be shown: as a line of text is.
const LEAST_HEIGHT: f32 = 24.0;
/// What a tall one leaves of the page above it and below, where all of it is seen: as far as the
/// page fades there.
const AROUND: f32 = SCROLL_FADE;
/// How low a page makes a tall one, however low it is: about five lines.
const LEAST_TALL: f32 = 120.0;
/// The room between it and the lines around it.
const ROOM: Space = Space::Sm;
const CORNERS: Radius = Radius::Group;

/// A block of the text, shown by one of its widgets.
#[derive(Clone, Copy)]
struct Shown {
    state: State,
    embed: Memo<Option<ResolvedEmbed>>,
}

impl Shown {
    fn read<T: PartialEq + 'static>(self, read: fn(&ResolvedEmbed) -> T) -> Memo<Option<T>> {
        create_memo(move || self.embed.with(|embed| embed.as_ref().map(read)))
    }

    /// How large it says it is.
    fn told(self) -> Memo<Option<Vec2>> {
        let id = self.read(|embed| embed.id);
        let pictured = self.read(ResolvedEmbed::size);
        create_memo(move || {
            let told = || {
                let id = id.get()?;
                self.state.embed_sizes.with(|sizes| sizes.get(&id).copied())
            };
            pictured
                .get()
                .flatten()
                .or_else(told)
                .filter(|size| size.x > 0.0 && size.y > 0.0)
        })
    }

    /// How large it is shown where there is room, at least as high as a line.
    fn natural(self) -> Memo<Vec2> {
        let told = self.told();
        create_memo(move || {
            let size = told.get().unwrap_or(UNTOLD);
            size * (LEAST_HEIGHT / size.y).max(1.0)
        })
    }

    fn selected(self) -> Memo<bool> {
        let start = self.read(|embed| embed.range.start);
        create_memo(move || {
            let held = |start| self.state.text.line_selection(start);
            start.get().and_then(held).is_some()
        })
    }
}

/// Opens the block the widget shows where a followed link opens.
pub(crate) fn open_embed(state: State, widget: usize) {
    let target = state.embeds.with_untracked(|embeds| {
        let embed = embeds.get(widget).filter(|embed| embed.available)?;
        Some((embed.id, embed.block_type))
    });
    if let Some((id, block_type)) = target {
        state.editor.open(OpenRequest::of(id, block_type));
    }
}

/// Where an embed lies in the room it has: what is left free before it and after it, and which of its
/// corners are round.
#[derive(Clone, Copy, PartialEq)]
struct Lies {
    before: f32,
    after: f32,
    corners: CornerSet,
}

impl Lies {
    /// One `wide` by itself, no wider than the room: from where the text begins, if it ends within
    /// the room from there. A side that lies on the page's edge has square corners.
    fn picture(room: TextBlockRoom, wide: f32) -> Self {
        let free = (room.width - wide).max(0.0);
        let before = room.text.0.min(free);
        let (left, right) = (before > 0.0, free > before);
        let (left, right) = (left || !room.page.0, right || !room.page.1);
        Self {
            before,
            after: 0.0,
            corners: CornerSet::new(left, right, right, left),
        }
    }

    /// A line that says something, where the text's lines are.
    fn line(room: TextBlockRoom) -> Self {
        let (before, after) = room.text;
        Self {
            before,
            after,
            corners: CornerSet::ALL,
        }
    }
}

/// The block of one of the text's widgets that has a line of its own: its picture alone, as large as
/// it says it is, and smaller, keeping its shape, in a room narrower than that, which goes past the
/// text's sides ([`TextBlockRoom`]), or for all of it to be `seen` at once, where that is known; one
/// that would be lower than a line there is cut at its sides instead. What it shows of the block
/// (its name, its type, whether it can be reached) may come after the embed does.
#[component]
pub(crate) fn LargeEmbed(
    state: State,
    block: TextBlockHandle,
    seen: Option<ReadSignal<f32>>,
) -> NodeId {
    let TextBlockHandle { widget, room } = block;
    let embed = create_memo(move || state.embeds.with(|embeds| embeds.get(widget).cloned()));
    let shown = Shown { state, embed };
    let natural = shown.natural();
    let largest = create_memo(move || {
        let (size, seen) = (natural.get(), seen.map_or(f32::INFINITY, |seen| seen.get()));
        let most = (seen - 2.0 * AROUND).max(LEAST_TALL);
        size * (most / size.y).min(1.0)
    });
    let form = shown.read(|embed| embed.form);
    let missing = create_memo(move || matches!(form.get(), Some(EmbedForm::Missing(_))));
    let reached = create_memo(move || !missing.get());
    // One that is gone keeps its room only while it may yet come back.
    let told = shown.told();
    let line = create_memo(move || match form.get() {
        Some(EmbedForm::Missing(why)) => why.is_some() || told.get().is_none(),
        _ => false,
    });
    let width = create_memo(move || match line.get() {
        true => Length::INTRINSIC,
        false => Length::AtMost(Size::Custom(largest.get().x)),
    });
    let lies = create_memo(move || match line.get() {
        true => Lies::line(room.get()),
        false => Lies::picture(room.get(), largest.get().x),
    });
    let sides = create_memo(move || {
        let Lies { before, after, .. } = lies.get();
        Padding::new(Space::Custom(before), ROOM, Space::Custom(after), ROOM)
    });
    let corners = create_memo(move || lies.get().corners);
    let selected = shown.selected();
    let preview = create_signal(ChildPreview::Waiting);
    let thumbhash = shown.read(|embed| embed.thumbhash.clone());
    let named = create_memo(move || missing.get() || preview.get() == ChildPreview::Label);
    let pictured = create_memo(move || matches!(preview.get(), ChildPreview::Image(_)));
    let blurred = create_memo(move || {
        let blur = thumbhash.with(|thumbhash| matches!(thumbhash, Some(Some(_))));
        blur && !pictured.get() && !named.get()
    });
    let unpictured = create_memo(move || {
        named.get() || (preview.get() == ChildPreview::Waiting && !blurred.get())
    });
    let deleted = shown.read(|embed| embed.deleted);
    let name = shown.read(|embed| embed.label.clone());
    let says = create_memo(move || {
        let name = name.get().unwrap_or_default();
        match deleted.get() == Some(true) {
            true => format!("{name}, in Recently Deleted"),
            false => name,
        }
    });
    view! {
        <Frame padding=sides>
            <List spacing=Space::None align=Align::Start>
                <Tooltip label={says}>
                    <Frame
                        width
                        height=Length::AtLeast(Size::Custom(LEAST_HEIGHT))
                        radius=CORNERS
                        corners
                        clip=true
                        @test_id={format!("text.embed.{widget}")}
                    >
                        <Layers>
                            <Frame
                                width
                                height=Length::AtLeast(Size::Custom(LEAST_HEIGHT))
                                aspect_ratio={move || {
                                    (!line.get()).then(|| natural.get().x / natural.get().y)
                                }}
                            >
                                <Layers>
                                    <Show value={blurred}>
                                        <Picture
                                            image=None
                                            thumbhash={move || thumbhash.get().flatten()}
                                            fit=ImageFit::Cover
                                        />
                                    </Show>
                                    <Show value={unpictured}>
                                        <Unpictured shown named />
                                    </Show>
                                    <Show value={reached}>
                                        <EmbeddedPreview shown natural preview />
                                    </Show>
                                </Layers>
                            </Frame>
                            <Show value={selected}>
                                <Frame
                                    radius=CORNERS
                                    corners
                                    border={Border::new(ColorRole::Accent).width(Stroke::Focus)}
                                />
                            </Show>
                        </Layers>
                    </Frame>
                </Tooltip>
            </List>
        </Frame>
    }
}

/// What a block has no picture for: what it is and its name, and why it cannot be shown, where that is
/// known. Nothing is said while a picture may yet come.
#[component]
fn Unpictured(shown: Shown, named: Memo<bool>) -> NodeId {
    let icon = create_memo(move || shown.embed.with(|embed| embed.as_ref()?.icon));
    let has_icon = create_memo(move || named.get() && icon.get().is_some());
    let automatic = shown.read(|embed| embed.automatic);
    let name = shown.read(|embed| embed.label.clone());
    let name = create_memo(move || name.get().unwrap_or_default());
    let has_name = create_memo(move || named.get() && name.with(|name| !name.is_empty()));
    let why = shown.read(ResolvedEmbed::note);
    let why = create_memo(move || why.get().flatten().unwrap_or_default().to_owned());
    view! {
        <Frame fill=ColorRole::Shade padding={Padding::horizontal(Space::Md)} align=Align2::CENTER>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Show value={has_icon}>
                    <Text color=TextColor::Muted>
                        <Icon glyph={icon} />
                    </Text>
                </Show>
                <Show value={has_name}>
                    <Text
                        italic={move || automatic.get() == Some(true)}
                        overflow=Overflow::Ellipsis
                    >
                        {name}
                    </Text>
                </Show>
                <Show value={move || !why.get().is_empty()}>
                    <Text color=TextColor::Muted>{why}</Text>
                </Show>
            </List>
        </Frame>
    }
}

#[component]
fn EmbeddedPreview(shown: Shown, natural: Memo<Vec2>, preview: Signal<ChildPreview>) -> NodeId {
    let Shown { state, .. } = shown;
    let target = create_memo(move || {
        shown.embed.with(|embed| {
            let embed = embed.as_ref()?;
            Some(ChildTarget::new(embed.id, embed.block_type))
        })
    });
    on_cleanup(move || preview.set(ChildPreview::Waiting));
    view! {
        <ChildBlock
            editor={state.editor}
            block={target}
            mode=ChildMode::Preview
            labelled=false
            intrinsic={move || Some(natural.get())}
            on_state={move |child: ChildState| {
                preview.set(child.preview);
                let Some((target, size)) = target.get_untracked().zip(child.said.intrinsic) else {
                    return;
                };
                if state.embed_sizes.with_untracked(|sizes| sizes.get(&target.id) != Some(&size)) {
                    state.embed_sizes.update(|sizes| {
                        sizes.insert(target.id, size);
                    });
                }
            }}
        />
    }
}
