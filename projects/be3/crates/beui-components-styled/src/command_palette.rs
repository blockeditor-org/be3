use crate::frame::{Border, ColorRole, Frame, Radius};

use crate::backdrop::{Backdrop, Scrim};
use crate::list::List;
use crate::row::{RowFace, RowSize, RowTrailing};
use crate::scroll::Scroll;
use crate::text::{Icon, Text, TextColor, TextStyle};
use crate::text_area::FieldText;
use crate::text_input::{FieldFace, field_geometry};
use crate::theme::use_density;
use crate::tokens::{Padding, Size, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    CommandPaletteApi, CommandPaletteEntry, CommandPaletteItems, CommandPaletteRowHandle,
    TextInputHandle, TextRowHandle,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::TextAlign;
use beui_view::types::icons::ICON_SEARCH;
use beui_view::types::{Align, Direction, Extent};

const WIDTH: f32 = 560.0;
const LIST_HEIGHT: f32 = 360.0;
const MARGIN: Space = Space::Lg;
const PADDING: Space = Space::Sm;
const SEARCH_HEIGHT: Size = Size::Custom(38.0);
const PADDING_HORIZONTAL: Space = Space::Md;
const ROW_SPACING: Space = Space::Lg;
const HEADING_PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs);

#[component]
pub fn CommandPalette(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CommandPaletteApi>,
    open: Binding<bool>,
    #[prop(default = CommandPaletteItems::Actions)] items: CommandPaletteItems,
    #[prop(default = create_signal(String::new()))] query: Signal<String>,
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
            label
            shown_in
            on_select={move |key: String| on_select.call(key)}
        >|shown: Memo<Vec<CommandPaletteEntry>>| {
            let placeholder = placeholder.clone();
            view! {
                <Backdrop scrim=Scrim::Soft>
                    <PalettePanel @test_id={id.with(String::clone)}>
                        <List spacing=PADDING>
                            <CommandPaletteField
                                @test_id={id.with(|id| format!("{id}.search"))}
                                placeholder
                            />
                            <ListItem max=LIST_HEIGHT shrink=1.0>
                                <Scroll fit=true>
                                    <CommandPaletteRows shown id={id.with(String::clone)} />
                                </Scroll>
                            </ListItem>
                        </List>
                    </PalettePanel>
                </Backdrop>
            }
        }</unstyled::CommandPalette>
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
                            <Text style=TextStyle::CAPTION>{title}</Text>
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
fn PalettePanel(children: Child) -> NodeId {
    view! {
        <Frame padding=MARGIN>
            <Frame
                width={Extent::at_most(WIDTH)}
                fill=ColorRole::Surface
                border={Border::DEFAULT}
                radius=Radius::Lg
                padding=PADDING
            >
                {children}
            </Frame>
        </Frame>
    }
}

#[component]
pub(crate) fn CommandPaletteField(placeholder: Prop<String>) -> NodeId {
    view! {
        <unstyled::SearchListField
            placeholder
            geometry={field_geometry()}
            text={|row: TextRowHandle| view! {
                <FieldText row />
            }}
        >|handle: TextInputHandle|
            <FieldFace handle>
                <Frame
                    height=SEARCH_HEIGHT
                    fill=ColorRole::Surface
                    border={Border::new(ColorRole::Accent)}
                    radius=Radius::Md
                    padding={Padding::horizontal(PADDING_HORIZONTAL)}
                >
                    <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                        <Text color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph=ICON_SEARCH />
                        </Text>
                        <ListItem grow=1.0>
                            <Frame>{handle.field}</Frame>
                        </ListItem>
                    </List>
                </Frame>
            </FieldFace>
        </unstyled::SearchListField>
    }
}

#[component]
fn CommandPaletteRow(key: String) -> NodeId {
    let density = use_density();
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
                    size={move || RowSize::Palette(density.get())}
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
