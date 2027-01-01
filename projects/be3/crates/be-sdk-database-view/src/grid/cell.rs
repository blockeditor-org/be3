use be_sdk_beui::beui::accesskit::{Node, Role};
use be_sdk_beui::beui::icons::{ICON_SQUARE, ICON_SQUARE_CHECK, ICON_TRIANGLE_ALERT};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, NodeId, TextAlign};
use be_sdk_database::color_of;
use be_sdk_ui_database::{cell_text, misfit};
use be_type_database::database::{CellValue, DatabaseRow, DatabaseValue};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use beui::{Align, Direction, Overflow};
use uuid::Uuid;

use super::{CELL_PADDING, LINE, Shared, Sheet};
use crate::sort::BlockLabels;
use crate::table::{Line, TableView};

const SWATCH_WIDTH: f32 = 18.0;
const SWATCH_HEIGHT: Size = Size::Custom(14.0);

/// Whether the cell shows a box to tick.
pub(super) fn has_mark(data: &TableView, line: Line, id: Uuid) -> bool {
    let Some(field) = data.with_field(id, DatabaseField::clone) else {
        return false;
    };
    let row = match line {
        Line::Row(row) => data.row(row),
        Line::New(_) => None,
    };
    marks(row.as_deref(), &field)
}

fn marks(row: Option<&DatabaseRow>, field: &DatabaseField) -> bool {
    let other = |row: &DatabaseRow| {
        let value = row.value(field.id);
        row.misread(field.id).is_some()
            || value.is_some_and(|value| !matches!(value, DatabaseValue::Boolean(_)))
    };
    field.field_type == DatabaseFieldType::Boolean && !row.is_some_and(other)
}

/// What a cell shows, worked out in one go: a cell that scrolls into view is made over whole.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shown {
    text: String,
    /// The box to tick, and whether it is ticked.
    ticked: Option<bool>,
    /// What is wrong with what it holds.
    wrong: Option<&'static str>,
    swatch: Option<Color32>,
    number: bool,
}

impl Shown {
    fn of(row: Option<&DatabaseRow>, field: &DatabaseField, labels: &BlockLabels) -> Self {
        let value = row.and_then(|row| row.cell(field));
        let wrong = value.as_ref().and_then(|value| misfit(value, field));
        let value = match &value {
            Some(CellValue::Value(value)) => Some(value),
            _ => None,
        };
        if marks(row, field) {
            return Self {
                ticked: Some(value == Some(&DatabaseValue::Boolean(true))),
                ..Self::default()
            };
        }
        let text = row.map_or_else(String::new, |row| cell_text(row, field, labels));
        Self {
            // A cell shows one line, whatever was pasted into it.
            text: match text.contains(['\n', '\r']) {
                true => text.lines().collect::<Vec<&str>>().join(" "),
                false => text,
            },
            ticked: None,
            wrong,
            swatch: match value {
                Some(DatabaseValue::Color(color)) => Some(color_of(*color)),
                _ => None,
            },
            number: wrong.is_none() && matches!(value, Some(DatabaseValue::Number(_))),
        }
    }

    fn said(&self) -> &str {
        match self.ticked {
            Some(true) => "Checked",
            Some(false) => "Not checked",
            None if self.text.is_empty() => "Blank",
            None => &self.text,
        }
    }
}

#[component]
pub(super) fn Cell(sheet: Sheet, row: Shared, id: Uuid) -> NodeId {
    let data = sheet.data;
    let Shared {
        entry,
        position,
        height,
        chosen: chosen_here,
        active: active_here,
    } = row;
    let field = create_memo(move || {
        let fields = data.columns;
        fields.with(|fields| fields.iter().find(|field| field.id == id).cloned())
    });
    let column = create_memo(move || data.column_at(id));
    let width = create_memo(move || {
        let width = field.with(|field| field.as_ref().map_or(0.0, |field| data.width(field)));
        Size::Custom(width - LINE)
    });
    let shown = create_memo(move || {
        let row = entry.get();
        field.with(|field| {
            let field = field.as_ref();
            field.map_or_else(Shown::default, |field| {
                data.labels
                    .with(|labels| Shown::of(row.as_deref(), field, labels))
            })
        })
    });
    let text = create_memo(move || shown.with(|shown| shown.text.clone()));
    let marked = create_memo(move || shown.with(|shown| shown.ticked.is_some()));
    let wrong = create_memo(move || shown.with(|shown| shown.wrong.is_some()));
    let swatch = create_memo(move || shown.with(|shown| shown.swatch));
    let active = create_memo(move || active_here.get() == Some(id));
    let chosen = create_memo(move || {
        let held = chosen_here.get();
        held.is_some_and(|held| {
            let here = column
                .get()
                .is_some_and(|column| held.columns.contains(&column));
            here && (held.alone || !active.get())
        })
    });
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::GridCell);
        if let Some(column) = column.get() {
            node.set_column_index(column + 1);
        }
        shown.with(|shown| {
            node.set_label(shown.said());
            if let Some(wrong) = shown.wrong {
                node.set_description(wrong);
            }
        });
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
        true => TextColor::Danger,
        false => TextColor::Default,
    };
    let align = move || match shown.with(|shown| shown.number) {
        true => TextAlign::End,
        false => TextAlign::Start,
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
                            glyph={move || match shown.with(|shown| shown.ticked) {
                                Some(true) => ICON_SQUARE_CHECK,
                                _ => ICON_SQUARE,
                            }}
                        />
                    </Text>
                </Show>
                <Show value={wrong}>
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
                    <Text align={align} color={color} overflow=Overflow::Ellipsis>
                        {text}
                    </Text>
                </ListItem>
            </List>
        </Frame>
    }
}
