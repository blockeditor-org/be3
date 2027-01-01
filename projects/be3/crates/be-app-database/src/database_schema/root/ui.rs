use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::{Edit, Misread, ObjectId, unread as unread_words};
use be_sdk_beui::beui::canvas::Interactive;
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::styled::*;
use be_sdk_database::{
    ChoiceMark, choice_color_label, choice_glyph, choice_icon_label, watch_fields,
};
use be_sdk_formula::{Going, close_ranges};
use be_type_database::database::DatabaseValue;
use be_type_database::database::{Database, DatabaseContent};
use be_type_database::database_schema::{
    ChoiceColor, ChoiceIcon, DatabaseEnumOption, DatabaseField, DatabaseFieldType,
    DatabaseNumberOptions, DatabaseNumberScale, DatabaseSchema, DatabaseSchemaContent, EnumOption,
    HoldsFields, SchemaField,
};

use be_sdk_beui::beui::icons::{
    ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_BLOCKS, ICON_CALENDAR, ICON_CALENDAR_CLOCK,
    ICON_CIRCLE_CHEVRON_DOWN, ICON_HASH, ICON_LINK, ICON_PALETTE, ICON_PLUS, ICON_SQUARE_CHECK,
    ICON_TEXT_ALIGN_START, ICON_TRASH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{NodeId, Vec2};
use be_sdk_beui::{
    BlockFilter, ChildTarget, Editor, EditorExt, LiveExt, RelatedContent, watch_block_label,
};
use uuid::Uuid;

use super::field_line_count;
use be_sdk_beui::beui::TextAlign;
use beui::{Align, Direction, Justify};

/// Whose fields these are.
#[derive(Clone, Copy)]
pub enum Schema {
    Table(RelatedContent<DatabaseContent>),
    /// Those of a canvas's components.
    Components(RelatedContent<DatabaseSchemaContent>),
}

impl Schema {
    fn fields(self) -> Memo<Vec<DatabaseField>> {
        watch_fields(match self {
            Self::Table(table) => table.objects(ObjectId::ROOT, Database::FIELDS),
            Self::Components(schema) => schema.objects(ObjectId::ROOT, DatabaseSchema::FIELDS),
        })
    }

    fn operate(self, edit: Edit) {
        match self {
            Self::Table(table) => table.operate(edit),
            Self::Components(schema) => schema.operate(edit),
        }
    }

    fn add_field(self) {
        let (name, field_type) = ("Field", DatabaseFieldType::String);
        self.operate(match self {
            Self::Table(_) => Database::add_field(name, field_type).1,
            Self::Components(_) => DatabaseSchema::add_field(name, field_type).1,
        });
    }

    fn move_field(self, field: Uuid, after: Option<Uuid>) {
        let edit = match self {
            Self::Table(table) => table.read(|table| Database::move_field(table, field, after)),
            Self::Components(schema) => {
                schema.read(|schema| DatabaseSchema::move_field(schema, field, after))
            }
        };
        self.operate(edit.unwrap_or_default());
    }

    fn remove_field(self, field: Uuid) {
        let mut edit = match self {
            Self::Table(table) => {
                let is_going =
                    |going: Going| matches!(going, Going::Column(column) if column.id() == field);
                table.read(|table| close_ranges(table, is_going))
            }
            Self::Components(_) => None,
        }
        .unwrap_or_default();
        edit.0.extend(SchemaField::remove(field).0);
        self.operate(edit);
    }

    fn set_field_type(self, field: Uuid, kind: DatabaseFieldType) {
        let edit = match self {
            Self::Table(table) => table.read(|table| Database::set_field_type(table, field, kind)),
            Self::Components(schema) => {
                schema.read(|schema| DatabaseSchema::set_field_type(schema, field, kind))
            }
        };
        self.operate(edit.unwrap_or_default());
    }
}

const SECTION_SPACING: Space = Space::Md;
const ROW_SPACING: Space = Space::Md;
const FIELD_PADDING: Padding = Padding::all(Space::Lg);
const NAME_WIDTH: Size = Size::Custom(240.0);
const NUMBER_WIDTH: Size = Size::Custom(120.0);
const INTRINSIC_WIDTH: f32 = 600.0;
const ROW_HEIGHT: f32 = 40.0;

/// The fields of a canvas's components, a block of their own.
#[component]
pub fn ComponentsEditor(editor: Editor) -> NodeId {
    let block = editor.block_id();
    let content = RelatedContent::following(editor, create_memo(move || Some(block)));
    let schema = Schema::Components(content);
    let rows = schema.fields();
    create_effect(move || {
        let (lines, count) = rows.with(|rows| {
            (
                rows.iter().map(field_line_count).sum::<usize>() + 2,
                rows.len(),
            )
        });
        let around = SECTION_SPACING.px() + 2.0 * Space::Lg.px();
        let height = ROW_HEIGHT * lines as f32 + around * count as f32;
        editor.set_intrinsic_size(Vec2::new(INTRINSIC_WIDTH, height));
    });

    let read_only = create_memo(move || !editor.editable().get());
    view! {
        <SchemaView editor={editor} schema={schema} read_only={read_only} />
    }
}

const FIELD_TYPES: [(DatabaseFieldType, &str, Glyph); 9] = [
    (DatabaseFieldType::String, "Text", ICON_TEXT_ALIGN_START),
    (DatabaseFieldType::Number, "Number", ICON_HASH),
    (DatabaseFieldType::Enum, "Choice", ICON_CIRCLE_CHEVRON_DOWN),
    (DatabaseFieldType::Block, "Block", ICON_BLOCKS),
    (DatabaseFieldType::Boolean, "Checkbox", ICON_SQUARE_CHECK),
    (DatabaseFieldType::Color, "Color", ICON_PALETTE),
    (DatabaseFieldType::Date, "Date", ICON_CALENDAR),
    (
        DatabaseFieldType::LocalDateTime,
        "Date and time",
        ICON_CALENDAR_CLOCK,
    ),
    (DatabaseFieldType::Relation, "Link to rows", ICON_LINK),
];

const NUMBER_SCALES: [(DatabaseNumberScale, &str); 2] = [
    (DatabaseNumberScale::Linear, "Linear"),
    (DatabaseNumberScale::Logarithmic, "Logarithmic"),
];

fn field_type_label(kind: DatabaseFieldType) -> &'static str {
    FIELD_TYPES
        .iter()
        .find(|(held, _, _)| *held == kind)
        .map_or("", |(_, label, _)| *label)
}

