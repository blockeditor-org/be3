use std::collections::HashMap;

use be_sdk::Editor;
use be_type_database::database::DatabaseValue;
use be_type_database::database_schema::{
    ChoiceIcon, DatabaseEnumOption, DatabaseField, DatabaseFieldType,
};
use uuid::Uuid;

use crate::find;
use crate::table::{Table, inverse_name};

/// What `fields` prints: each column of `table` and what it holds.
pub async fn lines(editor: Editor, table: &Table) -> Result<Vec<String>, String> {
    let linked = (table.fields.iter()).filter_map(|field| field.relation_options.database);
    let linked = linked.chain(table.linking.iter().map(|(source, _)| *source));
    let mut names = HashMap::new();
    for id in linked {
        let info = find::block(editor, id).await;
        let name = info.map_or_else(
            |_| id.to_string(),
            |info| format!("{} ({})", find::label(&info), find::short(id)),
        );
        names.insert(id, name);
    }
    let own = (table.fields.iter()).map(|field| {
        let holds = holds(field, table.title, &names);
        format!("{}\t{holds}", field.name)
    });
    let linking = table.linking.iter().map(|(source, field)| {
        format!(
            "{}\trows of {} whose {} links here",
            inverse_name(field),
            names[source],
            field.name
        )
    });
    Ok(own.chain(linking).collect())
}

fn holds(field: &DatabaseField, title: Option<Uuid>, names: &HashMap<Uuid, String>) -> String {
    match field.field_type {
        DatabaseFieldType::String if Some(field.id) == title => "text, the title".to_owned(),
        DatabaseFieldType::String => "text".to_owned(),
        DatabaseFieldType::Number => "number".to_owned(),
        DatabaseFieldType::Boolean => "boolean".to_owned(),
        DatabaseFieldType::Color => "color".to_owned(),
        DatabaseFieldType::Date => "date".to_owned(),
        DatabaseFieldType::LocalDateTime => "datetime".to_owned(),
        DatabaseFieldType::Block => "block".to_owned(),
        DatabaseFieldType::Enum => {
            let options = (field.enum_options.iter()).map(|option| choice(field, option));
            format!("one of {}", options.collect::<Vec<_>>().join(", "))
        }
        DatabaseFieldType::Relation => {
            let options = &field.relation_options;
            let target = (options.database).map_or("no database yet", |id| names[&id].as_str());
            let many = match options.multiple {
                true => "rows",
                false => "a row",
            };
            match inverse_name(field) {
                "" => format!("{many} of {target}"),
                inverse => format!("{many} of {target}, shown there as {inverse}"),
            }
        }
    }
}

fn choice(field: &DatabaseField, option: &DatabaseEnumOption) -> String {
    let mut traits = vec![option.color.name().to_owned()];
    if option.icon != ChoiceIcon::None {
        traits.push(format!("icon {}", option.icon.name()));
    }
    if option.closed {
        traits.push("closed".to_owned());
    }
    if field.default_value() == Some(&DatabaseValue::Enum(option.id)) {
        traits.push("default".to_owned());
    }
    format!("{} ({})", option.name, traits.join(", "))
}
