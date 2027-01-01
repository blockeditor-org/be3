//! The heads of the columns: a press on one selects its column, its edge drawn sets its width, and
//! its menu has the rest.

use be_sdk_beui::beui::accesskit::{Node, Role, SortDirection as Sorted};
use be_sdk_beui::beui::canvas::Interactive;
use be_sdk_beui::beui::icons::{
    ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_CHEVRON_DOWN, ICON_EYE_OFF, ICON_FOLD_HORIZONTAL,
    ICON_RULER, ICON_UNFOLD_HORIZONTAL, ICON_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{CursorIcon, NodeId, PointerPress, Pos2, TextAlign};
use be_type_database::database_view::{ColumnRef, SortDirection};
use beui::{Align, Align2, Area as Within, Direction, FingerClaim, Overflow};
use uuid::Uuid;

use super::{CELL_PADDING, LINE, Sheet};
use crate::area::Area;
use crate::sort::{ROW_HEADER_WIDTH, column_name};
use crate::table::TableView;

/// The part of a head's end that draws its column wider or narrower.
const EDGE: f32 = 10.0;
const MENU_WIDTH: Size = Size::Md;
const LEAST_WIDTH: f32 = 40.0;
const MOST_WIDTH: f32 = 1_200.0;
/// How much wider or narrower the menu makes a column at a time.
const WIDTH_STEP: f32 = 20.0;

#[component]
pub(super) fn Head(sheet: Sheet) -> NodeId {
    let data = sheet.data;
    let fields = data.columns;
    let keys = create_memo(move || {
        fields.with(|fields| fields.iter().map(|field| field.id).collect::<Vec<Uuid>>())
    });
    component_accessibility(create_memo(|| Node::new(Role::Row)));
    view! {
        <Frame
            fill=ColorRole::Border
            padding={Padding::ZERO.bottom(Space::Custom(LINE)).right(Space::Custom(LINE))}
        >
            <List direction=Direction::Horizontal spacing=Space::Custom(LINE)>
                <HeadButton label={"Select all"} on_click={move || data.select_all()}>
                    <Frame
                        width={Size::Custom(ROW_HEADER_WIDTH - LINE)}
                        height={sheet.cell_height()}
                        fill=ColorRole::Surface
                    />
                </HeadButton>
                <ForEach value={keys}>|id: Uuid|
                    <ColumnHead sheet={sheet} id />
                </ForEach>
            </List>
        </Frame>
    }
}

/// A button that leaves the keyboard with the cells: by keys, the cells have what it does.
#[component]
fn HeadButton(label: Prop<String>, on_click: Callback<()>, children: NodeId) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Button);
        node.set_label(label.get());
        node
    }));
    let press = Press::new().on_click(move || on_click.call(()));
    view! {
        <Interactive
            focusable=true
            tab_stop=false
            press_focus=false
            capture_presses=Within::Whole
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_activate={move || on_click.call(())}
        >
            {children}
        </Interactive>
    }
}

