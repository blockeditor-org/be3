use be_sdk::{VersionCommand, VersionCommit, VersionOperation, short_id};
use beui::icons::ICON_UNDO_2;
use beui::reactive::*;
use beui::styled::*;

use crate::Editor;

/// The changes of `log`, as the rows of a grouped `Section`.
#[component]
pub fn VersionHistory(log: Memo<Vec<VersionCommit>>) -> DynamicSegment<ListItem> {
    let rows = create_memo(move || {
        log.with(|log| {
            log.iter()
                .map(|commit| {
                    (
                        commit.id,
                        commit.change,
                        commit.message.clone(),
                        commit.conflicted,
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    view! {
        <ForEach
            value={rows}
            fallback={|| view! {
                <EmptyState title="No changes have been saved yet." />
            }}
        >|(id, change, message, conflicted): ([u8; 32], uuid::Uuid, String, bool)| {
            let message = match message.is_empty() {
                true => "(no description)".to_owned(),
                false => message,
            };
            let description = match conflicted {
                true => "still has clashing edits",
                false => "",
            };
            view! {
                <SettingsRow
                    label={message}
                    description={description}
                    compact=true
                    @test_id={format!("version.commit.{}", short_id(&id))}
                >||
                    <SelectableText>
                        <Text style=TextStyle::CAPTION>{short_id(change.as_bytes())}</Text>
                    </SelectableText>
                </SettingsRow>
            }
        }</ForEach>
    }
}

/// What was done, each step with the button that undoes it, as the rows of a grouped `Section`.
#[component]
pub fn VersionSteps(
    editor: Editor,
    operations: Memo<Vec<VersionOperation>>,
    blocked: Memo<bool>,
) -> DynamicSegment<ListItem> {
    let rows = create_memo(move || {
        operations.with(|operations| {
            operations
                .iter()
                .map(|operation| {
                    (
                        operation.id,
                        operation.description.clone(),
                        operation.undone,
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    view! {
        <ForEach
            value={rows}
            fallback={|| view! {
                <EmptyState title="Nothing has been done yet." />
            }}
        >|(id, description, undone): (uuid::Uuid, String, bool)| {
            let short = short_id(id.as_bytes());
            let undo_test_id = format!("version.undo.{short}");
            view! {
                <SettingsRow
                    label={description}
                    compact=true
                    @test_id={format!("version.step.{short}")}
                >||
                    {undone.then(|| view! {
                        <Text style=TextStyle::CAPTION>"Undone"</Text>
                    })}
                    <Button
                        label="Undo"
                        glyph=ICON_UNDO_2
                        disabled={move || blocked.get() || undone}
                        @test_id=undo_test_id
                        on_click={move || editor.version(VersionCommand::Undo { operation: id })}
                    />
                </SettingsRow>
            }
        }</ForEach>
    }
}
