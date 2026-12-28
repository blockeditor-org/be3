use std::time::{Duration, Instant};

use uuid::Uuid;

use crate::{BlockMove, Undo};

pub const EDIT_BURST: Duration = Duration::from_millis(750);
pub const HISTORY_STEPS: usize = 200;

pub trait Moment: Copy {
    fn within(self, earlier: Self, burst: Duration) -> bool;
}

impl Moment for Instant {
    fn within(self, earlier: Self, burst: Duration) -> bool {
        self.saturating_duration_since(earlier) <= burst
    }
}

impl Moment for u64 {
    fn within(self, earlier: Self, burst: Duration) -> bool {
        u128::from(self.saturating_sub(earlier)) <= burst.as_millis()
    }
}

/// A gesture, named by the editor that opened it and an id of that editor's, so one editor can
/// hold several at once (two fingers, two controllers) and each ends on its own.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GestureId {
    pub editor: Option<u64>,
    pub id: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GestureKind {
    /// Groups its edits into one undo step, a move's part of this container if one is named. They
    /// are written as they happen.
    Group(Option<BlockMove>),
    /// Its edits are held until it commits (projects/be3/decisions/tentative_edits_wait_for_release.md). The
    /// open tentative gestures form one layer, which becomes one undo step when the last of them
    /// ends.
    Tentative,
}

/// What an undo or redo did: the operations that step it, or, when an undo found a tentative
/// layer held, the open tentative gestures it ended. A non-empty `cancelled` means the caller
/// drops its whole layer, with the edits of gestures that committed and were waiting for the
/// rest; `cancelled` names only the open ones, which are told their gesture ended.
#[must_use]
#[derive(Clone)]
pub struct Stepped<Op> {
    pub operations: Vec<Op>,
    pub cancelled: Vec<GestureId>,
    /// The undo groups the undo or redo committed first, each a step of its own now: their
    /// editors are told they ended.
    pub committed: Vec<GestureId>,
    /// The step is this container's part of a move: whoever steps has the whole move taken back
    /// or made again, this part of it by `step_move`.
    pub moved: Option<BlockMove>,
}

impl<Op> Default for Stepped<Op> {
    fn default() -> Self {
        Self {
            operations: Vec::new(),
            cancelled: Vec::new(),
            committed: Vec::new(),
            moved: None,
        }
    }
}

impl<Op> Stepped<Op> {
    pub fn changed(&self) -> bool {
        !self.operations.is_empty() || !self.cancelled.is_empty()
    }
}

/// When a step's last edit was made, and by whom, while later edits may still absorb into it.
struct Burst<T> {
    at: T,
    origin: Option<u64>,
}

/// A step, and the move it is this container's part of, if any.
struct Recorded<S> {
    step: S,
    moved: Option<BlockMove>,
}

impl<S> Recorded<S> {
    fn is_of(&self, id: Uuid) -> bool {
        self.moved.as_ref().is_some_and(|moved| moved.id == id)
    }
}

/// An open undo group.
struct Group<S> {
    gesture: GestureId,
    step: Option<S>,
    moved: Option<BlockMove>,
}

pub struct History<C: Undo, T: Moment = Instant> {
    undo: Vec<(Recorded<C::Step>, Option<Burst<T>>)>,
    redo: Vec<Recorded<C::Step>>,
    /// Open undo groups, in the order they began.
    groups: Vec<Group<C::Step>>,
    /// Open tentative gestures, in the order they began.
    tentative: Vec<GestureId>,
    /// The tentative layer's steps in the order its edits were made, a gesture's consecutive
    /// edits joined, kept until the last open tentative gesture ends. A committed gesture's
    /// steps stay here until then; a cancelled one's go.
    held: Vec<(GestureId, C::Step)>,
    stopped: bool,
}

impl<C: Undo, T: Moment> Default for History<C, T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            groups: Vec::new(),
            tentative: Vec::new(),
            held: Vec::new(),
            stopped: false,
        }
    }
}

