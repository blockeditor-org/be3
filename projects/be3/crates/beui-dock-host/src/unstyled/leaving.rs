//! What a pane shows as another of its tabs, or of the groups in it, takes its place: nothing slides
//! there, so what was shown stays over the new one while that opens, but no longer than a moment, from
//! which on its app says itself what it waits for.

use super::patience::waited;
use super::*;

/// What `leaf` still shows over what it holds now: the first left of those shown since it last showed
/// one whole.
fn leaving(dock: State, leaf: LeafId) -> Memo<Option<Entry>> {
    let state = dock.state;
    let shown = create_memo(move || {
        state.with(|state| {
            let entry = state.active_entry(leaf)?;
            Some(state.joined_entry(entry))
        })
    });
    let left = create_signal(None::<Entry>);
    let own = dock.shows_through(dock.floats(leaf));
    let grouped = dock.shows_through(false);
    let stays = create_memo(move || {
        let left = left.get()?;
        // One closed or taken elsewhere has nothing to stay for. The first link followed in a tab
        // puts it in a group with what it opened, where it still is.
        let (held, active) = state.with(|state| {
            let entries = state.entries(leaf).into_iter();
            let mut held = entries.flat_map(|entry| [vec![entry], state.documents(entry)].concat());
            let away = state.fullscreen().map(Entry::Tab) == Some(left);
            let held = held.find(|held| !away && state.joined_entry(*held) == left);
            (held, state.active_entry(leaf))
        });
        let held = held?;
        let seen = active.map_or_else(Vec::new, |active| dock.entry_shows(active));
        // Behind one on no plate the one that opens would show. A group's panes are no window's own.
        let through = match held {
            Entry::Tab(_) => own,
            Entry::Group(_) => grouped,
        };
        let shows = dock.entry_shows(held);
        let mut shows = shows.into_iter();
        let ends = shows.any(|tab| seen.contains(&tab) || dock.is_bare(through, Some(tab)));
        (!ends).then_some(held)
    });
    let opens = create_memo(move || {
        let active = state.with(|state| state.active_entry(leaf));
        active.is_some_and(|active| dock.entry_opens(active))
    });
    let waiting = create_memo(move || left.get().filter(|_| stays.get().is_some()));
    let waits = waited(waiting, move || !opens.get(), None);
    create_effect_on(
        move || shown.get(),
        move |&shown, before| {
            let before = before
                .copied()
                .flatten()
                .filter(|before| Some(*before) != shown);
            if before.is_some() && opens.get_untracked() && stays.get_untracked().is_none() {
                left.set(before);
            }
        },
    );
    create_effect(move || {
        if left.with(Option::is_some) && !waits.get() {
            left.set(None);
        }
    });
    create_memo(move || stays.get().filter(|_| waits.get()))
}

/// Something `DockPage` shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    /// The tab the pane shows, or nothing.
    Tab,
    /// The tab it showed.
    Left(TabId),
    /// What the pane would show once what is carried is dropped where it is.
    After(Option<Entry>),
    /// A group, whether it shows that or did: its strips stay as they were scrolled.
    Group(GroupId),
}

