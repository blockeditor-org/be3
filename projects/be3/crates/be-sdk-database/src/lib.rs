use beui::Overflow;
use std::collections::{BTreeMap, BTreeSet};

use be_block_content::BlockContent as _;
use be_sdk_beui::be_block_content::be_block_model::Touched;
use be_sdk_beui::be_block_content::{Misread, ObjectId, unread as unread_words};
use be_sdk_beui::{EditorExt, LiveExt, Objects, be_block_content};
pub use be_sdk_ui_database::ValueLabels;
use be_sdk_ui_database::{
    DatabaseValueChange, block_reference_text, field_type_label, misfit, number_value, read_number,
    shown_text, typed_number,
};
use be_type_database::database::{
    CellValue, Database, DatabaseColor, DatabaseContent, DatabaseRow, DatabaseValue, Inverse,
    RowRef, inverse_fields, inverses_of, short_id,
};
use be_type_database::database_schema::{
    DatabaseField, DatabaseFieldType, DatabaseNumberOptions, DatabaseNumberScale, HoldsFields,
    SchemaField, title_field,
};
use be_type_database::style::{NumberFormat, NumberKind};
use beui::datetime::DateTime;
use beui::icons::ICON_X;
use beui::reactive::*;
use beui::styled::*;
use beui::{Color32, NodeId};
use uuid::Uuid;

mod choice;
pub mod tags;

use beui::{Align, Direction};
pub use choice::{
    ChoiceChip, ChoiceColors, ChoiceMark, choice_color_label, choice_glyph, choice_icon_label,
    use_choice_colors,
};

const SPACING: Space = Space::Sm;
const FIELD_SPACING: Space = Space::Lg;

pub type RowValues = BTreeMap<Uuid, CellValue>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatabaseBlockPickRequest {
    pub field_id: Uuid,
    pub block_type: Option<Uuid>,
    pub anchor: be_sdk_beui::PickAnchor,
}