impl<C: Undo, T: Moment> History<C, T> {
    /// Records `operation`, about to be applied to `content`, made by `origin` in its gesture
    /// `gesture`, if any. An edit naming a gesture that is not open is recorded as one made
    /// outside any.
    pub fn record(
        &mut self,
        content: &C,
        operation: &C::Op,
        origin: Option<u64>,
        gesture: Option<u64>,
        at: Option<T>,
    ) {
        let Some(step) = content.step(operation) else {
            return;
        };
        let gesture = gesture.map(|id| GestureId { editor: origin, id });
        if let Some(gesture) = gesture
            && self.tentative.contains(&gesture)
        {
            match self.held.last_mut() {
                Some((last, held)) if *last == gesture => C::then(held, step),
                _ => self.held.push((gesture, step)),
            }
            return;
        }
        self.redo.clear();
        if let Some(gesture) = gesture
            && let Some(group) = self
                .groups
                .iter_mut()
                .find(|group| group.gesture == gesture)
        {
            match &mut group.step {
                Some(held) => C::then(held, step),
                None => group.step = Some(step),
            }
            return;
        }
        let step = match (self.undo.last_mut(), at) {
            (Some((previous, Some(burst))), Some(now))
                if burst.origin == origin && now.within(burst.at, EDIT_BURST) =>
            {
                match C::absorb(&mut previous.step, step) {
                    Ok(()) => {
                        burst.at = now;
                        return;
                    }
                    Err(step) => step,
                }
            }
            _ => step,
        };
        self.push(step, at.map(|at| Burst { at, origin }));
    }

    /// Records `operation`, about to be applied to `content`, as part of `moved`: one step with
    /// what the move edited here before.
    pub fn record_move(&mut self, content: &C, operation: &C::Op, moved: BlockMove) {
        let Some(step) = content.step(operation) else {
            return;
        };
        self.redo.clear();
        let begun = self
            .undo
            .iter_mut()
            .rfind(|(recorded, _)| recorded.is_of(moved.id));
        match begun {
            Some((begun, _)) => C::then(&mut begun.step, step),
            None => self.keep((
                Recorded {
                    step,
                    moved: Some(moved),
                },
                None,
            )),
        }
    }

    /// Takes back (`undone`) or makes again what the move `id` edited here, wherever its step
    /// stands (`Undo::step_move`): none if it has no step here (any longer). The step stays where
    /// it stands if `content` refuses what that takes, which the blocks `leaving` it are part of.
    pub fn step_move(
        &mut self,
        content: &C,
        id: Uuid,
        undone: bool,
        leaving: &[Uuid],
    ) -> Option<Vec<C::Op>>
    where
        C: Clone,
    {
        let step = |recorded: &Recorded<C::Step>| match &recorded.moved {
            Some(of) => content.step_move(&recorded.step, of, undone),
            None => Vec::new(),
        };
        let undo = self
            .undo
            .iter()
            .rposition(|(recorded, _)| recorded.is_of(id));
        let redo = self.redo.iter().rposition(|recorded| recorded.is_of(id));
        let operations = match (undo, redo) {
            (Some(at), _) if undone => step(&self.undo[at].0),
            (_, Some(at)) => step(&self.redo[at]),
            (Some(at), None) => step(&self.undo[at].0),
            (None, None) => return None,
        };
        if content.refuses_child(&operations, leaving).is_some() {
            return Some(operations);
        }
        // An undo or a redo here that came to it put it with the others already.
        match (undo, redo) {
            (Some(at), _) if undone => {
                let (recorded, _) = self.undo.remove(at);
                self.redo.push(recorded);
            }
            (_, Some(at)) if !undone => {
                let recorded = self.redo.remove(at);
                self.keep((recorded, None));
            }
            _ => {}
        }
        Some(operations)
    }

