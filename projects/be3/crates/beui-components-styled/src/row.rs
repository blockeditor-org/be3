use crate::choice::RadioMark;
use crate::context_menu::MenuTreeLead;
use crate::frame::{ColorRole, Frame, Radius};
use crate::picture::Picture;
use crate::state_shade::StateShade;
use crate::text::{
    Icon, Text, TextColor, TextSize, TextStyle, Weight, use_icon_size, use_text_room,
};
use beui_view::reactive::NodeId;
use beui_view::types::Image;
use beui_view::types::MainPointer;
use beui_view::types::icons::{Glyph, ICON_CHECK, ICON_CHEVRON_RIGHT};
use beui_view::types::{Overflow, TextAlign};

use crate::list::List;
use crate::material::row_ink;
use crate::search_list::highlight;
use crate::tokens::{Length, Padding, Size, Space};
use beui_view::reactive::*;
use beui_view::types::{Align, Direction, Justify};

const TREE_INDENT: Space = Space::Xl2;
const TREE_CHEVRON: Size = Size::Custom(28.0);

/// How a row measures. A row that acts, one of a list and a menu's item are one, as tall as their
/// main pointer says ([`RowSize::here`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RowSize {
    Compact,
    /// Under `MainPointer::Coarse`, tall enough to tap.
    Touch,
    /// A command palette's, whose pictures are as large as its rows are tall.
    Palette(MainPointer),
    /// A table's cell.
    Cell(MainPointer),
}

impl RowSize {
    pub(crate) fn here() -> Memo<Self> {
        let pointer = use_main_pointer();
        create_memo(move || match pointer.get() {
            MainPointer::Fine => RowSize::Compact,
            MainPointer::Coarse => RowSize::Touch,
        })
    }

    pub(crate) fn padding(self) -> Padding {
        match self {
            RowSize::Compact => Padding::symmetric(Space::Lg, Space::Sm),
            RowSize::Touch => Padding::symmetric(Space::Lg, Space::Xs),
            RowSize::Palette(_) => Padding::symmetric(Space::Md, Space::Sm),
            RowSize::Cell(_) => Padding::symmetric(Space::Md, Space::Xs),
        }
    }

    pub(crate) fn spacing(self) -> Space {
        match self {
            RowSize::Compact | RowSize::Cell(_) => Space::Md,
            RowSize::Touch | RowSize::Palette(_) => Space::Lg,
        }
    }

    pub(crate) fn height(self) -> Length {
        match self {
            RowSize::Touch | RowSize::Palette(MainPointer::Coarse) => {
                Length::AtLeast(Size::TouchRow)
            }
            RowSize::Cell(MainPointer::Coarse) => Length::AtLeast(Size::Touch),
            _ => Length::INTRINSIC,
        }
    }

    /// About how tall a row is that is `compact` without the person's text size and a finger, for
    /// a list that builds only the rows in view.
    pub(crate) fn about(size: Memo<Self>, compact: f32) -> Memo<f32> {
        let room = use_text_room(Size::Custom(compact));
        create_memo(move || {
            let least = size.get().height().px().min.unwrap_or(0.0);
            room.get().px().max(least)
        })
    }