#[component]
pub fn DatabaseValueEditor(
    fields: Prop<Vec<DatabaseField>>,
    values: Prop<RowValues>,
    /// The fields whose value this build does not read, and why: each says so in its place, and a
    /// damaged one can be cleared.
    #[prop(default = BTreeMap::new())]
    unread: Prop<BTreeMap<Uuid, Misread>>,
    /// How the values' numbers are written, where not as their fields say.
    #[prop(default = BTreeMap::new())]
    formats: Prop<BTreeMap<Uuid, NumberFormat>>,
    #[prop(default = Reader::new(ValueLabels::new))] labels: Reader<ValueLabels>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = String::new())] prefix: Prop<String>,
    #[prop(default = true)] headings: Prop<bool>,
    on_change: Callback<DatabaseValueChange>,
    on_pick: Callback<DatabaseBlockPickRequest>,
    on_submit: Callback<Uuid>,
) -> NodeId {
    let headings = headings.memo();
    let fields = fields.memo();
    let values = values.memo();
    let unread = unread.memo();
    let formats = formats.memo();
    let disabled = disabled.memo();
    let prefix = prefix.memo();
    let keys = create_memo(move || {
        fields.with(|fields| fields.iter().map(|field| field.id).collect::<Vec<Uuid>>())
    });
    view! {
        <List spacing=FIELD_SPACING>
            <ForEach value={keys}>|id: Uuid| {
                let field = field_of(fields, id);
                let value = value_of(values, id);
                let unread = create_memo(move || unread.with(|unread| unread.get(&id).copied()));
                let format = create_memo(move || {
                    let own = formats.with(|formats| formats.get(&id).cloned());
                    let of_field = || field.with(|field| Some(field.as_ref()?.style.number.clone()));
                    own.or_else(of_field).unwrap_or_default()
                });
                let test_id = format!("{}.field.{id}", prefix.get_untracked());
                view! {
                    <DatabaseValueRow
                        field={field}
                        value={value}
                        unread={unread}
                        format={format}
                        labels={labels}
                        headings={headings}
                        disabled={disabled}
                        id={test_id}
                        on_change={forward(on_change)}
                        on_pick={forward(on_pick)}
                        on_submit={forward(on_submit)}
                    />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn DatabaseValueRow(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    unread: Memo<Option<Misread>>,
    format: Memo<NumberFormat>,
    labels: Reader<ValueLabels>,
    headings: Memo<bool>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
    on_pick: Callback<DatabaseBlockPickRequest>,
    on_submit: Callback<Uuid>,
) -> NodeId {
    let heading = create_memo(move || {
        field.with(|field| {
            field.as_ref().map_or_else(String::new, |field| {
                format!("{} ({})", field.name, field_type_label(field.field_type))
            })
        })
    });
    let set = create_memo(move || {
        value.with(Option::is_some) && !disabled.get() && unread.get().is_none()
    });
    let control_id = id.clone();
    let clear = clearing(field, on_change);
    view! {
        <List spacing=SPACING>
            <Show value={headings}>|| {
                let id = id.clone();
                view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <Text style=TextStyle::CAPTION>{heading}</Text>
                        <Spacer />
                        <Show value={set}>|| {
                            let id = id.clone();
                            view! {
                                <Toolbar>||
                                    <Button
                                        icon_only=true
                                        glyph=ICON_X
                                        label="Clear"
                                        @test_id={format!("{id}.clear")}
                                        on_click={clear}
                                    />
                                </Toolbar>
                            }
                        }</Show>
                    </List>
                }
            }</Show>
            <DatabaseValueControl
                field={field}
                value={value}
                unread={unread}
                format={format}
                labels={labels}
                disabled={disabled}
                id={control_id}
                on_change={forward(on_change)}
                on_pick={forward(on_pick)}
                on_submit={forward(on_submit)}
            />
        </List>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Control {
    Of(DatabaseFieldType),
    Links,
    Unread,
}

#[component]
fn DatabaseValueControl(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    unread: Memo<Option<Misread>>,
    format: Memo<NumberFormat>,
    labels: Reader<ValueLabels>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
    on_pick: Callback<DatabaseBlockPickRequest>,
    on_submit: Callback<Uuid>,
) -> DynamicSegment<ListItem> {
    view! {
        <Dynamic
            value={move || {
                let unread = unread.get().is_some() || misfits(field, value);
                field.with(|field| {
                    field.as_ref().map(|field| match field.field_type {
                        _ if unread => Control::Unread,
                        DatabaseFieldType::Relation if field.relation_options.multiple => {
                            Control::Links
                        }
                        other => Control::Of(other),
                    })
                })
            }}
            fallback={|| view! {
                <Frame />
            }}
        >|control: Control| {
            let test_id = id.clone();
            let on_change = forward(on_change);
            let on_pick = forward(on_pick);
            let on_submit = forward(on_submit);
            match control {
                Control::Unread => view! {
                    <UnreadValue
                        field={field}
                        value={value}
                        unread={unread}
                        labels={labels}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Of(DatabaseFieldType::String) => view! {
                    <StringValue
                        field={field}
                        value={value}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                        on_submit={on_submit}
                    />
                },
                Control::Of(DatabaseFieldType::Number) => view! {
                    <NumberValue
                        field={field}
                        value={value}
                        format={format}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Of(DatabaseFieldType::Enum) => view! {
                    <EnumValue
                        field={field}
                        value={value}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Of(DatabaseFieldType::Boolean) => view! {
                    <BooleanValue
                        field={field}
                        value={value}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Of(DatabaseFieldType::Color) => view! {
                    <ColorValue
                        field={field}
                        value={value}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Of(kind @ (DatabaseFieldType::Date | DatabaseFieldType::LocalDateTime)) => view! {
                    <DateValue
                        parts={match kind {
                            DatabaseFieldType::Date => DateTimeParts::Date,
                            _ => DateTimeParts::DateTime,
                        }}
                        field={field}
                        value={value}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Links => view! {
                    <LinksValue
                        field={field}
                        value={value}
                        labels={labels}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Of(DatabaseFieldType::Relation) => view! {
                    <RelationValue
                        field={field}
                        value={value}
                        labels={labels}
                        disabled={disabled}
                        id={test_id}
                        on_change={on_change}
                    />
                },
                Control::Of(DatabaseFieldType::Block) => view! {
                    <BlockValue
                        field={field}
                        value={value}
                        labels={labels}
                        disabled={disabled}
                        id={test_id}
                        on_pick={on_pick}
                    />
                },
            }
        }</Dynamic>
    }
}

/// Whether the value is none the field takes: text typed or pasted that is not of its type, or a
/// choice since deleted.
fn misfits(field: Memo<Option<DatabaseField>>, value: Memo<Option<CellValue>>) -> bool {
    field.with(|field| {
        value.with(|value| match (field, value) {
            (Some(field), Some(value)) => misfit(value, field).is_some(),
            _ => false,
        })
    })
}

/// What clears the field's value.
fn clearing(
    field: Memo<Option<DatabaseField>>,
    on_change: Callback<DatabaseValueChange>,
) -> impl Fn() + Copy + 'static {
    move || {
        if let Some(field_id) = field.with_untracked(|field| field.as_ref().map(|field| field.id)) {
            on_change.call(DatabaseValueChange {
                field_id,
                value: None,
                continuous: false,
                format: None,
            });
        }
    }
}

/// A value this build does not read, one of a field it does not, or one the field does not take:
/// what it reads of it, or why it reads none, with a button that clears it if a newer build would
/// not read it either.
#[component]
fn UnreadValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    unread: Memo<Option<Misread>>,
    labels: Reader<ValueLabels>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let today = use_today();
    let text = create_memo(move || match (field.get(), value.get()) {
        (Some(field), Some(value)) => {
            labels.with(|labels| shown_text(&value, &field, labels, today.get()))
        }
        _ => (unread.get()).map_or_else(String::new, |misread| unread_words(misread).to_owned()),
    });
    let clears = create_memo(move || {
        let hopeless = match unread.get() {
            Some(misread) => misread == Misread::Damaged,
            None => misfits(field, value),
        };
        hopeless
            && !disabled.get()
            && field.with(|field| field.as_ref().is_some_and(|field| !field.is_newer()))
    });
    let clear = clearing(field, on_change);
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            <Text color=TextColor::Muted @test_id={id.clone()}>{text}</Text>
            <Show value={clears}>|| {
                let id = format!("{id}.clear"); view! {
                    <Button
                        icon_only=true
                        glyph=ICON_X
                        label="Clear"
                        @test_id={id}
                        on_click={clear}
                    />
                }
            }</Show>
        </List>
    }
}

#[component]
fn StringValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
    on_submit: Callback<Uuid>,
) -> NodeId {
    let text = create_memo(move || match value.get() {
        Some(CellValue::Value(DatabaseValue::String(text))) => text,
        _ => String::new(),
    });
    let submitted = move |_: String| {
        if let Some(id) = field.with_untracked(|field| field.as_ref().map(|field| field.id)) {
            on_submit.call(id);
        }
    };
    let edited = changer(field, on_change, true, |typed: String| {
        Some(DatabaseValue::String(typed))
    });
    view! {
        <TextInput
            value={Binding::new(text, edited)}
            placeholder="Empty"
            disabled={disabled}
            @test_id={id}
            on_submit={submitted}
        />
    }
}

#[component]
fn NumberValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    format: Memo<NumberFormat>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let options = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map(|field| field.number_options)
                .unwrap_or_default()
        })
    });
    let number = create_memo(move || match value.get() {
        Some(CellValue::Value(DatabaseValue::Number(number))) => number,
        _ => initial_number(options.get()),
    });
    let bounds = options.get_untracked();
    let edited = changer(field, on_change, true, |typed: f64| {
        Some(DatabaseValue::Number(typed))
    });
    let kept = move |typed: String| {
        let change = field.with_untracked(|field| {
            let field = field.as_ref()?;
            let (number, format) = format.with_untracked(|format| read_number(&typed, format))?;
            Some(DatabaseValueChange {
                field_id: field.id,
                value: Some(number_value(number, field)?.into()),
                continuous: false,
                format,
            })
        });
        if let Some(change) = change {
            on_change.call(change);
        }
    };
    let words = NumberWords {
        write: Func::new(move |number| format.with(|format| typed_number(number, format))),
        read: Func::new(move |typed: String| {
            let (number, _) = format.with(|format| read_number(&typed, format))?;
            // One the field does not take is no number here.
            field.with(|field| number_value(number, field.as_ref()?))?;
            Some(number)
        }),
        on_keep: Callback::new(kept),
    };
    // A scrub shows here and reaches `on_change` once, when it is kept.
    let held = HeldValue::new(Binding::new(number, edited));
    view! {
        <NumberInput
            value={held.value}
            on_scrub={held.on_drag}
            min={bounds.minimum.unwrap_or(f64::NEG_INFINITY)}
            max={bounds.maximum.unwrap_or(f64::INFINITY)}
            drag={create_memo(move || number_drag(bounds, format.with(|format| format.kind == NumberKind::Percent)))}
            words={Some(words)}
            disabled={disabled}
            @test_id={id}
        />
    }
}

#[component]
fn EnumValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let options = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map(|field| field.enum_options.clone())
                .unwrap_or_default()
        })
    });
    let keys = create_memo(move || {
        options.with(|options| {
            options
                .iter()
                .map(|option| option.id)
                .collect::<Vec<Uuid>>()
        })
    });
    let selected = create_memo(move || match value.get() {
        Some(CellValue::Value(DatabaseValue::Enum(id))) => Some(id),
        _ => None,
    });
    let picked = move |chosen: Option<Uuid>| {
        let (Some(chosen), Some(field_id)) = (
            chosen,
            field.with_untracked(|field| field.as_ref().map(|field| field.id)),
        ) else {
            return;
        };
        on_change.call(DatabaseValueChange {
            field_id,
            value: Some(DatabaseValue::Enum(chosen).into()),
            continuous: false,
            format: None,
        });
    };
    view! {
        <Select
            options={view! {
                <ForEach value={keys}>|id: Uuid| {
                    let label = create_memo(move || {
                        options.with(|options| {
                            options
                                .iter()
                                .find(|option| option.id == id)
                                .map_or_else(String::new, |option| option.name.clone())
                        })
                    });
                    view! {
                        <ChoiceItem value=id label={label} />
                    }
                }</ForEach>
            }}
            selected={Binding::new(selected, picked)}
            label="Value"
            disabled={disabled}
            @test_id={id}
        />
    }
}

