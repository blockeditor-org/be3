use std::cell::{Cell, RefCell};

use be_sdk_beui::beui::datetime::DateTime;
use be_sdk_beui::beui::dock::{DockEntry, DockId, DockOpensIn, DockTab, TabId};
use be_sdk_beui::beui::icons::ICON_ROTATE_CCW_CLOCK;
use be_sdk_beui::beui::{NodeId, reactive::*, styled::*};
use be_sdk_beui::{ChildTarget, Editor, LiveExt, answer};
use be_sdk_beui::{Revision, RevisionPreview, RevisionsPage};
use uuid::Uuid;

use be_sdk_shell::{TabItem, Workspace};
use beui::Direction;

/// Where the ids of the histories' tabs start: that of a document's is its tab's from there.
const HISTORIES: u64 = 1 << 39;

pub(crate) fn history_tab(of: TabId) -> TabId {
    TabId::new(HISTORIES + of.value())
}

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
    workspace: Workspace,
    editor: Editor,
    /// The tab of the document whose history is open, which it closes with.
    of: Signal<Option<TabId>>,
    target: Memo<Option<TabItem>>,
    /// The target's revisions as the host lists them, again whenever its head moves: `None`
    /// while there is no target. Asked after the last page taken of the same block, the host
    /// sends only what changed.
    listing: AsyncMemo<Listed>,
    /// The revisions of `shown`, one item each, kept while the next listing loads and while a
    /// later one fails for the same block: a page writes only the rows it changes.
    rows: KeyedStore<[u8; 32], Revision>,
    /// `rows`' keys in the order the host lists them.
    order: Memo<Vec<[u8; 32]>>,
    /// The block `rows` are of.
    shown: Signal<Option<Uuid>>,
    /// The commit of the revision previewed, which only its row and the one before it hear.
    previewed: Selector<Option<[u8; 32]>>,
    selected: Signal<Option<Selected>>,
    busy: Signal<bool>,
    /// Whether what it is busy with is a restore.
    restoring: Signal<bool>,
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
    pub(crate) fn new(workspace: Workspace) -> Self {
        let editor = workspace.editor();
        let of = create_signal(None::<TabId>);
        let target = create_memo(move || workspace.tab(of.get()?));
        // Listed only while the panel shows: every edit saved in the file adds a revision.
        let listed = create_memo(move || {
            let shown = workspace.layout().is_shown(&history_tab(of.get()?));
            target.get().filter(|_| shown)
        });
        // None until the host answers, so that what it lists is what the head names.
        let head = create_memo(move || {
            let block = listed.get()?.id;
            let history = editor.history(block).get()?;
            Some((block, history.head, history.versions_read))
        });
        let state = store(Requests::default());
        let listing = create_async_memo(move || {
            let asked = head.get().map(|(block, ..)| {
                let since = state
                    .value()
                    .taken
                    .get()
                    .filter(|(taken, _)| *taken == block)
                    .map(|(_, sequence)| sequence);
                (block, since, editor.revisions(block, since))
            });
            async move {
                let Some((block, since, asked)) = asked else {
                    return Ok(None);
                };
                Ok(Some((block, since, answer(asked).await?)))
            }
        });
        let rows = KeyedStore::new();
        let sorted = rows.sorted_by_key(|_, revision| listed_order(revision));
        let order = create_memo(move || {
            sorted.with(|sorted| sorted.iter().map(|item| item.key).collect::<Vec<_>>())
        });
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
                                rows.set(revision.commit, revision.clone());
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
                    Ok(None) | Err(Pending::Loading) => false,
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
            workspace,
            editor,
            of,
            target,
            listing,
            rows,
            order,
            shown,
            previewed,
            selected,
            busy: create_signal(false),
            restoring: create_signal(false),
            confirm: create_signal(false),
            wanted: create_signal(None),
            state,
        };
        // Of another document, or of none any more.
        create_effect_on(
            move || target.get(),
            move |target, was| {
                if was.is_some_and(|was| was != target) {
                    history.current();
                    if target.is_none() {
                        clear(rows, shown, state);
                    }
                }
            },
        );
        // A revision asked for before its block was listed is shown once it is.
        create_effect(move || {
            let Some((block, commit)) = history.wanted.get() else {
                return;
            };
            // The rows of a listing before may lack it.
            let listed = head.get().is_some_and(|(listed, ..)| listed == block)
                && !listing.pending()
                && shown.get() == Some(block);
            let found = listed.then(|| {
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

    /// The tabs whose history is open: one, while it is.
    pub(crate) fn open_of(self) -> Option<TabId> {
        self.of.get().filter(|_| self.target.get().is_some())
    }

    /// Opens the history of the document in `tab` beside it, in place of another's.
    pub(crate) fn open(self, tab: TabId) {
        if self.of.get_untracked() == Some(tab) {
            self.workspace.layout().open_from(&history_tab(tab), &tab);
        }
        self.of.set(Some(tab));
    }

    fn close(self) {
        self.of.set(None);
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
        let asked = self.editor.preview_revision(block, revision.commit);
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
                    .report_failure(format!("The revision could not be shown. {error}")),
            }
        });
    }

    pub(crate) fn current(self) {
        let state = self.state.value();
        state.generation.set(state.generation.get() + 1);
        self.busy.set(false);
        self.restoring.set(false);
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
        self.restoring.set(true);
        self.confirm.set(false);
        let generation = self.state.value().generation.get();
        let asked = self
            .editor
            .restore_revision(selected.block, selected.commit);
        self.editor.then(asked, move |result| {
            if !self.state.is_alive() || generation != self.state.value().generation.get() {
                return;
            }
            self.busy.set(false);
            self.restoring.set(false);
            match result {
                Ok(()) => {
                    self.current();
                    self.listing.refresh();
                }
                Err(error) => self
                    .editor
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

/// About how tall a revision's row is, which the list estimates the rows it has not built by.
const REVISION_ROW: Size = Size::Custom(40.0);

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
pub(crate) fn HistoryTab(history: RevisionHistory, of: TabId) -> DockEntry {
    view! {
        <DockTab
            id={history_tab(of)}
            title="History"
            icon=ICON_ROTATE_CCW_CLOCK
            opens_in={DockOpensIn::Beside(DockId::of(&of))}
            on_close={move || history.close()}
        >
            <RevisionHistoryPanel history of />
        </DockTab>
    }
}

#[component]
fn RevisionHistoryPanel(history: RevisionHistory, of: TabId) -> NodeId {
    let workspace = history.workspace;
    let none_listed = create_memo(move || history.order.with(Vec::is_empty));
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
    let about = create_memo(move || match history.target.get() {
        Some(item) => workspace.label(item.id, item.block_type).name,
        None => String::new(),
    });
    let working = create_memo(move || {
        match history.restoring.get() {
            true => "Restoring. What you type now is kept in the version “Before restoring”.",
            false => "Working…",
        }
        .to_owned()
    });
    let revision_row = use_tap_room(REVISION_ROW);
    // The listing has its own boundary, so the workspace never waits for it: before the first
    // listing arrives it says so here.
    let fallback = move |pending: Pending| match pending {
        Pending::Loading => view! {
            <LoadingState label="Loading revisions" />
        },
        Pending::Failed(error) => view! {
            <ListingFailed history error />
        },
    };
    view! {
        <Page title="Revision history" description={about} @test_id={"workspace.revisions"}>
            <Section>
                <Loading fallback>||
                    <Show value={move || history.listing.pending() && elsewhere.get()}>
                        <LoadingState label="Loading revisions" />
                    </Show>
                    <Show value={history.busy}>
                        <Text style=TextStyle::CAPTION>{working}</Text>
                    </Show>
                    <Show
                        value={move || {
                            !history.listing.pending()
                                && error.with(Option::is_none)
                                && none_listed.get()
                        }}
                    >
                        <EmptyState title="No saved revisions yet." />
                    </Show>
                    <Show value={error}>|error: ReadSignal<String>|
                        <ListingFailed history error />
                    </Show>
                    <VirtualList
                        value={history.order}
                        item_size={move || revision_row.get().px()}
                    >|key: ReadSignal<[u8; 32]>| {
                        let row = create_memo(move || {
                            let commit = key.get();
                            history.rows.try_get(&commit).map(|row| row.get())
                        });
                        // Its name, or else when it was saved, over the rest.
                        let words = create_memo(move || row.with(|row| {
                            let Some(entry) = row else {
                                return Default::default();
                            };
                            let state = if history.previewed.is_selected(&Some(entry.commit)) {
                                Some("Preview")
                            } else {
                                entry.current.then_some("Current")
                            };
                            let state = state.map(str::to_owned);
                            let time = revision_time(entry.time);
                            let mut words = (entry.name.iter().cloned()).chain([time]).chain(state);
                            (words.next().unwrap_or_default(), words.collect::<Vec<_>>().join(" · "))
                        }));
                        view! {
                            <ActionRow
                                label={move || words.with(|(label, _)| label.clone())}
                                detail={move || words.with(|(_, detail)| detail.clone())}
                                disabled={stale}
                                @test_id={move || format!("workspace.revision.{}", revision_key(&key.get()))}
                                on_click={move || {
                                    if let Some(revision) = row.get_untracked() {
                                        history.choose(revision);
                                        if workspace.phone().get_untracked() {
                                            // Not back to it, which would close the history
                                            // and with it the preview.
                                            workspace.layout().show(&of);
                                        }
                                    }
                                }}
                            />
                        }
                    }</VirtualList>
                </Loading>
            </Section>
        </Page>
    }
}

/// Why the history could not be listed, with a way to ask again.
#[component]
fn ListingFailed(history: RevisionHistory, error: Prop<String>) -> NodeId {
    view! {
        <List spacing=Space::Md>
            <Text style=TextStyle::CAPTION>{error}</Text>
            <Button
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
    let current = Callback::new(move |()| history.current());
    steps_back(
        create_memo(move || visible.get() && !history.busy.get()),
        current,
    );
    view! {
        <List spacing=Space::None>
            <Show value={visible}>
                <Frame padding=Space::Lg>
                    <List spacing=Space::Md>
                        <Text style=TextStyle::CAPTION>{label}</Text>
                        <List direction=Direction::Horizontal spacing=Space::Md wrap=true>
                            <Button
                                label="Back to current"
                                disabled={history.busy}
                                @test_id={"workspace.revision.current"}
                                on_click={current}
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
                                    role=ButtonRole::Primary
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
                                        role=ButtonRole::Primary
                                        label="Restore"
                                        @test_id={"workspace.revision.confirm"}
                                        on_click={move || history.restore()}
                                    />
                                    <Button
                                        label="Cancel"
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