/// What a pane shows under its strip: its tab or its group, beneath what it showed before while that
/// stays (`leaving`). Neither is pressed or has the keyboard meanwhile: the one is only seen, the other
/// not yet.
#[component]
pub(super) fn DockPage(dock: State, leaf: LeafId) -> NodeId {
    let state = dock.state;
    let left = leaving(dock, leaf);
    let pages = create_memo(move || {
        let after = dock.left_after(leaf).map(Page::After);
        // The page carried shows where it would land. Any other stays built under what is shown over it,
        // as the places are among its bars.
        if dock.carries_page_of(leaf) {
            let own = || Page::After(state.with(|state| state.active_entry(leaf)));
            return vec![after.unwrap_or_else(own)];
        }
        let shown = match state.with(|state| state.active_entry(leaf).and_then(Entry::group)) {
            Some(group) => Page::Group(group),
            None => Page::Tab,
        };
        let left = left.get().map(|left| match left {
            Entry::Tab(tab) => Page::Left(tab),
            Entry::Group(group) => Page::Group(group),
        });
        let pages = std::iter::once(shown).chain(left).chain(after);
        pages.collect::<Vec<_>>()
    });
    let inert = create_memo(move || left.with(Option::is_some));
    let covered = dock.provide_covered(Some(leaf), inert);
    let node = NodeRef::new();
    dock.measure_pages(leaf, node);
    let view = view! {
        <Layers @node_ref=&node>
            <ForEach value={pages}>|page: Page| {
                let stays = create_memo(move || {
                    let after = matches!(page, Page::After(_));
                    !after && pages.with(|pages| pages.first() != Some(&page))
                });
                let body = match page {
                    Page::Tab | Page::Left(_) => {
                        let shown = create_memo(move || match page {
                            Page::Left(tab) => Some(tab),
                            _ => state.with(|state| state.active_tab(leaf)),
                        });
                        view! {
                            <DockTabBody dock leaf shown />
                        }
                    }
                    Page::After(entry) => view! {
                        <Layers>
                            <DockPlate
                                dock
                                see_through={create_memo(|| false)}
                                shape={dock.plate_shape(leaf)}
                            >
                                <Frame />
                            </DockPlate>
                            <fluid::DockPageAfter dock leaf entry />
                        </Layers>
                    },
                    Page::Group(group) => view! {
                        <DockTreeView dock tree={Tree::Group(group)} />
                    },
                };
                view! {
                    <Layers>
                        <Frame inert>{body}</Frame>
                        <Show value={stays}>
                            <Lingering dock page />
                        </Show>
                    </Layers>
                }
            }</ForEach>
        </Layers>
    };
    dock.keep_keyboard_from(
        covered,
        move || {
            let active = state.with(|state| state.active_entry(leaf));
            active.map_or_else(Vec::new, |active| dock.entry_shows(active))
        },
        move || {
            left.get()
                .map_or_else(Vec::new, |left| dock.entry_shows(left))
        },
    );
    view
}

/// Counts what `page` shows among what is seen, and takes the presses on it.
#[component]
fn Lingering(dock: State, page: Page) -> NodeId {
    let tabs = match page {
        Page::Tab | Page::After(_) => Vec::new(),
        Page::Left(tab) => vec![tab],
        Page::Group(group) => untrack(|| dock.entry_shows(Entry::Group(group))),
    };
    dock.linger(tabs);
    view! {
        <Unpressable />
    }
}

impl State {
    /// Notes how large `node`, the page of `leaf`, is as a carry of the dock's own is lifted, for each
    /// tab of the pane.
    fn measure_pages(&self, leaf: LeafId, node: NodeRef) {
        let dock = *self;
        let carrying = create_memo(move || dock.carried().is_some());
        create_effect_on_change(
            move || carrying.get(),
            move |&carrying, _| {
                let size = node.try_get().filter(|_| carrying);
                let size = size.and_then(|node| measure(node).get_untracked());
                let Some(size) = size.map(|measured| measured.size()) else {
                    return;
                };
                let entries = dock.state.with_untracked(|state| state.entries(leaf));
                dock.page_sizes
                    .update(|sizes| sizes.extend(entries.into_iter().map(|entry| (entry, size))));
            },
        );
    }

    /// Whether something `entry` shows is yet to be built or to open.
    fn entry_opens(&self, entry: Entry) -> bool {
        self.entry_shows(entry)
            .into_iter()
            .any(|tab| self.unopened(tab))
    }

    /// Whether all that `entry` shows is built; tracked.
    pub(super) fn is_built(&self, entry: Entry) -> bool {
        let shows = self.entry_shows(entry);
        self.panels
            .with(|panels| shows.iter().all(|tab| panels.contains_key(tab)))
    }

    /// The tabs seen where `entry` is: itself, or the one each pane of the group shows.
    fn entry_shows(&self, entry: Entry) -> Vec<TabId> {
        match entry {
            Entry::Tab(tab) => vec![tab],
            Entry::Group(group) => {
                let shown: Vec<Entry> = self.state.with(|state| {
                    let leaves = state.tree_leaves(Tree::Group(group));
                    leaves
                        .into_iter()
                        .filter_map(|leaf| state.active_entry(leaf))
                        .collect()
                });
                shown
                    .into_iter()
                    .flat_map(|entry| self.entry_shows(entry))
                    .collect()
            }
        }
    }
}
