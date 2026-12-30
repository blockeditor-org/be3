use be_sdk::{VersionCommand, VersionCommit, VersionOperation, short_id};
use beui::NodeId;
use beui::icons::ICON_UNDO_2;
use beui::reactive::*;
use beui::styled::*;

use crate::Editor;
use beui::{Align, Direction};

#[component]
pub fn VersionHistory(log: Memo<Vec<VersionCommit>>) -> NodeId {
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
        <List spacing=Space::Sm>
            <ForEach
                value={rows}
                fallback={|| view! {
                    <EmptyState title="No changes have been saved yet." />
                }}
            >|(id, change, message, conflicted): ([u8; 32], uuid::Uuid, String, bool)| {
                let commit_test_id = format!("version.commit.{}", short_id(&id));
                let message = match message.is_empty() {
                    true => "(no description)".to_owned(),
                    false => message,
                };
                view! {
                    <List
                        direction=Direction::Horizontal
                        spacing=Space::Md
                        @test_id={commit_test_id}
                    >
                        <SelectableText>
                            <Text style=TextStyle::CAPTION>{short_id(change.as_bytes())}</Text>
                        </SelectableText>
                        <ListItem shrink=1.0>
                            <Text>{message}</Text>
                        </ListItem>
                        {conflicted.then(|| view! {
                            <Text style=TextStyle::CAPTION>"still has clashing edits"</Text>
                        })}
                    </List>
                }
            }</ForEach>
        </List>
    }
}

#[component]
pub fn VersionSteps(
    editor: Editor,
    operations: Memo<Vec<VersionOperation>>,
    blocked: Memo<bool>,
) -> NodeId {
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
        <List spacing=Space::Sm>
            <ForEach
                value={rows}
                fallback={|| view! {
                    <EmptyState title="Nothing has been done yet." />
                }}
            >|(id, description, undone): (uuid::Uuid, String, bool)| {
                let short = short_id(id.as_bytes());
                let (step_test_id, undo_test_id) =
                    (format!("version.step.{short}"), format!("version.undo.{short}"));
                view! {
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=Space::Md
                        @test_id=step_test_id
                    >
                        <ListItem grow=1.0>
                            <Text>{description}</Text>
                        </ListItem>
                        {undone.then(|| view! {
                            <Text style=TextStyle::CAPTION>"Undone"</Text>
                        })}
                        <Toolbar>||
                            <Button
                                label="Undo"
                                glyph=ICON_UNDO_2
                                disabled={move || blocked.get() || undone}
                                @test_id=undo_test_id
                                on_click={move || editor.version(VersionCommand::Undo { operation: id })}
                            />
                        </Toolbar>
                    </List>
                }
            }</ForEach>
        </List>
    }
}
