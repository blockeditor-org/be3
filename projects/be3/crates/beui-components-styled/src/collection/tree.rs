use crate::place::Place;
use std::hash::Hash;

use super::list::Rows;
use super::{CollectionEntryMenuButton, OUTLINE_WIDTH, RenameField, highlight, mute, part_id};
use crate::button::Button;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::{List, Spacer};
use crate::scroll::Scroll;
use crate::state_shade::StateShade;
use crate::text::{Icon, Text, TextColor, TextSize, use_text_room};
use crate::tokens::{Padding, Size, Space};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ButtonHandle, CollectionEntriesHandle, CollectionEntryHandle, CollectionRevealHandle,
    CollectionTreeToggleHandle, Edge,
};
use beui_view::primitives::{self, KeepAlive, Kept, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::MainPointer;
use beui_view::types::TextAlign;
use beui_view::types::icons::{
    ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT,
};
use beui_view::types::{Align, Direction, InsetSides, Sides};

const INDENT: Space = Space::Lg;
const CHEVRON_RADIUS: Radius = Radius::Inner;
const SPACING: Space = Space::Sm;
/// Between two compact rows.
const GAP: Space = Space::Xs2;
const PADDING_HORIZONTAL: Space = Space::Xs;
const REVEAL_PADDING: Space = Space::Md;
/// Two lines of text, and what a finger hits among rows that touch.
const COMFORTABLE_ROW: Size = Size::Custom(44.0);
/// A picture as high as a finger needs, clear of those of the rows around it.
const PICTURED_ROW: Size = Size::Custom(60.0);

/// How much room the rows of a [`CollectionTree`] take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeSize {
    /// One line of text each, close together, for a mouse.
    Compact,
    /// Tall enough to tap, with room for a second line, and no gap between them.
    Comfortable,
    /// Taller yet, each led by a picture (an `IconTile` is as large as one) in place of an icon.
    Pictured,
}

impl From<MainPointer> for TreeSize {
    fn from(pointer: MainPointer) -> Self {
        match pointer {
            MainPointer::Fine => Self::Compact,
            MainPointer::Coarse => Self::Comfortable,
        }
    }
}

/// Of the tree that what is being built is in the rows of.
#[derive(Clone, Copy)]
struct Within {
    size: Memo<TreeSize>,
    row: Memo<Size>,
}

/// The size of the tree that what is being built is in the rows of, or outside of any what the main
/// pointer has a tree be.
pub fn use_tree_size() -> Memo<TreeSize> {
    use_context::<Within>().map_or_else(by_pointer, |within| within.size)
}

fn by_pointer() -> Memo<TreeSize> {
    let pointer = use_main_pointer();
    create_memo(move || pointer.get().into())
}

/// How wide and high the button for its menu is in a tree's row: small in a compact one under a mouse,
/// else as much as a finger needs, though no higher than the row, or those of its neighbours would lie
/// over it.
pub(super) fn menu_button_room() -> Option<(Memo<Size>, Memo<Size>)> {
    let Within { size, row } = use_context()?;
    let (small, wide) = (use_text_room(Size::Sm), use_text_room(COMFORTABLE_ROW));
    let pointer = use_main_pointer();
    let pointed =
        create_memo(move || (size.get(), pointer.get()) == (TreeSize::Compact, MainPointer::Fine));
    let either = move |large: Memo<Size>| {
        create_memo(move || match pointed.get() {
            true => small.get(),
            false => large.get(),
        })
    };
    Some((either(wide), either(row)))
}

#[derive(Clone, Copy, PartialEq)]
struct Metrics {
    row: Size,
    indent: f32,
    spacing: f32,
    chevron: f32,
    glyph: TextSize,
}

fn metrics(size: TreeSize) -> Metrics {
    match size {
        TreeSize::Compact => Metrics {
            row: Size::Row,
            indent: INDENT.px(),
            spacing: SPACING.px(),
            chevron: Size::Xs.px(),
            glyph: TextSize::Small,
        },
        TreeSize::Comfortable => Metrics {
            row: COMFORTABLE_ROW,
            indent: Space::Xl.px(),
            spacing: Space::Md.px(),
            chevron: Size::Lg.px(),
            glyph: TextSize::Name,
        },
        TreeSize::Pictured => Metrics {
            row: PICTURED_ROW,
            ..metrics(TreeSize::Comfortable)
        },
    }
}

