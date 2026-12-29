use crate::state_shade::StateShade;
use accesskit::{Node, Role};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    CommandPaletteEntry, CommandPaletteItem, CommandPaletteList, CommandPaletteRowHandle,
    SearchListApi, SearchListRowHandle, TextInputHandle, TextRowHandle,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_SEARCH;
use beui_view::types::{Align, Overflow, TextAlign, Track};
use std::hash::Hash;

use crate::command_palette::{CommandPaletteRows, Matches};
use crate::frame::{ColorRole, Frame, Radius};

use crate::list::{Grid, List};
use crate::picture::Picture;
use crate::row::{RowFace, RowSize};
use crate::scroll::Scroll;
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::text_area::FieldText;
use crate::text_input::{FieldFace, TextInputFrame, field_geometry};
use crate::tokens::{Length, Padding, Size, Space};
use crate::tooltip::Tooltip;

const LIST_HEIGHT: Length = Length::AtMost(Size::Custom(360.0));
const SPACING: Space = Space::Sm;
const TILE_PADDING: Space = Space::Sm;
const TILE_SPACING: Space = Space::Xs;
const TILE_ICON: Size = Size::Lg;

#[component]
pub fn SearchList(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SearchListApi<String>>,
    items: Prop<Vec<CommandPaletteItem>>,
    #[prop(default = create_signal(String::new()))] query: Signal<String>,
    #[prop(default = create_signal(None))] highlighted: Signal<Option<String>>,
    #[prop(default = 1)] columns: Prop<usize>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = LIST_HEIGHT)] list_height: Prop<Length>,
    #[prop(default = "Search".to_owned())] placeholder: Prop<String>,
    #[prop(default = "Search".to_owned())] label: Prop<String>,
    #[prop(default = "search-list".to_owned())] id: String,
    on_select: Callback<String>,
) -> NodeId {
    let search_accessibility = search_node(label);
    let columns = create_memo(move || columns.get().max(1));
    let gridded = create_memo(move || columns.get() > 1);
    let list_height = create_memo(move || list_height.get().px());
    view! {
        <CommandPaletteList
            api
            items
            query
            highlighted
            gridded
            focused
            search_accessibility
            on_select
        >|shown: Memo<Vec<CommandPaletteEntry>>|
            <List spacing=SPACING>
                <SearchField @test_id={format!("{id}.search")} placeholder />
                <ListItem
                    length={move || list_height.get().exact}
                    max={move || list_height.get().max.unwrap_or(f32::INFINITY)}
                    shrink=1.0
                >
                    <Scroll fit=true>
                        <Matches>
                            <PaletteRows shown columns id />
                        </Matches>
                    </Scroll>
                </ListItem>
            </List>
        </CommandPaletteList>
    }
}

/// A search whose field and results a page places where they go, apart from each other and among
/// what else it shows: a [`SearchField`], and, in a [`SearchResultList`], a [`SearchResult`] for
/// each of `results`, in their order (one shown another way, as a tree's row, has none), which
/// the app finds itself from the `query` typed. The keyboard stays in the field: its
/// arrows walk the results and Enter chooses the highlighted one. Where the results are all there is
/// under the field, a [`SearchList`].
#[component]
pub fn SearchResults<K>(
    query: Signal<String>,
    results: Prop<Vec<K>>,
    #[prop(default = create_signal(None))] highlighted: Signal<Option<K>>,
    label: Prop<String>,
    /// Whether the `results` are still those of the text before: until what is typed is answered,
    /// Enter chooses none.
    #[prop(default = false)]
    pending: Prop<bool>,
    /// What a screen reader is told of what is found, as it changes; else how many `results`.
    said: Option<Prop<String>>,
    /// Told what Enter chooses as it changes: nothing while the field is without the keyboard.
    on_highlight: Callback<Option<K>>,
    on_select: Callback<K>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let search_accessibility = search_node(label);
    let typing = create_signal(false);
    create_effect(move || {
        let chosen = match typing.get() {
            true => highlighted.get(),
            false => None,
        };
        untrack(|| on_highlight.call(chosen));
    });
    view! {
        <unstyled::SearchList
            query
            highlighted
            on_focus_change={typing}
            rank={move |_: String| results.get()}
            search_accessibility
            pending
            said
            on_select
        >|_: Memo<Vec<K>>| {
            content.call()
        }</unstyled::SearchList>
    }
}

