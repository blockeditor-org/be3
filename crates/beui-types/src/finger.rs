//! Which movement of a finger an `Interactive` takes, and the one rule both cores settle a
//! finger by (decisions/beui_touch_claims_are_core_arbitration.md). The core arbitrates with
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
    /// Any movement once the finger has been held still first (a reorder handle in a list that
    /// scrolls the other way).
    AfterHold,
    /// A surface a pen draws on: any movement, and a finger draws there too while the user lets
    /// fingers draw (`Preferences::canvas_touch`); otherwise fingers pass over it to pan and
    /// zoom. A host is told where these surfaces are.
    Draws,
}

impl FingerMoves {
    /// Whether this claim takes a finger settled on `axis`, `held` saying whether it was held
    /// still first.
    pub fn takes(self, axis: Direction, held: bool) -> bool {
        match self {
            FingerMoves::None => false,
            FingerMoves::Along(along) => along == axis,
            FingerMoves::All | FingerMoves::Draws => true,
            FingerMoves::AfterHold => held,
        }
    }

    /// Whether a finger held still on a node with this claim lifts it, `lifts` saying the
    /// node lifts on a long press: a node that takes no movement never does, and one that
    /// takes movement after a hold only lifts if it says so. Both cores time the hold by it.
    pub fn lifts_on_hold(self, lifts: bool) -> bool {
        lifts && self != FingerMoves::None
    }
}

/// Which finger movement an `Interactive` takes, where (`within`, the whole node unless a
/// region of it), and whether it takes two fingers' pinch and pan there.
#[derive(Clone, PartialEq, Debug)]
pub struct FingerClaim {
    pub moves: FingerMoves,
    pub pinch: bool,
    pub within: Area,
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

    /// A drawing surface: every movement, from a finger only while the user lets fingers draw.
    pub fn drawing() -> Self {
        Self {
            moves: FingerMoves::Draws,
            ..Self::none()
        }
    }

    /// Takes every movement once the finger has been held still (a reorder handle).
    pub fn after_hold() -> Self {
        Self {
            moves: FingerMoves::AfterHold,
            ..Self::none()
        }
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
pub fn settle_finger(
    movement: Vec2,
    slop: f32,
    held: bool,
    claims: &[FingerMoves],
) -> Option<Settled> {
    if movement.length() < slop {
        return None;
    }
    let axis = match movement.y.abs() >= movement.x.abs() {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    };
    Some(settle_on(axis, held, claims))
}

/// Settles `claims`, innermost first, on a finger that settled on `axis`: the first that takes
/// it owns the finger, and the others that do not take it lose it. `held` says whether the
/// finger was held still before it moved. A caller hands a claim whose area the finger did not
/// land in as `FingerMoves::None`.
pub fn settle_on(axis: Direction, held: bool, claims: &[FingerMoves]) -> Settled {
    let takes = |claim: &FingerMoves| claim.takes(axis, held);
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
