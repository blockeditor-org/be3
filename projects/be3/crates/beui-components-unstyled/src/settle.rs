use be_lib_motion::rubber_band::spring_back;
use be_lib_motion::{Spring, SpringMotion};
use beui_view::reactive::{provide_context, use_context};

#[derive(Clone, Copy)]
struct Provided(Spring);

/// Settles whatever a part under this component moves or lets go of (a glide, a gap in a row of
/// items, a page or toast on its way) on `spring`. A styled face calls it around its part.
pub fn provide_settle(spring: Spring) {
    provide_context(Provided(spring));
}

/// How a component's motions come to rest: on the spring its styled face provides, or at once
/// under none.
#[derive(Clone, Copy)]
pub struct Settle(Option<Spring>);

pub fn use_settle() -> Settle {
    Settle(use_context::<Provided>().map(|Provided(spring)| spring))
}

impl Settle {
    /// Moves `motion` on by `seconds`; whether it still moves.
    pub fn advance(self, motion: &mut SpringMotion, seconds: f32) -> bool {
        match self.0 {
            Some(spring) => motion.advance(spring, seconds),
            None => {
                *motion = SpringMotion::default();
                false
            }
        }
    }

    /// Moves what is `distance` from where it lands on by `seconds`, never past that.
    pub(crate) fn land(self, distance: &mut f32, velocity: &mut f32, seconds: f32) {
        match self.0 {
            Some(spring) => spring_back(distance, velocity, seconds, spring.landing()),
            None => (*distance, *velocity) = (0.0, 0.0),
        }
    }
}
