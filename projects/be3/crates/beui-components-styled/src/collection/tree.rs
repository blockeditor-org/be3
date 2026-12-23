use std::hash::Hash;

use super::{OUTLINE_WIDTH, RenameField, highlight, part_id};
use crate::button::{Button, ButtonVariant};
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::{List, Spacer};
use crate::scroll::Scroll;
use crate::state_shade::StateShade;
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::theme::{Density, use_density};
use crate::tokens::{Padding, Size, Space};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ButtonHandle, CollectionEntriesHandle, CollectionEntryHandle, CollectionItem,
    CollectionRevealHandle, CollectionTreeToggleHandle, Edge, PopupTriggerHandle,
};
use beui_view::primitives::{KeepAlive, Kept};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::TextAlign;
use beui_view::types::icons::{
    ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_ELLIPSIS,
};
use beui_view::types::{Align, Direction};

const INDENT: Space = Space::Lg;
const CHEVRON_RADIUS: Radius = Radius::Sm;
const SPACING: Space = Space::Sm;
const PADDING_HORIZONTAL: Space = Space::Xs;
const REVEAL_PADDING: Space = Space::Md;

#[derive(Clone, Copy, PartialEq)]
struct Metrics {
    row: f32,
    indent: f32,
    spacing: f32,
    chevron: f32,
    menu: f32,
    glyph: TextSize,
}

/// The tree's sizes at each density. Density sizes the tree alone: under
/// `Density::Comfortable` its rows are tall enough to tap.
fn metrics(density: Density) -> Metrics {
    match density {
        Density::Compact => Metrics {
            row: Size::Row.px(),
            indent: INDENT.px(),
            spacing: SPACING.px(),
            chevron: Size::Xs.px(),
            menu: Size::Sm.px(),
            glyph: TextSize::Xs,
        },
        Density::Comfortable => Metrics {
            row: Size::TouchRow.px(),
            indent: Space::Xl.px(),
            spacing: Space::Md.px(),
            chevron: Size::Lg.px(),
            menu: Size::Xl.px(),
            glyph: TextSize::Lg,
        },
    }
}

/// The [`Collection`](super::Collection) it is placed in as a tree: the face of unstyled's
/// `CollectionTree`, which says how its rows are walked. A row is its `leading` and its `content`
/// on a highlight, and everything left of the highlight (indent and chevron) is one button, so a
/// finger there expands the row without opening it. It owns its `Scroll` (`padding` goes inside).
/// Given `ancestors`, it marks the chevron above a hidden current row and floats a button that
/// reports `on_reveal`, then scrolls the row into view once the caller has expanded its ancestors.
#[component]
pub fn CollectionTree<K>(
    keys: Prop<Vec<K>>,
    ancestors: Option<Func<K, Vec<K>>>,
    #[prop(default = Space::None)] spacing: Prop<Space>,
    #[prop(default = Space::None)] padding: Prop<Space>,
    entry_test_id: Option<Func<K, String>>,
    #[prop(default = String::new())] reveal_test_id: String,
    on_expand: Callback<(K, bool)>,
    on_reveal: Callback<K>,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    #[prop(children)] content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let entry_test_id = entry_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    let viewport = NodeRef::new();
    view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <Scroll @node_ref={&viewport}>
                    <Frame padding=padding>
                        <unstyled::CollectionTree
                            keys
                            ancestors
                            on_expand={on_expand}
                        >|rows: CollectionEntriesHandle<K>|
                            <List spacing>
                                <ForEach value={rows.keys} handle={rows.entries}>|key: K|
                                    <unstyled::CollectionEntry
                                        entry_key={key}
                                    >|handle: CollectionEntryHandle<K>| {
                                        let named = entry_test_id.call(handle.key.clone());
                                        view! {
                                            <TreeRow handle named leading content />
                                        }
                                    }</unstyled::CollectionEntry>
                                </ForEach>
                            </List>
                        </unstyled::CollectionTree>
                    </Frame>
                </Scroll>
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
            <Button
                @test_id={named}
                glyph={glyph}
                label={label}
                variant=ButtonVariant::Secondary
                on_click={reveal}
            />
        </Frame>
    }
}

