use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::runtime::untrack;
use crate::scope::{on_cleanup, provide_context, use_context};

/// The hand-overs of a row that a list hands from one item to the next, as what is built in it
/// finds them.
#[derive(Clone, Default)]
pub struct HandedOn(Rc<Handed>);

#[derive(Default)]
struct Handed {
    before: Runs,
    after: Runs,
    under_way: Cell<bool>,
}

type Run = (Rc<()>, Rc<dyn Fn()>);

#[derive(Default)]
struct Runs(RefCell<Vec<Run>>);

impl Runs {
    fn run(&self) {
        let runs = self.0.borrow().clone();
        for (_, run) in runs {
            untrack(|| run());
        }
    }
}

fn add(row: HandedOn, runs: fn(&Handed) -> &Runs, run: impl Fn() + 'static) {
    let name = Rc::new(());
    let entry: Run = (name.clone(), Rc::new(run));
    runs(&row.0).0.borrow_mut().push(entry);
    on_cleanup(move || {
        let removed = {
            let mut held = runs(&row.0).0.borrow_mut();
            let at = held.iter().position(|(other, _)| Rc::ptr_eq(other, &name));
            at.map(|at| held.remove(at))
        };
        drop(removed);
    });
}

impl HandedOn {
    /// Says that what is built in the scope running is a row handed from one item to the next.
    pub fn provide() -> Self {
        let row = Self::default();
        provide_context(row.clone());
        row
    }

    /// The row this is called in, if it is one that is handed on.
    pub fn around() -> Option<Self> {
        use_context()
    }

    /// Hands the row on: `next` makes it the next item's, and `show` runs its effects, once each,
    /// with all that is the row's own begun anew before them.
    pub fn hand_on(&self, next: impl FnOnce(), show: impl FnOnce()) {
        self.0.before.run();
        next();
        self.0.under_way.set(true);
        self.0.after.run();
        show();
        self.0.under_way.set(false);
    }

    /// Whether the row shows its next item for the first time just now, so that nothing moves from
    /// how the last one was.
    pub fn under_way(&self) -> bool {
        self.0.under_way.get()
    }
}

/// Runs `run` each time the row this is called in is handed another item: its signals are that
/// item's by then, and none of its effects has run yet. For what is the row's own and not derived
/// from its key, as a scroll's offset is. It never runs outside a list that recycles its rows
/// (`VirtualList`).
pub fn on_handed_on(run: impl Fn() + 'static) {
    if let Some(row) = HandedOn::around() {
        add(row, |handed| &handed.after, run);
    }
}

/// Runs `run` each time the row this is called in is about to be handed another item, while it is
/// still the last one's: for what has to end as that item's.
pub fn before_handed_on(run: impl Fn() + 'static) {
    if let Some(row) = HandedOn::around() {
        add(row, |handed| &handed.before, run);
    }
}