#[component]
fn BooleanValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let checked = create_memo(move || {
        matches!(
            value.get(),
            Some(CellValue::Value(DatabaseValue::Boolean(true)))
        )
    });
    let toggled = changer(field, on_change, false, |checked: bool| {
        Some(DatabaseValue::Boolean(checked))
    });
    view! {
        <Checkbox
            label="Checked"
            checked={Binding::new(checked, toggled)}
            disabled={disabled}
            @test_id={id}
        />
    }
}

#[component]
fn ColorValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let color = create_memo(move || match value.get() {
        Some(CellValue::Value(DatabaseValue::Color(color))) => color_of(color),
        _ => Color32::WHITE,
    });
    let edited = changer(field, on_change, true, |picked: Color32| {
        let [red, green, blue, alpha] = picked.to_array();
        Some(DatabaseValue::Color(DatabaseColor {
            red,
            green,
            blue,
            alpha,
        }))
    });
    // A drag shows here and reaches `on_change` once, when it is kept.
    let held = HeldValue::new(Binding::new(color, edited));
    view! {
        <ColorInput
            value={held.value}
            on_drag_change={held.on_drag}
            label="Color"
            disabled={disabled}
            @test_id={id}
        />
    }
}

#[component]
fn DateValue(
    parts: DateTimeParts,
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let moment = create_memo(move || match value.get() {
        Some(CellValue::Value(value)) => value.minutes().map(DateTime::from_minutes),
        _ => None,
    });
    let label = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map(|field| field.name.clone())
                .unwrap_or_default()
        })
    });
    let edited = move |next: Option<DateTime>| {
        let Some(field_id) = field.with_untracked(|field| field.as_ref().map(|field| field.id))
        else {
            return;
        };
        on_change.call(DatabaseValueChange {
            field_id,
            value: next.map(|next| {
                let value = match parts {
                    DateTimeParts::Date => DatabaseValue::Date(next.date.days()),
                    _ => DatabaseValue::LocalDateTime(next.to_minutes()),
                };
                value.into()
            }),
            continuous: true,
            format: None,
        });
    };
    view! {
        <DateTimePicker value={Binding::new(moment, edited)} parts label disabled @test_id={id} />
    }
}

