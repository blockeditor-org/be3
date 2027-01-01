use std::collections::BTreeMap;
use std::rc::Rc;

use be_sdk_beui::be_block_content::{Edit, Misread, ObjectId, unread};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::clock;
use be_sdk_beui::beui::icons::{ICON_LIST_FILTER, ICON_PLUS, ICON_X};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::popover::PANEL_PADDING;
use be_sdk_beui::beui::styled::*;
use be_sdk_database::{ChoiceMark, DatabaseBlockPickRequest, DatabaseValueEditor};
use be_sdk_ui_database::{DatabaseValueChange, ValueLabels, database_value_text, number_text};
use be_type_database::database::{CellValue, DatabaseColor, DatabaseRow, DatabaseValue, RowRef};
use be_type_database::database_schema::{DatabaseEnumOption, DatabaseField, DatabaseFieldType};
use be_type_database::database_view::{DatabaseView, FilterCondition, ViewFilter, Wanted};
use uuid::Uuid;

use crate::database_view::root::controls::MARK;
use crate::database_view::root::data::Data;
use be_sdk_beui::beui::TextAlign;
use beui::{Align, Direction};

const SPACING: Space = Space::Sm;
const EDITOR_WIDTH: f32 = 300.0;
const EDITOR_POPOVER_WIDTH: Size = Size::Custom(EDITOR_WIDTH + PANEL_PADDING.px() * 2.0);
const CHOICES_HEIGHT: Size = Size::Custom(280.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    AnyOf,
    NoneOf,
    Open,
    Closed,
    Set,
    Empty,
    Contains,
}

/// What a filter asks for besides its condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Asks {
    Nothing,
    Choices,
    Value,
    Text,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::AnyOf => "is",
            Self::NoneOf => "is not",
            Self::Open => "is open",
            Self::Closed => "is closed",
            Self::Set => "is set",
            Self::Empty => "is empty",
            Self::Contains => "contains",
        }
    }

    fn of(condition: FilterCondition) -> Self {
        match condition {
            FilterCondition::AnyOf => Self::AnyOf,
            FilterCondition::NoneOf => Self::NoneOf,
            FilterCondition::IsOpen => Self::Open,
            FilterCondition::IsClosed => Self::Closed,
            FilterCondition::IsSet => Self::Set,
            FilterCondition::IsEmpty => Self::Empty,
            FilterCondition::Contains => Self::Contains,
        }
    }

    fn condition(self) -> FilterCondition {
        match self {
            Self::AnyOf => FilterCondition::AnyOf,
            Self::NoneOf => FilterCondition::NoneOf,
            Self::Open => FilterCondition::IsOpen,
            Self::Closed => FilterCondition::IsClosed,
            Self::Set => FilterCondition::IsSet,
            Self::Empty => FilterCondition::IsEmpty,
            Self::Contains => FilterCondition::Contains,
        }
    }

    fn asks(self, field: Option<&DatabaseField>) -> Asks {
        match (self, field.map(|field| field.field_type)) {
            (
                Self::AnyOf | Self::NoneOf,
                Some(DatabaseFieldType::Enum | DatabaseFieldType::Relation),
            ) => Asks::Choices,
            (Self::AnyOf | Self::NoneOf, _) => Asks::Value,
            (Self::Contains, _) => Asks::Text,
            _ => Asks::Nothing,
        }
    }
}

pub fn kinds_for(field: &DatabaseField) -> Vec<Kind> {
    match field.field_type {
        DatabaseFieldType::Enum => vec![
            Kind::AnyOf,
            Kind::NoneOf,
            Kind::Open,
            Kind::Closed,
            Kind::Set,
            Kind::Empty,
        ],
        DatabaseFieldType::String => vec![Kind::Contains, Kind::Set, Kind::Empty],
        DatabaseFieldType::Block => vec![Kind::Set, Kind::Empty],
        _ => vec![Kind::AnyOf, Kind::NoneOf, Kind::Set, Kind::Empty],
    }
}

fn add_filter(view: ObjectId, field: &DatabaseField) -> (ObjectId, Edit) {
    let (condition, value) = match field.field_type {
        DatabaseFieldType::Enum | DatabaseFieldType::Relation => (FilterCondition::AnyOf, None),
        DatabaseFieldType::String => (FilterCondition::Contains, starting_value(field)),
        DatabaseFieldType::Boolean => (FilterCondition::AnyOf, starting_value(field)),
        _ => (FilterCondition::IsSet, None),
    };
    DatabaseView::add_filter(view, field.column(), condition, value.map(Wanted::Value))
}

