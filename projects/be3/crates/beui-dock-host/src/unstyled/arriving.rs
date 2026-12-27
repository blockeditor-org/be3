//! How a page comes to the stacked dock: at once, with its bar's title, and all the rest of it
//! together, once it has its whole picture. Until then it is covered, but no longer than a moment after
//! it slid in: from then on the app says itself what it waits for.

use super::*;
use beui_components_unstyled::settle::LOADING_GRACE;

pub(super) struct Arriving {
    /// Whether the page shown has yet to be uncovered.
    pub(super) covered: Memo<bool>,
    /// Whether it says that it loads: as soon as it slid in.
    pub(super) late: Memo<bool>,
}

/// How the page `stacked` shows comes, one opened over the page back leads to by a slide.
pub(super) fn arriving(dock: State, stacked: Memo<Option<TabId>>) -> Arriving {
    let state = dock.state;
    // The tabs of an editor's dock joined in place of a tab are of that tab's page. The documents of
    // one tab are each a page.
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

    // The page waited for that slid in.
    let slid = create_signal(None);
    let patience = create_timer(move || {
        seen.set(page.get_untracked());
        None
    });
    create_effect_on(
        move || {
            let waits = page.get().filter(|_| covered.get());
            (waits, dock.holding_page.get())
        },
        move |&(waits, slides), _| {
            patience.stop();
            match (waits, slides) {
                (None, _) => slid.set(None),
                (Some(_), true) => slid.set(waits),
                (Some(_), false) => patience.start(LOADING_GRACE),
            }
        },
    );
    let late = create_memo(move || {
        covered.get() && !dock.holding_page.get() && slid.with(|slid| *slid == page.get())
    });

    let opens = create_memo(move || state.with(DockState::opens));
    create_effect_on(
        move || (page.get(), opens.get()),
        move |&(_, opens), before| {
            let Some(&(left, before)) = before else {
                return;
            };
            let from = state.with_untracked(|state| Some(state.standing_in(state.back()?.from)));
            if opens > before && from.is_some() && from == left {
                dock.slide.get().arrive();
            }
        },
    );
    Arriving { covered, late }
}
