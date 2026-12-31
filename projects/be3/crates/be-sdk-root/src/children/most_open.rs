//! Which of the large previews keep their editors open.
//!
//! A preview in a place larger than a thumbnail is drawn by its own editor, which follows its block
//! as it changes. Only the `MOST_OPEN` largest do that at once: the rest show a picture as large,
//! drawn as a thumbnail is, in the queue's turn (`thumbnails`), and anew once their block changes.
//!
//! Which they are is chosen as the view comes to rest, not on the way: opening an editor takes a
//! tenth of a second, and one passed by would be opened for nothing. One that is open keeps its
//! place against one about as large, so that a pan back and forth has no two take turns.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    time::Duration,
};

use super::{Child, Editor, changed, drawn_at::RESTS};

/// The most large previews that keep their editors open. A canvas's editor holds up to 30 MB and an
/// app's memory never shrinks, so on a phone, whose browser ends a tab somewhere past half a
/// gigabyte, twelve and the app they lie in still fit; and twelve large ones fill any screen, so a
/// larger device has nothing from more.
pub(super) const MOST_OPEN: usize = 12;

/// How much larger than one that is open another is that takes its place.
const TAKES_OVER: f32 = 1.25;

/// How a large preview stands among the others.
#[derive(Clone, Copy, PartialEq)]
struct Stands {
    /// The pixels its place covers.
    area: f32,
    /// Whether its placer shows any of its place, not only keeps it at hand near its view.
    seen: bool,
    /// Whether it is one of those open, once that was chosen.
    open: Option<bool>,
}

/// How an editor's preview stands among the large ones, while it is one.
#[derive(Default)]
pub(super) struct Rank(Cell<Option<Stands>>);

impl Rank {
    /// Whether it is one of those open, once that was chosen: none too for one that is not large.
    pub(super) fn open(&self) -> Option<bool> {
        self.0.get()?.open
    }

    /// Whether it is large and it has yet to be chosen whether it is open.
    pub(super) fn waits(&self) -> bool {
        self.0.get().is_some_and(|stands| stands.open.is_none())
    }
}

#[derive(Default)]
struct Choice {
    large: Vec<Weak<Editor>>,
    /// When one last came, went or changed its place, on the frame clock, until they were chosen
    /// anew.
    moved: Option<Duration>,
    /// Whether they have rested since, as `due` told.
    rested: bool,
}

thread_local! {
    static CHOICE: RefCell<Choice> = RefCell::new(Choice::default());
}

/// Takes in that `child`'s preview covers `area` pixels as a large one, or is none, at the frame
/// clock's `now`.
pub(super) fn placed(child: &Child, area: Option<f32>, now: Duration) {
    let rank = &child.editor.rank.0;
    let before = rank.get();
    let after = area.map(|area| {
        let place = child.placement.rect.intersect(child.placement.clip);
        Stands {
            area,
            seen: place.is_positive(),
            open: before.and_then(|before| before.open),
        }
    });
    if before == after {
        return;
    }
    rank.set(after);
    CHOICE.with_borrow_mut(|choice| {
        (choice.moved, choice.rested) = (Some(now), false);
        if before.is_none() {
            choice.large.push(Rc::downgrade(&child.editor));
        }
    });
    // Its editor opens or not by the next settle's choice, unless there are others to wait for.
    if before.is_none() || after.is_none() {
        changed();
    }
}

/// Chooses which are open, as a settle starts at the frame clock's `now`: all while there are no
/// more than `MOST_OPEN`, else once none has moved for `RESTS`.
pub(super) fn choose(now: Duration) {
    let chosen = CHOICE.with_borrow_mut(|choice| {
        let before = choice.large.len();
        let mut large: Vec<(Rc<Editor>, Stands)> = (choice.large.iter())
            .filter_map(|editor| {
                let editor = editor.upgrade()?;
                let stands = editor.rank.0.get()?;
                Some((editor, stands))
            })
            .collect();
        choice.large = (large.iter())
            .map(|(editor, _)| Rc::downgrade(editor))
            .collect();
        if large.len() < before {
            choice.moved.get_or_insert(now);
        }
        let moved = choice.moved?;
        if large.len() > MOST_OPEN && !choice.rested && now < moved + RESTS {
            return None;
        }
        (choice.moved, choice.rested) = (None, false);
        large.sort_by(|(_, one), (_, other)| {
            let weight = |stands: &Stands| match stands.open {
                Some(true) => stands.area * TAKES_OVER,
                _ => stands.area,
            };
            (other.seen.cmp(&one.seen)).then(weight(other).total_cmp(&weight(one)))
        });
        Some(large)
    });
    for (at, (editor, stands)) in chosen.into_iter().flatten().enumerate() {
        let open = Some(at < MOST_OPEN);
        if stands.open != open {
            editor.rank.0.set(Some(Stands { open, ..stands }));
            changed();
        }
    }
}

/// When they are next chosen, on the frame clock.
pub(super) fn next() -> Option<Duration> {
    CHOICE.with_borrow(|choice| {
        choice
            .moved
            .filter(|_| !choice.rested)
            .map(|moved| moved + RESTS)
    })
}

/// Marks that something changed once the frame clock's `now` passes that, for the settle that
/// follows to choose them.
pub(super) fn due(now: Duration) {
    if next().is_some_and(|rests| rests <= now) {
        CHOICE.with_borrow_mut(|choice| choice.rested = true);
        changed();
    }
}