/// The [`Collection`](super::Collection) it is placed in as a tree: the face of unstyled's
/// `CollectionTree`, which says how its rows are walked. A row is its `leading` and its `content`
/// on a highlight, and everything left of the highlight (indent and chevron) is one button, so a
/// finger there expands the row without opening it. It owns its `Scroll` (`padding` goes inside), and
/// builds only the rows in view. What is `above` the rows scrolls away with them. Its rows are of
/// one `size`, by the main pointer where the caller names none. With no `on_expand` all of it stays
/// open, and its rows have no room for a chevron. Without `menu_buttons` the menu of a row is reached
/// as a context menu, and by holding the row.
/// Given `ancestors`, it marks the chevron above a hidden current row and floats a button that
/// reports `on_reveal`, then scrolls the row into view once the caller has expanded its ancestors.
#[component]
pub fn CollectionTree<K>(
    keys: Prop<Vec<K>>,
    depth: Func<K, usize>,
    ancestors: Option<Func<K, Vec<K>>>,
    size: Option<Prop<TreeSize>>,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    entry_test_id: Option<Func<K, String>>,
    #[prop(default = String::new())] reveal_test_id: String,
    #[prop(default = true)] menu_buttons: bool,
    on_expand: Callback<(K, bool)>,
    on_reveal: Callback<K>,
    above: Option<BuildFn<NodeId>>,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    #[prop(children)] content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let entry_test_id = entry_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    // Of the scroll, what no bar over it covers.
    let viewport = NodeRef::new();
    let covered = create_signal(Sides::ZERO);
    let size = size.map_or_else(by_pointer, Prop::memo);
    let sized = create_memo(move || metrics(size.get()));
    let spacing = create_memo(move || match size.get() {
        TreeSize::Compact => GAP,
        TreeSize::Comfortable | TreeSize::Pictured => Space::None,
    });
    let height = use_text_room(create_memo(move || sized.get().row));
    provide_context(Within { size, row: height });
    let expands = !on_expand.is_empty();
    let row_size = create_memo(move || height.get().px() + spacing.get().px());
    // A row of a `VirtualList` has the space after it as its own.
    let margin = create_memo(move || Padding::ZERO.bottom(spacing.get()));
    let row = RenderFn::new(move |key: Prop<K>| {
        view! {
            <unstyled::CollectionEntry entry_key={key}>|handle: CollectionEntryHandle<K>| {
                let named = create_memo(move || handle.key.with(|key| entry_test_id.call(key.clone())));
                view! {
                    <Frame padding={margin}>
                        <TreeRow handle named sized height expands menu_buttons leading content />
                    </Frame>
                }
            }</unstyled::CollectionEntry>
        }
    });
    view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <Layers>
                    <primitives::Frame
                        takes_insets={InsetSides::ALL}
                        on_insets={covered}
                        padding={covered}
                    >
                        <primitives::Frame @node_ref={&viewport} />
                    </primitives::Frame>
                    <Scroll>
                        <Frame padding=padding>
                            <List spacing=Space::None>
                                {above.map(|above| above.call())}
                                <unstyled::CollectionTree
                                    keys
                                    depth
                                    ancestors
                                    on_expand={on_expand}
                                >|rows: CollectionEntriesHandle<K>|
                                    <Rows rows spacing item_size={Some(row_size.into_prop())} row />
                                </unstyled::CollectionTree>
                            </List>
                        </Frame>
                    </Scroll>
                </Layers>
            </ListItem>
            <unstyled::CollectionReveal
                viewport
                on_reveal={on_reveal}
                face={move |handle: CollectionRevealHandle| {
                    let named = reveal_test_id.clone();
                    view! {
                        <RevealButton handle named />
                    }
                }}
            />
        </List>
    }
}

#[component]
fn RevealButton(handle: CollectionRevealHandle, named: String) -> NodeId {
    let CollectionRevealHandle {
        edge,
        label,
        reveal,
    } = handle;
    let glyph = create_memo(move || match edge.get() {
        Edge::Top | Edge::TopStart | Edge::TopEnd => ICON_ARROW_UP,
        Edge::Bottom | Edge::BottomStart | Edge::BottomEnd => ICON_ARROW_DOWN,
    });
    view! {
        <Frame padding=REVEAL_PADDING>
            <Button @test_id={named} glyph={glyph} label={label} on_click={reveal} />
        </Frame>
    }
}

