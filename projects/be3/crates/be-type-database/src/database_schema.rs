use be_block_model::{Anchor, BlockRef, Change, Document, Edit, List, Misread, Model, ObjectId};
use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::database::{DatabaseRow, DatabaseValue};
use crate::database_view::ColumnRef;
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

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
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

    pub fn name(self) -> &'static str {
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
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|color| color.name().eq_ignore_ascii_case(name.trim()))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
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

    pub fn name(self) -> &'static str {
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
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|icon| icon.name().eq_ignore_ascii_case(name.trim()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DatabaseEnumOption {
    pub id: Uuid,
    pub name: String,
    pub color: ChoiceColor,
    pub icon: ChoiceIcon,
    pub closed: bool,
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

    /// The default, unless the field was changed to hold something else since it was chosen.
    pub fn default_value(&self) -> Option<&DatabaseValue> {
        let fits = |value: &&DatabaseValue| match (self.field_type, value) {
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
        };
        let FieldDefault::Value(value) = self.default.as_ref()?;
        Some(value).filter(fits)
    }
}

/// What a new row has in a field. One that is a row is to be a variant holding a `RowRef`.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum FieldDefault {
    Value(DatabaseValue),
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DatabaseSchema {
    pub fields: List<SchemaField>,
    /// The text field that names a row, once the first of them might become another: until then,
    /// and once it is no text field, it is the first (`title_field`).
    pub title: Option<Uuid>,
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
    /// As they were set, which two people may have done at once to bounds that cross.
    fn number_options(&self) -> DatabaseNumberOptions {
        DatabaseNumberOptions {
            minimum: self.minimum,
            maximum: self.maximum,
            step: self.step,
            scale: self.scale,
        }
    }
}

impl DatabaseSchema {
    pub fn fields(&self) -> Vec<DatabaseField> {
        self.fields
            .iter()
            .map(|field| DatabaseField {
                id: field.id.as_uuid(),
                inverse: None,
                name: field.name.clone(),
                field_type: field.field_type,
                enum_options: field
                    .enum_options
                    .iter()
                    .map(|option| DatabaseEnumOption {
                        id: option.id.as_uuid(),
                        name: option.name.clone(),
                        color: option.color,
                        icon: option.icon,
                        closed: option.closed,
                        misread: option.misread,
                    })
                    .collect(),
                number_options: field.number_options().normalized(),
                block_type: field.block_type,
                relation_options: DatabaseRelationOptions {
                    database: field.links_to.map(|database| database.0),
                    multiple: field.multiple,
                    inverse: field.inverse.clone(),
                },
                default: field.default.clone(),
                misread: field.misread,
            })
            .collect()
    }

    pub fn title_field(&self) -> Option<Uuid> {
        let texts = || {
            let texts = self.fields.iter();
            let texts = texts.filter(|field| field.field_type == DatabaseFieldType::String);
            texts.map(|field| field.id.as_uuid())
        };
        let named = self
            .title
            .filter(|title| texts().any(|text| text == *title));
        named.or_else(|| texts().next())
    }

    pub fn field_named(&self, name: &str) -> Option<DatabaseField> {
        let name = name.trim();
        self.fields()
            .into_iter()
            .find(|field| field.name.trim().eq_ignore_ascii_case(name))
    }

    pub fn add_field(name: impl Into<String>, field_type: DatabaseFieldType) -> (Uuid, Edit) {
        let field = SchemaField {
            name: name.into(),
            field_type,
            ..SchemaField::default()
        };
        let (id, change) = Self::FIELDS.insert(ObjectId::ROOT, Anchor::End, &field);
        (id.as_uuid(), change.into())
    }

    /// The rows keep their cells of it, which undoing this shows again.
    pub fn remove_field(field: Uuid) -> Edit {
        Change::remove(ObjectId::from_uuid(field)).into()
    }

    pub fn rename_field(field: Uuid, name: impl Into<String>) -> Edit {
        SchemaField::NAME
            .set(ObjectId::from_uuid(field), &name.into())
            .into()
    }

    pub fn set_field_type(
        content: &DatabaseSchemaContent,
        field: Uuid,
        field_type: DatabaseFieldType,
    ) -> Edit {
        let retyped = SchemaField::FIELD_TYPE.set(ObjectId::from_uuid(field), &field_type);
        Self::keeping_title(content, retyped)
    }

    /// `change`, which may put another text field first, and the title set to what it is before.
    fn keeping_title(content: &DatabaseSchemaContent, change: Change) -> Edit {
        let schema = content.root();
        let title = schema
            .title_field()
            .filter(|title| schema.title != Some(*title));
        let kept = title.map(|title| Self::TITLE.set(ObjectId::ROOT, &Some(title)));
        kept.into_iter().chain([change]).collect()
    }

    /// The edit that sets those of `options` that are others than `field` has.
    pub fn set_number_options(
        content: &DatabaseSchemaContent,
        field: Uuid,
        options: DatabaseNumberOptions,
    ) -> Edit {
        let field = ObjectId::from_uuid(field);
        let held = content.read::<SchemaField>(field).unwrap_or_default();
        let (held, options) = (held.number_options(), options.normalized());
        let mut edit = Edit::default();
        if held.minimum != options.minimum {
            edit.0
                .push(SchemaField::MINIMUM.set(field, &options.minimum));
        }
        if held.maximum != options.maximum {
            edit.0
                .push(SchemaField::MAXIMUM.set(field, &options.maximum));
        }
        if held.step != options.step {
            edit.0.push(SchemaField::STEP.set(field, &options.step));
        }
        if held.scale != options.scale {
            edit.0.push(SchemaField::SCALE.set(field, &options.scale));
        }
        edit
    }

    pub fn set_block_type(field: Uuid, block_type: Option<Uuid>) -> Edit {
        SchemaField::BLOCK_TYPE
            .set(ObjectId::from_uuid(field), &block_type)
            .into()
    }

    pub fn set_links_to(field: Uuid, database: Option<Uuid>) -> Edit {
        SchemaField::LINKS_TO
            .set(ObjectId::from_uuid(field), &database.map(BlockRef))
            .into()
    }

    pub fn set_multiple(field: Uuid, multiple: bool) -> Edit {
        SchemaField::MULTIPLE
            .set(ObjectId::from_uuid(field), &multiple)
            .into()
    }

    pub fn set_inverse(field: Uuid, name: impl Into<String>) -> Edit {
        SchemaField::INVERSE
            .set(ObjectId::from_uuid(field), &name.into())
            .into()
    }

    pub fn add_enum_option(field: Uuid, name: impl Into<String>) -> (Uuid, Edit) {
        let option = EnumOption {
            name: name.into(),
            ..EnumOption::default()
        };
        let (id, change) =
            SchemaField::ENUM_OPTIONS.insert(ObjectId::from_uuid(field), Anchor::End, &option);
        (id.as_uuid(), change.into())
    }

    pub fn rename_enum_option(option: Uuid, name: impl Into<String>) -> Edit {
        EnumOption::NAME
            .set(ObjectId::from_uuid(option), &name.into())
            .into()
    }

    pub fn set_option_color(option: Uuid, color: ChoiceColor) -> Edit {
        EnumOption::COLOR
            .set(ObjectId::from_uuid(option), &color)
            .into()
    }

    pub fn set_option_icon(option: Uuid, icon: ChoiceIcon) -> Edit {
        EnumOption::ICON
            .set(ObjectId::from_uuid(option), &icon)
            .into()
    }

    pub fn set_option_closed(option: Uuid, closed: bool) -> Edit {
        EnumOption::CLOSED
            .set(ObjectId::from_uuid(option), &closed)
            .into()
    }

    pub fn set_default(field: Uuid, value: Option<DatabaseValue>) -> Edit {
        SchemaField::DEFAULT
            .set(ObjectId::from_uuid(field), &value.map(FieldDefault::Value))
            .into()
    }

    pub fn move_field(content: &DatabaseSchemaContent, field: Uuid, after: Option<Uuid>) -> Edit {
        let anchor = after.map_or(Anchor::Start, |after| {
            Anchor::After(ObjectId::from_uuid(after))
        });
        let moved = Self::FIELDS.move_into(ObjectId::ROOT, anchor, ObjectId::from_uuid(field));
        Self::keeping_title(content, moved)
    }

    pub fn move_enum_option(field: Uuid, option: Uuid, after: Option<Uuid>) -> Edit {
        let anchor = after.map_or(Anchor::Start, |after| {
            Anchor::After(ObjectId::from_uuid(after))
        });
        SchemaField::ENUM_OPTIONS
            .move_into(
                ObjectId::from_uuid(field),
                anchor,
                ObjectId::from_uuid(option),
            )
            .into()
    }

    pub fn defaults(&self) -> Vec<(Uuid, DatabaseValue)> {
        self.fields()
            .iter()
            .filter_map(|field| Some((field.id, field.default_value()?.clone())))
            .collect()
    }

    pub fn remove_enum_option(option: Uuid) -> Edit {
        Change::remove(ObjectId::from_uuid(option)).into()
    }
}

impl Root for DatabaseSchema {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6461_7461_6261_7365_2d73_6368_656d_6101);

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let ChildChange::Replace { old, new } = change else {
            return None;
        };
        let mut edit = Edit::default();
        for field in document.referencing(ObjectId::ROOT, Self::FIELDS, old) {
            if field.links_to == Some(BlockRef(old)) {
                let field = field.id.as_uuid();
                edit.0.extend(Self::set_links_to(field, Some(new)).0);
            }
            if field.default == Some(FieldDefault::Value(DatabaseValue::Block(old))) {
                let block = Some(FieldDefault::Value(DatabaseValue::Block(new)));
                edit.0.push(SchemaField::DEFAULT.set(field.id, &block));
            }
        }
        (!edit.0.is_empty()).then_some(edit)
    }
}

pub type DatabaseSchemaContent = Document<DatabaseSchema>;
