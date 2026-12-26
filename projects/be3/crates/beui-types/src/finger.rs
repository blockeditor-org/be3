//! Which movement of a finger an `Interactive` takes, and the one rule both cores settle a
//! finger by (projects/be3/decisions/beui_touch_claims_are_core_arbitration.md). The core arbitrates with
//! the claim; what the finger then does (a drag, a long press, a pinch) is unstyled's.

use be_lib_geometry::Vec2;

use crate::layout::Direction;
use crate::region::Area;

/// The movement a claim takes once a finger has moved past the slop.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FingerMoves {
    /// None: the finger scrolls whatever around it scrolls (a button).
    #[default]
    None,
    /// Movement along one axis (a swipe row horizontally, a slider along its track).
    Along(Direction),
    /// Any movement (a canvas, a drawing surface).
    All,
    /// A surface a pen draws on: any movement, and a finger draws there too while the user lets
    /// fingers draw (`Preferences::canvas_touch`); otherwise fingers pass over it to pan and
    /// zoom. A host is told where these surfaces are.
    Draws,
}

impl FingerMoves {
    /// Whether this claim takes a finger settled on `axis`.
    pub fn takes(self, axis: Direction) -> bool {
        match self {
            FingerMoves::None => false,
            FingerMoves::Along(along) => along == axis,
            FingerMoves::All | FingerMoves::Draws => true,
        }
    }
}

/// Which finger movement an `Interactive` takes, where (`within`, the whole node unless a
/// region of it), whether it takes two fingers' pinch and pan there, and whether a finger held
/// still on it is its (`hold`), and whether a drag it has taken keeps the finger once another
/// lands (`keeps`).
#[derive(Clone, PartialEq, Debug)]
pub struct FingerClaim {
    pub moves: FingerMoves,
    pub pinch: bool,
    pub within: Area,
    /// Whether a finger held still where the claim holds, past the long-press delay and before
    /// it has settled on an axis, is this node's: both cores time the hold, give the finger to
    /// the innermost owner of the press that holds (or takes secondary presses), cancel the
    /// press for the others, and hand it a `PointerStage::Held` sample, after which every
    /// movement of that finger is its (a reorder handle in a list that scrolls the other way).
    pub hold: bool,
    /// Whether a drag of a finger it has taken goes on when a second finger lands, which then does
    /// nothing until it lifts. Otherwise the second calls the drag off and the two pinch and pan
    /// what is under them, as on a surface a finger draws on, where that is how to move about. It
    /// is the host's to hold to (`WindowRequests::keeps_finger`), since a second finger is a
    /// gesture of a camera outside the document.
    pub keeps: bool,
}

impl Default for FingerClaim {
    fn default() -> Self {
        Self::none()
    }
}

impl FingerClaim {
    /// Takes no movement: a finger dragged across it scrolls what is around it (a button).
    pub fn none() -> Self {
        Self {
            moves: FingerMoves::None,
            pinch: false,
            within: Area::Whole,
            hold: false,
            keeps: true,
        }
    }

    /// Takes movement along `direction` (a swipe row, a slider).
    pub fn along(direction: Direction) -> Self {
        Self {
            moves: FingerMoves::Along(direction),
            ..Self::none()
        }
    }

    /// Takes every movement (a drawing surface).
    pub fn all() -> Self {
        Self {
            moves: FingerMoves::All,
            ..Self::none()
        }
    }

    /// A drawing surface: every movement, from a finger only while the user lets fingers draw. A
    /// second finger calls off what the first draws, unless it is `keeping`.
    pub fn drawing() -> Self {
        Self {
            moves: FingerMoves::Draws,
            keeps: false,
            ..Self::none()
        }
    }

    /// Takes a finger once it has been held still, and every movement then (a reorder handle).
    pub fn after_hold() -> Self {
        Self::none().held()
    }

    /// The same claim, taking a finger held still on it too.
    pub fn held(self) -> Self {
        Self { hold: true, ..self }
    }

    /// The same claim, whose drags keep their finger once a second lands if `keeps`.
    pub fn keeping(self, keeps: bool) -> Self {
        Self { keeps, ..self }
    }

    /// The same claim over `area` of the node only (a canvas's viewport inside its chrome).
    pub fn within(self, area: impl Into<Area>) -> Self {
        Self {
            within: area.into(),
            ..self
        }
    }

    /// The same claim, taking two fingers' pinch and pan too.
    pub fn pinching(self) -> Self {
        Self {
            pinch: true,
            ..self
        }
    }
}

/// How a finger settled: the axis its first movement past the slop took, the claimant that
/// takes it (an index into the claims handed over, innermost first), and the claims that do not
/// take that axis, whose presses are cancelled.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Settled {
    pub axis: Direction,
    pub claimant: Option<usize>,
    pub cancelled: Vec<usize>,
}

/// Settles a finger that has moved `movement` from where it landed, past `slop`: its axis is
/// the one it moved along most (vertical on a tie), and the claims settle on it
/// (`settle_on`). `None` while it has not moved past `slop`. Both cores call it, so two beui
/// contenders settle alike on each.
pub fn settle_finger(movement: Vec2, slop: f32, claims: &[FingerMoves]) -> Option<Settled> {
    if movement.length() < slop {
        return None;
    }
    let axis = match movement.y.abs() >= movement.x.abs() {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    };
    Some(settle_on(axis, claims))
}

/// Settles `claims`, innermost first, on a finger that settled on `axis`: the first that takes
/// it owns the finger, and the others that do not take it lose it. A caller hands a claim whose
/// area the finger did not land in as `FingerMoves::None`.
pub fn settle_on(axis: Direction, claims: &[FingerMoves]) -> Settled {
    let takes = |claim: &FingerMoves| claim.takes(axis);
    Settled {
        axis,
        claimant: claims.iter().position(takes),
        cancelled: claims
            .iter()
            .enumerate()
            .filter(|(_, claim)| !takes(claim))
            .map(|(index, _)| index)
            .collect(),
    }
}

#[cfg(test)]
mod tests;