fn number_scale_label(scale: DatabaseNumberScale) -> &'static str {
    NUMBER_SCALES
        .iter()
        .find(|(held, _)| *held == scale)
        .map_or("", |(_, label)| *label)
}

#[component]
pub fn SchemaView(editor: Editor, schema: Schema, read_only: Memo<bool>) -> NodeId {
    let rows = schema.fields();
    let keys = create_memo(move || {
        rows.with(|rows| rows.iter().map(|field| field.id).collect::<Vec<Uuid>>())
    });

    let add = move || schema.add_field();
    let moved = move |moved: ReorderMove<Uuid, Uuid>| {
        schema.move_field(moved.payload, moved.after);
    };
    let name = move |id: Uuid| {
        rows.with_untracked(|rows| {
            rows.iter()
                .find(|field| field.id == id)
                .map_or_else(String::new, |field| field.name.clone())
        })
    };
    let preview = move |id: Uuid| {
        view! {
            <Chip label={name(id)} />
        }
    };

    view! {
        <Page>
            <Reorder
                value={keys}
                payload={Func::new(|id: Uuid| Some(id))}
                disabled={read_only}
                lifts_on_long_press=true
                text={name}
                preview={preview}
                on_move={moved}
            >|reorder: ReorderHandle<Uuid, Uuid>|
                <List spacing=SECTION_SPACING>
                    <ForEach value={reorder.order} handle={reorder.rows}>|id: Uuid| {
                        let field = create_memo(move || {
                            rows.with(|rows| {
                                rows.iter().find(|field| field.id == id).cloned()
                            })
                        });
                        view! {
                            <ReorderEntry reorder item=id>|_: ReorderEntryHandle|
                                <FieldRow
                                    editor={editor}
                                    schema={schema}
                                    reorder={reorder}
                                    id={id}
                                    field={field}
                                    read_only={read_only}
                                />
                            </ReorderEntry>
                        }
                    }</ForEach>
                </List>
            </Reorder>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Button
                    label="Add field"
                    role=ButtonRole::Primary
                    disabled={read_only}
                    @test_id={"database-schema.add-field"}
                    on_click={add}
                />
                <Spacer />
            </List>
        </Page>
    }
}

