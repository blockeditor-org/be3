use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

use crate::{Editor, LiveExt, StoredFile};

const SPACING: Space = Space::Md;

/// "Replace …" for a file type's editor: a button that picks a file, imports it with `import`
/// and replaces the block's content with it (`Editor::replace_content`), and the reason an
/// import failed. It is disabled while a file is read and for a reader. `on_replaced` runs
/// once the content is replaced (the PDF goes back to its first page).
#[component]
pub fn ContentFileReplace<C>(
    editor: Editor,
    label: String,
    id_prefix: String,
    filter: FileFilter,
    import: Func<StoredFile, Result<C, String>>,
    on_replaced: Option<Callback<()>>,
) -> NodeId
where
    C: be_block_content::BlockContent + 'static,
{
    let busy = create_signal(false);
    let failure = create_signal(None::<String>);
    let choose = move || {
        failure.set(None);
        busy.set(true);
        editor.then(editor.pick_file(filter.clone()), move |picked| {
            if !busy.is_alive() {
                return;
            }
            busy.set(false);
            let Some(imported) = picked
                .and_then(|file| file.map(|file| import.call(file)).transpose())
                .transpose()
            else {
                return;
            };
            match imported {
                Ok(replacement) => {
                    editor.replace_content(editor.block_id(), &replacement);
                    if let Some(replaced) = on_replaced {
                        replaced.call(());
                    }
                }
                Err(error) => failure.set(Some(error)),
            }
        });
    };
    let replace_id = format!("{id_prefix}.replace");
    let error_id = format!("{id_prefix}.replace-error");
    view! {
        <List spacing=SPACING>
            <Button
                label
                disabled={move || !editor.editable().get() || busy.get()}
                @test_id={replace_id}
                on_click={choose}
            />
            <Show value={failure}>|reason: ReadSignal<String>|
                <Text style=TextStyle::CAPTION color=TextColor::Danger @test_id={error_id.clone()}>
                    {reason}
                </Text>
            </Show>
        </List>
    }
}
