//! What `be` does with a text block (projects/be3/guides/adding_an_app.md, "Commands"). Its help is
//! the text app's manifest's.

use be_sdk::Editor;
use be_sdk::command::{Arguments, text};
use be_type_text::{TextBlock, TextContent};
use uuid::Uuid;

pub async fn run(editor: Editor, arguments: Vec<String>) -> Result<(), String> {
    run_on(editor, editor.block_id(), Arguments::new(arguments)).await
}

/// Runs the command `arguments` name on the text block `block`, which another app's commands may
/// name: a row's page is one.
pub async fn run_on(editor: Editor, block: Uuid, mut arguments: Arguments) -> Result<(), String> {
    let verb = arguments.next();
    let content = editor.content::<TextContent>(block);
    match verb.as_deref().unwrap_or("cat") {
        "cat" => {
            arguments.finish()?;
            content.load().await?;
            let text = content.visible(TextBlock::text);
            if !text.is_empty() {
                println!("{text}");
            }
            return Ok(());
        }
        verb @ ("write" | "append") => {
            let given = (arguments.next()).ok_or_else(|| format!("{verb} needs the text"))?;
            arguments.finish()?;
            let given = text(given)?;
            content.load().await?;
            if !content.editable() {
                return Err("this account may only view it".to_owned());
            }
            // Its own writer among those the text keeps, as every editing of it is.
            let client = Uuid::new_v4().as_u64_pair().0;
            let edit = content.visible(|held| {
                let now = TextBlock::body(held)
                    .ok_or("it holds no text to change")?
                    .items();
                Ok::<_, String>(match verb {
                    "write" => TextBlock::rewrite(held, client, given.as_bytes()),
                    _ => {
                        let given = match now.last() {
                            None | Some(b'\n') => given,
                            Some(_) => format!("\n{given}"),
                        };
                        TextBlock::insert(held, client, now.len(), given.as_bytes())
                    }
                })
            })?;
            if let Some(edit) = edit {
                content.operate(edit);
            }
        }
        other => {
            return Err(format!(
                "a text block takes cat, write and append, not {other}"
            ));
        }
    }
    Ok(())
}
