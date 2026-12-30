use be_sdk_beui::beui::canvas::Interactive;
use be_sdk_beui::beui::icons::{ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_SQUARE, ICON_SQUARE_CHECK};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, Key, KeyPress, NodeId, TextAlign};
use be_sdk_database::use_choice_colors;
use be_sdk_ui_database::cell_text;
use be_type_database::database::{CellValue, DatabaseColor, DatabaseRow, DatabaseValue};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use be_type_database::database_view::{ColumnRef, SortDirection};
use be_type_database::style::{CellAlign, CellStyle};
use beui::Overflow;
use std::rc::Rc;
use uuid::Uuid;

use crate::database_view::root::data::{Data, Line};
use crate::database_view::sort::{ROW_HEADER_WIDTH, ROW_HEIGHT, column_name, next_sort};
use beui::{Align, Direction};

const CELL_PADDING: Space = Space::Sm;
const SWATCH_WIDTH: f32 = 18.0;
/// How much of a cell's background is the color chosen for it, for the text to be read on it.
const BACKGROUND_SHARE: f32 = 0.25;
const SWATCH_HEIGHT: Size = Size::Custom(14.0);

#[component]
pub fn Spreadsheet(data: Data) -> NodeId {
    let fields = data.fields;
    let empty = create_memo(move || fields.with(Vec::is_empty));
    let keyboard = Callback::new(keyboard(data));
    view! {
        <Frame fill=ColorRole::Background fill_insets=true>
            <List spacing=Space::None>
                <Show
                    value={empty}
                    fallback={move || view! {
                        <ListItem grow=1.0>
                            <Grid data={data} header={data} on_key={keyboard} />
                        </ListItem>
                    }}
                >
                    <EmptyState title="This database has no columns yet." />
                </Show>
            </List>
        </Frame>
    }
}

