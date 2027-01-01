use be_block_model::{
    Anchor, BlockRef, Change, Document, Edit, FieldRef, List, Misread, Model, ObjectId,
};
use be_wasm_schema::{Schema, UnknownVariant};
use uuid::Uuid;

use crate::database::{DatabaseRow, DatabaseValue};
use crate::database_view::ColumnRef;
use crate::style::{CellAlign, CellStyle, NumberFormat, StylePart};
use be_block_content::{ChildChange, Root};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum DatabaseFieldType {
    #[default]
    #[schema(default)]
    String,
    Number,
    Enum,
    Block,
    Boolean,
    Color,
    Date,
    LocalDateTime,
    Relation,
}

impl DatabaseFieldType {
    pub fn is_date(self) -> bool {
        matches!(self, Self::Date | Self::LocalDateTime)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum DatabaseNumberScale {
    #[default]
    #[schema(default)]
    Linear,
    Logarithmic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DatabaseNumberOptions {
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub step: Option<f64>,
    pub scale: DatabaseNumberScale,
}

impl DatabaseNumberOptions {
    pub fn effective_step(self) -> f64 {
        self.step.unwrap_or(match self.scale {
            DatabaseNumberScale::Linear => 1.0,
            DatabaseNumberScale::Logarithmic => 1.01,
        })
    }

    pub fn normalized(mut self) -> Self {
        self.minimum = self.minimum.filter(|value| value.is_finite());
        self.maximum = self.maximum.filter(|value| value.is_finite());
        self.step = self.step.filter(|value| value.is_finite());
        if self.scale == DatabaseNumberScale::Logarithmic {
            self.minimum = self.minimum.filter(|value| *value > 0.0);
            self.maximum = self.maximum.filter(|value| *value > 0.0);
        }
        if let (Some(minimum), Some(maximum)) = (self.minimum, self.maximum)
            && minimum > maximum
        {
            self.minimum = Some(maximum);
            self.maximum = Some(minimum);
        }
        self.step = match self.scale {
            DatabaseNumberScale::Linear => self.step.filter(|value| *value > 0.0),
            DatabaseNumberScale::Logarithmic => self.step.filter(|value| *value > 1.0),
        };
        self
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DatabaseRelationOptions {
    pub database: Option<Uuid>,
    pub multiple: bool,
    pub inverse: String,
}

/// One a later build adds is kept as it is and drawn as the plain one: it is no more than a look,
/// so it locks nothing, and is never `#[schema(critical)]`.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub enum ChoiceColor {
    #[default]
    #[schema(default)]
    Gray,
    Blue,
    Teal,
    Green,
    Yellow,
    Orange,
    Red,
    Pink,
    Purple,
    #[schema(unknown)]
    Later(UnknownVariant),
}

impl ChoiceColor {
    pub const ALL: [Self; 9] = [
        Self::Gray,
        Self::Blue,
        Self::Teal,
        Self::Green,
        Self::Yellow,
        Self::Orange,
        Self::Red,
        Self::Pink,
        Self::Purple,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Blue => "blue",
            Self::Teal => "teal",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Orange => "orange",
            Self::Red => "red",
            Self::Pink => "pink",
            Self::Purple => "purple",
            Self::Later(_) => "a newer version's color",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|color| color.name().eq_ignore_ascii_case(name.trim()))
    }

    /// The color of a choice added to those of the colors `held`: the first that fewest of them
    /// have, and gray after every other.
    pub fn next<'a>(held: impl IntoIterator<Item = &'a Self>) -> Self {
        let mut counts = [0_usize; Self::ALL.len()];
        for color in held {
            if let Some(at) = Self::ALL.iter().position(|known| known == color) {
                counts[at] += 1;
            }
        }
        let [gray, colors @ ..] = Self::ALL;
        let [grays, counts @ ..] = counts;
        let after = colors.into_iter().zip(counts).chain([(gray, grays)]);
        after
            .min_by_key(|(_, count)| *count)
            .map_or_else(Self::default, |(color, _)| color)
    }
}

/// As `ChoiceColor`, of one a later build adds.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub enum ChoiceIcon {
    #[default]
    #[schema(default)]
    None,
    Backlog,
    Todo,
    Started,
    Review,
    Done,
    Canceled,
    Low,
    Medium,
    High,
    Urgent,
    Flag,
    Star,
    #[schema(unknown)]
    Later(UnknownVariant),
}

impl ChoiceIcon {
    pub const ALL: [Self; 13] = [
        Self::None,
        Self::Backlog,
        Self::Todo,
        Self::Started,
        Self::Review,
        Self::Done,
        Self::Canceled,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Urgent,
        Self::Flag,
        Self::Star,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::Started => "started",
            Self::Review => "review",
            Self::Done => "done",
            Self::Canceled => "canceled",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Urgent => "urgent",
            Self::Flag => "flag",
            Self::Star => "star",
            Self::Later(_) => "of a newer version",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|icon| icon.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// How far a row is, as its choice of a field that has a closed one says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceStage {
    /// The field's first option.
    First,
    Between,
    Closed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DatabaseEnumOption {
    pub id: Uuid,
    pub name: String,
    pub color: ChoiceColor,
    pub icon: ChoiceIcon,
    pub closed: bool,
    /// How far a row that has it is. None in a field that has no closed option.
    pub stage: Option<ChoiceStage>,
    /// Why this build does not read all the option is, such as its icon, if it does not: a newer
    /// version's takes no change here.
    pub misread: Option<Misread>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DatabaseField {
    pub id: Uuid,
    /// The field of another database it shows the other way round, if it does.
    pub inverse: Option<ColumnRef>,
    pub name: String,
    pub field_type: DatabaseFieldType,
    pub enum_options: Vec<DatabaseEnumOption>,
    pub number_options: DatabaseNumberOptions,
    pub block_type: Option<Uuid>,
    pub relation_options: DatabaseRelationOptions,
    pub default: Option<FieldDefault>,
    /// How its cells look where their rows don't say (`DatabaseRow::style`).
    pub style: CellStyle,
    /// Why this build does not read all the field is, such as its type, if it does not: neither
    /// a newer version's nor a cell of it is changed here.
    pub misread: Option<Misread>,
}

impl DatabaseField {
    /// What a view stores to name the field.
    pub fn column(&self) -> ColumnRef {
        self.inverse.unwrap_or(ColumnRef::from(self.id))
    }

    /// Whether `row`'s cell of the field takes no change here: only a newer build reads all the
    /// field is, or the cell. A damaged cell is written over or cleared.
    pub fn locks(&self, row: &DatabaseRow) -> bool {
        self.is_newer() || row.misread(self.id) == Some(Misread::Newer)
    }

    pub fn is_newer(&self) -> bool {
        self.misread == Some(Misread::Newer)
    }

    pub fn option(&self, id: Uuid) -> Option<&DatabaseEnumOption> {
        self.enum_options.iter().find(|option| option.id == id)
    }

    pub fn closes(&self, id: Uuid) -> bool {
        self.option(id).is_some_and(|option| option.closed)
    }

    pub fn first_closed(&self) -> Option<&DatabaseEnumOption> {
        self.enum_options.iter().find(|option| option.closed)
    }

    /// Whether its choices say how far a row is (`DatabaseEnumOption::stage`).
    pub fn is_staged(&self) -> bool {
        self.field_type == DatabaseFieldType::Enum && self.first_closed().is_some()
    }

    /// The color an option added to it gets.
    pub fn next_color(&self) -> ChoiceColor {
        ChoiceColor::next(self.enum_options.iter().map(|option| &option.color))
    }

    /// The default, unless the field was changed to hold something else since it was chosen.
    pub fn default_value(&self) -> Option<&DatabaseValue> {
        let FieldDefault::Value(value) = self.default.as_ref()?;
        Some(value).filter(|value| self.suits(value))
    }

    /// Whether the value is one of the field's own, rather than text that was typed where it does not
    /// parse, one from before the field's type changed, or a choice that is gone.
    pub fn suits(&self, value: &DatabaseValue) -> bool {
        match (self.field_type, value) {
            (DatabaseFieldType::Enum, DatabaseValue::Enum(option)) => {
                self.option(*option).is_some()
            }
            (field_type, value) => matches!(
                (field_type, value),
                (DatabaseFieldType::String, DatabaseValue::String(_))
                    | (DatabaseFieldType::Number, DatabaseValue::Number(_))
                    | (DatabaseFieldType::Block, DatabaseValue::Block(_))
                    | (DatabaseFieldType::Boolean, DatabaseValue::Boolean(_))
                    | (DatabaseFieldType::Color, DatabaseValue::Color(_))
                    | (DatabaseFieldType::Date, DatabaseValue::Date(_))
                    | (
                        DatabaseFieldType::LocalDateTime,
                        DatabaseValue::LocalDateTime(_)
                    )
            ),
        }
    }
}

/// What a new row has in a field. One that is a row is to be a variant holding a `RowRef`.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum FieldDefault {
    Value(DatabaseValue),
}

/// The fields of a canvas's components, which are in no table. A table holds its own
/// (`Database::fields`).
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DatabaseSchema {
    pub fields: List<SchemaField>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct SchemaField {
    pub name: String,
    pub field_type: DatabaseFieldType,
    pub enum_options: List<EnumOption>,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub step: Option<f64>,
    pub scale: DatabaseNumberScale,
    pub block_type: Option<Uuid>,
    /// The database a relation links to, whether to several rows, and what the column is named
    /// that those rows show their links in, if any.
    pub links_to: Option<BlockRef>,
    pub multiple: bool,
    pub inverse: String,
    /// What a new row has in it, if it fits the field (`DatabaseField::default_value`).
    pub default: Option<FieldDefault>,
    /// How its cells look where their rows don't say (`CellStyle`).
    pub bold: bool,
    pub italic: bool,
    pub align: CellAlign,
    pub color: Option<ChoiceColor>,
    pub highlight: Option<ChoiceColor>,
    pub number: NumberFormat,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
pub struct EnumOption {
    pub name: String,
    pub color: ChoiceColor,
    pub icon: ChoiceIcon,
    pub closed: bool,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

impl SchemaField {
    /// The field as it is shown, held under `id`.
    pub fn read(&self, id: ObjectId) -> DatabaseField {
        let staged = self.enum_options.iter().any(|option| option.closed);
        DatabaseField {
            id: id.as_uuid(),
            inverse: None,
            name: self.name.clone(),
            field_type: self.field_type,
            enum_options: self
                .enum_options
                .iter()
                .enumerate()
                .map(|(at, option)| DatabaseEnumOption {
                    id: option.id.as_uuid(),
                    name: option.name.clone(),
                    color: option.color.clone(),
                    icon: option.icon.clone(),
                    closed: option.closed,
                    stage: staged.then_some(match (option.closed, at) {
                        (true, _) => ChoiceStage::Closed,
                        (false, 0) => ChoiceStage::First,
                        (false, _) => ChoiceStage::Between,
                    }),
                    misread: option.misread,
                })
                .collect(),
            // As they were set, which two people may have done at once to bounds that cross.
            number_options: DatabaseNumberOptions {
                minimum: self.minimum,
                maximum: self.maximum,
                step: self.step,
                scale: self.scale,
            }
            .normalized(),
            block_type: self.block_type,
            relation_options: DatabaseRelationOptions {
                database: self.links_to.map(|database| database.0),
                multiple: self.multiple,
                inverse: self.inverse.clone(),
            },
            default: self.default.clone(),
            style: CellStyle {
                bold: self.bold,
                italic: self.italic,
                align: self.align.clone(),
                color: self.color.clone(),
                highlight: self.highlight.clone(),
                number: self.number.clone(),
            },
            misread: self.misread,
        }
    }

    pub fn rename(field: Uuid, name: impl Into<String>) -> Edit {
        Self::NAME
            .set(ObjectId::from_uuid(field), &name.into())
            .into()
    }

    /// The rows keep their cells of it, which undoing this shows again.
    pub fn remove(field: Uuid) -> Edit {
        Change::remove(ObjectId::from_uuid(field)).into()
    }

    pub fn set_minimum(field: Uuid, minimum: Option<f64>) -> Edit {
        Self::MINIMUM
            .set(ObjectId::from_uuid(field), &minimum)
            .into()
    }

    pub fn set_maximum(field: Uuid, maximum: Option<f64>) -> Edit {
        Self::MAXIMUM
            .set(ObjectId::from_uuid(field), &maximum)
            .into()
    }

    pub fn set_step(field: Uuid, step: Option<f64>) -> Edit {
        Self::STEP.set(ObjectId::from_uuid(field), &step).into()
    }

    pub fn set_scale(field: Uuid, scale: DatabaseNumberScale) -> Edit {
        Self::SCALE.set(ObjectId::from_uuid(field), &scale).into()
    }

    pub fn set_block_type(field: Uuid, block_type: Option<Uuid>) -> Edit {
        Self::BLOCK_TYPE
            .set(ObjectId::from_uuid(field), &block_type)
            .into()
    }

    pub fn set_links_to(field: Uuid, database: Option<Uuid>) -> Edit {
        Self::LINKS_TO
            .set(ObjectId::from_uuid(field), &database.map(BlockRef))
            .into()
    }

    pub fn set_multiple(field: Uuid, multiple: bool) -> Edit {
        Self::MULTIPLE
            .set(ObjectId::from_uuid(field), &multiple)
            .into()
    }

    pub fn set_inverse(field: Uuid, name: impl Into<String>) -> Edit {
        Self::INVERSE
            .set(ObjectId::from_uuid(field), &name.into())
            .into()
    }

    pub fn set_default(field: Uuid, value: Option<DatabaseValue>) -> Edit {
        Self::DEFAULT
            .set(ObjectId::from_uuid(field), &value.map(FieldDefault::Value))
            .into()
    }

    /// The edit that has the field say `part`. The cells that say another themselves go on so
    /// (`Database::style_field`).
    pub fn set_style(field: Uuid, part: &StylePart) -> Edit {
        let field = ObjectId::from_uuid(field);
        let said = match part {
            StylePart::Bold(bold) => Self::BOLD.set(field, bold),
            StylePart::Italic(italic) => Self::ITALIC.set(field, italic),
            StylePart::Align(align) => Self::ALIGN.set(field, align),
            StylePart::Color(color) => Self::COLOR.set(field, color),
            StylePart::Highlight(highlight) => Self::HIGHLIGHT.set(field, highlight),
            StylePart::Number(number) => Self::NUMBER.set(field, number),
        };
        said.into()
    }

    /// Adds an option of `color`, which `DatabaseField::next_color` chooses.
    pub fn add_option(
        field: Uuid,
        name: impl Into<String>,
        color: ChoiceColor,
    ) -> (Uuid, Edit) {
        let option = EnumOption {
            name: name.into(),
            color,
            ..EnumOption::default()
        };
        let (id, change) =
            Self::ENUM_OPTIONS.insert(ObjectId::from_uuid(field), Anchor::End, &option);
        (id.as_uuid(), change.into())
    }

    pub fn move_option(field: Uuid, option: Uuid, after: Option<Uuid>) -> Edit {
        let option = ObjectId::from_uuid(option);
        Self::ENUM_OPTIONS
            .move_into(ObjectId::from_uuid(field), after_id(after), option)
            .into()
    }
}

impl EnumOption {
    pub fn rename(option: Uuid, name: impl Into<String>) -> Edit {
        Self::NAME
            .set(ObjectId::from_uuid(option), &name.into())
            .into()
    }

    pub fn remove(option: Uuid) -> Edit {
        Change::remove(ObjectId::from_uuid(option)).into()
    }

    pub fn set_color(option: Uuid, color: ChoiceColor) -> Edit {
        Self::COLOR.set(ObjectId::from_uuid(option), &color).into()
    }

    pub fn set_icon(option: Uuid, icon: ChoiceIcon) -> Edit {
        Self::ICON.set(ObjectId::from_uuid(option), &icon).into()
    }

    pub fn set_closed(option: Uuid, closed: bool) -> Edit {
        Self::CLOSED
            .set(ObjectId::from_uuid(option), &closed)
            .into()
    }
}

fn after_id(after: Option<Uuid>) -> Anchor {
    after.map_or(Anchor::Start, |after| {
        Anchor::After(ObjectId::from_uuid(after))
    })
}

/// What holds fields in an order: a table, or the schema of a canvas's components.
pub trait HoldsFields: Root {
    const HELD: FieldRef<Self, List<SchemaField>>;

    /// `change` to the fields, which may put another text field first, with what has the rows go on
    /// being named by the one they are.
    fn keeping_title(_: &Document<Self>, change: Change) -> Edit {
        change.into()
    }

    fn fields_of(content: &Document<Self>) -> Vec<DatabaseField> {
        read_fields(&content.field(ObjectId::ROOT, Self::HELD))
    }

    fn add_field(name: impl Into<String>, field_type: DatabaseFieldType) -> (Uuid, Edit) {
        let field = SchemaField {
            name: name.into(),
            field_type,
            ..SchemaField::default()
        };
        let (id, change) = Self::HELD.insert(ObjectId::ROOT, Anchor::End, &field);
        (id.as_uuid(), change.into())
    }

    fn set_field_type(
        content: &Document<Self>,
        field: Uuid,
        field_type: DatabaseFieldType,
    ) -> Edit {
        let retyped = SchemaField::FIELD_TYPE.set(ObjectId::from_uuid(field), &field_type);
        Self::keeping_title(content, retyped)
    }

    fn move_field(content: &Document<Self>, field: Uuid, after: Option<Uuid>) -> Edit {
        let field = ObjectId::from_uuid(field);
        let moved = Self::HELD.move_into(ObjectId::ROOT, after_id(after), field);
        Self::keeping_title(content, moved)
    }

    /// The edit that has the fields name the block `new` where they name `old`.
    fn fields_relinked(document: &Document<Self>, old: Uuid, new: Uuid) -> Edit {
        let mut edit = Edit::default();
        for field in document.referencing::<SchemaField>(old) {
            if field.links_to == Some(BlockRef(old)) {
                let field = field.id.as_uuid();
                edit.0.extend(SchemaField::set_links_to(field, Some(new)).0);
            }
            if field.default == Some(FieldDefault::Value(DatabaseValue::Block(old))) {
                let block = Some(FieldDefault::Value(DatabaseValue::Block(new)));
                edit.0.push(SchemaField::DEFAULT.set(field.id, &block));
            }
        }
        edit
    }
}

pub fn read_fields(fields: &List<SchemaField>) -> Vec<DatabaseField> {
    fields.iter().map(|field| field.read(field.id)).collect()
}

/// The text field that names a row: the one `named`, or else the first.
pub fn title_field(fields: &[DatabaseField], named: Option<Uuid>) -> Option<Uuid> {
    let texts = || {
        let texts = fields.iter();
        let texts = texts.filter(|field| field.field_type == DatabaseFieldType::String);
        texts.map(|field| field.id)
    };
    let named = named.filter(|title| texts().any(|text| text == *title));
    named.or_else(|| texts().next())
}

/// What a new row has in the fields.
pub fn defaults(fields: &[DatabaseField]) -> Vec<(Uuid, DatabaseValue)> {
    let fields = fields.iter();
    fields
        .filter_map(|field| Some((field.id, field.default_value()?.clone())))
        .collect()
}

impl HoldsFields for DatabaseSchema {
    const HELD: FieldRef<Self, List<SchemaField>> = Self::FIELDS;
}

impl Root for DatabaseSchema {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6461_7461_6261_7365_2d73_6368_656d_6101);

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let ChildChange::Replace { old, new } = change else {
            return None;
        };
        let edit = Self::fields_relinked(document, old, new);
        (!edit.0.is_empty()).then_some(edit)
    }
}

pub type DatabaseSchemaContent = Document<DatabaseSchema>;
