//! How a page comes to the stacked dock: at once, with its bar's title, and all the rest of it
//! together, once it has its whole picture. Until then it is covered, but no longer than a moment after
//! it slid in: from then on the app says itself what it waits for.

use super::*;
use beui_components_unstyled::BackSlideApi;
use beui_components_unstyled::settle::LOADING_GRACE;

pub(super) struct Arriving {
    /// Whether the page shown has yet to be uncovered.
    pub(super) covered: Memo<bool>,
    /// Whether it says that it loads: as soon as it slid in.
    pub(super) late: Memo<bool>,
}

/// How the page `stacked` shows comes, one opened over the page back leads to by `slide`.
pub(super) fn arriving(
    dock: State,
    stacked: Memo<Option<TabId>>,
    slide: ComponentRef<BackSlideApi>,
) -> Arriving {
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

    let history = create_memo(move || state.with(|state| state.history().to_vec()));
    create_effect_on(
        move || (page.get(), history.get()),
        move |(_, history), before| {
            let Some((left, before)) = before else {
                return;
            };
            let grew = history.len() >= before.len() && history != before;
            let from = state
                .with_untracked(|state| state.back().map(|visit| state.standing_in(visit.from)));
            if grew && from.is_some() && from == *left {
                slide.get().arrive();
            }
        },
    );
    Arriving { covered, late }
}
