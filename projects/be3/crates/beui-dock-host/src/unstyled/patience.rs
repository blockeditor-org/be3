//! How long the dock waits for something to be whole before it shows what there is of it.

use super::*;
use beui_components_unstyled::settle::LOADING_GRACE;

/// Whether what `waiting` names is still waited for: until it is `whole`, or `LOADING_GRACE` passed
/// since it was named or `held` ended. One waited for once is not again until another is named.
pub(super) fn waited<K: Copy + PartialEq + 'static>(
    waiting: Memo<Option<K>>,
    whole: impl Fn() -> bool + 'static,
    held: Signal<bool>,
) -> Memo<bool> {
    let seen = create_signal(None);
    let waited = create_memo(move || {
        let waiting = waiting.get();
        waiting.is_some() && seen.get() != waiting && !whole()
    });
    create_effect(move || {
        if !waited.get() {
            seen.set(waiting.get());
        }
    });
    let patience = create_timer(move || {
        seen.set(waiting.get_untracked());
        None
    });
    create_effect_on(
        move || (waiting.get().filter(|_| waited.get()), held.get()),
        move |&(waits, held), _| {
            patience.stop();
            if waits.is_some() && !held {
                patience.start(LOADING_GRACE);
            }
        },
    );
    waited
}