#[component]
fn Grid(data: Data, header: Data, on_key: Callback<KeyPress, bool>) -> NodeId {
    let row = use_tap_room(ROW_HEIGHT);
    view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <Scroll>
                    <Scroll direction=Direction::Horizontal>
                        <Interactive focusable=true on_key={on_key}>
                            <List spacing=Space::None>
                                <HeaderRow data={header} />
                                <VirtualList
                                    value={data.lines}
                                    item_size={move || row.get().px()}
                                    overscan={move || row.get().px() * 2.0}
                                >|line: ReadSignal<Line>, position: ReadSignal<usize>|
                                    <Row data={data} line={line} position={position} />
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
                height={use_tap_room(ROW_HEIGHT)}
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
                        Size::Custom(field.as_ref().map_or(0.0, |field| data.width(field)))
                    })
                });
                let sorted = sorted_direction(data.sort, id);
                let resort = move || {
                    if let Some(column) = data.column(Some(id)) {
                        let sort = next_sort(data.sort.get_untracked(), column);
                        data.sort_by(sort);
                    }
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
            height={use_tap_room(ROW_HEIGHT)}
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
fn Row(data: Data, line: ReadSignal<Line>, position: ReadSignal<usize>) -> NodeId {
    let entry = create_memo(move || match line.get() {
        Line::Row(row) => data.row(row),
        Line::New(_) => None,
    });
    let number = create_memo(move || (position.get() + 1).to_string());
    let selected = create_memo(move || {
        data.selected
            .get()
            .is_some_and(|selection| selection.line == line.get())
    });
    let fields = data.fields;
    let keys = create_memo(move || {
        fields.with(|fields| fields.iter().map(|field| field.id).collect::<Vec<Uuid>>())
    });
    let header_fill = move || match selected.get() {
        true => ColorRole::Picked,
        false => ColorRole::Surface,
    };
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem length=ROW_HEADER_WIDTH>
                <Frame
                    height={use_tap_room(ROW_HEIGHT)}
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
                    <Cell data={data} entry={entry} field={field} line={line} position={position} />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn Cell(
    data: Data,
    entry: Memo<Option<Rc<DatabaseRow>>>,
    field: Memo<Option<DatabaseField>>,
    line: ReadSignal<Line>,
    position: ReadSignal<usize>,
) -> NodeId {
    let id = field
        .get_untracked()
        .map(|field| field.id)
        .unwrap_or_default();
    let width = create_memo(move || {
        field.with(|field| Size::Custom(field.as_ref().map_or(0.0, |field| data.width(field))))
    });
    let value = create_memo(move || {
        entry.with(|entry| entry.as_ref().and_then(|entry| entry.value(id).cloned()))
    });
    let style = create_memo(move || {
        entry.with(|entry| {
            field.with(|field| {
                let shown = entry.as_ref().zip(field.as_ref());
                shown.map_or_else(CellStyle::default, |(entry, field)| entry.style(field))
            })
        })
    });
    let boolean = create_memo(move || {
        field.with(|field| {
            let field = field.as_ref();
            let field = field.filter(|field| field.field_type == DatabaseFieldType::Boolean);
            field.is_some_and(|field| {
                entry.with(|entry| {
                    entry.as_ref().is_none_or(|entry| {
                        let formula = matches!(entry.cell(field), Some(CellValue::Formula(_)));
                        entry.misread(id).is_none() && !formula
                    })
                })
            })
        })
    });
    let text = create_memo(move || {
        let (Some(entry), Some(field)) = (entry.get(), field.get()) else {
            return String::new();
        };
        if boolean.get() {
            return String::new();
        }
        data.labels.with(|labels| cell_text(&entry, &field, labels))
    });
    let selected = create_memo(move || {
        data.selected
            .get()
            .is_some_and(|selection| selection.line == line.get() && selection.field == Some(id))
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
        match style.with(|style| style.align) {
            Some(CellAlign::Start) => TextAlign::Start,
            Some(CellAlign::Center) => TextAlign::Center,
            Some(CellAlign::End) => TextAlign::End,
            None if numeric => TextAlign::End,
            None => TextAlign::Start,
        }
    });
    let colors = use_choice_colors();
    let theme = use_theme();
    let weight = move || match style.with(|style| style.bold) {
        Some(true) => Weight::Bold,
        _ => Weight::Normal,
    };
    let italic = move || style.with(|style| style.italic) == Some(true);
    let color = move || {
        let chosen = style.with(|style| style.color);
        chosen.map_or(TextColor::Default, |color| {
            TextColor::Custom(colors.get(color))
        })
    };
    let element_test_id =
        create_memo(move || format!("database-view.cell.{}.{id}", position.get()));
    let click = move || {
        let line = line.get_untracked();
        data.select(line, Some(id));
        if boolean.get_untracked() {
            let value = !checked.get_untracked();
            data.set_cell(line, id, Some(DatabaseValue::Boolean(value).into()));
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
        true => ColorRole::Picked,
        false => match style.with(|style| style.background) {
            Some(color) => {
                let ground = theme.background.get();
                ColorRole::Custom(ground.mix(colors.get(color), BACKGROUND_SHARE))
            }
            None => ColorRole::Background,
        },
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
            height={use_tap_room(ROW_HEIGHT)}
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
                            <Text
                                align={align}
                                overflow=Overflow::Ellipsis
                                weight={weight}
                                italic={italic}
                                color={color}
                            >
                                {text}
                            </Text>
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
    sort: Memo<Option<(ColumnRef, SortDirection)>>,
    field_id: Uuid,
) -> Memo<Option<SortDirection>> {
    create_memo(move || {
        sort.get()
            .filter(|(column, _)| column.id() == field_id)
            .map(|(_, direction)| direction)
    })
}

fn keyboard(data: Data) -> impl Fn(KeyPress) -> bool + use<> {
    move |press: KeyPress| {
        if !press.pressed {
            return false;
        }
        let (columns, rows) = match press.key {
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
                data.set_cell(selection.line, field, None);
                return true;
            }
            _ => return false,
        };
        data.step_selection(rows, columns);
        true
    }
}