#[component]
fn BlockValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    labels: Reader<ValueLabels>,
    disabled: Memo<bool>,
    id: String,
    on_pick: Callback<DatabaseBlockPickRequest>,
) -> NodeId {
    let label = create_memo(move || match value.get() {
        Some(CellValue::Value(DatabaseValue::Block(reference))) => {
            labels.with(|labels| block_reference_text(&reference, &labels.blocks))
        }
        _ => "Choose block".to_owned(),
    });
    let button = NodeRef::new();
    let choose = move || {
        let Some(field) = field.get_untracked() else {
            return;
        };
        on_pick.call(DatabaseBlockPickRequest {
            field_id: field.id,
            block_type: field.block_type,
            anchor: be_sdk_beui::PickAnchor::Node(button),
        });
    };
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem shrink=1.0>
                <Button
                    @node_ref={&button}
                    label={label}
                    disabled={disabled}
                    @test_id={id}
                    on_click={choose}
                />
            </ListItem>
            <Spacer />
        </List>
    }
}

#[component]
fn RelationValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    labels: Reader<ValueLabels>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let target = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .and_then(|field| field.relation_options.database)
        })
    });
    let choices = create_memo(move || {
        let Some(database) = target.get() else {
            return Vec::new();
        };
        labels.with(|labels| labels.rows_of(database))
    });
    let keys = create_memo(move || {
        choices.with(|choices| {
            choices
                .iter()
                .map(|(link, _)| *link)
                .collect::<Vec<RowRef>>()
        })
    });
    let selected = create_memo(move || match value.get() {
        Some(CellValue::Links(links)) => links.first().copied(),
        _ => None,
    });
    let picked = move |link: Option<RowRef>| {
        let Some(field_id) = field.with_untracked(|field| field.as_ref().map(|field| field.id))
        else {
            return;
        };
        on_change.call(DatabaseValueChange {
            field_id,
            value: link.map(|link| CellValue::Links(vec![link])),
            continuous: false,
            format: None,
        });
    };
    view! {
        <List spacing=SPACING>
            <Show value={move || target.get().is_none()}>
                <Text style=TextStyle::CAPTION>"Choose the database this column links to."</Text>
            </Show>
            <Select
                options={view! {
                    <ForEach value={keys}>|link: RowRef| {
                        let label = create_memo(move || {
                            choices.with(|choices| {
                                choices
                                    .iter()
                                    .find(|(held, _)| *held == link)
                                    .map_or_else(String::new, |(_, label)| label.clone())
                            })
                        });
                        view! {
                            <ChoiceItem value=link label={label} />
                        }
                    }</ForEach>
                }}
                selected={Binding::new(selected, picked)}
                label="Row"
                disabled={disabled}
                @test_id={id}
            />
        </List>
    }
}