#[component]
fn FieldRow(
    editor: Editor,
    schema: Schema,
    reorder: ReorderHandle<Uuid, Uuid>,
    id: Uuid,
    field: Memo<Option<DatabaseField>>,
    read_only: Memo<bool>,
) -> NodeId {
    let name = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map_or_else(String::new, |field| field.name.clone())
        })
    });
    let kind = create_memo(move || {
        field.with(|field| {
            let field = field.as_ref().filter(|field| !field.is_newer())?;
            Some(field.field_type)
        })
    });
    let misread =
        create_memo(move || field.with(|field| field.as_ref().and_then(|field| field.misread)));
    let newer = create_memo(move || misread.get() == Some(Misread::Newer));
    let damaged = create_memo(move || misread.get() == Some(Misread::Damaged));
    let said = create_memo(move || {
        (misread.get()).map_or_else(String::new, |misread| unread_words(misread).to_owned())
    });
    let off = create_memo(move || read_only.get() || newer.get());
    let renamed = move |name: String| {
        schema.operate(SchemaField::rename(id, name));
    };
    let retyped = move |selected: Option<DatabaseFieldType>| {
        let Some(kind) = selected else {
            return;
        };
        schema.set_field_type(id, kind);
    };
    let remove = move || {
        schema.remove_field(id);
    };
    let glyph = create_memo(move || {
        kind.get()
            .and_then(|kind| FIELD_TYPES.iter().find(|(value, _, _)| *value == kind))
            .map(|(_, _, glyph)| *glyph)
    });
    let mover = move |by: isize| {
        reorder.step(id, by);
    };
    view! {
        <Card padding=FIELD_PADDING>
            <List spacing=ROW_SPACING>
                <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                    <Text size=TextSize::Name color=TextColor::Muted align=TextAlign::Center>
                        <Icon glyph={glyph} />
                    </Text>
                    <ListItem grow=1.0>
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            justify=Justify::SpaceBetween
                            spacing=ROW_SPACING
                            wrap=true
                        >
                            <Interactive capture_presses=true>
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=ROW_SPACING
                                    wrap=true
                                >
                                    <Frame width={Length::AtMost(NAME_WIDTH)}>
                                        <TextInput
                                            value={Binding::new(name, renamed)}
                                            label="Field name"
                                            disabled={off}
                                            @test_id={format!("database-schema.name.{id}")}
                                        />
                                    </Frame>
                                    <Show
                                        value={newer}
                                        fallback={move || view! {
                                            <Select
                                                options={view! {
                                                    <ForEach
                                                        value={FIELD_TYPES.map(|(kind, _, _)| kind).to_vec()}
                                                    >|kind: DatabaseFieldType|
                                                        <ChoiceItem
                                                            value=kind
                                                            label={field_type_label(kind)}
                                                        />
                                                    </ForEach>
                                                }}
                                                selected={Binding::new(kind, retyped)}
                                                label="Field type"
                                                disabled={read_only}
                                                @test_id={format!("database-schema.type.{id}")}
                                            />
                                        }}
                                    >
                                        <Text color=TextColor::Muted>{said}</Text>
                                    </Show>
                                </List>
                            </Interactive>
                            <Interactive capture_presses=true>
                                <Toolbar label="Field" spacing=ROW_SPACING>||
                                    <Button
                                        icon_only=true
                                        glyph=ICON_ARROW_UP
                                        label="Move up"
                                        disabled={read_only}
                                        @test_id={format!("database-schema.up.{id}")}
                                        on_click={move || mover(-1)}
                                    />
                                    <Button
                                        icon_only=true
                                        glyph=ICON_ARROW_DOWN
                                        label="Move down"
                                        disabled={read_only}
                                        @test_id={format!("database-schema.down.{id}")}
                                        on_click={move || mover(1)}
                                    />
                                    <Button
                                        icon_only=true
                                        glyph=ICON_TRASH
                                        label="Delete field"
                                        disabled={read_only}
                                        @test_id={format!("database-schema.delete.{id}")}
                                        on_click={remove}
                                    />
                                </Toolbar>
                            </Interactive>
                        </List>
                    </ListItem>
                </List>
                <Show value={damaged}>
                    <Text color=TextColor::Muted>{said}</Text>
                </Show>
                <Show value={kind}>|kind: ReadSignal<DatabaseFieldType>|
                    <Match value={kind}>
                        <Case is={DatabaseFieldType::Number}>
                            <Interactive capture_presses=true>
                                <NumberOptions
                                    schema={schema}
                                    id={id}
                                    field={field}
                                    read_only={read_only}
                                />
                            </Interactive>
                        </Case>
                        <Case is={DatabaseFieldType::Enum}>
                            <Interactive capture_presses=true>
                                <EnumOptions
                                    schema={schema}
                                    id={id}
                                    field={field}
                                    read_only={read_only}
                                />
                            </Interactive>
                        </Case>
                        <Case is={DatabaseFieldType::Block}>
                            <Interactive capture_presses=true>
                                <BlockOptions
                                    editor={editor}
                                    schema={schema}
                                    id={id}
                                    field={field}
                                    read_only={read_only}
                                />
                            </Interactive>
                        </Case>
                        <Case is={DatabaseFieldType::Relation}>
                            <Interactive capture_presses=true>
                                <RelationOptions
                                    editor={editor}
                                    schema={schema}
                                    id={id}
                                    field={field}
                                    read_only={read_only}
                                />
                            </Interactive>
                        </Case>
                    </Match>
                </Show>
            </List>
        </Card>
    }
}

