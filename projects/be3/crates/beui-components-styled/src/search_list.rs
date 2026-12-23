use crate::state_shade::StateShade;
use accesskit::{Node, Role};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    CommandPaletteItem, CommandPaletteList, CommandPaletteRowHandle, SearchListApi,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Overflow, TextAlign, Track};

use crate::command_palette::{CommandPaletteField, CommandPaletteRow};
use crate::frame::{ColorRole, Frame, Radius};

use crate::list::{Grid, List};
use crate::picture::Picture;
use crate::scroll::Scroll;
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::tokens::{Padding, Size, Space};
use crate::tooltip::Tooltip;

const LIST_HEIGHT: Size = Size::Custom(360.0);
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
    #[prop(default = LIST_HEIGHT)] list_height: Prop<Size>,
    #[prop(default = false)] fill_height: Prop<bool>,
    #[prop(default = "Search".to_owned())] placeholder: Prop<String>,
    #[prop(default = "Search".to_owned())] label: Prop<String>,
    #[prop(default = "search-list".to_owned())] id: String,
    on_select: Callback<String>,
) -> NodeId {
    let search_accessibility = create_memo(move || {
        let mut node = Node::new(Role::SearchInput);
        node.set_label(label.get());
        node
    });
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
        >|shown: Memo<Vec<String>>|
            <List spacing=SPACING>
                <CommandPaletteField @test_id={format!("{id}.search")} placeholder />
                <ListItem
                    length={move || fill_height.get().then(|| list_height.get())}
                    max=list_height
                    shrink=1.0
                >
                    <Scroll fit=true>
                        <PaletteRows shown columns id />
                    </Scroll>
                </ListItem>
            </List>
        </CommandPaletteList>
    }
}

/// The rows in a column, or as tiles in a grid of more `columns`.
#[component]
fn PaletteRows(shown: Memo<Vec<String>>, columns: Memo<usize>, id: String) -> NodeId {
    let id = store(id);
    let row_id = move |key: &str| id.with(|id| format!("{id}.item.{key}"));
    view! {
        <List spacing=Space::None>
            <Show
                value={move || columns.get() > 1}
                fallback={move || view! {
                    <ForEach value={shown}>|key: String|
                        <CommandPaletteRow @test_id={row_id(&key)} key={key.clone()} />
                    </ForEach>
                }}
            >
                <Grid
                    columns={move || vec![Track::Fraction(1.0); columns.get()]}
                    column_spacing=SPACING
                    row_spacing=SPACING
                >
                    <ForEach value={shown}>|key: String|
                        <PaletteTile @test_id={row_id(&key)} key={key.clone()} />
                    </ForEach>
                </Grid>
            </Show>
        </List>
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
        (true, true) => ColorRole::State(StateShade::AccentSoftHover),
        (true, false) => ColorRole::AccentSoft,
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
