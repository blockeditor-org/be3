use be_sdk_beui::beui::icons::{ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_SQUARE, ICON_SQUARE_CHECK};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, Key, KeyPress, NodeId, TextAlign};
use be_sdk_ui_database::cell_text;
use be_type_database::database::{DatabaseColor, DatabaseValue};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use be_type_database::database_view::{DatabaseView, DatabaseViewSort, SortDirection};
use beui::Overflow;
use std::collections::HashMap;
use uuid::Uuid;

use crate::database_view::root::data::Data;
use crate::database_view::sort::{
    DisplayRow, ROW_HEADER_WIDTH, ROW_HEIGHT, column_name, column_width, display_rows, next_sort,
};
use beui::{Align, Direction};

const CELL_PADDING: Space = Space::Sm;
const SWATCH_WIDTH: f32 = 18.0;
const SWATCH_HEIGHT: Size = Size::Custom(14.0);

#[component]
pub fn Spreadsheet(data: Data) -> NodeId {
    let display = display(data);
    let fields = data.fields;
    let keys = create_memo(move || {
        display.with(|display| display.iter().map(|row| row.index).collect::<Vec<usize>>())
    });
    let empty = create_memo(move || fields.with(Vec::is_empty));
    let keyboard = Callback::new(keyboard(data, display));
    view! {
        <Frame fill=ColorRole::Background>
            <List spacing=Space::None>
                <Show
                    value={empty}
                    fallback={move || view! {
                        <ListItem grow=1.0>
                            <Grid
                                data={data}
                                header={data}
                                display={display}
                                keys={keys}
                                on_key={keyboard}
                            />
                        </ListItem>
                    }}
                >
                    <Frame padding=Space::Lg>
                        <Text style=TextStyle::CAPTION>"This database has no columns yet."</Text>
                    </Frame>
                </Show>
            </List>
        </Frame>
    }
}

#[component]
fn Grid(
    data: Data,
    header: Data,
    display: Memo<Vec<DisplayRow>>,
    keys: Memo<Vec<usize>>,
    on_key: Callback<KeyPress, bool>,
) -> NodeId {
    let positions = create_memo(move || {
        display.with(|display| {
            display
                .iter()
                .enumerate()
                .map(|(position, row)| (row.index, position))
                .collect::<HashMap<usize, usize>>()
        })
    });
    view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <Scroll>
                    <Scroll direction=Direction::Horizontal>
                        <Interactive focusable=true on_key={on_key}>
                            <List spacing=Space::None>
                                <HeaderRow data={header} />
                                <VirtualList
                                    value={keys}
                                    item_size=ROW_HEIGHT
                                    overscan={ROW_HEIGHT * 2.0}
                                >|index: ReadSignal<usize>|
                                    <Row
                                        data={data}
                                        display={display}
                                        positions={positions}
                                        index={index}
                                    />
                                </VirtualList>
                            </List>
                        </Interactive>
                    </Scroll>
                </Scroll>
            </ListItem>
        </List>
    }
}