#[component]
fn NumberOptions(
    schema: Schema,
    id: Uuid,
    field: Memo<Option<DatabaseField>>,
    read_only: Memo<bool>,
) -> NodeId {
    let options = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map(|field| field.number_options)
                .unwrap_or_default()
        })
    });
    let scale = create_memo(move || Some(options.get().scale));
    let rescaled = move |selected: Option<DatabaseNumberScale>| {
        let Some(scale) = selected else {
            return;
        };
        schema.operate(SchemaField::set_scale(id, scale));
    };
    view! {
        <List spacing=ROW_SPACING>
            <Frame padding={Padding::ZERO.left(Space::Xl2)}>
                <List spacing=ROW_SPACING>
                    <OptionalNumber
                        schema={schema}
                        id={id}
                        options={options}
                        bound=Bound::Minimum
                        read_only={read_only}
                    />
                    <OptionalNumber
                        schema={schema}
                        id={id}
                        options={options}
                        bound=Bound::Maximum
                        read_only={read_only}
                    />
                    <OptionalNumber
                        schema={schema}
                        id={id}
                        options={options}
                        bound=Bound::Step
                        read_only={read_only}
                    />
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=ROW_SPACING
                        wrap=true
                    >
                        <Text>"Scale"</Text>
                        <Select
                            options={view! {
                                <ForEach
                                    value={NUMBER_SCALES.map(|(scale, _)| scale).to_vec()}
                                >|scale: DatabaseNumberScale|
                                    <ChoiceItem value=scale label={number_scale_label(scale)} />
                                </ForEach>
                            }}
                            selected={Binding::new(scale, rescaled)}
                            label="Number scale"
                            disabled={read_only}
                            @test_id={format!("database-schema.number.{id}.scale")}
                        />
                    </List>
                </List>
            </Frame>
        </List>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bound {
    Minimum,
    Maximum,
    Step,
}

impl Bound {
    fn label(self) -> &'static str {
        match self {
            Bound::Minimum => "Minimum",
            Bound::Maximum => "Maximum",
            Bound::Step => "Step",
        }
    }

    fn test_id(self) -> &'static str {
        match self {
            Bound::Minimum => "minimum",
            Bound::Maximum => "maximum",
            Bound::Step => "step",
        }
    }

    fn read(self, options: DatabaseNumberOptions) -> Option<f64> {
        match self {
            Bound::Minimum => options.minimum,
            Bound::Maximum => options.maximum,
            Bound::Step => options.step,
        }
    }

    fn fallback(self, options: DatabaseNumberOptions) -> f64 {
        match self {
            Bound::Minimum => 0.0,
            Bound::Maximum => 100.0,
            Bound::Step => options.effective_step(),
        }
    }

    fn set(self, field: Uuid, value: Option<f64>) -> Edit {
        match self {
            Bound::Minimum => SchemaField::set_minimum(field, value),
            Bound::Maximum => SchemaField::set_maximum(field, value),
            Bound::Step => SchemaField::set_step(field, value),
        }
    }
}

