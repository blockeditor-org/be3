//! What `be` does with a database or a view of one (projects/be3/guides/adding_an_app.md,
//! "Commands"). Its help is the database app's manifest's.

mod add_column;
mod fields;
mod find;
mod option;
mod table;

use be_sdk::Editor;
use be_sdk::command::Arguments;

use crate::table::Table;

pub async fn run(editor: Editor, arguments: Vec<String>) -> Result<(), String> {
    let mut arguments = Arguments::new(arguments);
    let opened = find::block(editor, editor.block_id()).await?;
    let database = find::database_of(editor, &opened).await?;
    let table = match arguments.next().as_deref() {
        Some("fields") => {
            arguments.finish()?;
            Table::load(editor, database).await?
        }
        Some("option") => option::change(editor, database, arguments).await?,
        Some("add-column") => add_column::add(editor, database, arguments).await?,
        other => {
            return Err(format!(
                "a database takes fields, option and add-column, and what `be help` says be does, \
                 not {}",
                other.unwrap_or("nothing")
            ));
        }
    };
    println!("{}", fields::lines(editor, &table).await?.join("\n"));
    Ok(())
}
