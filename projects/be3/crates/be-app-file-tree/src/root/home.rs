//! What Home shows above the places on a narrow dock, where it is a page: the tabs shown last as cards
//! and the pins as buttons, each with the menu its row has in the sidebar.

use be_sdk_beui::be_block::SYSTEM_TYPES;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::card::{self, INSIDE_BORDER};
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, Direction, NodeId, Overflow, TextAlign, Track};
use be_sdk_beui::{LiveExt, block_icon_color};

use super::bar::OrganizationName;
use super::icons::{BlockPicture, PictureAt};
use super::menu::{RowMenu, RowTools};
use super::rows::{Row, RowKey};
use super::ui::row_test_id;

/// How high a card's picture is.
const PICTURE: Size = Size::Custom(92.0);
const GAP: Space = Space::Md;
/// As far in as a row of the places is, whose highlight is around it.
const INSET: Space = Space::Xs;
/// Above a heading, and from it to what is under it.
const PART_ABOVE: Space = Space::Xl2;
const PART_BELOW: Space = Space::Lg;
/// How many cards there are, all in one row: the rest are in the list See all opens.
const COLUMNS: usize = 2;

#[component]
pub(crate) fn HomeCards(tools: RowTools, on_open: Callback<RowKey>) -> NodeId {
    let editor = tools.editor;
    let cards = tools.tree.cards();
    let of = move |wanted: fn(&RowKey) -> bool| {
        create_memo(move || {
            cards.with(|cards| {
                let wanted = cards.iter().filter(|key| wanted(key));
                wanted.cloned().collect::<Vec<_>>()
            })
        })
    };
    let recent = of(|key| matches!(key, RowKey::RecentTab(_)));
    let recent = create_memo(move || {
        recent.with(|recent| Vec::from_iter(recent.iter().take(COLUMNS).cloned()))
    });
    let pins = of(|key| matches!(key, RowKey::Pin(_)));
    let all = move || editor.show_tabs();
    view! {
        <List spacing=Space::None>
            <OrganizationName tools />
            <Show value={move || !recent.with(Vec::is_empty)}>
                <Part>
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                        <ListItem grow=1.0>
                            <Text weight=Weight::Semibold>"Recent"</Text>
                        </ListItem>
                        <Toolbar>||
                            <Button
                                label="See all"
                                icon_only=true
                                leading={view! {
                                    <Text color=TextColor::Accent>"See all"</Text>
                                }}
                                @test_id={"file-tree.recent.all"}
                                on_click={all}
                            />
                        </Toolbar>
                    </List>
                    <Grid
                        columns={vec![Track::Fraction(1.0); COLUMNS]}
                        column_spacing=GAP
                        row_spacing=GAP
                    >
                        <ForEach value={recent}>|key: RowKey|
                            <RecentCard tools key on_open />
                        </ForEach>
                    </Grid>
                </Part>
            </Show>
            <Show value={move || !pins.with(Vec::is_empty)}>
                <Part>
                    <Text weight=Weight::Semibold>"Pinned"</Text>
                    <List direction=Direction::Horizontal spacing=GAP wrap=true>
                        <ForEach value={pins}>|key: RowKey|
                            <Pin tools key on_open />
                        </ForEach>
                    </List>
                </Part>
            </Show>
        </List>
    }
}

/// A heading and what is under it.
#[component]
fn Part(children: Children<ListItem>) -> NodeId {
    view! {
        <Frame padding={Padding::horizontal(INSET).top(PART_ABOVE)}>
            <List spacing=PART_BELOW>{children}</List>
        </Frame>
    }
}

fn label(row: Memo<Option<Row>>) -> Memo<String> {
    create_memo(move || {
        row.with(|row| {
            row.as_ref()
                .map(|row| row.label.clone())
                .unwrap_or_default()
        })
    })
}

/// A tab shown last: its document's picture and name, and where that lies or what is beside it in the
/// tab.
#[component]
fn RecentCard(tools: RowTools, key: RowKey, on_open: Callback<RowKey>) -> NodeId {
    let editor = tools.editor;
    let row = tools.tree.row({
        let key = key.clone();
        move || key.clone()
    });
    let label = label(row);
    let within = create_memo(move || {
        let Some(row) = row.get() else {
            return String::new();
        };
        let within = move || {
            let above = editor.info(row.id?).get()?.parent?.block()?;
            let above = editor.info(above).get()?;
            // The pages of the files are kept in the settings, which are no place to go.
            if SYSTEM_TYPES.contains(&above.block_type) {
                return None;
            }
            Some(above.label(editor.block_types().get().as_ref()).name)
        };
        row.detail.clone().or_else(within).unwrap_or_default()
    });
    let named = row_test_id(&key);
    let menu = key.clone();
    let card = view! {
        <Card padding=INSIDE_BORDER>||
            <Pressable
                label={label}
                radius={card::RADIUS}
                @test_id={named}
                on_click={move || on_open.call(key.clone())}
            >||
                <List spacing=Space::None>
                    <Frame height=PICTURE>
                        <BlockPicture editor row at=PictureAt::Card(TileSize::Large) />
                    </Frame>
                    <Frame padding=Space::Lg>
                        <List spacing=Space::None>
                            <Text overflow=Overflow::Ellipsis>{label}</Text>
                            <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>
                                {within}
                            </Text>
                        </List>
                    </Frame>
                </List>
            </Pressable>
        </Card>
    };
    view! {
        <ContextMenu
            items={view! {
                <RowMenu tools key={menu} />
            }}
        >
            {card}
        </ContextMenu>
    }
}

#[component]
fn Pin(tools: RowTools, key: RowKey, on_open: Callback<RowKey>) -> NodeId {
    let row = tools.tree.row({
        let key = key.clone();
        move || key.clone()
    });
    let theme = use_theme();
    let color = create_memo(move || {
        let color = row.with(|row| row.as_ref().and_then(|row| row.icon_color));
        block_icon_color(&theme, color)
    });
    let glyph = create_memo(move || row.with(|row| row.as_ref().and_then(|row| row.glyph)));
    let named = row_test_id(&key);
    let menu = key.clone();
    let pin = view! {
        <Button
            label={label(row)}
            leading={view! {
                <Text color={color} align=TextAlign::Center>
                    <Icon glyph={glyph} />
                </Text>
            }}
            @test_id={named}
            on_click={move || on_open.call(key.clone())}
        />
    };
    view! {
        <ContextMenu
            items={view! {
                <RowMenu tools key={menu} />
            }}
        >
            {pin}
        </ContextMenu>
    }
}
