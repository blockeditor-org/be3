use be_block_repository::{Checkout, CheckoutContent, ConflictKind, Repository};
use be_sdk_beui::be_block_content::Root as _;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{
    ICON_ARROW_DOWN_TO_LINE, ICON_CHECK, ICON_GIT_BRANCH, ICON_GIT_MERGE,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    BlockRow, ChildTarget, ConflictSide, Editor, EditorExt, LiveExt, VersionBranch,
    VersionChangeKind, VersionCommand, VersionHistory, VersionSteps, short_id,
};
use beui::{Align, Direction};
use uuid::Uuid;

/// The least of a sentence that stands beside its buttons: with less, they go below it.
const SENTENCE_LEAST: f32 = 160.0;

type ChangeRow = (Uuid, Uuid, Option<String>, &'static str);

/// A branch, and whether it is the one shown.
type BranchRow = (VersionBranch, bool);

type ConflictRow = (
    Uuid,
    Uuid,
    &'static str,
    Option<Uuid>,
    Option<Uuid>,
    Option<Uuid>,
);

fn change_label(kind: VersionChangeKind) -> &'static str {
    match kind {
        VersionChangeKind::Added => "Added",
        VersionChangeKind::Removed => "Removed",
        VersionChangeKind::Modified => "Changed",
        VersionChangeKind::Moved => "Moved or renamed",
    }
}

fn conflict_label(kind: ConflictKind) -> &'static str {
    match kind {
        ConflictKind::Content => "Changed here and in the incoming changes",
        ConflictKind::Placement => "Moved to different places",
        ConflictKind::Name => "Given different names",
        ConflictKind::EditedAndRemoved => "Changed on one side and removed on the other",
        ConflictKind::Metadata => "Its details were changed both ways",
    }
}