#[component]
fn OptionalNumber(
    schema: Schema,
    id: Uuid,
    options: Memo<DatabaseNumberOptions>,
    bound: Bound,
    read_only: Memo<bool>,
) -> NodeId {
    let set = create_memo(move || bound.read(options.get()).is_some());
    let value = create_memo(move || {
        let options = options.get();
        bound
            .read(options)
            .unwrap_or_else(|| bound.fallback(options))
    });
    let write = move |value: Option<f64>| schema.operate(bound.set(id, value));
    let toggled = move |enabled: bool| {
        let fallback = bound.fallback(options.get_untracked());
        write(enabled.then_some(fallback));
    };
    // A scrub shows here and is written once, when it is kept.
    let typed = HeldValue::new(Binding::new(value, move |value: f64| write(Some(value))));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING wrap=true>
            <Checkbox
                label={bound.label()}
                checked={Binding::new(set, toggled)}
                disabled={read_only}
                @test_id={format!("database-schema.number.{id}.{}.set", bound.test_id())}
            />
            <Frame width=NUMBER_WIDTH>
                <NumberInput
                    value={typed.value}
                    on_scrub={typed.on_drag}
                    label={bound.label()}
                    disabled={move || !set.get() || read_only.get()}
                    @test_id={format!("database-schema.number.{id}.{}", bound.test_id())}
                />
            </Frame>
        </List>
    }
}

#[component]
fn EnumOptions(
    schema: Schema,
    id: Uuid,
    field: Memo<Option<DatabaseField>>,
    read_only: Memo<bool>,
) -> NodeId {
    let options = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map(|field| field.enum_options.clone())
                .unwrap_or_default()
        })
    });
    let add = move || {
        let count = field
            .with_untracked(|field| field.as_ref().map_or(0, |field| field.enum_options.len()));
        schema.operate(SchemaField::add_option(id, format!("Option {}", count + 1)).1);
    };
    view! {
        <Frame padding={Padding::ZERO.left(Space::Xl2)}>
            <List spacing=ROW_SPACING>
                <ForEach
                    value={options}
                    key={|option: &DatabaseEnumOption| option.id}
                >|option: ReadSignal<DatabaseEnumOption>|
                    <EnumOptionRow
                        schema={schema}
                        id={id}
                        option={option}
                        field={field}
                        read_only={read_only}
                    />
                </ForEach>
                <List direction=Direction::Horizontal spacing=Space::None>
                    <Button
                        glyph=ICON_PLUS
                        label="Add option"
                        disabled={read_only}
                        @test_id={format!("database-schema.enum.{id}.add")}
                        on_click={add}
                    />
                </List>
                <Text style=TextStyle::CAPTION>
                    "A closed option marks a row finished: views can hide closed rows, the board folds their columns, and a merged pull request moves rows to the first one. New rows start at the default."
                </Text>
            </List>
        </Frame>
    }
}

