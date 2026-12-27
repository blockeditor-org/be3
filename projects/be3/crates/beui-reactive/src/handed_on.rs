use crate::{Trigger, create_effect_on_change, provide_context, use_context};

/// Tells what is built in a row that a list hands from one item to the next that it was.
#[derive(Clone, Copy)]
struct HandedOn(Trigger);

/// Says that what is built in the scope running is a row handed from one item to the next, and that
/// `handed` is notified once it was.
pub fn provide_handed_on(handed: Trigger) {
    provide_context(HandedOn(handed));
}

/// Runs `run` each time the row this is called in has been handed another item, once all it shows is
/// that item's: for what is the row's own and not derived from its key, as a scroll's offset is. It
/// never runs outside a list that recycles its rows (`VirtualList`).
pub fn on_handed_on(run: impl Fn() + 'static) {
    if let Some(HandedOn(handed)) = use_context::<HandedOn>() {
        create_effect_on_change(move || handed.track(), move |(), _| run());
    }
}