/// What a filter whose value is typed asks for at first.
fn starting_value(field: &DatabaseField) -> Option<DatabaseValue> {
    match field.field_type {
        DatabaseFieldType::String => Some(DatabaseValue::String(String::new())),
        DatabaseFieldType::Number => Some(DatabaseValue::Number(0.0)),
        DatabaseFieldType::Boolean => Some(DatabaseValue::Boolean(true)),
        DatabaseFieldType::Color => Some(DatabaseValue::Color(DatabaseColor::default())),
        DatabaseFieldType::Date => Some(DatabaseValue::Date(clock::today().days())),
        DatabaseFieldType::LocalDateTime => {
            Some(DatabaseValue::LocalDateTime(clock::now().to_minutes()))
        }
        _ => None,
    }
}

pub fn summary(filter: &ViewFilter, fields: &[DatabaseField], labels: &ValueLabels) -> String {
    let Some(field) = filter
        .column
        .and_then(|column| fields.iter().find(|field| field.id == column.id()))
    else {
        return "Any row".to_owned();
    };
    if let Some(misread) = filter.misread {
        return format!("{}: {}", field.name, unread(misread));
    }
    let kind = Kind::of(filter.condition);
    // One that two people ticked at once is there twice.
    let mut wanted: Vec<String> = Vec::new();
    for held in filter.values.iter() {
        let name = match (&held.wanted, kind) {
            (Some(wanted), Kind::Contains) => {
                format!("“{}”", value_name(wanted, field, labels))
            }
            (Some(wanted), _) => value_name(wanted, field, labels),
            (None, _) => unread(held.misread.unwrap_or(Misread::Newer)).to_owned(),
        };
        if !wanted.contains(&name) {
            wanted.push(name);
        }
    }
    let detail = match kind.asks(Some(field)) {
        Asks::Nothing => String::new(),
        _ if wanted.is_empty() => "…".to_owned(),
        _ => wanted.join(", "),
    };
    [field.name.as_str(), kind.label(), detail.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn value_name(wanted: &Wanted, field: &DatabaseField, labels: &ValueLabels) -> String {
    match wanted {
        Wanted::Row(link) => labels.row(link),
        Wanted::Value(DatabaseValue::Number(number)) => number_text(*number, &field.style.number),
        Wanted::Value(value) => database_value_text(value, field, labels),
    }
}

#[component]
pub fn FilterBar(data: Data) -> NodeId {
    let keys = create_memo(move || {
        data.filter_items
            .with(|items| items.iter().map(|(id, _)| *id).collect::<Vec<ObjectId>>())
    });
    view! {
        <Toolbar label="Filters" spacing=SPACING wrap=true>||
            <ForEach value={keys}>|id: ObjectId|
                <FilterChip data={data} id={id} />
            </ForEach>
            <AddFilter data={data} />
        </Toolbar>
    }
}

#[component]
fn FilterChip(data: Data, id: ObjectId) -> NodeId {
    let text = create_memo(move || {
        let filter = data.filter_items.with(|items| {
            items
                .iter()
                .find(|(held, _)| *held == id)
                .map(|(_, filter)| filter.clone())
        });
        let Some(filter) = filter else {
            return String::new();
        };
        data.fields
            .with(|fields| data.labels.with(|labels| summary(&filter, fields, labels)))
    });
    let remove = move || data.operate_view(DatabaseView::remove_filter(id));
    let read_only = data.view_read_only;
    view! {
        <Frame fill=ColorRole::Control radius=Radius::Control>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <Button
                    label={text}
                    popover_width=EDITOR_POPOVER_WIDTH
                    @test_id={format!("database-view.filter.{}", id.as_uuid())}
                >|_: PopupHandle|
                    <FilterEditor data={data} id={id} />
                </Button>
                <Button
                    icon_only=true
                    glyph=ICON_X
                    label="Remove filter"
                    disabled={read_only}
                    @test_id={format!("database-view.filter.{}.remove", id.as_uuid())}
                    on_click={remove}
                />
            </List>
        </Frame>
    }
}

#[component]
fn AddFilter(data: Data) -> NodeId {
    let adding = create_signal(None::<ObjectId>);
    let open = create_signal(false);
    let open = Binding::new(open, move |next: bool| {
        open.set(next);
        if !next {
            adding.set(None);
        }
    });
    let read_only = data.view_read_only;
    view! {
        <Button
            label="Filter"
            glyph=ICON_LIST_FILTER
            disabled={read_only}
            popover_width=EDITOR_POPOVER_WIDTH
            @test_id={"database-view.filters.add"}
            open
        >|_: PopupHandle|
            <List spacing=Space::None>
                <Dynamic
                    value={adding}
                    fallback={move || view! {
                        <FieldChoices
                            data={data}
                            on_pick={move |id: ObjectId| adding.set(Some(id))}
                        />
                    }}
                >|id: ObjectId|
                    <FilterEditor data={data} id={id} />
                </Dynamic>
            </List>
        </Button>
    }
}

#[component]
fn FieldChoices(data: Data, on_pick: be_sdk_beui::beui::reactive::Callback<ObjectId>) -> NodeId {
    let keys = create_memo(move || {
        data.fields.with(|fields| {
            fields
                .iter()
                .filter(|field| field.field_type != DatabaseFieldType::Block)
                .map(|field| field.id)
                .collect::<Vec<Uuid>>()
        })
    });
    view! {
        <List spacing=Space::Xs2>
            <Text style=TextStyle::CAPTION>"Filter by"</Text>
            <ForEach value={keys}>|field: Uuid| {
                let name = create_memo(move || {
                    data.fields.with(|fields| {
                        fields
                            .iter()
                            .find(|known| known.id == field)
                            .map_or_else(String::new, |known| known.name.clone())
                    })
                });
                let pick = move || {
                    let Some(known) = data.fields.with_untracked(|fields| {
                        fields.iter().find(|known| known.id == field).cloned()
                    }) else {
                        return;
                    };
                    let (id, edit) = add_filter(data.view_id(), &known);
                    data.operate_view(edit);
                    on_pick.call(id);
                };
                view! {
                    <ActionRow
                        label={name}
                        @test_id={format!("database-view.filters.field.{field}")}
                        on_click={pick}
                    />
                }
            }</ForEach>
        </List>
    }
}

#[component]
pub fn FilterEditor(data: Data, id: ObjectId) -> NodeId {
    let filter = create_memo(move || {
        data.filter_items.with(|items| {
            items
                .iter()
                .find(|(held, _)| *held == id)
                .map(|(_, filter)| filter.clone())
                .unwrap_or_default()
        })
    });
    let field = create_memo(move || {
        let chosen = filter.with(|filter| filter.column)?.id();
        data.fields
            .with(|fields| fields.iter().find(|field| field.id == chosen).cloned())
    });
    let name = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map(|field| field.name.clone())
                .unwrap_or_default()
        })
    });
    let kinds =
        create_memo(move || field.with(|field| field.as_ref().map(kinds_for).unwrap_or_default()));
    let kind = create_memo(move || filter.with(|filter| Kind::of(filter.condition)));
    let selected = create_memo(move || Some(kind.get()));
    let asks = create_memo(move || field.with(|field| kind.get().asks(field.as_ref())));
    let recondition = move |chosen: Option<Kind>| {
        let Some(kind) = chosen else {
            return;
        };
        let Some(field) = field.get_untracked() else {
            return;
        };
        let mut edit = DatabaseView::set_filter_condition(id, kind.condition());
        let asked = filter.with_untracked(|filter| filter.values.is_empty())
            && matches!(kind.asks(Some(&field)), Asks::Value | Asks::Text);
        if let Some(value) = starting_value(&field).filter(|_| asked) {
            edit.0
                .extend(ViewFilter::add_value(id, Wanted::Value(value)).0);
        }
        data.operate_view(edit);
    };
    let first = create_memo(move || {
        filter.with(|filter| {
            filter.values.iter().find_map(|held| match &held.wanted {
                Some(Wanted::Value(value)) => Some(value.clone()),
                _ => None,
            })
        })
    });
    let revalue = move |value: DatabaseValue| {
        data.operate_view(
            filter.with_untracked(|filter| filter.set_value(id, Wanted::Value(value))),
        );
    };
    let needle = create_memo(move || match first.get() {
        Some(DatabaseValue::String(text)) => text,
        _ => String::new(),
    });
    let searched_for = move |text: String| revalue(DatabaseValue::String(text));
    let values = create_memo(move || {
        let column = filter.with(|filter| filter.column);
        (column.zip(first.get()).into_iter())
            .map(|(column, wanted)| (column.id(), wanted.into()))
            .collect::<BTreeMap<Uuid, CellValue>>()
    });
    let changed = move |change: DatabaseValueChange| {
        if let Some(CellValue::Value(value)) = change.value {
            revalue(value);
        }
    };
    let picked = |_: DatabaseBlockPickRequest| {};
    let off = create_memo(move || {
        data.view_read_only.get() || filter.with(|filter| filter.misread == Some(Misread::Newer))
    });
    let (condition_off, value_off, text_off) = (off, off, off);
    let labels = data.labels;
    view! {
        <Frame width={Size::Custom(EDITOR_WIDTH)}>
            <List spacing=Space::Md>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <Text>{name}</Text>
                    <ListItem grow=1.0>
                        <Frame>
                            <Select
                                options={view! {
                                    <ForEach value={kinds}>|kind: Kind|
                                        <ChoiceItem value=kind label={kind.label()} />
                                    </ForEach>
                                }}
                                selected={Binding::new(selected, recondition)}
                                label="Condition"
                                disabled={condition_off}
                                @test_id={format!("database-view.filter.{}.condition", id.as_uuid())}
                            />
                        </Frame>
                    </ListItem>
                </List>
                <Match value={asks}>
                    <Case is={Asks::Choices}>
                        <ValueChoices data={data} id={id} filter={filter} field={field} />
                    </Case>
                    <Case is={Asks::Value}>
                        <DatabaseValueEditor
                            fields={move || field.get().into_iter().collect::<Vec<_>>()}
                            values={values}
                            labels={labels}
                            disabled={value_off}
                            prefix={format!("database-view.filter.{}", id.as_uuid())}
                            headings=false
                            on_change={changed}
                            on_pick={picked}
                        />
                    </Case>
                    <Case is={Asks::Text}>
                        <TextInput
                            value={Binding::new(needle, searched_for)}
                            placeholder="Text"
                            disabled={text_off}
                            focused=true
                            @test_id={format!("database-view.filter.{}.text", id.as_uuid())}
                        />
                    </Case>
                </Match>
            </List>
        </Frame>
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Choice {
    value: Wanted,
    label: String,
    option: Option<DatabaseEnumOption>,
    count: usize,
}

impl Choice {
    /// What tells choices apart: an option's id, or the row it links to.
    fn key(&self) -> (Option<Uuid>, Option<RowRef>) {
        match self.value {
            Wanted::Value(DatabaseValue::Enum(option)) => (Some(option), None),
            Wanted::Row(row) => (None, Some(row)),
            _ => (None, None),
        }
    }
}

#[component]
fn ValueChoices(
    data: Data,
    id: ObjectId,
    filter: Memo<ViewFilter>,
    field: Memo<Option<DatabaseField>>,
) -> NodeId {
    let query = create_signal(String::new());
    let choices = create_memo(move || {
        let Some(field) = field.get() else {
            return Vec::new();
        };
        let others: Vec<ViewFilter> = data.filter_items.with(|items| {
            items
                .iter()
                .filter(|(held, _)| *held != id)
                .map(|(_, filter)| filter.clone())
                .collect()
        });
        let query = query.get().trim().to_lowercase();
        filter.track();
        let rows = data.rows.keys().with(|ids| {
            (ids.iter().filter_map(|id| data.row(*id))).collect::<Vec<Rc<DatabaseRow>>>()
        });
        data.fields.with(|fields| {
            data.labels.with(|labels| {
                let kept: Vec<_> = rows
                    .iter()
                    .filter(|row| others.iter().all(|other| other.matches(row, fields)))
                    .collect();
                let count = |wanted: &Wanted| {
                    kept.iter()
                        .filter(|row| {
                            row.misread(field.id).is_none()
                                && wanted.is_in(row.cell(&field).as_ref())
                        })
                        .count()
                };
                let all: Vec<Choice> = match field.field_type {
                    DatabaseFieldType::Enum => field
                        .enum_options
                        .iter()
                        .map(|option| {
                            let value = Wanted::Value(DatabaseValue::Enum(option.id));
                            Choice {
                                count: count(&value),
                                value,
                                label: option.name.clone(),
                                option: Some(option.clone()),
                            }
                        })
                        .collect(),
                    _ => field
                        .relation_options
                        .database
                        .map(|database| labels.rows_of(database))
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(link, label)| {
                            let value = Wanted::Row(link);
                            Choice {
                                count: count(&value),
                                value,
                                label,
                                option: None,
                            }
                        })
                        .collect(),
                };
                all.into_iter()
                    .filter(|choice| {
                        query.is_empty() || choice.label.to_lowercase().contains(&query)
                    })
                    .collect()
            })
        })
    });
    let many = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .is_some_and(|field| field.field_type == DatabaseFieldType::Relation)
        })
    });
    let read_only = data.view_read_only;
    let typed = move |text: String| query.set(text);
    view! {
        <List spacing=SPACING>
            <Show value={many}>
                <TextInput
                    value={Binding::new(query, typed)}
                    placeholder="Search"
                    @test_id={format!("database-view.filter.{}.search", id.as_uuid())}
                />
            </Show>
            <Scroll max_length=CHOICES_HEIGHT>
                <List spacing=Space::Xs2>
                    <ForEach
                        value={choices}
                        key={Choice::key}
                    >|choice: ReadSignal<Choice>, index: ReadSignal<usize>| {
                        let label = create_memo(move || choice.with(|choice| choice.label.clone()));
                        let count = create_memo(move || choice.with(|choice| choice.count.to_string()));
                        let option = create_memo(move || choice.with(|choice| choice.option.clone()));
                        let marked = create_memo(move || option.with(Option::is_some));
                        let checked = create_memo(move || {
                            let value = choice.with(|choice| choice.value.clone());
                            filter.with(|filter| filter.values.iter().any(|held| held.wanted.as_ref() == Some(&value)))
                        });
                        let toggle = move |on: bool| {
                            let choice = choice.get_untracked();
                            data.operate_view(match on {
                                true => ViewFilter::add_value(id, choice.value),
                                false => filter.with_untracked(|filter| filter.remove_value(&choice.value)),
                            });
                        };
                        let element_test_id = move || format!("database-view.filter.{}.choice.{}", id.as_uuid(), index.get());
                        view! {
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=SPACING
                            >
                                <Show value={marked}>
                                    <ChoiceMark option={option} size=MARK />
                                </Show>
                                <ListItem grow=1.0 shrink=1.0>
                                    <Checkbox
                                        label={label}
                                        checked={Binding::new(checked, toggle)}
                                        disabled={read_only}
                                        @test_id={element_test_id}
                                    />
                                </ListItem>
                                <Text style=TextStyle::CAPTION>{count}</Text>
                            </List>
                        }
                    }</ForEach>
                </List>
            </Scroll>
        </List>
    }
}

