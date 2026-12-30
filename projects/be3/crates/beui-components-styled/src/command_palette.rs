use crate::frame::{Border, ColorRole, Frame, Radius};

use crate::back_slide::Ground;
use crate::backdrop::{Backdrop, Scrim};
use crate::empty_state::EmptyState;
use crate::list::List;
use crate::row::{RowFace, RowSize, RowTrailing};
use crate::scroll::Scroll;
use crate::search_list::SearchField;
use crate::text::{Text, TextColor, TextStyle};
use crate::tokens::{Padding, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    CommandPaletteApi, CommandPaletteEntry, CommandPaletteItems, CommandPaletteRowHandle,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Extent;

const WIDTH: f32 = 560.0;
const LIST_HEIGHT: f32 = 360.0;
const MARGIN: Space = Space::Lg;
const PADDING: Space = Space::Sm;
const HEADING: TextStyle = TextStyle::CAPTION.heading(3);
const HEADING_PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs);

#[component]
pub fn CommandPalette(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CommandPaletteApi>,
    open: Binding<bool>,
    #[prop(default = CommandPaletteItems::Actions)] items: CommandPaletteItems,
    #[prop(default = create_signal(String::new()))] query: Signal<String>,
    /// Whether what `query` finds is still on its way: until it comes, nothing found is not said
    /// and Enter chooses nothing.
    #[prop(default = false)]
    pending: Prop<bool>,
    #[prop(default = "Run a command".to_owned())] placeholder: Prop<String>,
    #[prop(default = "Command palette".to_owned())] label: Prop<String>,
    #[prop(default = "command-palette".to_owned())] id: String,
    #[prop(default = None)] shown_in: Prop<Option<beui_view::types::WindowId>>,
    on_select: Callback<String>,
) -> NodeId {
    let id = store(id);
    view! {
        <unstyled::CommandPalette
            api
            open
            items
            query
            pending
            label
            shown_in
            on_select={move |key: String| on_select.call(key)}
        >|shown: Memo<Vec<CommandPaletteEntry>>| {
            let placeholder = placeholder.clone();
            view! {
                <Backdrop scrim=Scrim::Soft>
                    <PalettePanel @test_id={id.with(String::clone)}>
                        <List spacing=PADDING>
                            <SearchField
                                @test_id={id.with(|id| format!("{id}.search"))}
                                placeholder
                            />
                            <ListItem max=LIST_HEIGHT shrink=1.0>
                                <Scroll fit=true>
                                    <Matches>
                                        <CommandPaletteRows shown id={id.with(String::clone)} />
                                    </Matches>
                                </Scroll>
                            </ListItem>
                        </List>
                    </PalettePanel>
                </Backdrop>
            }
        }</unstyled::CommandPalette>
    }
}

/// The rows of a palette or a search, or that nothing matches.
#[component]
pub(crate) fn Matches(children: Child) -> NodeId {
    view! {
        <List spacing=Space::None>
            <unstyled::SearchListNothing>|typed: Memo<String>|
                <EmptyState
                    title={move || format!("Nothing matches \u{201c}{}\u{201d}", typed.get())}
                />
            </unstyled::SearchListNothing>
            <unstyled::SearchListOptions>{children}</unstyled::SearchListOptions>
        </List>
    }
}

/// The rows of a palette or a search in a column, under the headings of their groups.
#[component]
pub(crate) fn CommandPaletteRows(shown: Memo<Vec<CommandPaletteEntry>>, id: String) -> NodeId {
    let id = store(id);
    view! {
        <List spacing=Space::None>
            <ForEach value={shown}>|entry: CommandPaletteEntry| {
                match entry {
                    CommandPaletteEntry::Heading(title) => view! {
                        <Frame padding=HEADING_PADDING>
                            <Text style=HEADING>{title}</Text>
                        </Frame>
                    },
                    CommandPaletteEntry::Item(key) => view! {
                        <CommandPaletteRow
                            @test_id={id.with(|id| format!("{id}.item.{key}"))}
                            key={key.clone()}
                        />
                    },
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn PalettePanel(#[prop(children)] content: Build<NodeId>) -> NodeId {
    Ground::Filled(ColorRole::Surface).provide();
    view! {
        <Frame padding=MARGIN>
            <Frame
                width={Extent::at_most(WIDTH)}
                fill=ColorRole::Surface
                border={Border::DEFAULT}
                radius=Radius::Lg
                padding=PADDING
            >
                {content.call()}
            </Frame>
        </Frame>
    }
}

#[component]
fn CommandPaletteRow(key: String) -> NodeId {
    let pointer = use_main_pointer();
    view! {
        <unstyled::CommandPaletteRow key>|row: CommandPaletteRowHandle| {
            let checked = row.checked;
            let trailing = create_memo(move || match checked.get() {
                Some(true) => RowTrailing::Check,
                _ => RowTrailing::None,
            });
            view! {
                <RowFace
                    hovered={row.hovered}
                    selected={row.highlighted}
                    disabled={row.disabled}
                    size={move || RowSize::Palette(pointer.get())}
                    label={row.label}
                    detail={row.detail}
                    glyph={row.glyph}
                    glyph_color={move || row.glyph_color.get().map(TextColor::Custom)}
                    image={row.image}
                    leading=true
                    shortcut={row.shortcut}
                    trailing
                />
            }
        }</unstyled::CommandPaletteRow>
    }
}
