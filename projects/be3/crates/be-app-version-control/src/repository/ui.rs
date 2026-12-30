use be_block_repository::{Repository, RepositoryContent};
use be_sdk_beui::be_block_content::Root as _;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    BlockFilter, BlockLink, ChildTarget, Editor, EditorExt, LiveExt, VersionCommand,
    VersionHistory, VersionSteps, short_id,
};
use beui::Overflow;
use beui::{Align, Direction};

use crate::NAME_LEAST;

#[component]
pub fn RepositoryView(editor: Editor) -> NodeId {
    let content = editor.content_signal::<RepositoryContent>(editor.block_id());
    let upstream = content.project(|content| content.root().upstream);
    let status = hold(editor.version_status().signal());
    let editable = editor.editable().signal();
    let branches = create_memo(move || {
        status.with(|status| {
            status
                .branches
                .iter()
                .map(|branch| {
                    let head = branch.head.map(|head| short_id(&head));
                    (branch.name.clone(), head.unwrap_or_default())
                })
                .collect::<Vec<_>>()
        })
    });
    let log = create_memo(move || status.with(|status| status.log.clone()));
    let operations = create_memo(move || status.with(|status| status.operations.clone()));
    let unversioned = create_memo(move || branches.with(Vec::is_empty));
    let blocked = create_memo(move || !editable.get() || status.with(|status| status.busy));
    let note = create_memo(move || {
        status.with(|status| match (status.busy, &status.error) {
            (true, _) => "Working…".to_owned(),
            (false, Some(error)) => error.clone(),
            (false, None) => String::new(),
        })
    });
    let has_upstream = create_memo(move || upstream.get().is_some());
    let pull_blocked = create_memo(move || blocked.get() || !has_upstream.get());

    let adopt = NodeRef::new();
    let choose = move || {
        editor.pick_block(
            BlockFilter {
                name: "Choose what to version".into(),
                ..BlockFilter::default()
            },
            adopt,
            move |picked| {
                editor.version(VersionCommand::Adopt {
                    block_id: picked.block_id,
                });
            },
        );
    };
    let rows = move |(name, head): (String, String)| {
        view! {
            <BranchRow editor blocked name head />
        }
    };

    view! {
        <Page title="Repository">
            <Show value={move || !note.with(String::is_empty)}>
                <Text style=TextStyle::CAPTION @test_id={"repository.note"}>{note}</Text>
            </Show>
            <Show
                value={unversioned}
                fallback={move || view! {
                    <Section title="Branches">
                        <ForEach value={branches} view={rows} />
                    </Section>
                }}
            >
                <EmptyState
                    title="Nothing is versioned here yet"
                    message="Choose a block, and everything inside it is saved as the first change. From then on its edits gather into changes you describe and save, and any step can be undone."
                    action={view! {
                        <Button
                            @node_ref={&adopt}
                            label="Choose what to version"
                            role=ButtonRole::Primary
                            disabled={blocked}
                            @test_id={"repository.adopt"}
                            on_click={choose}
                        />
                    }}
                />
            </Show>
            <Section title="Original">
                <Show
                    value={has_upstream}
                    fallback={|| view! {
                        <Text style=TextStyle::CAPTION>
                            "A copy of a repository follows the one it was made from: it can bring in its changes and send its own back."
                        </Text>
                    }}
                >
                    <BlockLink
                        editor={editor}
                        block={move || {
                            upstream
                                .get()
                                .map(|upstream| ChildTarget::new(upstream.into(), Repository::CONTENT_TYPE))
                        }}
                        @test_id={"repository.upstream"}
                    />
                </Show>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=Space::Md
                    wrap=true
                >
                    <Button
                        label="Copy this history"
                        disabled={blocked}
                        @test_id={"repository.fork"}
                        on_click={move || editor.version(VersionCommand::Fork)}
                    />
                    <Button
                        label="Bring in"
                        disabled={pull_blocked}
                        @test_id={"repository.pull"}
                        on_click={move || editor.version(VersionCommand::PullUpstream)}
                    />
                    <Button
                        label="Send back"
                        disabled={pull_blocked}
                        @test_id={"repository.push"}
                        on_click={move || editor.version(VersionCommand::PushUpstream)}
                    />
                </List>
            </Section>
            <Section title="Saved changes">
                <VersionHistory log={log} />
            </Section>
            <Section title="What was done">
                <VersionSteps editor={editor} operations={operations} blocked={blocked} />
            </Section>
        </Page>
    }
}

#[component]
fn BranchRow(editor: Editor, blocked: Memo<bool>, name: String, head: String) -> NodeId {
    let branch = name.clone();
    let branch_test_id = format!("repository.branch.{name}");
    let checkout_test_id = format!("repository.checkout.{name}");
    view! {
        <List
            direction=Direction::Horizontal
            align=Align::Center
            spacing=Space::Md
            wrap=true
            @test_id=branch_test_id
        >
            <ListItem grow=1.0 min=NAME_LEAST>
                <Text overflow=Overflow::Ellipsis>{name}</Text>
            </ListItem>
            <SelectableText>
                <Text style=TextStyle::CAPTION>{head}</Text>
            </SelectableText>
            <Button
                label="Open a copy to edit"
                disabled={blocked}
                @test_id=checkout_test_id
                on_click={move || editor.version(VersionCommand::NewCheckout { branch: branch.clone() })}
            />
        </List>
    }
}
