//! How a page comes to the stacked dock: at once, with its bar's title, and all the rest of it
//! together, once it has its whole picture. Until then it is covered.

use super::*;
use beui_components_unstyled::settle::LOADING_GRACE;

pub(super) struct Arriving {
    /// Whether the page shown has yet to have its whole picture.
    pub(super) covered: Memo<bool>,
    /// Whether it says that it loads, from then on: once it slid in, or after a moment where it
    /// did not slide.
    pub(super) late: ReadSignal<bool>,
    /// Counts the pages opened over the one back leads to (`BackSlide::arrived`).
    pub(super) opened: ReadSignal<u64>,
}

pub(super) fn arriving(dock: State, stacked: Memo<Option<TabId>>) -> Arriving {
    let state = dock.state;
    // A tab is of the same page as the one an editor's dock joined in its place.
    let page = create_memo(move || {
        let tab = stacked.get()?;
        Some(state.with(|state| state.standing_in(tab)))
    });
    let seen = create_signal(None);
    let covered = create_memo(move || {
        let page = page.get();
        page.is_some() && seen.get() != page && !stacked.get().is_none_or(|tab| dock.whole(tab))
    });
    create_effect(move || {
        if !covered.get() {
            seen.set(page.get());
        }
    });

    let late = create_signal(false);
    let patience = create_timer(move || {
        late.set(true);
        None
    });
    create_effect_on(
        move || covered.get().then(|| page.get()),
        move |waits, _| {
            patience.stop();
            late.set(false);
            if waits.is_some() {
                patience.start(LOADING_GRACE);
            }
        },
    );
    create_effect_on(
        move || dock.holding_page.get(),
        move |&slides, slid| match slides {
            true => patience.stop(),
            false if slid == Some(&true) => late.set(true),
            false => {}
        },
    );

    let opened = create_signal(0);
    let history = create_memo(move || state.with(|state| state.history().to_vec()));
    create_effect_on(
        move || (page.get(), history.get()),
        move |(_, history), before| {
            let Some((left, before)) = before else {
                return;
            };
            let grew = history.len() >= before.len() && history != before;
            let from = state.with_untracked(|state| {
                state.back().map(|visit| state.standing_in(visit.from))
            });
            if grew && from.is_some() && from == *left {
                opened.update(|opened| *opened += 1);
            }
        },
    );
    Arriving {
        covered,
        late: late.read_only(),
        opened: opened.read_only(),
    }
}