    /// Opens `gesture`, which must not be open: a caller given a begin under an open name
    /// commits that gesture first, so it sees a layer that ends and writes it. Every other open
    /// gesture stays open.
    pub fn begin(&mut self, gesture: GestureId, kind: GestureKind) {
        debug_assert!(
            !self.groups.iter().any(|group| group.gesture == gesture)
                && !self.tentative.contains(&gesture),
            "{gesture:?} is already open"
        );
        match kind {
            GestureKind::Group(moved) => self.groups.push(Group {
                gesture,
                step: None,
                moved,
            }),
            GestureKind::Tentative => self.tentative.push(gesture),
        }
    }

    /// Ends `gesture`, keeping its edits. An undo group becomes a step of its own; a tentative
    /// gesture's edits wait for the rest of the layer, and the layer becomes one step when its
    /// last gesture ends.
    pub fn commit(&mut self, gesture: GestureId) {
        if let Some(at) = self
            .groups
            .iter()
            .position(|group| group.gesture == gesture)
        {
            let group = self.groups.remove(at);
            self.keep_group(group);
        } else if let Some(at) = self.tentative.iter().position(|open| *open == gesture) {
            self.tentative.remove(at);
            self.settle_layer();
        }
    }

    /// Ends `gesture`, leaving no step of it. For an undo group, the operations that take its
    /// edits back. A tentative gesture's edits were never written, so the caller drops them from
    /// its layer: nothing is returned for one.
    pub fn cancel(&mut self, content: &C, gesture: GestureId) -> Vec<C::Op> {
        if let Some(at) = self
            .groups
            .iter()
            .position(|group| group.gesture == gesture)
        {
            let group = self.groups.remove(at);
            return group
                .step
                .map(|step| content.revert(&step))
                .unwrap_or_default();
        }
        if let Some(at) = self.tentative.iter().position(|open| *open == gesture) {
            self.tentative.remove(at);
            self.held.retain(|(of, _)| *of != gesture);
            self.settle_layer();
        }
        Vec::new()
    }

    /// Drops what the tentative gesture `gesture` recorded, open or committed and waiting for
    /// the rest of the layer, and keeps it open if it is: its edits could not be kept (the
    /// content they moved is gone), but it ends only when its editor ends it.
    pub fn void(&mut self, gesture: GestureId) {
        self.held.retain(|(of, _)| *of != gesture);
    }

    /// Commits the open undo groups of `editor`, which left without ending them: their edits
    /// were written as they were made, so each is kept as one step.
    pub fn commit_groups_of(&mut self, editor: u64) {
        let (left, open) = std::mem::take(&mut self.groups)
            .into_iter()
            .partition::<Vec<_>, _>(|group| group.gesture.editor == Some(editor));
        self.groups = open;
        for group in left {
            self.keep_group(group);
        }
    }

    /// Ends the burst `origin`'s last edit went into, so its next edit starts a step of its
    /// own however soon it comes. An edit made in an open gesture goes into that gesture
    /// whatever the burst.
    pub fn split(&mut self, origin: Option<u64>) {
        if let Some((_, burst)) = self.undo.last_mut()
            && burst.as_ref().is_some_and(|burst| burst.origin == origin)
        {
            *burst = None;
        }
    }

    /// Takes back the last step. While a tentative layer is held, cancels the whole layer
    /// instead, as Escape would, and leaves the steps alone. Open undo groups commit first.
    pub fn undo(&mut self, content: &C) -> Stepped<C::Op> {
        if self.holding() {
            self.held.clear();
            return Stepped {
                cancelled: std::mem::take(&mut self.tentative),
                ..Stepped::default()
            };
        }
        let committed = self.close_groups();
        let Some((recorded, _)) = self.undo.pop() else {
            return Stepped {
                committed,
                ..Stepped::default()
            };
        };
        let moved = recorded.moved.clone();
        let operations = match &moved {
            Some(_) => Vec::new(),
            None => content.revert(&recorded.step),
        };
        self.redo.push(recorded);
        Stepped {
            operations,
            committed,
            moved,
            ..Stepped::default()
        }
    }