#[component]
fn EnumOptionRow(
    schema: Schema,
    id: Uuid,
    option: ReadSignal<DatabaseEnumOption>,
    field: Memo<Option<DatabaseField>>,
    read_only: Memo<bool>,
) -> NodeId {
    let option_id = option.with_untracked(|option| option.id);
    let name = create_memo(move || option.with(|option| option.name.clone()));
    let misread = create_memo(move || option.with(|option| option.misread));
    let off = create_memo(move || read_only.get() || misread.get() == Some(Misread::Newer));
    let closed = create_memo(move || option.with(|option| option.closed));
    let default = create_memo(move || {
        let option = DatabaseValue::Enum(option_id);
        field.with(|field| field.as_ref().and_then(DatabaseField::default_value) == Some(&option))
    });
    let renamed = move |name: String| {
        schema.operate(EnumOption::rename(option_id, name));
    };
    let remove = move || {
        schema.operate(EnumOption::remove(option_id));
    };
    let close = move |on: bool| {
        schema.operate(EnumOption::set_closed(option_id, on));
    };
    let defaulted = move |on: bool| {
        let value = on.then_some(DatabaseValue::Enum(option_id));
        schema.operate(SchemaField::set_default(id, value));
    };
    let mover = move |by: isize| {
        let order: Vec<Uuid> = field.with_untracked(|field| {
            field
                .as_ref()
                .map(|field| {
                    field
                        .enum_options
                        .iter()
                        .map(|option| option.id)
                        .collect::<Vec<Uuid>>()
                })
                .unwrap_or_default()
        });
        let Some(at) = order.iter().position(|held| *held == option_id) else {
            return;
        };
        let Some(to) = at.checked_add_signed(by).filter(|to| *to < order.len()) else {
            return;
        };
        let mut moved = order.clone();
        moved.remove(at);
        let after = to.checked_sub(1).map(|before| moved[before]);
        schema.operate(SchemaField::move_option(id, option_id, after));
    };
    let color_label = create_memo(move || {
        let color = || option.with(|option| choice_color_label(&option.color));
        misread.get().map_or_else(color, unread_words).to_owned()
    });
    let marked = create_memo(move || Some(option.get()));
    let dotted = create_memo(move || {
        option.with(|option| {
            Some(DatabaseEnumOption {
                icon: ChoiceIcon::None,
                ..option.clone()
            })
        })
    });
    view! {
        <Toolbar label="Option" spacing=ROW_SPACING wrap=true>||
            <Button
                label="Icon"
                disabled={off}
                icon_only=true
                leading={view! {
                    <ChoiceMark option={marked} size=TextSize::Body />
                }}
                @test_id={format!("database-schema.enum.{id}.{option_id}.icon")}
                menu={view! {
                    <ForEach value={ChoiceIcon::ALL.to_vec()}>|icon: ChoiceIcon| {
                        let (label, glyph, name) = (choice_icon_label(&icon), choice_glyph(&icon), icon.name());
                        view! {
                            <MenuItem
                                label={label}
                                glyph={glyph}
                                @test_id={format!("database-schema.enum.{id}.{option_id}.icon.{name}")}
                                on_click={move || schema.operate(EnumOption::set_icon(option_id, icon.clone()))}
                            />
                        }
                    }</ForEach>
                }}
            />
            <Frame width={Length::AtMost(NAME_WIDTH)}>
                <TextInput
                    value={Binding::new(name, renamed)}
                    label="Option name"
                    disabled={off}
                    select_on_focus=true
                    @test_id={format!("database-schema.enum.{id}.{option_id}.name")}
                />
            </Frame>
            <Button
                label={color_label}
                disabled={off}
                leading={view! {
                    <ChoiceMark option={dotted} size=TextSize::Small />
                }}
                @test_id={format!("database-schema.enum.{id}.{option_id}.color")}
                menu={view! {
                    <ForEach value={ChoiceColor::ALL.to_vec()}>|color: ChoiceColor| {
                        let (label, name) = (choice_color_label(&color), color.name());
                        view! {
                            <MenuItem
                                label={label}
                                @test_id={format!("database-schema.enum.{id}.{option_id}.color.{name}")}
                                on_click={move || schema.operate(EnumOption::set_color(option_id, color.clone()))}
                            />
                        }
                    }</ForEach>
                }}
            />
            <ToggleButton
                label="Closed"
                pressed={Binding::new(closed, close)}
                disabled={off}
                @test_id={format!("database-schema.enum.{id}.{option_id}.closed")}
            />
            <ToggleButton
                label="Default"
                pressed={Binding::new(default, defaulted)}
                disabled={read_only}
                @test_id={format!("database-schema.enum.{id}.{option_id}.default")}
            />
            <Button
                icon_only=true
                glyph=ICON_ARROW_UP
                label="Move up"
                disabled={read_only}
                @test_id={format!("database-schema.enum.{id}.{option_id}.up")}
                on_click={move || mover(-1)}
            />
            <Button
                icon_only=true
                glyph=ICON_ARROW_DOWN
                label="Move down"
                disabled={read_only}
                @test_id={format!("database-schema.enum.{id}.{option_id}.down")}
                on_click={move || mover(1)}
            />
            <Button
                icon_only=true
                glyph=ICON_TRASH
                label="Delete option"
                disabled={read_only}
                @test_id={format!("database-schema.enum.{id}.{option_id}.delete")}
                on_click={remove}
            />
        </Toolbar>
    }
}

