use std::cell::{Cell, RefCell};

use be_sdk_beui::beui::datetime::DateTime;
use be_sdk_beui::beui::{NodeId, dock::TabId, reactive::*, styled::*};
use be_sdk_beui::{ChildTarget, Editor, Pushed, answer};
use be_sdk_beui::{Revision, RevisionPreview, RevisionsPage};
use uuid::Uuid;

use be_sdk_shell::{TabItem, Workspace};
use beui::Direction;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Selected {
    block: Uuid,
    commit: [u8; 32],
    preview: Uuid,
    time: i64,
}

/// A page of revisions as the host sent it, with the block it is of and the `since` it was
/// asked with.
type Listed = Option<(Uuid, Option<u64>, RevisionsPage)>;

/// The order the host lists revisions in: newest first, then the current one, then by commit.
fn listed_order(
    revision: &Revision,
) -> (std::cmp::Reverse<i64>, bool, std::cmp::Reverse<[u8; 32]>) {
    (
        std::cmp::Reverse(revision.time),
        !revision.current,
        std::cmp::Reverse(revision.commit),
    )
}

#[derive(Clone, Copy)]
pub(crate) struct RevisionHistory {
    editor: Editor,
    target: Signal<Option<TabItem>>,
    /// The target's revisions as the host lists them, again whenever its head moves: `None`
    /// while there is no target. Asked after the last page taken of the same block, the host
    /// sends only what changed.
    listing: AsyncMemo<Listed>,
    /// The revisions of `shown`, one item each, kept while the next listing loads and while a
    /// later one fails for the same block: a page writes only the rows it changes.
    rows: KeyedStore<[u8; 32], Revision>,
    /// `rows`' keys in the order the host lists them.
    order: ReadSignal<Vec<[u8; 32]>>,
    /// The block `rows` are of.
    shown: Signal<Option<Uuid>>,
    /// The commit of the revision previewed, which only its row and the one before it hear.
    previewed: Selector<Option<[u8; 32]>>,
    selected: Signal<Option<Selected>>,
    busy: Signal<bool>,
    confirm: Signal<bool>,
    wanted: Signal<Option<(Uuid, [u8; 32])>>,
    state: Stored<Requests>,
}

#[derive(Default)]
struct Requests {
    generation: Cell<u64>,
    /// The block and sequence of the last page `rows` took, which the next listing of the
    /// block is asked after. The host keeps one page per block for the instance, so two
    /// panels of one block in one instance are each sent whole pages.
    taken: Cell<Option<(Uuid, u64)>>,
    /// The preview of the selected revision, closed when dropped.
    preview: RefCell<Option<RevisionPreview>>,
}

