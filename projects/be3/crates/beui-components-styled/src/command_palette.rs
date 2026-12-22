use crate::frame::{Border, ColorRole, Frame, Radius};

use crate::dialog::{Scrim, Scrimmed};
use crate::list::List;
use crate::row::{RowFace, RowSize, RowTrailing};
use crate::scroll::Scroll;
use crate::text::{Icon, Text, TextColor};
use crate::text_input::text_input_style;
use crate::tokens::{Padding, Size, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    CommandPaletteApi, CommandRowHandle, PaletteItem, PaletteItems, PaletteScore, TextInputHandle,
    WindowBackdropHandle,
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

#[component]
pub fn CommandPalette(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CommandPaletteApi>,
    open: Binding<bool>,
    #[prop(default = PaletteItems::Actions)] items: PaletteItems,
    #[prop(default = PaletteItem::substring_score as PaletteScore)] score: PaletteScore,
    #[prop(default = create_signal(String::new()))] query: Signal<String>,
    #[prop(default = "Run a command".to_owned())] placeholder: Prop<String>,
    #[prop(default = "Command palette".to_owned())] label: Prop<String>,
    #[prop(default = "command-palette".to_owned())] id: String,
    #[prop(default = None)] shown_in: Prop<Option<beui_view::types::WindowId>>,
    on_choose: Callback<String>,
) -> NodeId {
    let search_id = format!("{id}.search");
    let row_id = id.clone();
    view! {
        <unstyled::CommandPalette
            api
            open
            items
            score
            query
            label
            shown_in
            on_choose={move |key: String| on_choose.call(key)}
            list_height=LIST_HEIGHT
            spacing={PADDING.px()}
            search_placeholder={placeholder}
            search_content={move |handle| view! {
                <PaletteSearch @test_id={search_id.clone()} handle />
            }}
            search_style={text_input_style()}
            scroll={|rows: NodeId| view! {
                <Scroll fit=true>{rows}</Scroll>
            }}
            row={move |handle: CommandRowHandle| {
                let row_test_id = format!("{row_id}.item.{}", handle.key);
                view! {
                    <PaletteRow @test_id={row_test_id} handle />
                }
            }}
        >|content| {
            let id = id.clone();
            view! {
                <unstyled::WindowBackdrop
                    face={|backdrop: WindowBackdropHandle| view! {
                        <Scrimmed backdrop scrim=Scrim::Soft />
                    }}
                >
                    <PalettePanel @test_id={id}>{content}</PalettePanel>
                </unstyled::WindowBackdrop>
            }
        }</unstyled::CommandPalette>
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
pub(crate) fn PaletteSearch(handle: TextInputHandle) -> NodeId {
    let TextInputHandle { field, .. } = handle;
    view! {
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
                    <Frame>{field}</Frame>
                </ListItem>
            </List>
        </Frame>
    }
}

#[component]
pub(crate) fn PaletteRow(handle: CommandRowHandle) -> NodeId {
    let CommandRowHandle {
        label,
        detail,
        glyph,
        image,
        shortcut,
        checked,
        disabled,
        highlighted,
        hovered,
        ..
    } = handle;
    let trailing = create_memo(move || match checked.get() {
        Some(true) => RowTrailing::Check,
        _ => RowTrailing::None,
    });
    view! {
        <RowFace
            hovered
            selected={highlighted}
            disabled
            size=RowSize::Large
            label
            detail
            glyph
            image
            leading=true
            shortcut
            trailing
        />
    }
}