#[component]
fn TreeRow<K>(
    handle: CollectionEntryHandle<K>,
    named: Memo<String>,
    sized: Memo<Metrics>,
    height: Memo<Size>,
    expands: bool,
    menu_buttons: bool,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + 'static,
{
    Place::Row.provide();
    mute(&handle);
    let CollectionEntryHandle {
        depth,
        buries_current,
        focused,
        editing,
        has_menu,
        ..
    } = handle;
    let (fill, border) = highlight(&handle);
    let lead = move || leading.map_or_else(Children::default, |leading| leading.call(handle));
    let leading = lead();
    let shown = content.call(handle);
    let area = view! {
        <LeadingAnd leading>{shown}</LeadingAnd>
    };
    let field = move || {
        view! {
            <LeadingAnd leading={lead()}>
                <RenameField
                    @test_id={part_id(named, "rename")}
                    height={height}
                    padding=PADDING_HORIZONTAL
                />
            </LeadingAnd>
        }
    };
    // A pair of Shows, not one with a kept fallback: the name area is kept, but the editor
    // reads the name once and finishes once, so each rename builds a fresh one.
    let named_field = view! {
        <List align=Align::Stretch spacing=Space::None>
            <KeepAlive>
                <Show value={move || !editing.get()}>
                    <ListItem grow=1.0>
                        <Kept>
                            <unstyled::CollectionEntryArea>{area}</unstyled::CollectionEntryArea>
                        </Kept>
                    </ListItem>
                </Show>
            </KeepAlive>
            <Show value={editing}>{field()}</Show>
        </List>
    };
    let body = match has_menu && menu_buttons {
        false => named_field,
        true => {
            view! {
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <ListItem grow=1.0>{named_field}</ListItem>
                    <CollectionEntryMenuButton @test_id={part_id(named, "more")} />
                </List>
            }
        }
    };
    let indent = match expands {
        true => view! {
            <Chevron depth marked={buries_current} sized height named={part_id(named, "chevron")} />
        },
        false => {
            let width = create_memo(move || Size::Custom(depth.get() as f32 * sized.get().indent));
            view! {
                <Frame width />
            }
        }
    };
    view! {
        <Frame height={height}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                {indent}
                <ListItem grow=1.0>
                    <Frame
                        @test_id={part_id(named, "row")}
                        height={height}
                        fill={fill}
                        border={border}
                        focus={focused}
                        radius=Radius::Row
                        padding={Padding::horizontal(PADDING_HORIZONTAL)}
                    >
                        {body}
                    </Frame>
                </ListItem>
            </List>
        </Frame>
    }
}

/// What leads a row, and the rest of it beside that.
#[component]
fn LeadingAnd(leading: Children<ListItem>, children: Child) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            {leading}
            <ListItem grow=1.0>{children}</ListItem>
        </List>
    }
}

#[component]
fn Chevron(
    depth: Memo<usize>,
    marked: Memo<bool>,
    sized: Memo<Metrics>,
    height: Memo<Size>,
    named: Memo<String>,
) -> NodeId {
    let zone = create_memo(move || {
        let sized = sized.get();
        Size::Custom(depth.get() as f32 * sized.indent + sized.chevron + sized.spacing)
    });
    view! {
        <Frame width={zone}>
            <List spacing=Space::None>
                <unstyled::CollectionTreeToggle
                    button_test_id=named
                >|handle: CollectionTreeToggleHandle|
                    <ChevronFace handle depth marked={marked} sized height />
                </unstyled::CollectionTreeToggle>
            </List>
        </Frame>
    }
}

#[component]
fn ChevronFace(
    handle: CollectionTreeToggleHandle,
    depth: Memo<usize>,
    marked: Memo<bool>,
    sized: Memo<Metrics>,
    height: Memo<Size>,
) -> NodeId {
    let CollectionTreeToggleHandle {
        button:
            ButtonHandle {
                hovered,
                active,
                focused,
                label,
                ..
            },
        expanded,
    } = handle;
    let fill = create_memo(move || match (active.get(), marked.get(), hovered.get()) {
        (true, _, _) => ColorRole::State(StateShade::Pressed),
        (false, true, _) => ColorRole::Picked,
        (false, false, true) => ColorRole::State(StateShade::Hover),
        (false, false, false) => ColorRole::None,
    });
    let color = create_memo(move || match marked.get() || hovered.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
    let glyph = create_memo(move || match expanded.get() {
        true => ICON_CHEVRON_DOWN,
        false => ICON_CHEVRON_RIGHT,
    });
    let indent = create_memo(move || Space::Custom(depth.get() as f32 * sized.get().indent));
    let width = create_memo(move || Size::Custom(sized.get().chevron));
    let glyph_size = create_memo(move || sized.get().glyph);
    view! {
        <Tooltip label={label}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <Spacer width={indent} />
                <Frame
                    width={width}
                    height={height}
                    fill={fill}
                    border={move || marked.get().then_some(Border::new(ColorRole::Accent).width(OUTLINE_WIDTH))}
                    focus={focused}
                    radius=CHEVRON_RADIUS
                >
                    <Text size={glyph_size} color={color} align=TextAlign::Center>
                        <Icon glyph={glyph} />
                    </Text>
                </Frame>
                <Spacer width=SPACING />
            </List>
        </Tooltip>
    }
}