impl RevisionHistory {
    pub(crate) fn new(editor: Editor) -> Self {
        let target = create_signal(None::<TabItem>);
        create_effect(move || {
            if let Some(item) = target.get() {
                editor.host().watch_history([item.id]);
            }
        });
        let changed = editor.pushed(Pushed::Histories);
        let host = editor.host();
        let head = create_memo(move || {
            changed.track();
            target
                .get()
                .map(|item| (item.id, host.history(item.id).head))
        });
        let host = editor.host();
        let state = store(Requests::default());
        let listing = create_async_memo(move || {
            let asked = head.get().map(|(block, _)| {
                let since = state
                    .value()
                    .taken
                    .get()
                    .filter(|(taken, _)| *taken == block)
                    .map(|(_, sequence)| sequence);
                (block, since, host.list_revisions(block, since))
            });
            async move {
                let Some((block, since, asked)) = asked else {
                    return Ok(None);
                };
                Ok(Some((block, since, answer(asked).await?)))
            }
        });
        let rows = KeyedStore::new();
        let order = rows.sorted_by_key(listed_order);
        let shown = create_signal(None::<Uuid>);
        let selected = create_signal(None::<Selected>);
        let previewed = create_selector(move || selected.get().map(|selected| selected.commit));
        // Each page that arrives writes what it changed into the rows.
        create_effect(move || {
            let behind = listing.with(|listed| {
                untrack(|| match listed {
                    Ok(Some((block, since, page))) => {
                        let taken = &state.value().taken;
                        if page.whole {
                            rows.reconcile(
                                page.revisions
                                    .iter()
                                    .map(|revision| (revision.commit, revision)),
                            );
                        } else if since.is_some()
                            && taken.get() == since.map(|since| (*block, since))
                        {
                            for commit in &page.removed {
                                rows.remove(commit);
                            }
                            for revision in &page.revisions {
                                rows.set(revision.commit, *revision);
                            }
                        } else {
                            // Not after what the rows hold: list it whole.
                            taken.set(None);
                            return true;
                        }
                        taken.set(Some((*block, page.sequence)));
                        shown.set(Some(*block));
                        false
                    }
                    Ok(None) => {
                        clear(rows, shown, state);
                        false
                    }
                    Err(Pending::Loading) => false,
                    Err(Pending::Failed(_)) => {
                        let target = target.with(|target| target.as_ref().map(|item| item.id));
                        if shown.get() != target {
                            clear(rows, shown, state);
                        }
                        false
                    }
                })
            });
            if behind {
                untrack(|| listing.refresh());
            }
        });
        let history = Self {
            editor,
            target,
            listing,
            rows,
            order,
            shown,
            previewed,
            selected,
            busy: create_signal(false),
            confirm: create_signal(false),
            wanted: create_signal(None),
            state,
        };
        // A revision asked for before its block was listed is shown once it is.
        create_effect(move || {
            let Some((block, commit)) = history.wanted.get() else {
                return;
            };
            let found = (shown.get() == Some(block)).then(|| {
                order.track();
                rows.try_get(&commit).map(|row| row.get_untracked())
            });
            if let Some(found) = found {
                untrack(|| {
                    history.wanted.set(None);
                    if let Some(revision) = found {
                        history.choose(revision);
                    }
                });
            }
        });
        history
    }

    pub(crate) fn target(self) -> Option<TabItem> {
        self.target.get_untracked()
    }

    pub(crate) fn follow(self, target: Option<TabItem>) {
        if self.target.get_untracked() == target {
            return;
        }
        self.current();
        self.target.set(target);
    }

    /// Previews `commit` of `block` once the history lists it.
    pub(crate) fn show_at(self, block: Uuid, commit: [u8; 32]) {
        self.wanted.set(Some((block, commit)));
    }

    fn choose(self, revision: Revision) {
        let Some(item) = self.target.get_untracked() else {
            return;
        };
        self.current();
        let state = self.state.value();
        state.generation.set(state.generation.get() + 1);
        self.busy.set(true);
        let generation = state.generation.get();
        let block = item.id;
        let asked = self.editor.host().preview_revision(block, revision.commit);
        self.editor.then(asked, move |result| {
            if !self.state.is_alive() || generation != self.state.value().generation.get() {
                return;
            }
            self.busy.set(false);
            match result {
                Ok(preview) => {
                    self.selected.set(Some(Selected {
                        block,
                        commit: revision.commit,
                        preview: preview.block,
                        time: revision.time,
                    }));
                    self.state.value().preview.replace(Some(preview));
                }
                Err(error) => self
                    .editor
                    .host()
                    .report_failure(format!("The revision could not be shown. {error}")),
            }
        });
    }

    pub(crate) fn current(self) {
        let state = self.state.value();
        state.generation.set(state.generation.get() + 1);
        self.busy.set(false);
        if self.selected.get_untracked().is_some() {
            self.selected.set(None);
        }
        state.preview.take();
        self.confirm.set(false);
    }

    fn restore(self) {
        let Some(selected) = self.selected.get_untracked() else {
            return;
        };
        self.busy.set(true);
        self.confirm.set(false);
        let generation = self.state.value().generation.get();
        let asked = self
            .editor
            .host()
            .restore_revision(selected.block, selected.commit);
        self.editor.then(asked, move |result| {
            if !self.state.is_alive() || generation != self.state.value().generation.get() {
                return;
            }
            self.busy.set(false);
            match result {
                Ok(()) => {
                    self.current();
                    self.listing.refresh();
                }
                Err(error) => self
                    .editor
                    .host()
                    .report_failure(format!("The revision could not be restored. {error}")),
            }
        });
    }