#[component]
pub fn FilterList(data: Data) -> NodeId {
    let keys = create_memo(move || {
        data.filter_items
            .with(|items| items.iter().map(|(id, _)| *id).collect::<Vec<ObjectId>>())
    });
    let names = data.fields;
    let add = move |chosen: Option<Uuid>| {
        let Some(field) = chosen.and_then(|chosen| {
            data.fields
                .with_untracked(|fields| fields.iter().find(|field| field.id == chosen).cloned())
        }) else {
            return;
        };
        data.operate_view(add_filter(data.view_id(), &field).1);
    };
    let read_only = data.view_read_only;
    view! {
        <List spacing=Space::Lg>
            <ForEach
                value={keys}
                fallback={|| view! {
                    <Text style=TextStyle::CAPTION>"Every row is shown."</Text>
                }}
            >|id: ObjectId| {
                let remove = move || data.operate_view(DatabaseView::remove_filter(id));
                let read_only = data.view_read_only;
                view! {
                    <List direction=Direction::Horizontal align=Align::Start spacing=SPACING>
                        <ListItem grow=1.0>
                            <FilterEditor data={data} id={id} />
                        </ListItem>
                        <Toolbar>||
                            <Button
                                icon_only=true
                                glyph=ICON_X
                                label="Remove filter"
                                disabled={read_only}
                                @test_id={format!("database-view.filter.{}.remove", id.as_uuid())}
                                on_click={remove}
                            />
                        </Toolbar>
                    </List>
                }
            }</ForEach>
            <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                <Text color=TextColor::Muted align=TextAlign::Center>
                    <Icon glyph=ICON_PLUS />
                </Text>
                <ListItem grow=1.0>
                    <Frame>
                        <Select
                            options={view! {
                                <ForEach
                                    value={names}
                                    key={|field: &DatabaseField| field.id}
                                >|field: ReadSignal<DatabaseField>|
                                    <ChoiceItem
                                        value={field.with_untracked(|field| field.id)}
                                        label={move || field.with(|field| field.name.clone())}
                                    />
                                </ForEach>
                            }}
                            selected={Binding::new(None, add)}
                            label="Add a filter"
                            placeholder="Add a filter"
                            disabled={read_only}
                            @test_id={"database-view.filters.add-field"}
                        />
                    </Frame>
                </ListItem>
            </List>
        </List>
    }
}