#[component]
fn TreeRow<K>(
    handle: CollectionEntryHandle<K>,
    named: String,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + 'static,
{
    let CollectionEntryHandle {
        item,
        buries_current,
        focused,
        editing,
        has_menu,
        ..
    } = handle.clone();
    let density = use_density();
    let sized = create_memo(move || metrics(density.get()));
    let height = create_memo(move || Size::Custom(sized.get().row));
    let (fill, border) = highlight(&handle);
    let renaming = store(part_id(&named, "rename"));
    let lead = {
        let handle = handle.clone();
        move || leading.map_or_else(Children::default, |leading| leading.call(handle.clone()))
    };
    let leading = lead();
    let shown = content.call(handle);
    let area = view! {
        <LeadingAnd leading>{shown}</LeadingAnd>
    };
    let field_height =
        create_memo(move || Size::Custom(sized.get().row - 2.0 * OUTLINE_WIDTH.px()));
    let field = move || {
        view! {
            <LeadingAnd leading={lead()}>
                <RenameField
                    @test_id={renaming.with(String::clone)}
                    height={field_height}
                    padding={Space::Custom(PADDING_HORIZONTAL.px() - OUTLINE_WIDTH.px())}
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
    let body = match has_menu {
        false => named_field,
        true => {
            let more = part_id(&named, "more");
            view! {
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <ListItem grow=1.0>{named_field}</ListItem>
                    <unstyled::CollectionEntryMenuButton
                        @test_id={more}
                    >|handle: PopupTriggerHandle|
                        <RowMenuFace handle sized={sized} />
                    </unstyled::CollectionEntryMenuButton>
                </List>
            }
        }
    };
    view! {
        <Frame height={height}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <Chevron
                    item={item}
                    marked={buries_current}
                    sized={sized}
                    named={part_id(&named, "chevron")}
                />
                <ListItem grow=1.0>
                    <Frame
                        @test_id={part_id(&named, "row")}
                        height={height}
                        fill={fill}
                        border={border}
                        focus={focused}
                        radius=Radius::Md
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
fn RowMenuFace(handle: PopupTriggerHandle, sized: Memo<Metrics>) -> NodeId {
    let PopupTriggerHandle {
        open,
        button:
            ButtonHandle {
                hovered,
                active,
                focused,
                tooltip,
                ..
            },
    } = handle;
    let fill = create_memo(move || match (active.get() || open.get(), hovered.get()) {
        (true, _) => ColorRole::State(StateShade::Pressed),
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    });
    let color = create_memo(move || match hovered.get() || active.get() || open.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
    let extent = create_memo(move || Size::Custom(sized.get().menu));
    let glyph_size = create_memo(move || sized.get().glyph);
    view! {
        <Tooltip label={tooltip}>
            <Frame width={extent} height={extent} fill={fill} focus={focused} radius=CHEVRON_RADIUS>
                <Text size={glyph_size} color={color} align=TextAlign::Center>
                    <Icon glyph=ICON_ELLIPSIS />
                </Text>
            </Frame>
        </Tooltip>
    }
}

#[component]
fn Chevron(
    item: Memo<CollectionItem>,
    marked: Memo<bool>,
    sized: Memo<Metrics>,
    named: String,
) -> NodeId {
    let zone = create_memo(move || {
        let sized = sized.get();
        Size::Custom(item.get().depth as f32 * sized.indent + sized.chevron + sized.spacing)
    });
    view! {
        <Frame width={zone}>
            <List spacing=Space::None>
                <unstyled::CollectionTreeToggle
                    button_test_id=named
                >|handle: CollectionTreeToggleHandle|
                    <ChevronFace handle item marked={marked} sized={sized} />
                </unstyled::CollectionTreeToggle>
            </List>
        </Frame>
    }
}

#[component]
fn ChevronFace(
    handle: CollectionTreeToggleHandle,
    item: Memo<CollectionItem>,
    marked: Memo<bool>,
    sized: Memo<Metrics>,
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
        (false, true, _) => ColorRole::AccentSoft,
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
    let indent = create_memo(move || Space::Custom(item.get().depth as f32 * sized.get().indent));
    let width = create_memo(move || Size::Custom(sized.get().chevron));
    let height = create_memo(move || Size::Custom(sized.get().row));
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
