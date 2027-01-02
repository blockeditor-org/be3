use be_sdk::Editor;
use be_sdk::be_block_content::Edit;
use be_sdk::command::Arguments;
use be_type_database::database::DatabaseValue;
use be_type_database::database_schema::{
    ChoiceColor, ChoiceIcon, DatabaseField, DatabaseFieldType, EnumOption, FieldDefault,
    SchemaField,
};
use uuid::Uuid;

use crate::table::Table;

/// `option FIELD OPTION [SETTING=VALUE]... [--new]`: answers the database as it is then.
pub async fn change(
    editor: Editor,
    database: Uuid,
    mut arguments: Arguments,
) -> Result<Table, String> {
    let adding = arguments.flag("--new");
    let (Some(field), Some(option)) = (arguments.next(), arguments.next()) else {
        return Err("usage: be DATABASE option FIELD OPTION [SETTING=VALUE]...".to_owned());
    };
    let option = option.trim();
    let table = Table::load(editor, database).await?;
    let field = (table.field(&field))
        .filter(|field| field.field_type == DatabaseFieldType::Enum)
        .ok_or_else(|| format!("{} has no choice column called {field}", table.name))?;
    if option.is_empty() {
        return Err(format!("name an option of {}", field.name));
    }
    let mut edit = Edit::default();
    let id = match (named(field, option), adding) {
        (Ok(id), false) => id,
        (Err(error), false) => return Err(format!("{error}; add it with --new")),
        (Ok(_), true) => return Err(format!("{} already has {option}", field.name)),
        (Err(_), true) => {
            let (id, add) = SchemaField::add_option(field.id, option);
            edit.0.extend(add.0);
            id
        }
    };
    while let Some(setting) = arguments.next() {
        edit.0.extend(set(field, id, &setting)?.0);
    }
    table.change(edit)?;
    if adding {
        println!("added {option} to {}", field.name);
    }
    Table::load(editor, database).await
}

/// The option of `field` called `name`.
fn named(field: &DatabaseField, name: &str) -> Result<Uuid, String> {
    let name = name.trim();
    let mut options = field.enum_options.iter();
    (options.find(|option| option.name.eq_ignore_ascii_case(name)))
        .map(|option| option.id)
        .ok_or_else(|| {
            let options = field.enum_options.iter().map(|option| option.name.clone());
            let options = options.collect::<Vec<_>>().join(", ");
            format!("{name} is not one of {}: {options}", field.name)
        })
}

/// What `setting`, such as `color=blue`, changes of the option `id` of `field`.
fn set(field: &DatabaseField, id: Uuid, setting: &str) -> Result<Edit, String> {
    let (setting, value) =
        (setting.split_once('=')).ok_or_else(|| format!("{setting} is not SETTING=VALUE"))?;
    let (setting, value) = (setting.trim(), value.trim());
    let yes = || match value.to_ascii_lowercase().as_str() {
        "yes" | "true" | "on" | "1" => Ok(true),
        "no" | "false" | "off" | "0" => Ok(false),
        _ => Err(format!("{setting} is yes or no, not {value}")),
    };
    let nothing = Edit::default();
    Ok(match setting.to_ascii_lowercase().as_str() {
        "color" | "colour" => {
            let color = ChoiceColor::named(value).ok_or_else(|| {
                let all = ChoiceColor::ALL.each_ref().map(ChoiceColor::name);
                format!("{value} is not a colour; use {}", all.join(", "))
            })?;
            EnumOption::set_color(id, color)
        }
        "icon" => {
            let icon = ChoiceIcon::named(value).ok_or_else(|| {
                let all = ChoiceIcon::ALL.each_ref().map(ChoiceIcon::name);
                format!("{value} is not an icon; use {}", all.join(", "))
            })?;
            EnumOption::set_icon(id, icon)
        }
        "closed" => EnumOption::set_closed(id, yes()?),
        "default" => {
            let this = DatabaseValue::Enum(id);
            match yes()? {
                true => SchemaField::set_default(field.id, Some(this)),
                false if field.default == Some(FieldDefault::Value(this)) => {
                    SchemaField::set_default(field.id, None)
                }
                false => nothing,
            }
        }
        "name" if value.is_empty() => return Err("an option needs a name".to_owned()),
        "name" => {
            if named(field, value).is_ok_and(|other| other != id) {
                return Err(format!("{} already has {value}", field.name));
            }
            EnumOption::rename(id, value)
        }
        "after" => match named(field, value)? {
            after if after == id => nothing,
            after => SchemaField::move_option(field.id, id, Some(after)),
        },
        "first" => match yes()? {
            true => SchemaField::move_option(field.id, id, None),
            false => nothing,
        },
        other => {
            return Err(format!(
                "an option takes color, icon, closed, default, name, after and first, not {other}"
            ));
        }
    })
}