    /// Makes the last step undone again. Refused, doing nothing, while a tentative layer is
    /// held. Open undo groups commit first.
    pub fn redo(&mut self, content: &C) -> Stepped<C::Op> {
        if self.holding() {
            return Stepped::default();
        }
        let committed = self.close_groups();
        let Some(recorded) = self.redo.pop() else {
            return Stepped {
                committed,
                ..Stepped::default()
            };
        };
        let moved = recorded.moved.clone();
        let operations = match &moved {
            Some(_) => Vec::new(),
            None => content.reapply(&recorded.step),
        };
        self.keep((recorded, None));
        Stepped {
            operations,
            committed,
            moved,
            ..Stepped::default()
        }
    }

    /// Drops every step and every open gesture: the content was replaced, so none of them
    /// applies.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.groups.clear();
        self.tentative.clear();
        self.held.clear();
    }

    /// Drops the tentative layer and its open gestures, but no step: whoever opened them begins
    /// them again.
    pub fn drop_layer(&mut self) {
        self.tentative.clear();
        self.held.clear();
    }

    pub fn can_undo(&self) -> bool {
        self.holding()
            || !self.undo.is_empty()
            || self.groups.iter().any(|group| group.step.is_some())
    }

    pub fn can_redo(&self) -> bool {
        !self.holding() && !self.redo.is_empty()
    }

    /// The session restarted: the content was loaded afresh, so no step recorded before can
    /// apply. Undo and redo stop here, and `stopped` says there were steps behind it. Open
    /// gestures stay open with what they recorded, since their edits are carried onto the
    /// reloaded content: each still commits as one step.
    pub fn restart(&mut self) {
        self.stopped |= !self.undo.is_empty() || !self.redo.is_empty();
        self.undo.clear();
        self.redo.clear();
    }

    pub fn gesture_open(&self) -> bool {
        !self.groups.is_empty() || !self.tentative.is_empty()
    }

    /// Whether a tentative gesture is open, so the layer's edits are held.
    pub fn holding(&self) -> bool {
        !self.tentative.is_empty()
    }

    /// The open tentative gestures, in the order they began.
    pub fn tentative(&self) -> &[GestureId] {
        &self.tentative
    }

    /// Whether undo or redo, once out of steps, stopped at a restart rather than at the start.
    pub fn stopped(&self) -> bool {
        self.stopped
    }

    /// Commits every open undo group, returning them.
    fn close_groups(&mut self) -> Vec<GestureId> {
        let mut closed = Vec::new();
        for group in std::mem::take(&mut self.groups) {
            closed.push(group.gesture);
            self.keep_group(group);
        }
        closed
    }

    /// Once no tentative gesture is open, what the layer kept becomes one step.
    fn settle_layer(&mut self) {
        if self.holding() {
            return;
        }
        let mut held = std::mem::take(&mut self.held).into_iter();
        let Some((_, mut step)) = held.next() else {
            return;
        };
        for (_, next) in held {
            C::then(&mut step, next);
        }
        self.redo.clear();
        self.push(step, None);
    }

    fn keep_group(&mut self, Group { step, moved, .. }: Group<C::Step>) {
        if let Some(step) = step {
            self.keep((Recorded { step, moved }, None));
        }
    }

    fn push(&mut self, step: C::Step, burst: Option<Burst<T>>) {
        self.keep((Recorded { step, moved: None }, burst));
    }

    fn keep(&mut self, recorded: (Recorded<C::Step>, Option<Burst<T>>)) {
        self.undo.push(recorded);
        if self.undo.len() > HISTORY_STEPS {
            self.undo.remove(0);
        }
    }
}

#[cfg(test)]
mod tests;