#[component]
fn LinksValue(
    field: Memo<Option<DatabaseField>>,
    value: Memo<Option<CellValue>>,
    labels: Reader<ValueLabels>,
    disabled: Memo<bool>,
    id: String,
    on_change: Callback<DatabaseValueChange>,
) -> NodeId {
    let linked = create_memo(move || value.get().map_or_else(Vec::new, CellValue::links));
    let target = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .and_then(|field| field.relation_options.database)
        })
    });
    let addable = create_memo(move || {
        let Some(database) = target.get() else {
            return Vec::new();
        };
        let held = linked.get();
        labels.with(|labels| {
            labels
                .rows_of(database)
                .into_iter()
                .filter(|(link, _)| !held.contains(link))
                .collect::<Vec<_>>()
        })
    });
    let add_keys = create_memo(move || {
        addable.with(|rows| rows.iter().map(|(link, _)| *link).collect::<Vec<RowRef>>())
    });
    let emit = move |links: Vec<RowRef>| {
        let Some(field_id) = field.with_untracked(|field| field.as_ref().map(|field| field.id))
        else {
            return;
        };
        on_change.call(DatabaseValueChange {
            field_id,
            value: (!links.is_empty()).then_some(CellValue::Links(links)),
            continuous: false,
            format: None,
        });
    };
    let added = move |link: Option<RowRef>| {
        let Some(link) = link else {
            return;
        };
        let mut links = linked.get_untracked();
        links.push(link);
        emit(links);
    };
    let add_id = format!("{id}.add");
    view! {
        <List spacing=SPACING>
            <ForEach value={linked}>|link: RowRef| {
                let remove_id = format!("{id}.remove.{}", link.row);
                let label = create_memo(move || {
                    labels.with(|labels| labels.row(&link))
                });
                let remove = move || {
                    let links = linked
                        .get_untracked()
                        .into_iter()
                        .filter(|held| *held != link)
                        .collect();
                    emit(links);
                };
                view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <ListItem grow=1.0>
                            <Text overflow=Overflow::Ellipsis>{label}</Text>
                        </ListItem>
                        <Toolbar>||
                            <Button
                                icon_only=true
                                glyph=ICON_X
                                label="Remove link"
                                disabled={disabled}
                                @test_id={remove_id}
                                on_click={remove}
                            />
                        </Toolbar>
                    </List>
                }
            }</ForEach>
            <Select
                options={view! {
                    <ForEach value={add_keys}>|link: RowRef| {
                        let label = create_memo(move || {
                            addable.with(|rows| {
                                rows.iter()
                                    .find(|(held, _)| *held == link)
                                    .map_or_else(String::new, |(_, label)| label.clone())
                            })
                        });
                        view! {
                            <ChoiceItem value=link label={label} />
                        }
                    }</ForEach>
                }}
                selected={Binding::new(None, added)}
                label="Add a link"
                disabled={disabled}
                @test_id={add_id}
            />
        </List>
    }
}

