//! What a pane shows as another of its tabs, or of the groups in it, takes its place: nothing slides
//! there, so what was shown stays over the new one while that opens, but no longer than a moment, from
//! which on its app says itself what it waits for.

use super::keyboard::provide_covered;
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
        let back = dock.entry_shows(held).iter().any(|tab| seen.contains(tab));
        (!back).then_some(held)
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
            // What is behind one that is see-through is the one that opens.
            let before = before.filter(|before| {
                let shows = untrack(|| dock.entry_shows(*before));
                !shows
                    .iter()
                    .any(|tab| untrack(|| dock.is_see_through(*tab)))
            });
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
        let shown = match state.with(|state| state.active_entry(leaf).and_then(Entry::group)) {
            Some(group) => Page::Group(group),
            None => Page::Tab,
        };
        let left = left.get().map(|left| match left {
            Entry::Tab(tab) => Page::Left(tab),
            Entry::Group(group) => Page::Group(group),
        });
        std::iter::once(shown).chain(left).collect::<Vec<_>>()
    });
    let inert = create_memo(move || left.with(Option::is_some));
    let covered = provide_covered(inert);
    let view = view! {
        <Layers>
            <ForEach value={pages}>|page: Page| {
                let stays = create_memo(move || {
                    pages.with(|pages| pages.first() != Some(&page))
                });
                let body = match page {
                    Page::Tab => {
                        let shown = create_memo(move || state.with(|state| state.active_tab(leaf)));
                        view! {
                            <DockTabBody dock leaf shown />
                        }
                    }
                    Page::Left(tab) => {
                        let shown = create_memo(move || Some(tab));
                        view! {
                            <DockTabBody dock leaf shown />
                        }
                    }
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
        Page::Tab => Vec::new(),
        Page::Left(tab) => vec![tab],
        Page::Group(group) => untrack(|| dock.entry_shows(Entry::Group(group))),
    };
    dock.linger(tabs);
    view! {
        <Unpressable />
    }
}

impl State {
    /// Whether something `entry` shows is yet to be built or to open.
    fn entry_opens(&self, entry: Entry) -> bool {
        self.entry_shows(entry)
            .into_iter()
            .any(|tab| self.unopened(tab))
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