#[component]
fn ColumnHead(sheet: Sheet, id: Uuid) -> NodeId {
    let data = sheet.data;
    let name = create_memo(move || {
        data.with_field(id, |field| field.name.clone())
            .unwrap_or_default()
    });
    let label = create_memo(move || match data.position(id) {
        Some(position) => format!("{}  {}", column_name(position), name.get()),
        None => name.get(),
    });
    let width = create_memo(move || {
        data.with_field(id, |field| data.width(field))
            .unwrap_or(0.0)
    });
    let sorted = create_memo(move || {
        let (column, direction) = data.sort.get()?;
        (column.id() == id).then_some(direction)
    });
    let chosen = create_memo(move || {
        let at = data.column_at(id);
        let area = data.area.get();
        at.zip(area)
            .is_some_and(|(at, area)| area.columns.contains(&at))
    });
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::ColumnHeader);
        node.set_label(name.get());
        if let Some(at) = data.column_at(id) {
            node.set_column_index(at + 1);
        }
        match sorted.get() {
            Some(SortDirection::Ascending) => node.set_sort_direction(Sorted::Ascending),
            Some(SortDirection::Descending) => node.set_sort_direction(Sorted::Descending),
            None => {}
        }
        node
    }));
    let fill = move || match chosen.get() {
        true => ColorRole::Picked,
        false => ColorRole::Surface,
    };
    let reach = move |press: PointerPress| {
        if let Some((_, column)) = sheet.cell_at(press.pos)
            && let Some((_, field)) = untrack(|| data.cell_of(0, column))
        {
            data.select_column(field, true);
            let line = sheet.cell_at(press.pos).map_or(0, |(line, _)| line);
            sheet.show(&Area::cell(line, column));
        }
    };
    let pick = move |press: PointerPress| {
        data.select_column(id, press.modifiers.shift);
        sheet.touched.set(press.touch);
    };
    let press = Press::new()
        .on_press(move |press: PointerPress| {
            if !press.touch {
                pick(press);
            }
        })
        .on_click_at(move |press: PointerPress| {
            if press.touch {
                pick(press);
            }
        })
        .on_secondary_press(move |press: PointerPress| {
            if !press.touch {
                data.select_column(id, false);
                sheet.menu.set(Some(id));
            }
            true
        });
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if !press.touch {
                reach(press);
            }
        })
        .repeat(true)
        .press(press);
    let menu = NodeRef::new();
    create_effect(move || {
        if sheet.menu.get() == Some(id) {
            sheet.menu_at.set(MenuAnchor::Node(menu));
        }
    });
    let glyph = create_memo(move || match sorted.get() {
        Some(SortDirection::Ascending) => ICON_ARROW_UP,
        Some(SortDirection::Descending) => ICON_ARROW_DOWN,
        None => ICON_CHEVRON_DOWN,
    });
    let height = sheet.cell_height();
    let menu_width = use_tap_room(MENU_WIDTH);
    view! {
        <Layers>
            <Frame
                width={create_memo(move || Size::Custom(width.get() - LINE))}
                height={height}
                fill={fill}
            >
                <Interactive presses={drag.presses()} on_pointer={drag.on_pointer()}>
                    <Frame padding={Padding::ZERO.left(CELL_PADDING).right(Space::Xs)}>
                        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                            <ListItem grow=1.0>
                                <Text
                                    overflow=Overflow::Ellipsis
                                    @test_id={format!("database-view.column.{id}")}
                                >
                                    {label}
                                </Text>
                            </ListItem>
                            <HeadButton
                                @node_ref=&menu
                                @test_id={format!("database-view.column-menu.{id}")}
                                label={move || format!("Column {}", name.get())}
                                on_click={move || sheet.menu.set(Some(id))}
                            >
                                <Frame width={menu_width} height={height}>
                                    <Text color=TextColor::Muted align=TextAlign::Center>
                                        <Icon glyph={glyph} />
                                    </Text>
                                </Frame>
                            </HeadButton>
                        </List>
                    </Frame>
                </Interactive>
            </Frame>
            <Show value={move || !data.view_read_only.get()}>
                <Edge data={data} id width={width} height={height} />
            </Show>
        </Layers>
    }
}

/// The end of a head, which draws its column wider or narrower.
#[component]
fn Edge(data: TableView, id: Uuid, width: Memo<f32>, height: Memo<Size>) -> NodeId {
    let from = create_signal(None::<(Pos2, f32)>);
    let pressed = move |press: PointerPress| {
        from.set(Some((press.pos, width.get_untracked())));
    };
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if let Some((start, width)) = from.get_untracked() {
                let width = width + press.pos.x - start.x;
                data.drawn
                    .set(Some((id, width.round().clamp(LEAST_WIDTH, MOST_WIDTH))));
            }
        })
        .on_drag_end(move |end: DragEnd| {
            if let Some((_, width)) = data.drawn.get_untracked()
                && !end.cancelled
            {
                set_width(data, id, Some(width));
            }
            data.drawn.set(None);
        })
        .press(
            Press::new()
                .on_press(pressed)
                .on_click_at(move |press: PointerPress| {
                    if press.clicks == 2 {
                        set_width(data, id, None);
                    }
                }),
        );
    view! {
        <Frame align=Align2::new(Align::End, Align::Center)>
            <Interactive
                @test_id={format!("database-view.column-edge.{id}")}
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
                capture_presses=Within::Whole
                takes={FingerClaim::along(Direction::Horizontal)}
                cursor={Some(CursorIcon::ResizeColumn)}
            >
                <Frame width={Size::Custom(EDGE)} height={height} />
            </Interactive>
        </Frame>
    }
}