#[component]
pub fn CheckoutView(editor: Editor) -> NodeId {
    let content = editor.content_signal::<CheckoutContent>(editor.block_id());
    let state = content.project(|content| content.root());
    let status = hold(editor.version_status().signal());
    let editable = editor.editable().signal();
    let summary = create_memo(move || {
        let branch = state.with(|state| state.branch.clone());
        status.with(|status| match &status.working {
            Some(working) => format!(
                "Editing on {branch}, in change {}",
                short_id(working.change.as_bytes())
            ),
            None => format!("Editing on {branch}"),
        })
    });
    let repository = move || {
        state.with(|state| {
            state
                .repository
                .map(|repository| ChildTarget::new(repository.into(), Repository::CONTENT_TYPE))
        })
    };
    let blocked = create_memo(move || !editable.get() || status.with(|status| status.busy));
    let note = create_memo(move || {
        status.with(|status| match (status.busy, &status.error) {
            (_, Some(error)) => error.clone(),
            (true, None) => "Working…".to_owned(),
            // A move another device began, or one that was cut off.
            (false, None) if state.with(Checkout::unwritten) => {
                format!(
                    "Still moving to {}…",
                    state.with(|state| state.branch.clone())
                )
            }
            (false, None) => String::new(),
        })
    });
    let behind = create_memo(move || status.with(|status| status.behind));
    let changes = create_memo(move || {
        status.with(|status| {
            status
                .changes
                .iter()
                .map(|change| -> ChangeRow {
                    (
                        change.block_id,
                        change.block_type,
                        change.name.clone(),
                        change_label(change.kind),
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    let unchanged = create_memo(move || changes.with(Vec::is_empty));
    let conflicts = create_memo(move || {
        state.with(|state| {
            state
                .conflicts
                .iter()
                .map(|conflict| -> ConflictRow {
                    (
                        conflict.block,
                        conflict.content_type,
                        conflict_label(conflict.kind),
                        conflict.base.map(Uuid::from),
                        conflict.ours.map(Uuid::from),
                        conflict.theirs.map(Uuid::from),
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    let combining = create_memo(move || {
        status.with(|status| {
            status
                .working
                .as_ref()
                .is_some_and(|working| working.parents.len() > 1)
        })
    });
    let branches = create_memo(move || {
        let current = state.with(|state| state.branch.clone());
        status.with(|status| {
            status
                .branches
                .iter()
                .map(|branch| (branch.clone(), branch.name == current))
                .collect::<Vec<_>>()
        })
    });
    let log = create_memo(move || status.with(|status| status.log.clone()));
    let operations = create_memo(move || status.with(|status| status.operations.clone()));

    let description = create_signal(String::new());
    let save_blocked = create_memo(move || {
        blocked.get()
            || (unchanged.get() && !combining.get())
            || description.with(|description| description.trim().is_empty())
    });
    let branch_name = create_signal(String::new());
    let branch_blocked =
        create_memo(move || blocked.get() || branch_name.with(|name| name.trim().is_empty()));

    let change_rows = move |row: ChangeRow| {
        view! {
            <ChangeLine editor row />
        }
    };
    let conflict_rows = move |row: ConflictRow| {
        let blocked = blocked;
        view! {
            <ConflictLine editor blocked row />
        }
    };
    let branch_rows = move |row: ReadSignal<BranchRow>| {
        let blocked = blocked;
        view! {
            <BranchLine editor blocked row />
        }
    };

    view! {
        <Page title="Checkout" description={summary}>
            <List spacing=Space::Md>
                <Section grouped=true>
                    <GroupedRow>
                        <BlockRow
                            editor={editor}
                            block={repository}
                            @test_id={"checkout.repository"}
                        />
                    </GroupedRow>
                </Section>
                <Show value={move || !note.with(String::is_empty)}>
                    <Text style=TextStyle::CAPTION @test_id={"checkout.note"}>{note}</Text>
                </Show>
            </List>
            <Show value={behind}>
                <Card>
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=Space::Md
                        wrap=true
                    >
                        <ListItem grow=1.0 min=SENTENCE_LEAST>
                            <Text>"Someone saved newer changes on this branch."</Text>
                        </ListItem>
                        <Button
                            label="Bring them in"
                            glyph=ICON_ARROW_DOWN_TO_LINE
                            role=ButtonRole::Primary
                            disabled={blocked}
                            @test_id={"checkout.update"}
                            on_click={move || editor.version(VersionCommand::Update)}
                        />
                    </List>
                </Card>
            </Show>
            <Show value={move || !conflicts.with(Vec::is_empty)}>
                <Section
                    title="Clashing edits"
                    description="These blocks were changed in two ways at once. Choose a version for each, or edit it and keep it as it is. You can keep working and save changes before you decide."
                >
                    <ForEach value={conflicts} view={conflict_rows} />
                </Section>
            </Show>
            <Section
                title="Current change"
                description="Your edits are kept here as you make them. Describe them and save to start a new change on top."
            >
                <Show value={unchanged}>
                    <Show
                        value={combining}
                        fallback={|| view! {
                            <Text style=TextStyle::CAPTION>
                                "Nothing has changed since the last saved change."
                            </Text>
                        }}
                    >
                        <Text style=TextStyle::CAPTION>
                            "This change combines another branch into this one."
                        </Text>
                    </Show>
                </Show>
                <Show value={move || !unchanged.get()}>
                    <Section grouped=true>
                        <ForEach value={changes} view={change_rows} />
                    </Section>
                </Show>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <TextInput
                            value={description}
                            placeholder="What does this change do?"
                            label="Description"
                            @test_id={"checkout.description"}
                        />
                    </ListItem>
                    <Button
                        label="Save change"
                        glyph=ICON_CHECK
                        role=ButtonRole::Primary
                        disabled={save_blocked}
                        @test_id={"checkout.save"}
                        on_click={move || {
                            let text = description.get().trim().to_owned();
                            editor.version(VersionCommand::Finish { description: text });
                            description.set(String::new());
                        }}
                    />
                </List>
            </Section>
            <Section
                title="Branches"
                description="Edits you have not saved stay on their branch when you move to another. Making a new branch takes them along."
            >
                <Section grouped=true>
                    <ForEach
                        value={branches}
                        key={|(branch, _): &BranchRow| branch.name.clone()}
                        view={branch_rows}
                    />
                </Section>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <TextInput
                            value={branch_name}
                            placeholder="New branch"
                            label="New branch name"
                            @test_id={"checkout.branch-name"}
                        />
                    </ListItem>
                    <Button
                        label="Make branch"
                        glyph=ICON_GIT_BRANCH
                        disabled={branch_blocked}
                        @test_id={"checkout.make-branch"}
                        on_click={move || {
                            let name = branch_name.get().trim().to_owned();
                            editor.version(VersionCommand::CreateBranch { name });
                            branch_name.set(String::new());
                        }}
                    />
                </List>
            </Section>
            <Section grouped=true title="Saved changes">
                <VersionHistory log={log} />
            </Section>
            <Section
                grouped=true
                title="What was done"
                description="Every step is kept here, so any of them can be undone."
            >
                <VersionSteps editor={editor} operations={operations} blocked={blocked} />
            </Section>
        </Page>
    }
}

#[component]
fn ChangeLine(editor: Editor, row: ChangeRow) -> NodeId {
    let (block, block_type, name, label) = row;
    let removed = label == change_label(VersionChangeKind::Removed);
    let name = name.unwrap_or_else(|| "Untitled".to_owned());
    let target = Some(ChildTarget::new(block, block_type));
    let change_test_id = format!("checkout.change.{block}");
    match removed {
        true => view! {
            <SettingsRow label={name} description={label} @test_id=change_test_id />
        },
        false => view! {
            <GroupedRow @test_id=change_test_id>
                <BlockRow editor={editor} block={target} detail={label} />
            </GroupedRow>
        },
    }
}

#[component]
fn ConflictLine(editor: Editor, blocked: Memo<bool>, row: ConflictRow) -> NodeId {
    let (block, block_type, label, base, ours, theirs) = row;
    let side = |side: Option<Uuid>| side.map(|side| ChildTarget::new(side, block_type));
    let choose = move |take: ConflictSide| {
        move || {
            editor.version(VersionCommand::Resolve {
                block_id: block,
                take,
            });
        }
    };
    // A block only moved or renamed has no versions to compare.
    let compared = base.is_some() || ours.is_some() || theirs.is_some();
    let sides = [
        ("Before", "Use before", "base", base, ConflictSide::Base),
        ("Yours", "Use yours", "ours", ours, ConflictSide::Ours),
        (
            "Incoming",
            "Use incoming",
            "theirs",
            theirs,
            ConflictSide::Theirs,
        ),
    ]
    .map(|(called, label, named, held, take)| {
        let controls = move || {
            view! {
                <Button
                    label={label}
                    disabled={blocked}
                    @test_id={format!("checkout.{named}.{block}")}
                    on_click={choose(take)}
                />
            }
        };
        match compared {
            true => view! {
                <GroupedRow>
                    <RowWithControls controls={controls}>
                        <BlockRow
                            editor={editor}
                            block={side(held)}
                            detail={called}
                            fallback="none"
                        />
                    </RowWithControls>
                </GroupedRow>
            },
            false => view! {
                <SettingsRow label={called}>{controls()}</SettingsRow>
            },
        }
    });
    let keep = move || {
        view! {
            <Button
                label="Keep as it is"
                disabled={blocked}
                @test_id={format!("checkout.keep.{block}")}
                on_click={choose(ConflictSide::Merged)}
            />
        }
    };
    let working = side(Some(block));
    view! {
        <Section grouped=true @test_id={format!("checkout.conflict.{block}")}>
            <GroupedRow>
                <RowWithControls controls={keep}>
                    <BlockRow editor={editor} block={working} detail={label} />
                </RowWithControls>
            </GroupedRow>
            {Children::from_iter(sides)}
        </Section>
    }
}

#[component]
fn BranchLine(editor: Editor, blocked: Memo<bool>, row: ReadSignal<BranchRow>) -> NodeId {
    let name = row.with_untracked(|(branch, _)| branch.name.clone());
    let current = create_memo(move || row.with(|(_, current)| *current));
    let mergeable = create_memo(move || row.with(|(of, current)| of.head.is_some() && !current));
    let unsaved = create_memo(move || row.with(|(branch, _)| branch.unsaved));
    let left = create_memo(move || match unsaved.get() {
        0 => String::new(),
        1 => "1 changed file not saved as a version".to_owned(),
        count => format!("{count} changed files not saved as a version"),
    });
    let (switched, merged, thrown) = (name.clone(), name.clone(), name.clone());
    let gone = create_memo(move || row.with(|(of, current)| of.head.is_none() && !current));
    let discard = move || {
        editor.version(VersionCommand::Discard {
            branch: thrown.clone(),
        });
    };
    let discard_test_id = format!("checkout.discard.{name}");
    let merge = move || {
        editor.version(VersionCommand::Merge {
            branch: merged.clone(),
        });
    };
    let branch_test_id = format!("checkout.branch.{name}");
    let switch_test_id = format!("checkout.switch.{name}");
    let merge_test_id = format!("checkout.merge.{name}");
    view! {
        <SettingsRow label={name} description={left} @test_id=branch_test_id>||
            <Toolbar label="Branch" wrap=true>||
                <Show value={gone}>
                    <Button
                        label="Discard"
                        disabled={blocked}
                        @test_id={discard_test_id.clone()}
                        on_click={discard.clone()}
                    />
                </Show>
                <Show value={mergeable}>
                    <Button
                        label="Combine into this"
                        glyph=ICON_GIT_MERGE
                        disabled={blocked}
                        @test_id={merge_test_id.clone()}
                        on_click={merge.clone()}
                    />
                </Show>
                <Button
                    label={move || match current.get() {
                        true => "You are here".to_owned(),
                        false => "Move here".to_owned(),
                    }}
                    disabled={move || blocked.get() || current.get()}
                    @test_id=switch_test_id
                    on_click={move || editor.version(VersionCommand::Switch { branch: switched.clone() })}
                />
            </Toolbar>
        </SettingsRow>
    }
}