#[component]
fn HeaderRow(data: Data) -> NodeId {
    let fields = data.fields;
    let keys = create_memo(move || {
        fields.with(|fields| fields.iter().map(|field| field.id).collect::<Vec<Uuid>>())
    });
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Frame
                width={Size::Custom(ROW_HEADER_WIDTH)}
                height={Size::Custom(ROW_HEIGHT)}
                fill=ColorRole::Surface
                border={Border::new(ColorRole::Border)}
            />
            <ForEach value={keys}>|id: Uuid| {
                let field = create_memo(move || {
                    fields.with(|fields| fields.iter().find(|field| field.id == id).cloned())
                });
                let position = create_memo(move || {
                    fields.with(|fields| fields.iter().position(|field| field.id == id))
                });
                let label = create_memo(move || {
                    let name = field.with(|field| {
                        field.as_ref().map_or_else(String::new, |field| field.name.clone())
                    });
                    match position.get() {
                        Some(position) => format!("{}  {name}", column_name(position)),
                        None => name,
                    }
                });
                let width = create_memo(move || {
                    field.with(|field| {
                        Size::Custom(field.as_ref().map_or(0.0, |field| column_width(field.field_type)))
                    })
                });
                let sorted = sorted_direction(data.sort, id);
                let resort = move || {
                    let sort = next_sort(data.sort.get_untracked(), id);
                    data.operate_view(DatabaseView::set_sort(sort));
                };
                view! {
                    <HeaderCell
                        label={label}
                        width={width}
                        sorted={sorted}
                        @test_id={format!("database-view.column.{id}")}
                        on_click={resort}
                    />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn HeaderCell(
    label: Prop<String>,
    width: Prop<Size>,
    sorted: Prop<Option<SortDirection>>,
    on_click: Callback<()>,
) -> NodeId {
    let press = beui::styled::Press::new().on_click(on_click);
    view! {
        <Frame
            width=width
            height={Size::Custom(ROW_HEIGHT)}
            fill=ColorRole::Surface
            border={Border::new(ColorRole::Border)}
        >
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                <Frame padding={Padding::horizontal(CELL_PADDING)}>
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                        <Text>{label}</Text>
                        <Spacer />
                        <Show value={sorted}>|direction: ReadSignal<SortDirection>|
                            <Text color=TextColor::Muted align=TextAlign::Center>
                                <Icon
                                    glyph={move || match direction.get() {
                                        SortDirection::Ascending => Some(ICON_ARROW_UP),
                                        SortDirection::Descending => Some(ICON_ARROW_DOWN),
                                    }}
                                />
                            </Text>
                        </Show>
                    </List>
                </Frame>
            </Interactive>
        </Frame>
    }
}

#[component]
fn Row(
    data: Data,
    display: Memo<Vec<DisplayRow>>,
    positions: Memo<HashMap<usize, usize>>,
    index: ReadSignal<usize>,
) -> NodeId {
    let position =
        create_memo(move || positions.with(|positions| positions.get(&index.get()).copied()));
    let entry = create_memo(move || {
        let position = position.get()?;
        display.with(|display| display.get(position).cloned())
    });
    let number = create_memo(move || {
        position
            .get()
            .map_or_else(String::new, |position| (position + 1).to_string())
    });
    let selected = create_memo(move || {
        data.selected
            .get()
            .is_some_and(|selection| selection.row == index.get())
    });
    let fields = data.fields;
    let keys = create_memo(move || {
        fields.with(|fields| fields.iter().map(|field| field.id).collect::<Vec<Uuid>>())
    });
    let header_fill = move || match selected.get() {
        true => ColorRole::AccentSoft,
        false => ColorRole::Surface,
    };
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem length=ROW_HEADER_WIDTH>
                <Frame
                    height={Size::Custom(ROW_HEIGHT)}
                    fill={header_fill}
                    border={Border::new(ColorRole::Border)}
                >
                    <Text style=TextStyle::CAPTION align=TextAlign::Center>{number}</Text>
                </Frame>
            </ListItem>
            <ForEach value={keys}>|id: Uuid| {
                let field = create_memo(move || {
                    fields.with(|fields| fields.iter().find(|field| field.id == id).cloned())
                });
                view! {
                    <Cell data={data} entry={entry} field={field} row={index} />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn Cell(
    data: Data,
    entry: Memo<Option<DisplayRow>>,
    field: Memo<Option<DatabaseField>>,
    row: ReadSignal<usize>,
) -> NodeId {
    let id = field
        .get_untracked()
        .map(|field| field.id)
        .unwrap_or_default();
    let width = create_memo(move || {
        field.with(|field| {
            Size::Custom(
                field
                    .as_ref()
                    .map_or(0.0, |field| column_width(field.field_type)),
            )
        })
    });
    let value =
        create_memo(move || entry.with(|entry| entry.as_ref().and_then(|entry| entry.row.get(id))));
    let text = create_memo(move || {
        let (Some(entry), Some(field)) = (entry.get(), field.get()) else {
            return String::new();
        };
        if field.field_type == DatabaseFieldType::Boolean {
            return String::new();
        }
        data.labels
            .with(|labels| cell_text(&entry.row, &field, labels))
    });
    let selected = create_memo(move || {
        data.selected
            .get()
            .is_some_and(|selection| selection.row == row.get() && selection.field == Some(id))
    });
    let boolean = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .is_some_and(|field| field.field_type == DatabaseFieldType::Boolean)
        })
    });
    let checked = create_memo(move || matches!(value.get(), Some(DatabaseValue::Boolean(true))));
    let check_glyph = move || match checked.get() {
        true => ICON_SQUARE_CHECK,
        false => ICON_SQUARE,
    };
    let colored = create_memo(move || matches!(value.get(), Some(DatabaseValue::Color(_))));
    let swatch = create_memo(move || match value.get() {
        Some(DatabaseValue::Color(color)) => swatch_color(color),
        _ => Color32::TRANSPARENT,
    });
    let align = create_memo(move || {
        let numeric = field.with(|field| {
            field
                .as_ref()
                .is_some_and(|field| field.field_type == DatabaseFieldType::Number)
        });
        match numeric {
            true => TextAlign::End,
            false => TextAlign::Start,
        }
    });
    let element_test_id = create_memo(move || format!("database-view.cell.{}.{id}", row.get()));
    let click = move || {
        let row = row.get_untracked();
        data.select(row, Some(id));
        if boolean.get_untracked() {
            let value = !checked.get_untracked();
            data.set_cell(row, id, Some(DatabaseValue::Boolean(value)));
        }
    };
    let shown = NodeRef::new();
    create_effect(move || {
        if selected.get()
            && let Some(node) = shown.try_get()
        {
            node.reveal();
        }
    });
    let glyph_color = TextColor::Default;
    let fill = move || match selected.get() {
        true => ColorRole::AccentSoft,
        false => ColorRole::Background,
    };
    let outline = move || match selected.get() {
        true => ColorRole::Accent,
        false => ColorRole::Border,
    };
    let press = beui::styled::Press::new().on_click(click);
    view! {
        <Frame
            @node_ref=&shown
            width=width
            height={Size::Custom(ROW_HEIGHT)}
            fill={fill}
            border={move || Some(Border::new(outline()))}
        >
            <Interactive
                @test_id={element_test_id}
                presses={press.presses()}
                on_pointer={press.on_pointer()}
            >
                <Frame padding={Padding::horizontal(CELL_PADDING)}>
                    <List direction=Direction::Horizontal align=Align::Center spacing=CELL_PADDING>
                        <Show value={boolean}>
                            <Text color={glyph_color} align=TextAlign::Center>
                                <Icon glyph={check_glyph} />
                            </Text>
                        </Show>
                        <Show value={colored}>
                            <ListItem length=SWATCH_WIDTH>
                                <Frame
                                    height=SWATCH_HEIGHT
                                    fill={ColorRole::custom(swatch)}
                                    border={Border::new(ColorRole::Border)}
                                    radius=Radius::Xs
                                />
                            </ListItem>
                        </Show>
                        <ListItem grow=1.0>
                            <Text align={align} overflow=Overflow::Ellipsis>{text}</Text>
                        </ListItem>
                    </List>
                </Frame>
            </Interactive>
        </Frame>
    }
}

fn swatch_color(color: DatabaseColor) -> Color32 {
    Color32::from_rgba_unmultiplied(color.red, color.green, color.blue, color.alpha)
}

fn sorted_direction(
    sort: Memo<Option<DatabaseViewSort>>,
    field_id: Uuid,
) -> Memo<Option<SortDirection>> {
    create_memo(move || {
        sort.get()
            .filter(|sort| sort.field_id == field_id)
            .map(|sort| sort.direction)
    })
}

pub fn display(data: Data) -> Memo<Vec<DisplayRow>> {
    let rows = data.rows;
    let fields = data.fields;
    let labels = data.labels;
    let sort = data.sort;
    let filters = data.filters;
    let selected = data.selected;
    create_memo(move || {
        rows.with(|rows| {
            fields.with(|fields| {
                labels.with(|labels| {
                    filters.with(|filters| {
                        display_rows(
                            rows,
                            selected.get().map(|selection| selection.row),
                            sort.get(),
                            filters,
                            fields,
                            labels,
                        )
                    })
                })
            })
        })
    })
}

fn keyboard(data: Data, display: Memo<Vec<DisplayRow>>) -> impl Fn(KeyPress) -> bool + use<> {
    move |press: KeyPress| {
        if !press.pressed {
            return false;
        }
        let step = match press.key {
            Key::ArrowLeft => (-1, 0),
            Key::ArrowRight => (1, 0),
            Key::ArrowUp => (0, -1),
            Key::ArrowDown => (0, 1),
            Key::Delete | Key::Backspace => {
                let Some(selection) = data.selected.get_untracked() else {
                    return false;
                };
                let Some(field) = selection.field else {
                    return false;
                };
                data.set_cell(selection.row, field, None);
                return true;
            }
            _ => return false,
        };
        move_selection(data, display, step)
    }
}

fn move_selection(data: Data, display: Memo<Vec<DisplayRow>>, (dx, dy): (isize, isize)) -> bool {
    let rows = display.get_untracked();
    let fields = data.fields.get_untracked();
    if rows.is_empty() || fields.is_empty() {
        return false;
    }
    let (position, column) = match data.selected.get_untracked() {
        Some(selection) => {
            let position = rows
                .iter()
                .position(|row| row.index == selection.row)
                .unwrap_or(0);
            let column = selection
                .field
                .and_then(|field| fields.iter().position(|shown| shown.id == field))
                .unwrap_or(0);
            (
                position.saturating_add_signed(dy).min(rows.len() - 1),
                column.saturating_add_signed(dx).min(fields.len() - 1),
            )
        }
        None => (0, 0),
    };
    data.select(rows[position].index, Some(fields[column].id));
    true
}
