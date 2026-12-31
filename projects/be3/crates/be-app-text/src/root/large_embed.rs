use be_sdk_beui::{ChildBlock, ChildMode, ChildPreview, ChildState, ChildTarget, OpenRequest};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Align2, Direction, ImageFit, NodeId, Overflow, TextAlign, Vec2};

use super::embeds::{EmbedForm, ResolvedEmbed};
use super::state::State;

const TITLE_SPACING: Space = Space::Sm;
const TITLE_PADDING: Space = Space::Sm;
const TITLE_HEIGHT: f32 = 28.0;
const TITLE_GAP: f32 = 8.0;
const FRAME_PADDING: f32 = 12.0;
/// The size a block has until it says one.
const UNTOLD: Vec2 = Vec2::new(640.0, 480.0);
/// How narrow a small block's frame may be, for its title.
const LEAST_WIDTH: f32 = 240.0;
/// The room between it and the lines around it.
const ROOM: Space = Space::Sm;
const PICTURE_RADIUS: Radius = Radius::Group;

/// A block of the text, shown by one of its widgets.
#[derive(Clone, Copy)]
struct Shown {
    state: State,
    widget: usize,
    embed: Memo<Option<ResolvedEmbed>>,
}

impl Shown {
    fn read<T: PartialEq + 'static>(self, read: fn(&ResolvedEmbed) -> T) -> Memo<Option<T>> {
        create_memo(move || self.embed.with(|embed| embed.as_ref().map(read)))
    }

    fn name(self) -> Memo<String> {
        let name = self.read(|embed| embed.label.clone());
        create_memo(move || name.get().unwrap_or_default())
    }

    fn deleted(self) -> Memo<bool> {
        let deleted = self.read(|embed| embed.deleted);
        create_memo(move || deleted.get() == Some(true))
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

    fn natural(self) -> Memo<Vec2> {
        let told = self.told();
        create_memo(move || told.get().unwrap_or(UNTOLD))
    }

    /// How a selection holds its line, if one does.
    fn selected(self) -> Memo<Option<LineSelection>> {
        let start = self.read(|embed| embed.range.start);
        create_memo(move || self.state.text.line_selection(start.get()?))
    }

    /// Whether it has a button to open it: while a finger selected it alone, which has no Enter key.
    fn offers_to_open(self) -> Memo<bool> {
        let selected = self.selected();
        let touched = self.state.text.touch_mode();
        create_memo(move || touched.get() && selected.get() == Some(LineSelection::Alone))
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

/// The block of one of the text's widgets that has a line of its own. What it shows of the block
/// (its name, its type, whether it can be reached) may come after the embed does.
#[component]
pub(crate) fn LargeEmbed(state: State, widget: usize) -> NodeId {
    let embed = create_memo(move || state.embeds.with(|embeds| embeds.get(widget).cloned()));
    let shown = Shown {
        state,
        widget,
        embed,
    };
    let form = shown.read(|embed| embed.form);
    view! {
        <Frame padding={Padding::vertical(ROOM)}>
            <List spacing=Space::None align=Align::Start>
                <Dynamic value={form} fallback=()>|form: EmbedForm| {
                    match form {
                        EmbedForm::Picture => view! {
                            <EmbeddedPicture shown />
                        },
                        EmbedForm::Card => view! {
                            <EmbeddedCard shown />
                        },
                        EmbedForm::Missing(why) => view! {
                            <MissingBlock shown why />
                        },
                        EmbedForm::Link => view! {
                            <Frame />
                        },
                    }
                }</Dynamic>
            </List>
        </Frame>
    }
}

/// What stands in place of a line shows that it is selected.
fn outline(shown: Shown, resting: Option<Border>) -> impl Fn() -> Option<Border> + Copy {
    let selected = shown.selected();
    move || match selected.get() {
        Some(_) => Some(Border::new(ColorRole::Accent).width(Stroke::Focus)),
        None => resting,
    }
}

/// The name the text has for a block that cannot be shown, and `why`, where it is not only yet to be
/// heard of.
#[component]
fn MissingBlock(shown: Shown, why: Option<&'static str>) -> NodeId {
    let name = shown.name();
    // Its room is kept while it may yet come back.
    let told = shown.told();
    let kept = create_memo(move || told.get().filter(|_| why.is_none()));
    let named = create_memo(move || name.with(|name| !name.is_empty()));
    view! {
        <Frame
            radius=PICTURE_RADIUS
            border={outline(shown, None)}
            width={move || {
                kept.get().map_or(Length::INTRINSIC, |size| Length::AtMost(Size::Custom(size.x)))
            }}
            aspect_ratio={move || kept.get().map(|size| size.x / size.y)}
        >
            <List direction=Direction::Horizontal spacing=TITLE_SPACING>
                <Show value={named}>
                    <Text>{name}</Text>
                </Show>
                {why.map(|why| view! {
                    <Text color=TextColor::Muted>{why}</Text>
                })}
            </List>
        </Frame>
    }
}

/// A picture alone, as large as it is, and smaller, keeping its shape, in a text narrower than that.
#[component]
fn EmbeddedPicture(shown: Shown) -> NodeId {
    let natural = shown.natural();
    let deleted = shown.deleted();
    let thumbhash = shown.read(|embed| embed.thumbhash.clone());
    let pictured = create_signal(false);
    let offered = shown.offers_to_open();
    view! {
        <List spacing=Space::Xs align=Align::Start>
            <Frame radius=PICTURE_RADIUS border={outline(shown, None)}>
                <Frame
                    width={move || Length::AtMost(Size::Custom(natural.get().x))}
                    aspect_ratio={move || Some(natural.get().x / natural.get().y)}
                    @test_id={format!("text.embed.{}", shown.widget)}
                >
                    <Layers>
                        <Show value={move || !pictured.get()}>
                            <Picture
                                image=None
                                thumbhash={move || thumbhash.get().flatten()}
                                fit=ImageFit::Cover
                                radius=PICTURE_RADIUS
                            />
                        </Show>
                        <EmbeddedPreview
                            shown
                            natural
                            radius=PICTURE_RADIUS
                            on_picture={move |there: bool| pictured.set(there)}
                        />
                        <Show value={offered}>
                            <Frame padding=Space::Sm align={Align2::new(Align::End, Align::Start)}>
                                <OpenButton state={shown.state} widget={shown.widget} />
                            </Frame>
                        </Show>
                    </Layers>
                </Frame>
            </Frame>
            <Show value={deleted}>
                <DeletedNote />
            </Show>
        </List>
    }
}

/// A block framed under its name, as large as it says it is, and smaller, keeping its shape, in a
/// text narrower than that.
#[component]
fn EmbeddedCard(shown: Shown) -> NodeId {
    let natural = shown.natural();
    let icon = create_memo(move || shown.embed.with(|embed| embed.as_ref()?.icon));
    let has_icon = create_memo(move || icon.get().is_some());
    let automatic = shown.read(|embed| embed.automatic);
    let deleted = shown.deleted();
    let label = shown.name();
    let offered = shown.offers_to_open();
    view! {
        <Frame
            fill=ColorRole::Surface
            border={outline(shown, Some(Border::DEFAULT))}
            radius=Radius::Group
            padding={Space::Custom(FRAME_PADDING)}
            width={move || {
                Length::AtMost(Size::Custom(natural.get().x.max(LEAST_WIDTH) + FRAME_PADDING * 2.0))
            }}
            @test_id={format!("text.embed.{}", shown.widget)}
        >
            <List spacing={Space::Custom(TITLE_GAP)}>
                <Frame
                    height={Length::AtLeast(Size::Custom(TITLE_HEIGHT))}
                    fill=ColorRole::Shade
                    radius=Radius::Row
                    padding={Padding::horizontal(TITLE_PADDING)}
                >
                    <List direction=Direction::Horizontal align=Align::Center spacing=TITLE_SPACING>
                        <Show value={has_icon}>
                            <Text align=TextAlign::Center>
                                <Icon glyph={icon} />
                            </Text>
                        </Show>
                        <ListItem grow=1.0>
                            <Text
                                size=TextSize::Name
                                italic={move || automatic.get() == Some(true)}
                                overflow=Overflow::Ellipsis
                            >
                                {label}
                            </Text>
                        </ListItem>
                        <Show value={deleted}>
                            <DeletedNote />
                        </Show>
                        <Show value={offered}>
                            <OpenButton state={shown.state} widget={shown.widget} />
                        </Show>
                    </List>
                </Frame>
                <Frame
                    width={move || Length::AtMost(Size::Custom(natural.get().x))}
                    aspect_ratio={move || Some(natural.get().x / natural.get().y)}
                >
                    <EmbeddedPreview shown natural />
                </Frame>
            </List>
        </Frame>
    }
}

#[component]
fn DeletedNote() -> NodeId {
    view! {
        <Text size=TextSize::Detail color=TextColor::Muted>"In Recently Deleted"</Text>
    }
}

#[component]
pub(crate) fn OpenButton(state: State, widget: usize) -> NodeId {
    view! {
        <Button
            label="Open"
            @test_id={format!("text.embed.{widget}.open")}
            on_click={move || open_embed(state, widget)}
        />
    }
}

#[component]
fn EmbeddedPreview(
    shown: Shown,
    natural: Memo<Vec2>,
    #[prop(default = Radius::None)] radius: Radius,
    on_picture: Callback<bool>,
) -> NodeId {
    let Shown { state, .. } = shown;
    let target = create_memo(move || {
        shown.embed.with(|embed| {
            let embed = embed.as_ref()?;
            Some(ChildTarget::new(embed.id, embed.block_type))
        })
    });
    view! {
        <ChildBlock
            editor={state.editor}
            block={target}
            mode=ChildMode::Preview
            radius={radius.px()}
            intrinsic={move || Some(natural.get())}
            on_state={move |child: ChildState| {
                on_picture.call(matches!(child.preview, ChildPreview::Image(_)));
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