/// The field of the search it is placed in, which looks as a [`TextInput`](crate::TextInput).
#[component]
pub fn SearchField(placeholder: Prop<String>) -> NodeId {
    view! {
        <unstyled::SearchListField
            placeholder
            geometry={field_geometry()}
            text={|row: TextRowHandle| view! {
                <FieldText row />
            }}
        >|handle: TextInputHandle|
            <FieldFace handle>
                <TextInputFrame
                    handle
                    plain={create_memo(|| false)}
                    glyph={create_memo(|| Some(ICON_SEARCH))}
                    clearable={create_memo(|| true)}
                    copyable={create_memo(|| false)}
                    copy_label={create_memo(String::new)}
                />
            </FieldFace>
        </unstyled::SearchListField>
    }
}

/// The results of the [`SearchResults`] it is placed in, one beneath the other.
#[component]
pub fn SearchResultList(children: Children<ListItem>) -> NodeId {
    view! {
        <unstyled::SearchListOptions>
            <List spacing=Space::Xs2>{children}</List>
        </unstyled::SearchListOptions>
    }
}

/// The result `key` names in the [`SearchResults`] it is placed in: a row that shows its content and
/// reads as its `label`.
#[component]
pub fn SearchResult<K>(key: K, label: Prop<String>, children: Child) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let size = RowSize::here();
    view! {
        <unstyled::SearchListRow key label>|row: SearchListRowHandle|
            <RowFace hovered={row.hovered} selected={row.highlighted} size>{children}</RowFace>
        </unstyled::SearchListRow>
    }
}

fn search_node(label: Prop<String>) -> Memo<Node> {
    create_memo(move || {
        let mut node = Node::new(Role::SearchInput);
        node.set_label(label.get());
        node
    })
}

/// The rows in a column, or as tiles, under no headings, in a grid of more `columns`.
#[component]
fn PaletteRows(shown: Memo<Vec<CommandPaletteEntry>>, columns: Memo<usize>, id: String) -> NodeId {
    let id = store(id);
    let row_id = move |key: &str| id.with(|id| format!("{id}.item.{key}"));
    let tiles = create_memo(move || {
        shown.with(|shown| {
            shown
                .iter()
                .filter_map(|entry| match entry {
                    CommandPaletteEntry::Item(key) => Some(key.clone()),
                    CommandPaletteEntry::Heading(_) => None,
                })
                .collect::<Vec<_>>()
        })
    });
    view! {
        <Show
            value={move || columns.get() > 1}
            fallback={move || view! {
                <CommandPaletteRows shown id={id.with(String::clone)} />
            }}
        >
            <Grid
                columns={move || vec![Track::Fraction(1.0); columns.get()]}
                column_spacing=SPACING
                row_spacing=SPACING
            >
                <ForEach value={tiles}>|key: String|
                    <PaletteTile @test_id={row_id(&key)} key={key.clone()} />
                </ForEach>
            </Grid>
        </Show>
    }
}

#[component]
fn PaletteTile(key: String) -> NodeId {
    view! {
        <unstyled::CommandPaletteRow key>|handle: CommandPaletteRowHandle|
            <TileFace handle />
        </unstyled::CommandPaletteRow>
    }
}

#[component]
fn TileFace(handle: CommandPaletteRowHandle) -> NodeId {
    let CommandPaletteRowHandle {
        label,
        glyph,
        image,
        disabled,
        highlighted,
        hovered,
        ..
    } = handle;
    let truncated = create_signal(false);
    let pictured = create_memo(move || image.with(Option::is_some));
    let fill = create_memo(move || match (highlighted.get(), hovered.get()) {
        (true, true) => ColorRole::State(StateShade::PickedHover),
        (true, false) => ColorRole::Picked,
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    });
    let color = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    view! {
        <Tooltip label disabled={move || !truncated.get()}>
            <Frame fill radius=Radius::Md padding={Padding::all(TILE_PADDING)}>
                <List align=Align::Center spacing=TILE_SPACING>
                    <Show
                        value={pictured}
                        fallback={move || view! {
                            <Frame width=TILE_ICON height=TILE_ICON>
                                <List align=Align::Center spacing=Space::None>
                                    <Text size=TextSize::Xl color align=TextAlign::Center>
                                        <Icon glyph />
                                    </Text>
                                </List>
                            </Frame>
                        }}
                    >
                        <Frame width=TILE_ICON height=TILE_ICON>
                            <Picture image />
                        </Frame>
                    </Show>
                    <Text
                        size=TextSize::Sm
                        color
                        align=TextAlign::Center
                        overflow=Overflow::Ellipsis
                        on_truncated={move |cut: bool| truncated.set(cut)}
                    >
                        {label}
                    </Text>
                </List>
            </Frame>
        </Tooltip>
    }
}