/// The fields `held` lists, a table's or a canvas's components': an edit to a table's rows leaves
/// them alone.
pub fn watch_fields(held: impl Into<Reader<Objects<SchemaField>>>) -> Memo<Vec<DatabaseField>> {
    let held = held.into();
    create_memo(move || {
        let read = |held: &Objects<SchemaField>| {
            let fields = held.iter();
            fields
                .map(|(id, field)| field.read(*id))
                .collect::<Vec<_>>()
        };
        held.with(read)
    })
}

/// The field of `fields` that names a row, where the table names `named` (`title_field`).
pub fn watch_title(
    fields: Memo<Vec<DatabaseField>>,
    named: impl Into<Reader<Option<Uuid>>>,
) -> Memo<Option<Uuid>> {
    let named = named.into();
    create_memo(move || fields.with(|fields| title_field(fields, named.get())))
}

/// The relations other databases hold to `database`, loading until each of them is read.
pub fn watch_inverses(
    editor: be_sdk_beui::Editor,
    database: Memo<Option<Uuid>>,
) -> Memo<Ready<Vec<Inverse>>> {
    let found = create_source::<Vec<Inverse>>();
    let watched: std::cell::RefCell<Option<(Uuid, be_sdk_beui::BlockList)>> =
        std::cell::RefCell::new(None);
    create_binding(move || {
        let Some(target) = database.get() else {
            found.set(Ok(Vec::new()));
            return;
        };
        let mut held = watched.borrow_mut();
        if held.as_ref().is_none_or(|(id, _)| *id != target) {
            *held = Some((
                target,
                editor.blocks(be_sdk_beui::BlockQuery::Backrefs(target)),
            ));
        }
        let Some((_, backrefs)) = held.as_ref().filter(|(_, list)| list.get().is_ok()) else {
            return;
        };
        let mut sources: Vec<Uuid> = backrefs
            .get()
            .unwrap_or_default()
            .into_iter()
            .filter(|info| {
                info.block_type == DatabaseContent::CONTENT_TYPE && info.access.can_view()
            })
            .map(|info| info.id)
            // It may link its own rows to one another.
            .chain([target])
            .collect();
        drop(held);
        sources.sort();
        sources.dedup();
        let watched_sources: Vec<ReadSignal<Option<Vec<Inverse>>>> = sources
            .into_iter()
            .map(|source| source_inverses(editor, target, source))
            .collect();
        create_binding(move || {
            let mut all = Vec::new();
            for inverses in &watched_sources {
                let Some(inverses) = inverses.get() else {
                    return;
                };
                all.extend(inverses);
            }
            found.set(Ok(all));
        });
    });
    create_memo(move || found.get())
}