    pub(crate) fn preview_for(self, item: Option<TabItem>) -> Option<ChildTarget> {
        let item = item?;
        let selected = self.selected.get()?;
        (selected.block == item.id)
            .then(|| ChildTarget::new(selected.preview, item.block_type).edited_with(item.editor))
    }
}

/// About how tall a revision's row is with the space below it, which the list estimates the
/// rows it has not built by.
const REVISION_ROW: f32 = 40.0;

/// Empties `rows`: no block's revisions are shown.
fn clear(
    rows: KeyedStore<[u8; 32], Revision>,
    shown: Signal<Option<Uuid>>,
    state: Stored<Requests>,
) {
    rows.reconcile_owned(std::iter::empty());
    state.value().taken.set(None);
    shown.set(None);
}

fn revision_time(time: i64) -> String {
    let seconds = time.div_euclid(1000);
    format!(
        "{}:{:02} UTC",
        DateTime::from_unix(seconds).iso(),
        seconds.rem_euclid(60)
    )
}

fn revision_key(commit: &[u8; 32]) -> String {
    commit.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[component]
pub(crate) fn RevisionHistoryPanel(workspace: Workspace, history: RevisionHistory) -> NodeId {
    let none_listed = create_memo(move || history.order.with(Vec::is_empty));
    let no_file = create_memo(move || history.target.get().is_none());
    // Whether the revisions shown are of another block than the target, or none.
    let elsewhere =
        create_memo(move || history.shown.get() != history.target.get().map(|item| item.id));
    let stale = create_memo(move || history.busy.get() || elsewhere.get());
    // A failure shows until the history lists again.
    let error = create_memo(move || {
        if history.listing.pending() {
            return None;
        }
        history.listing.with(|listing| match listing {
            Err(Pending::Failed(error)) => Some(error.clone()),
            _ => None,
        })
    });
    let name = create_memo(move || {
        history
            .target
            .get()
            .map(|item| workspace.label(item.id, item.block_type).name)
            .unwrap_or_default()
    });
    // The listing has its own boundary, so the workspace never waits for it: before the first
    // listing arrives it says so here.
    let fallback = move |pending: Pending| match pending {
        Pending::Loading => view! {
            <Text style=TextStyle::CAPTION>"Loading revisions…"</Text>
        },
        Pending::Failed(error) => view! {
            <ListingFailed history error />
        },
    };
    view! {
        <Scroll @test_id={"workspace.revisions"}>
            <Frame padding=Space::Lg>
                <List spacing=Space::Md>
                    <Text style=TextStyle::HEADING>"Revision history"</Text>
                    <Show
                        value={no_file}
                        fallback={move || view! {
                            <Text>{name}</Text>
                        }}
                    >
                        <Text style=TextStyle::CAPTION>
                            "Open a file to see its revision history."
                        </Text>
                    </Show>
                    <Loading fallback>||
                        <Show value={move || history.listing.pending() && elsewhere.get()}>
                            <Text style=TextStyle::CAPTION>"Loading revisions…"</Text>
                        </Show>
                        <Show value={history.busy}>
                            <Text style=TextStyle::CAPTION>"Working…"</Text>
                        </Show>
                        <Show
                            value={move || {
                                !no_file.get()
                                    && !history.listing.pending()
                                    && error.with(Option::is_none)
                                    && none_listed.get()
                            }}
                        >
                            <Text style=TextStyle::CAPTION>"No saved revisions yet."</Text>
                        </Show>
                        <Show value={error}>|error: ReadSignal<String>|
                            <ListingFailed history error />
                        </Show>
                        <VirtualList
                            value={history.order}
                            item_size=REVISION_ROW
                        >|key: ReadSignal<[u8; 32]>| {
                            let row = create_memo(move || {
                                let commit = key.get();
                                history.rows.try_get(&commit).map(|row| row.get())
                            });
                            let label = create_memo(move || row.with(|row| row.map(|entry| {
                                let date = revision_time(entry.time);
                                format!("{date}{}", if history.previewed.is_selected(&Some(entry.commit)) { " · Preview" } else if entry.current { " · Current" } else { "" })
                            }).unwrap_or_default()));
                            view! {
                                <Frame padding={Padding::ZERO.bottom(Space::Md)}>
                                    <Button
                                        label
                                        variant=ButtonVariant::Secondary
                                        disabled={stale}
                                        @test_id={move || format!("workspace.revision.{}", revision_key(&key.get()))}
                                        on_click={move || {
                                            if let Some(revision) = row.get_untracked() {
                                                history.choose(revision);
                                                if workspace.phone().get_untracked() && let Some(item) = history.target.get_untracked()
                                                    && let Some(tab) = workspace.tab_showing(item.id) {
                                                    workspace.layout().show(&tab);
                                                }
                                            }
                                        }}
                                    />
                                </Frame>
                            }
                        }</VirtualList>
                    </Loading>
                </List>
            </Frame>
        </Scroll>
    }
}

/// Why the history could not be listed, with a way to ask again.
#[component]
fn ListingFailed(history: RevisionHistory, error: Prop<String>) -> NodeId {
    view! {
        <List spacing=Space::Md>
            <Text style=TextStyle::CAPTION>{error}</Text>
            <Button
                variant=ButtonVariant::Secondary
                label="Retry"
                @test_id={"workspace.revisions.retry"}
                on_click={move || history.listing.refresh()}
            />
        </List>
    }
}

#[component]
pub(crate) fn RevisionPreviewBar(
    history: RevisionHistory,
    tab: TabId,
    workspace: Workspace,
) -> NodeId {
    let visible = create_memo(move || history.preview_for(workspace.tab(tab)).is_some());
    let label = create_memo(move || {
        history
            .selected
            .get()
            .map(|selected| format!("Revision from {} · Read only", revision_time(selected.time)))
            .unwrap_or_default()
    });
    view! {
        <List spacing=Space::None>
            <Show value={visible}>
                <Frame padding=Space::Lg>
                    <List spacing=Space::Md>
                        <Text style=TextStyle::CAPTION>{label}</Text>
                        <List direction=Direction::Horizontal spacing=Space::Md>
                            <Button
                                label="Back to current"
                                variant=ButtonVariant::Secondary
                                disabled={history.busy}
                                @test_id={"workspace.revision.current"}
                                on_click={move || history.current()}
                            />
                            <Show
                                value={move || {
                                    history
                                        .target
                                        .get()
                                        .is_some_and(|item| workspace.can_edit(item.id))
                                }}
                            >
                                <Button
                                    variant=ButtonVariant::Primary
                                    label="Restore this revision"
                                    disabled={history.busy}
                                    @test_id={"workspace.revision.restore"}
                                    on_click={move || history.confirm.set(true)}
                                />
                            </Show>
                        </List>
                        <Show value={history.confirm}>
                            <List spacing=Space::Md>
                                <Text style=TextStyle::CAPTION>
                                    "Restore this file as a new revision? Current edits will be saved. Contained and linked files will stay unchanged."
                                </Text>
                                <List direction=Direction::Horizontal spacing=Space::Md>
                                    <Button
                                        variant=ButtonVariant::Primary
                                        label="Restore"
                                        @test_id={"workspace.revision.confirm"}
                                        on_click={move || history.restore()}
                                    />
                                    <Button
                                        label="Cancel"
                                        variant=ButtonVariant::Secondary
                                        @test_id={"workspace.revision.cancel"}
                                        on_click={move || history.confirm.set(false)}
                                    />
                                </List>
                            </List>
                        </Show>
                    </List>
                </Frame>
            </Show>
        </List>
    }
}