    /// How wide what leads a row of `size` is: an icon beside its text, or a picture.
    pub(crate) fn leading(size: Memo<Self>) -> Memo<Length> {
        let icon = use_icon_size(TextSize::Body);
        create_memo(move || {
            Length::Size(match size.get() {
                RowSize::Palette(_) => Size::Lg,
                _ => icon.get(),
            })
        })
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum RowTrailing {
    #[default]
    None,
    Chevron,
    Check,
    /// The mark of the one chosen of several.
    Chosen,
}

impl RowTrailing {
    fn glyph(self) -> Option<Glyph> {
        match self {
            RowTrailing::None | RowTrailing::Chosen => None,
            RowTrailing::Chevron => Some(ICON_CHEVRON_RIGHT),
            RowTrailing::Check => Some(ICON_CHECK),
        }
    }

    fn color(self) -> TextColor {
        match self {
            RowTrailing::Check => TextColor::Accent,
            _ => TextColor::Muted,
        }
    }
}

#[component]
pub(crate) fn RowFace(
    #[prop(default = false)] hovered: Prop<bool>,
    #[prop(default = false)] active: Prop<bool>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] danger: Prop<bool>,
    /// Only says something: to be read, not an action that can't be done now.
    #[prop(default = false)]
    note: bool,
    size: Prop<RowSize>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] detail: Prop<String>,
    #[prop(default = String::new())] lead: Prop<String>,
    #[prop(default = String::new())] shortcut: Prop<String>,
    /// Leads with the mark of the one chosen of several, in the place of a glyph.
    #[prop(default = false)]
    chosen: Prop<bool>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] glyph_color: Prop<Option<TextColor>>,
    #[prop(default = None)] image: Prop<Option<Image>>,
    #[prop(default = false)] leading: Prop<bool>,
    #[prop(default = RowTrailing::None)] trailing: Prop<RowTrailing>,
    #[prop(default = None)] depth: Prop<Option<usize>>,
    #[prop(default = None)] expanded: Prop<Option<bool>>,
    toggle: Callback<()>,
    children: Option<Child>,
) -> NodeId {
    let size = size.memo();
    let disabled = disabled.memo();
    let fill = create_memo(move || match active.get() && !disabled.get() {
        true => ColorRole::State(StateShade::Pressed),
        false => highlight(hovered.get()),
    });
    let focused = focused.memo();
    let (danger, color, strength) = row_ink(note, disabled, danger);
    let icon_color = create_memo(move || match danger.get() {
        true => TextColor::Danger,
        false => glyph_color.get().unwrap_or(TextColor::Muted),
    });
    let glyph = glyph.memo();
    let image = image.memo();
    let pictured = create_memo(move || image.with(Option::is_some));
    let lead = lead.memo();
    let shortcut = shortcut.memo();
    let trailing = trailing.memo();
    let trailing_glyph = create_memo(move || trailing.get().glyph());
    let trailing_color = create_memo(move || trailing.get().color());
    let side = RowSize::leading(size);
    let height = create_memo(move || size.get().height());
    let padding = create_memo(move || size.get().padding());
    let spacing = create_memo(move || size.get().spacing());
    let fill: Prop<ColorRole> = fill.into_prop();
    if let Some(children) = children {
        return view! {
            <Frame height fill={fill} radius=Radius::Row focus={focused} padding>{children}</Frame>
        };
    }
    view! {
        <Frame height fill radius=Radius::Row focus={focused} padding>
            <List direction=Direction::Horizontal align=Align::Center spacing>
                <MenuTreeLead depth expanded toggle indent=TREE_INDENT chevron=TREE_CHEVRON />
                <Show value={move || !lead.with(String::is_empty)}>
                    <Text size=TextSize::Detail color=TextColor::Muted>{lead}</Text>
                </Show>
                <Show
                    value={move || leading.get() || pictured.get() || glyph.with(Option::is_some)}
                >
                    <Frame width={side}>
                        <List spacing=Space::None align=Align::Center>
                            <Show
                                value={pictured}
                                fallback={move || view! {
                                    <RowMark chosen glyph color={icon_color} strength />
                                }}
                            >
                                <Frame width={side} height={side} opacity={strength}>
                                    <Picture image />
                                </Frame>
                            </Show>
                        </List>
                    </Frame>
                </Show>
                <ListItem grow=1.0>
                    <Frame>
                        <RowLabel size label detail color strength />
                    </Frame>
                </ListItem>
                <Show value={move || !shortcut.with(String::is_empty)}>
                    <Frame opacity={strength}>
                        <Text size=TextSize::Small color=TextColor::Muted align=TextAlign::End>
                            {shortcut}
                        </Text>
                    </Frame>
                </Show>
                <Show value={move || trailing.get() != RowTrailing::None}>
                    <RowMark
                        chosen={move || trailing.get() == RowTrailing::Chosen}
                        glyph={trailing_glyph}
                        color={trailing_color}
                        strength
                    />
                </Show>
            </List>
        </Frame>
    }
}

/// A row's glyph, or the mark of the one `chosen` of several, drawn as strongly as the row's label.
#[component]
pub(crate) fn RowMark(
    chosen: Prop<bool>,
    glyph: Prop<Option<Glyph>>,
    color: Prop<TextColor>,
    strength: Memo<f32>,
) -> NodeId {
    view! {
        <Frame opacity={strength}>
            <Show
                value={chosen}
                fallback={move || view! {
                    <Text color align=TextAlign::Center>
                        <Icon glyph={glyph} />
                    </Text>
                }}
            >
                <RadioMark checked=true />
            </Show>
        </Frame>
    }
}

#[component]
pub(crate) fn RowLabel(
    size: Prop<RowSize>,
    label: Prop<String>,
    detail: Prop<String>,
    color: Memo<TextColor>,
    /// How strongly `label` is drawn.
    #[prop(default = 1.0)]
    strength: Prop<f32>,
) -> NodeId {
    let detail = detail.memo();
    // A name over a second line.
    let weight = create_memo(move || match detail.with(String::is_empty) {
        true => Weight::Regular,
        false => Weight::Medium,
    });
    let overflow = create_memo(move || match size.get() {
        RowSize::Palette(_) => Overflow::Ellipsis,
        _ => Overflow::default(),
    });
    view! {
        <List justify=Justify::Center spacing=Space::None>
            <Frame opacity={strength}>
                <Text weight color align=TextAlign::Start overflow=Overflow::Ellipsis>{label}</Text>
            </Frame>
            <Show value={move || !detail.with(String::is_empty)}>
                <Text style=TextStyle::CAPTION align=TextAlign::Start overflow={overflow}>
                    {detail}
                </Text>
            </Show>
        </List>
    }
}
