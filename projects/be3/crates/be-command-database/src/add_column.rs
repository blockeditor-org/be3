use be_sdk::Editor;
use be_sdk::command::Arguments;
use be_type_database::database::Database;
use be_type_database::database_schema::{DatabaseFieldType, HoldsFields, SchemaField};
use uuid::Uuid;

use crate::find;
use crate::table::Table;

/// `add-column NAME TYPE [--options A,B] [--links DATABASE] [--multiple] [--inverse NAME]`:
/// answers the database as it is then.
pub async fn add(
    editor: Editor,
    database: Uuid,
    mut arguments: Arguments,
) -> Result<Table, String> {
    let options = arguments.value("--options")?.unwrap_or_default();
    let links = arguments.value("--links")?;
    let inverse = arguments.value("--inverse")?.unwrap_or_default();
    let multiple = arguments.flag("--multiple");
    let (Some(name), Some(kind)) = (arguments.next(), arguments.next()) else {
        return Err("usage: be DATABASE add-column NAME TYPE".to_owned());
    };
    arguments.finish()?;
    let name = name.trim();
    if name.is_empty() {
        return Err("a column needs a name".to_owned());
    }
    let field_type = match kind.trim().to_ascii_lowercase().as_str() {
        "text" | "string" => DatabaseFieldType::String,
        "number" => DatabaseFieldType::Number,
        "enum" | "select" | "option" | "status" => DatabaseFieldType::Enum,
        "bool" | "boolean" | "checkbox" => DatabaseFieldType::Boolean,
        "date" => DatabaseFieldType::Date,
        "datetime" => DatabaseFieldType::LocalDateTime,
        "color" | "colour" => DatabaseFieldType::Color,
        "block" => DatabaseFieldType::Block,
        "relation" | "link" | "links" => DatabaseFieldType::Relation,
        other => {
            return Err(format!(
                "{other} is not a column type; use text, number, enum, boolean, date, datetime, \
                 color, block or relation"
            ));
        }
    };
    let table = Table::load(editor, database).await?;
    if table.has_column(name) {
        return Err(format!("{} already has a column called {name}", table.name));
    }
    let (id, mut edit) = Database::add_field(name, field_type);
    let options = options.split(',').map(str::trim);
    for option in options.filter(|option| !option.is_empty()) {
        edit.0.extend(SchemaField::add_option(id, option).1.0);
    }
    if field_type == DatabaseFieldType::Relation {
        let links = links.ok_or("a relation column needs --links DATABASE")?;
        let target = find::database(editor, &links).await?;
        edit.0.extend(SchemaField::set_links_to(id, Some(target)).0);
        edit.0.extend(SchemaField::set_multiple(id, multiple).0);
        edit.0
            .extend(SchemaField::set_inverse(id, inverse.trim()).0);
    }
    table.change(edit)?;
    Table::load(editor, database).await
}
