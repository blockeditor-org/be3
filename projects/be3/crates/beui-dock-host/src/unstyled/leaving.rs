//! What a pane shows as another of its tabs, or of the groups in it, takes its place: nothing slides
//! there, so what was shown stays over the new one while that opens, but no longer than a moment, from
//! which on its app says itself what it waits for.

use super::*;
use beui_components_unstyled::settle::LOADING_GRACE;

/// What `leaf` still shows over what it holds now, whose view was made before: the effect here runs
/// once that view has put its panels in.
pub(super) fn leaving(dock: State, leaf: LeafId) -> Memo<Option<Entry>> {
    let state = dock.state;
    let entry = create_memo(move || state.with(|state| state.active_entry(leaf)));
    let opens = create_memo(move || entry.get().is_some_and(|entry| dock.entry_opens(entry)));
    let left = create_signal(None::<Entry>);
    let patience = create_timer(move || {
        left.set(None);
        None
    });
    create_effect_on(
        move || (entry.get(), opens.get()),
        move |&(entry, opens), before| {
            if !opens {
                patience.stop();
                left.set(None);
                return;
            }
            // One closed, taken elsewhere, or whose group took its place has nothing to stay for.
            let stays =
                |entry: &Entry| state.with_untracked(|state| state.entries(leaf).contains(entry));
            let before = before.and_then(|&(before, _)| before);
            let Some(gone) = before.filter(|before| Some(*before) != entry && stays(before)) else {
                return;
            };
            if left.get_untracked().is_none() {
                left.set(Some(gone));
            }
            patience.start(LOADING_GRACE);
        },
    );
    create_memo(move || {
        let left = left.get()?;
        state.with(|state| {
            let here = state.entries(leaf).contains(&left);
            let away = state
                .fullscreen()
                .is_some_and(|tab| left == Entry::Tab(tab));
            (here && !away && state.active_entry(leaf) != Some(left)).then_some(left)
        })
    })
}

/// The body `entry` had, to be seen and not pressed.
#[component]
pub(super) fn DockLeft(dock: State, entry: Entry) -> NodeId {
    untrack(|| dock.linger(dock.entry_shows(entry)));
    let body = match entry {
        Entry::Tab(tab) => {
            let tab = create_memo(move || Some(tab));
            view! {
                <DockBarred dock holder={BarHolder::Tab(tab)}>
                    <fluid::DockHeldSize dock>
                        <DockPanel dock tab />
                    </fluid::DockHeldSize>
                </DockBarred>
            }
        }
        Entry::Group(group) => view! {
            <DockTreeView dock tree={Tree::Group(group)} />
        },
    };
    view! {
        <Layers>
            <Frame inert=true>{body}</Frame>
            <Unpressable />
        </Layers>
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
