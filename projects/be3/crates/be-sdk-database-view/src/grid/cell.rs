use be_sdk_beui::beui::accesskit::{Node, Role};
use be_sdk_beui::beui::icons::{ICON_SQUARE, ICON_SQUARE_CHECK, ICON_TRIANGLE_ALERT};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, NodeId, TextAlign};
use be_sdk_database::color_of;
use be_sdk_ui_database::{cell_text, misfit};
use be_type_database::database::{CellValue, DatabaseValue};
use be_type_database::database_schema::DatabaseFieldType;
use beui::{Align, Direction, Overflow};
use uuid::Uuid;

use super::{CELL_PADDING, Entry, LINE, Sheet};
use crate::table::{Line, TableView};

const SWATCH_WIDTH: f32 = 18.0;
const SWATCH_HEIGHT: Size = Size::Custom(14.0);

/// Whether the cell shows a box to tick.
pub(super) fn has_mark(data: &TableView, line: Line, id: Uuid) -> bool {
    let boolean = data.with_field(id, |field| field.field_type == DatabaseFieldType::Boolean);
    if boolean != Some(true) {
        return false;
    }
    let Line::Row(row) = line else {
        return true;
    };
    data.row(row).is_none_or(|row| {
        let other = |value: &DatabaseValue| !matches!(value, DatabaseValue::Boolean(_));
        row.misread(id).is_none() && !row.value(id).is_some_and(other)
    })
}

#[component]
pub(super) fn Cell(
    sheet: Sheet,
    entry: Entry,
    id: Uuid,
    line: ReadSignal<Line>,
    position: ReadSignal<usize>,
    height: Memo<Size>,
) -> NodeId {
    let data = sheet.data;
    let field = create_memo(move || {
        let fields = data.columns;
        fields.with(|fields| fields.iter().find(|field| field.id == id).cloned())
    });
    let width = create_memo(move || {
        let width = field.with(|field| field.as_ref().map_or(0.0, |field| data.width(field)));
        Size::Custom(width - LINE)
    });
    let value = create_memo(move || {
        let (entry, field) = (entry.get()?, field.get()?);
        entry.cell(&field)
    });
    let marked = create_memo(move || has_mark(&data, line.get(), id));
    let text = create_memo(move || {
        let (Some(entry), Some(field)) = (entry.get(), field.get()) else {
            return String::new();
        };
        match marked.get() {
            true => String::new(),
            false => {
                let text = data.labels.with(|labels| cell_text(&entry, &field, labels));
                // A cell shows one line, whatever was pasted into it.
                match text.contains(['\n', '\r']) {
                    true => text.lines().collect::<Vec<&str>>().join(" "),
                    false => text,
                }
            }
        }
    });
    let wrong = create_memo(move || {
        value.with(|value| {
            field.with(|field| {
                let (value, field) = (value.as_ref()?, field.as_ref()?);
                misfit(value, field)
            })
        })
    });
    let place = create_memo(move || Some((position.get(), data.column_at(id)?)));
    let active = create_memo(move || {
        let selected = data.selected.get();
        selected.is_some_and(|held| held.field == Some(id) && held.line == line.get())
    });
    let chosen = create_memo(move || {
        data.area.with(|area| {
            let (area, (line, column)) = (area.as_ref()?, place.get()?);
            Some(area.holds(line, column) && (area.is_cell() || !active.get()))
        }) == Some(true)
    });
    let checked = create_memo(move || {
        value.with(|value| matches!(value, Some(CellValue::Value(DatabaseValue::Boolean(true)))))
    });
    let swatch = create_memo(move || match value.get() {
        Some(CellValue::Value(DatabaseValue::Color(color))) => Some(color_of(color)),
        _ => None,
    });
    let align = create_memo(move || {
        let number =
            value.with(|value| matches!(value, Some(CellValue::Value(DatabaseValue::Number(_)))));
        match number && wrong.get().is_none() {
            true => TextAlign::End,
            false => TextAlign::Start,
        }
    });
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::GridCell);
        if let Some((_, column)) = place.get() {
            node.set_column_index(column + 1);
        }
        let label = match (marked.get(), checked.get()) {
            (true, true) => "Checked".to_owned(),
            (true, false) => "Not checked".to_owned(),
            (false, _) => text.get(),
        };
        node.set_label(match label.is_empty() {
            true => "Blank".to_owned(),
            false => label,
        });
        if let Some(wrong) = wrong.get() {
            node.set_description(wrong);
        }
        node.set_selected(active.get() || chosen.get());
        node
    }));
    let node = component_node();
    create_effect(move || {
        let now = node.try_get().filter(|_| active.get());
        match now {
            Some(_) => sheet.active.set(now),
            None if sheet.active.get_untracked() == node.try_get() => sheet.active.set(None),
            None => {}
        }
    });
    let fill = move || match chosen.get() {
        true => ColorRole::Picked,
        false => ColorRole::Background,
    };
    let color = move || match wrong.get() {
        Some(_) => TextColor::Danger,
        None => TextColor::Default,
    };
    view! {
        <Frame
            @test_id={move || format!("database-view.cell.{}.{id}", position.get())}
            width={width}
            height={height}
            fill={fill}
            padding={Padding::horizontal(CELL_PADDING)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=CELL_PADDING>
                <Show value={marked}>
                    <Text
                        align=TextAlign::Center
                        @test_id={move || format!("database-view.cell.{}.{id}.tick", position.get())}
                    >
                        <Icon
                            glyph={move || match checked.get() {
                                true => ICON_SQUARE_CHECK,
                                false => ICON_SQUARE,
                            }}
                        />
                    </Text>
                </Show>
                <Show value={move || wrong.get().is_some()}>
                    <Text color=TextColor::Danger align=TextAlign::Center>
                        <Icon glyph=ICON_TRIANGLE_ALERT />
                    </Text>
                </Show>
                <Show value={swatch}>|color: ReadSignal<Color32>|
                    <ListItem length=SWATCH_WIDTH>
                        <Frame
                            height=SWATCH_HEIGHT
                            fill={ColorRole::custom(color)}
                            border={Border::new(ColorRole::Border)}
                            radius=Radius::Mark
                        />
                    </ListItem>
                </Show>
                <ListItem grow=1.0>
                    <Text align={align} color={color} overflow=Overflow::Ellipsis>{text}</Text>
                </ListItem>
            </List>
        </Frame>
    }
}