/// Whether `content` arrived, or settled as one this viewer cannot view.
fn settled<C>(content: be_sdk_beui::ContentProjection<C>) -> Memo<bool>
where
    C: be_block_content::LiveEdit + Clone + Default,
{
    create_memo(move || content.ready().is_ok())
}

fn source_inverses(
    editor: be_sdk_beui::Editor,
    target: Uuid,
    source: Uuid,
) -> ReadSignal<Option<Vec<Inverse>>> {
    let content = editor.content_signal::<DatabaseContent>(source);
    let content_settled = settled(content);
    let fields = watch_fields(content.objects(ObjectId::ROOT, Database::FIELDS));
    let fields = create_memo(move || {
        fields.with(|fields| {
            let linking = inverse_fields(target, fields).cloned();
            linking.collect::<Vec<DatabaseField>>()
        })
    });
    let linked = create_memo(move || fields.with(|fields| !fields.is_empty()));
    let found = create_signal(None);
    create_binding(move || {
        if !content_settled.get() {
            return;
        }
        // Most tables link to none this way, so their rows are not even held.
        if !linked.get() {
            found.set(Some(Vec::new()));
            return;
        }
        let rows = content.keyed(ObjectId::ROOT, Database::ROWS);
        let linking = rows.filter(move |_, row| {
            fields.with(|fields| fields.iter().any(|field| row.cell(field).is_some()))
        });
        create_binding(move || {
            let linking: Vec<_> = linking
                .with(|linking| linking.iter().map(|id| (*id, rows.get(id).get())).collect());
            let linking = linking.iter().map(|(id, row)| (*id, row.as_ref()));
            found.set(Some(
                fields.with(|fields| inverses_of(target, source, linking, fields)),
            ));
        });
    });
    found.read_only()
}

pub fn relation_targets(fields: &[DatabaseField]) -> Vec<Uuid> {
    let mut targets: Vec<Uuid> = fields
        .iter()
        .filter(|field| field.field_type == DatabaseFieldType::Relation)
        .filter_map(|field| field.relation_options.database)
        .collect();
    targets.sort();
    targets.dedup();
    targets
}

/// Keeps in `labels` those of the rows of `databases`, waiting for each to be read. While the
/// databases a change to `databases` adds are read, the labels of the others stay.
pub fn watch_row_labels(
    editor: be_sdk_beui::Editor,
    databases: Memo<Vec<Uuid>>,
    labels: Signal<ValueLabels>,
) {
    create_binding(move || {
        databases.with(|databases| {
            labels.update(|labels| {
                let rows = &mut labels.rows;
                rows.retain(|link, _| databases.contains(&link.database));
            });
            for database in databases {
                watch_row_titles(editor, *database, labels);
            }
        });
    });
    let unreachable = create_memo(move || {
        databases.with(|databases| {
            let refused = |database: &Uuid| {
                editor
                    .info(*database)
                    .get()
                    .is_some_and(|info| info.no_access())
            };
            databases
                .iter()
                .copied()
                .filter(refused)
                .collect::<BTreeSet<Uuid>>()
        })
    });
    create_binding(move || {
        let unreachable = unreachable.get();
        labels.update(|labels| labels.unreachable = unreachable);
    });
}