#[component]
fn BlockOptions(
    editor: Editor,
    schema: Schema,
    id: Uuid,
    field: Memo<Option<DatabaseField>>,
    read_only: Memo<bool>,
) -> NodeId {
    let known = create_memo(move || {
        let mut known: Vec<(Uuid, String)> = editor
            .block_types()
            .get()
            .iter()
            .map(|(id, entry)| (*id, entry.display_name.clone()))
            .collect();
        known.sort_by(|(left_id, left), (right_id, right)| {
            left.cmp(right).then_with(|| left_id.cmp(right_id))
        });
        known
    });
    let wanted =
        create_memo(move || field.with(|field| field.as_ref().and_then(|field| field.block_type)));
    let entries = create_memo(move || {
        let mut entries: Vec<(Option<Uuid>, String)> = vec![(None, "Any block".to_owned())];
        let known = known.get();
        entries.extend(known.iter().map(|(id, name)| (Some(*id), name.clone())));
        match wanted.get() {
            Some(unknown) if !known.iter().any(|(id, _)| *id == unknown) => {
                entries.push((Some(unknown), format!("Unknown type ({unknown})")));
            }
            _ => {}
        }
        entries
    });
    let selected = create_memo(move || Some(wanted.get()));
    let picked = move |selected: Option<Option<Uuid>>| {
        let Some(block_type) = selected else {
            return;
        };
        schema.operate(SchemaField::set_block_type(id, block_type));
    };
    view! {
        <Frame padding={Padding::ZERO.left(Space::Xl2)}>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING wrap=true>
                <Text>"Block type"</Text>
                <Select
                    options={view! {
                        <ForEach
                            value={entries}
                            key={|(block_type, _): &(Option<Uuid>, String)| *block_type}
                        >|entry: ReadSignal<(Option<Uuid>, String)>| {
                            let label = create_memo(move || entry.with(|(_, name)| name.clone()));
                            let block_type = entry.with_untracked(|(block_type, _)| *block_type);
                            view! {
                                <ChoiceItem value=block_type label={label} />
                            }
                        }</ForEach>
                    }}
                    selected={Binding::new(selected, picked)}
                    label="Block type"
                    disabled={read_only}
                    @test_id={format!("database-schema.block.{id}.type")}
                />
            </List>
        </Frame>
    }
}

#[component]
fn RelationOptions(
    editor: Editor,
    schema: Schema,
    id: Uuid,
    field: Memo<Option<DatabaseField>>,
    read_only: Memo<bool>,
) -> NodeId {
    let target = create_memo(move || {
        field
            .with(|field| {
                field
                    .as_ref()
                    .and_then(|field| field.relation_options.database)
            })
            .map(|database| ChildTarget::new(database, DatabaseContent::CONTENT_TYPE))
    });
    let shown = watch_block_label(editor, target);
    let label = create_memo(move || match target.get() {
        None => "Choose a database".to_owned(),
        Some(_) => shown.with(|shown| match shown.resolved {
            false => "Loading…".to_owned(),
            true => shown.name.clone(),
        }),
    });
    let options = create_memo(move || {
        field.with(|field| {
            field
                .as_ref()
                .map(|field| field.relation_options.clone())
                .unwrap_or_default()
        })
    });
    let button = NodeRef::new();
    let choose = move || {
        editor.pick_block(
            BlockFilter {
                block_types: vec![DatabaseContent::CONTENT_TYPE],
                ..BlockFilter::default()
            },
            button,
            move |picked| {
                schema.operate(SchemaField::set_links_to(id, Some(picked.block_id)));
            },
        );
    };
    let multiple = create_memo(move || options.get().multiple);
    let inverse = create_memo(move || options.get().inverse);
    let remultiplied = move |multiple: bool| {
        schema.operate(SchemaField::set_multiple(id, multiple));
    };
    let renamed = move |inverse: String| {
        schema.operate(SchemaField::set_inverse(id, inverse));
    };
    view! {
        <Frame padding={Padding::ZERO.left(Space::Xl2)}>
            <List spacing=ROW_SPACING>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=ROW_SPACING
                    wrap=true
                >
                    <Text>"Links to"</Text>
                    <Button
                        @node_ref={&button}
                        label={label}
                        disabled={read_only}
                        @test_id={format!("database-schema.relation.{id}.database")}
                        on_click={choose}
                    />
                    <Checkbox
                        label="Several rows"
                        checked={Binding::new(multiple, remultiplied)}
                        disabled={read_only}
                        @test_id={format!("database-schema.relation.{id}.multiple")}
                    />
                </List>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=ROW_SPACING
                    wrap=true
                >
                    <Text>"Shown on the linked rows as"</Text>
                    <Frame width={Length::AtMost(NAME_WIDTH)}>
                        <TextInput
                            value={Binding::new(inverse, renamed)}
                            placeholder="No column"
                            disabled={read_only}
                            @test_id={format!("database-schema.relation.{id}.inverse")}
                        />
                    </Frame>
                </List>
            </List>
        </Frame>
    }
}
