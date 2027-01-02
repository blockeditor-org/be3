use std::collections::BTreeSet;

use be_sdk::be_block_content::{BlockContent, Edit};
use be_sdk::{BlockQuery, Editor, LiveContent};
use be_type_database::database::{DatabaseContent, inverse_fields};
use be_type_database::database_schema::{DatabaseField, title_field};
use uuid::Uuid;

use crate::find;

/// A database's columns, as they are and as others make them.
pub struct Table {
    pub name: String,
    pub fields: Vec<DatabaseField>,
    pub title: Option<Uuid>,
    /// The relations to it that show on its rows the other way round, with the database each is in.
    pub linking: Vec<(Uuid, DatabaseField)>,
    content: LiveContent<DatabaseContent>,
}

impl Table {
    pub async fn load(editor: Editor, id: Uuid) -> Result<Self, String> {
        let content = editor.content::<DatabaseContent>(id);
        let links = editor.blocks(BlockQuery::Backrefs(id.into()));
        let name = find::label(&find::block(editor, id).await?);
        let sources = (links.load().await?.into_iter())
            .filter(|info| {
                info.block_type == DatabaseContent::CONTENT_TYPE && info.access.can_view()
            })
            .map(|info| info.id);
        // It may link its own rows to one another.
        let sources: BTreeSet<Uuid> = sources.chain([id]).collect();
        // All asked for before the first is waited for.
        let sources: Vec<_> = (sources.into_iter())
            .map(|source| (source, editor.content::<DatabaseContent>(source)))
            .collect();
        content.load().await?;
        let mut linking = Vec::new();
        for (source, held) in sources {
            // What one that does not read links to is not known.
            if held.load().await.is_ok() {
                let fields = held.visible(|held| held.root().fields());
                linking.extend(inverse_fields(id, &fields).map(|field| (source, field.clone())));
            }
        }
        let (fields, named) = content.visible(|held| {
            let held = held.root();
            (held.fields(), held.title)
        });
        let title = title_field(&fields, named);
        Ok(Self {
            name,
            fields,
            title,
            linking,
            content,
        })
    }

    /// Its own column called `name`.
    pub fn field(&self, name: &str) -> Option<&DatabaseField> {
        let mut fields = self.fields.iter();
        fields.find(|field| field.name.trim().eq_ignore_ascii_case(name.trim()))
    }

    /// Whether a column of its rows goes by `name`: `title` names the one that holds the title,
    /// whatever it is called.
    pub fn has_column(&self, name: &str) -> bool {
        let name = name.trim();
        self.field(name).is_some()
            || (name.eq_ignore_ascii_case("title") && self.title.is_some())
            || (self.linking.iter())
                .any(|(_, field)| inverse_name(field).eq_ignore_ascii_case(name))
    }

    /// Makes `edit`, as one change.
    pub fn change(&self, edit: Edit) -> Result<(), String> {
        if edit.0.is_empty() {
            return Ok(());
        }
        if !self.content.editable() {
            return Err(format!("this account may only view {}", self.name));
        }
        self.content.operate(edit);
        Ok(())
    }
}

/// What the column a relation makes in the database it links to goes by.
pub fn inverse_name(field: &DatabaseField) -> &str {
    field.relation_options.inverse.trim()
}