/// Keeps the titles of the rows of `database` in `labels`: an edit writes only those it changes.
fn watch_row_titles(editor: be_sdk_beui::Editor, database: Uuid, labels: Signal<ValueLabels>) {
    let content = editor.content_signal::<DatabaseContent>(database);
    let content_settled = settled(content);
    let fields = watch_fields(content.objects(ObjectId::ROOT, Database::FIELDS));
    let title = watch_title(fields, content.field(ObjectId::ROOT, Database::TITLE));
    create_binding(move || {
        if !content_settled.get() {
            return;
        }
        let prefix = content.field(ObjectId::ROOT, Database::PREFIX);
        create_binding(move || {
            let title = title.get();
            let prefix = prefix.get();
            let label = move |content: &DatabaseContent, row: ObjectId| {
                content.index_of(ObjectId::ROOT, Database::ROWS, row)?;
                let values = content.field(row, DatabaseRow::VALUES);
                match title.and_then(|field| values.get(&field)) {
                    Some(DatabaseValue::String(text)) if !text.trim().is_empty() => {
                        Some(text.clone())
                    }
                    _ => Some(short_id(&prefix, row.as_uuid())),
                }
            };
            let link = move |row: ObjectId| RowRef {
                database,
                row: row.as_uuid(),
            };
            content.on_touched(Touched::Subtree(ObjectId::ROOT), move |content, touched| {
                if touched.contains(&Touched::Everything) {
                    let ids = content.ids(ObjectId::ROOT, Database::ROWS);
                    let rows = ids.into_iter();
                    let read = rows.filter_map(|row| Some((link(row), label(content, row)?)));
                    let read: Vec<(RowRef, String)> = read.collect();
                    labels.update(|labels| {
                        labels.rows.retain(|link, _| link.database != database);
                        labels.rows.extend(read);
                    });
                    return;
                }
                let rows = touched.iter().filter_map(|touched| match touched {
                    Touched::Subtree(row) if *row != ObjectId::ROOT => Some(*row),
                    _ => None,
                });
                for row in rows {
                    let (link, label) = (link(row), label(content, row));
                    if labels.with_untracked(|labels| labels.rows.get(&link) == label.as_ref()) {
                        continue;
                    }
                    labels.update(|labels| match label {
                        Some(label) => labels.rows.insert(link, label),
                        None => labels.rows.remove(&link),
                    });
                }
            });
        });
    });
}

#[component]
pub fn DatabaseValueSummary(text: Prop<String>, aligned: Prop<bool>) -> NodeId {
    let aligned = aligned.memo();
    let align = create_memo(move || match aligned.get() {
        true => beui::TextAlign::End,
        false => beui::TextAlign::Start,
    });
    view! {
        <Frame padding={Padding::horizontal(SPACING)}>
            <Text align={align}>{text}</Text>
        </Frame>
    }
}

pub fn color_of(color: DatabaseColor) -> Color32 {
    Color32::from_rgba_unmultiplied(color.red, color.green, color.blue, color.alpha)
}

/// Where no step is set, one of a percent is a hundredth.
fn number_drag(options: DatabaseNumberOptions, percent: bool) -> NumberDrag {
    let step = options.effective_step();
    match options.scale {
        DatabaseNumberScale::Linear => NumberDrag::Linear {
            speed: match percent && options.step.is_none() {
                true => step / 100.0,
                false => step,
            },
        },
        DatabaseNumberScale::Logarithmic => NumberDrag::Logarithmic { factor: step },
    }
}

fn initial_number(options: DatabaseNumberOptions) -> f64 {
    match options.scale {
        DatabaseNumberScale::Linear => 0.0,
        DatabaseNumberScale::Logarithmic => options.minimum.unwrap_or(1.0),
    }
}

fn field_of(fields: Memo<Vec<DatabaseField>>, id: Uuid) -> Memo<Option<DatabaseField>> {
    create_memo(move || fields.with(|fields| fields.iter().find(|field| field.id == id).cloned()))
}

fn value_of(values: Memo<RowValues>, id: Uuid) -> Memo<Option<CellValue>> {
    create_memo(move || values.with(|values| values.get(&id).cloned()))
}

fn changer<T: 'static>(
    field: Memo<Option<DatabaseField>>,
    on_change: Callback<DatabaseValueChange>,
    continuous: bool,
    make: impl Fn(T) -> Option<DatabaseValue> + 'static,
) -> impl Fn(T) + 'static {
    move |typed| {
        let Some(field_id) = field.with_untracked(|field| field.as_ref().map(|field| field.id))
        else {
            return;
        };
        let Some(value) = make(typed) else {
            return;
        };
        on_change.call(DatabaseValueChange {
            field_id,
            value: Some(value.into()),
            continuous,
            format: None,
        });
    }
}

fn forward<T: 'static>(callback: Callback<T>) -> impl Fn(T) + 'static {
    move |value| callback.call(value)
}

/// A table to start from, with a field for a row's name.
pub fn blank_database() -> DatabaseContent {
    let mut database = DatabaseContent::default();
    database.apply(&Database::add_field("Name", DatabaseFieldType::String).1);
    database
}
