//! What `be` does with a counter (projects/be3/guides/adding_an_app.md, "Commands"): an example of an
//! app's commands, which be-tool-cli's tests run. `be` links nothing of it.

use be_sdk::Editor;
use be_sdk::command::{Arguments, text};
use be_type_example_counter::{Counter, CounterContent};
use uuid::Uuid;

pub async fn run(editor: Editor, arguments: Vec<String>) -> Result<(), String> {
    let mut arguments = Arguments::new(arguments);
    let verb = arguments.next();
    match verb.as_deref() {
        None => {
            let counter = editor.content::<CounterContent>(editor.block_id());
            counter.load().await?;
            println!("{}", counter.visible(|counter| counter.root().value()));
            Ok(())
        }
        Some("add") => {
            let by = arguments.next().unwrap_or_else(|| "1".to_owned());
            arguments.finish()?;
            let counter = editor.content::<CounterContent>(editor.block_id());
            counter.load().await?;
            if by == "-" {
                println!("{}", counter.visible(|counter| counter.root().value()));
            }
            let by = text(by)?;
            let by = (by.trim().parse()).map_err(|_| format!("{} is no number", by.trim()))?;
            counter.operate(Counter::add(by));
            Ok(())
        }
        Some("text") => {
            let block = arguments.next().and_then(|id| Uuid::parse_str(&id).ok());
            let block = block.ok_or("text needs the whole id of a text block")?;
            be_command_text::run_on(editor, block, arguments).await
        }
        Some("say") => {
            while let Some(argument) = arguments.next() {
                println!("{}", text(argument)?);
            }
            Ok(())
        }
        Some("exit") => {
            let code = arguments.next().and_then(|code| code.parse().ok());
            std::process::exit(code.ok_or("exit needs a code")?)
        }
        Some("panic") => panic!("it was told to"),
        Some(other) => Err(format!(
            "a counter takes add, text, say, exit and panic, not {other}"
        )),
    }
}