fn set_width(data: TableView, id: Uuid, width: Option<f32>) {
    if let Some(column) = untrack(|| data.column(Some(id))) {
        data.set_width(column, width);
    }
}

/// What the menu of the column has, whichever it is opened for.
#[component]
pub(super) fn ColumnDeeds(sheet: Sheet) -> DynamicSegment<MenuItem> {
    let data = sheet.data;
    let of = create_memo(move |was: Option<&Option<Uuid>>| {
        // Kept while it closes.
        sheet.menu.get().or_else(|| was.copied().flatten())
    });
    view! {
        <Show value={of}>|id: ReadSignal<Uuid>| {
            let locked = data.view_read_only;
            let column = move || untrack(|| data.column(Some(id.get())));
            let sort = move |direction: Option<SortDirection>| {
                if let Some(column) = column() {
                    data.sort_by(direction.map(|direction| (column, direction)));
                }
            };
            let sorted = create_memo(move || {
                let sort: Option<(ColumnRef, SortDirection)> = data.sort.get();
                sort.filter(|(column, _)| column.id() == id.get())
                    .map(|(_, direction)| direction)
            });
            let widen = move |by: f32| {
                let id = id.get_untracked();
                if let Some(width) = untrack(|| data.with_field(id, |field| data.width(field))) {
                    set_width(data, id, Some((width + by).clamp(LEAST_WIDTH, MOST_WIDTH)));
                }
            };
            let set = create_memo(move || data.widths.with(|widths| widths.contains_key(&id.get())));
            let title = create_memo(move || data.title_field.get() == Some(id.get()));
            view! {
                <MenuItem
                    label="Sort ascending"
                    glyph=ICON_ARROW_UP
                    checked={move || Some(sorted.get() == Some(SortDirection::Ascending))}
                    radio=true
                    disabled={locked}
                    @test_id={"database-view.column.sort-ascending"}
                    on_click={move || sort(Some(SortDirection::Ascending))}
                />
                <MenuItem
                    label="Sort descending"
                    glyph=ICON_ARROW_DOWN
                    checked={move || Some(sorted.get() == Some(SortDirection::Descending))}
                    radio=true
                    disabled={locked}
                    @test_id={"database-view.column.sort-descending"}
                    on_click={move || sort(Some(SortDirection::Descending))}
                />
                <MenuItem
                    label="Don't sort"
                    glyph=ICON_X
                    disabled={move || locked.get() || sorted.get().is_none()}
                    @test_id={"database-view.column.sort-none"}
                    on_click={move || sort(None)}
                />
                <MenuItem
                    label="Wider"
                    glyph=ICON_UNFOLD_HORIZONTAL
                    separated=true
                    then=MenuThen::Stay
                    disabled={locked}
                    @test_id={"database-view.column.wider"}
                    on_click={move || widen(WIDTH_STEP)}
                />
                <MenuItem
                    label="Narrower"
                    glyph=ICON_FOLD_HORIZONTAL
                    then=MenuThen::Stay
                    disabled={locked}
                    @test_id={"database-view.column.narrower"}
                    on_click={move || widen(-WIDTH_STEP)}
                />
                <MenuItem
                    label="Usual width"
                    glyph=ICON_RULER
                    disabled={move || locked.get() || !set.get()}
                    @test_id={"database-view.column.usual-width"}
                    on_click={move || set_width(data, id.get_untracked(), None)}
                />
                <MenuItem
                    label="Hide"
                    glyph=ICON_EYE_OFF
                    separated=true
                    disabled={move || locked.get() || title.get()}
                    @test_id={"database-view.column.hide"}
                    on_click={move || {
                        if let Some(column) = column() {
                            data.set_hidden(column, true);
                        }
                    }}
                />
            }
        }</Show>
    }
}
