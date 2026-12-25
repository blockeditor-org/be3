use std::os::fd::OwnedFd;

use smithay::utils::DeviceFd;

use super::*;

mod a_fling_started_by_the_lift_keeps_the_panel_fast;
mod a_touch_hurries_the_panel_until_the_finger_lifts_and_the_screen_is_still;
mod a_wheels_turns_keep_the_panel_fast_and_settle_once_after_the_last;
mod an_animation_holds_the_panel_fast_until_it_ends;
mod the_ioctls_match_the_drivers_numbers;
mod typing_leaves_the_panel_in_four_greys;

impl Panel {
    /// A panel whose device takes no hints.
    pub(crate) fn deaf() -> Self {
        let nothing = std::fs::File::open("/dev/null").expect("/dev/null opens");
        Self {
            drm: DrmDeviceFd::new(DeviceFd::from(OwnedFd::from(nothing))),
            found: None,
            pace: Pace::default(),
        }
    }
}
