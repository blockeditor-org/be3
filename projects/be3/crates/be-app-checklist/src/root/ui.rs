use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{ContentProjection, Editor, EditorExt, no_picture_while};
use be_type_checklist::{Checklist as ChecklistModel, ChecklistContent, ChecklistItem};
use beui::{Align, Direction};

type List = ContentProjection<ChecklistContent>;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum Filter {
    All,
    Open,
    Done,
}

impl Filter {
    fn keeps(self, done: bool) -> bool {
        match self {
            Self::All => true,
            Self::Open => !done,
            Self::Done => done,
        }
    }
}

/// How many tasks a checklist has, how many of them are done, and that in words, those of one with
/// none being `empty`.
struct Tally {
    total: Memo<usize>,
    done: Memo<usize>,
    summary: Memo<String>,
}

fn tally(checklist: List, empty: &'static str) -> Tally {
    let done = checklist.project(|checklist| checklist.root().done_count());
    let ids = checklist.ids(ObjectId::ROOT, ChecklistModel::ITEMS);
    let total = create_memo(move || ids.with(Vec::len));
    let summary = create_memo(move || match total.get() {
        0 => empty.to_owned(),
        total => format!("{} of {total} complete", done.get()),
    });
    Tally {
        total,
        done,
        summary,
    }
}

#[component]
fn Completion(total: Memo<usize>, done: Memo<usize>) -> NodeId {
    view! {
        <Progress
            value={move || match total.get() {
                0 => Some(0.0),
                total => Some(done.get() as f32 / total as f32),
            }}
            label="Checklist completion"
        />
    }
}

/// The checklist as a picture of it: its tasks, with nothing to add, filter or remove them by.
#[component]
pub fn ChecklistPreview(editor: Editor) -> NodeId {
    let checklist: List = editor.content_signal::<ChecklistContent>(editor.block_id());
    let ids = checklist.ids(ObjectId::ROOT, ChecklistModel::ITEMS);
    let Tally {
        total,
        done,
        summary,
    } = tally(checklist, "No tasks yet");
    no_picture_while(move || total.get() == 0);
    view! {
        <Page title="Checklist" description={summary}>
            <Completion total={total} done={done} />
            <List spacing=Space::Md>
                <ForEach value={ids}>|id: ObjectId|
                    <ChecklistRow checklist={checklist} id pictured=true />
                </ForEach>
            </List>
        </Page>
    }
}

#[component]
pub fn Checklist(editor: Editor) -> NodeId {
    let checklist: List = editor.content_signal::<ChecklistContent>(editor.block_id());
    let flags = checklist.project(|checklist| {
        checklist
            .root()
            .items
            .iter()
            .map(|item| (item.id, item.done))
            .collect::<Vec<_>>()
    });
    let Tally {
        total,
        done: done_count,
        summary,
    } = tally(checklist, "Add your first task below");

    let draft = create_signal(String::new());
    let filter = create_signal(Filter::All);
    let selected_filter = create_selector(move || filter.get());
    let visible = create_memo(move || {
        let filter = filter.get();
        flags.with(|flags| {
            flags
                .iter()
                .filter(|(_, done)| filter.keeps(*done))
                .map(|(id, _)| *id)
                .collect::<Vec<ObjectId>>()
        })
    });

    let rows = move |id: ObjectId| {
        view! {
            <ChecklistRow checklist={checklist} id />
        }
    };

    view! {
        <Page title="Checklist" description={summary}>
            <Completion total={total} done={done_count} />
            <ListItem sticky=true gap={Some(Space::Lg.px())}>
                <Frame fill=ColorRole::Background padding={Padding::vertical(Space::Md)}>
                    <List spacing=Space::Lg>
                        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                            <ListItem grow=1.0>
                                <TextInput
                                    value={draft}
                                    placeholder="What needs doing?"
                                    label="New checklist item"
                                    @test_id={"checklist.draft"}
                                    on_submit={move |value| {
                                        add_item(&checklist, draft, value);
                                    }}
                                />
                            </ListItem>
                            <Button
                                label="Add task"
                                role=ButtonRole::Primary
                                @test_id={"checklist.add"}
                                on_click={move || {
                                    add_item(&checklist, draft, draft.get());
                                }}
                            />
                        </List>
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=Space::Md
                            wrap=true
                        >
                            <ListItem grow=1.0>
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Sm
                                >
                                    <ToggleButton
                                        label="All"
                                        pressed={Binding::new(selected_filter.memo(|| Filter::All), move |_| filter.set(Filter::All))}
                                        @test_id={"checklist.filter.all"}
                                    />
                                    <ToggleButton
                                        label="Open"
                                        pressed={Binding::new(selected_filter.memo(|| Filter::Open), move |_| filter.set(Filter::Open))}
                                        @test_id={"checklist.filter.open"}
                                    />
                                    <ToggleButton
                                        label="Done"
                                        pressed={Binding::new(selected_filter.memo(|| Filter::Done), move |_| filter.set(Filter::Done))}
                                        @test_id={"checklist.filter.done"}
                                    />
                                </List>
                            </ListItem>
                            <Button
                                label="Clear completed"
                                disabled={move || done_count.get() == 0}
                                @test_id={"checklist.clear-done"}
                                on_click={move || {
                                    if let Ok(edit) = checklist.read(|content| content.root().clear_done()) {
                                        checklist.operate(edit);
                                    }
                                }}
                            />
                        </List>
                    </List>
                </Frame>
            </ListItem>
            <ListItem gap={Some(Space::Xs.px())}>
                <List spacing=Space::Md>
                    <ForEach
                        value={visible}
                        view={rows}
                        fallback={move || view! {
                            <Show value={move || total.get() > 0}>
                                <EmptyState title="No tasks match this view." />
                            </Show>
                        }}
                    />
                </List>
            </ListItem>
        </Page>
    }
}

fn add_item(checklist: &List, draft: Signal<String>, value: String) {
    let text = value.trim().to_owned();
    if text.is_empty() {
        return;
    }
    checklist.operate(ChecklistModel::add(text).1);
    draft.set(String::new());
}

#[component]
fn ChecklistRow(
    checklist: List,
    id: ObjectId,
    /// In a preview: with no way to remove it.
    #[prop(default = false)]
    pictured: bool,
) -> NodeId {
    let item = checklist.object::<ChecklistItem>(id);
    let label = create_memo(move || {
        item.with(|item| {
            item.as_ref()
                .map(|item| item.text.clone())
                .unwrap_or_default()
        })
    });
    let done = create_memo(move || item.with(|item| item.as_ref().is_some_and(|item| item.done)));
    view! {
        <Frame
            fill=ColorRole::Control
            radius=Radius::Row
            padding={Padding::symmetric(Space::Lg, Space::Md)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <ListItem grow=1.0>
                    <Checkbox
                        label={label}
                        checked={Binding::new(done, move |done| {
                            checklist.operate(ChecklistModel::set_done(id, done));
                        })}
                        @test_id={format!("checklist.item.{id}.done")}
                    />
                </ListItem>
                <Show value={move || !pictured}>
                    <Button
                        label="Remove"
                        @test_id={format!("checklist.item.{id}.remove")}
                        on_click={move || checklist.operate(ChecklistModel::remove(id))}
                    />
                </Show>
            </List>
        </Frame>
    }
}
