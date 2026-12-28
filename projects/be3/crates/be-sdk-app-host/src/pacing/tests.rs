use super::*;

mod a_frame_asked_for_ahead_counts_for_the_host_frame_it_is_for;
mod a_frame_asked_for_at_once_without_animating_is_drawn_in_the_next_host_frame_while_the_clock_stands_still;
mod a_frame_asked_for_while_one_is_in_flight_is_asked_again_once_it_is_answered;
mod a_frame_is_asked_once_per_host_frame;
mod a_frame_needed_before_the_app_lays_out_the_one_in_flight_is_met_by_it;
mod a_frame_that_must_show_its_own_waits_for_it_however_late_the_app_was;
mod a_frame_waits_for_apps_until_the_next_present_less_its_own_composite;
mod a_frame_whose_input_is_still_waiting_answers_nothing_until_the_next;
mod a_host_frame_shows_the_picture_before_until_the_app_rests;
mod a_late_app_whose_pictures_come_in_their_own_frames_shows_them_there;
mod a_moving_app_that_does_not_fit_shows_one_picture_a_refresh;
mod a_need_heard_before_a_present_nobody_asked_for_is_still_drawn;
mod a_picture_that_waits_for_the_input_to_be_taken_in_is_due;
mod a_placer_is_never_held_behind_a_child_it_holds;
mod a_wait_the_host_settled_itself_measures_its_composite_at_240_hz;
mod an_animation_that_presents_late_is_due_again_at_once;
mod an_app_animating_while_the_clock_stands_still_is_drawn_again_only_once_time_moves;
mod an_app_repaint_deadline_wakes_the_host_on_every_frame_until_it_is_due;
mod an_app_that_is_late_now_and_then_shows_each_picture_in_its_own_frame;
mod an_app_that_stops_while_it_is_late_is_late_no_more;
mod one_deadline_holds_for_every_settle_of_a_host_frame;
mod settling_ends_at_its_deadline;

fn frame(number: u64) -> Duration {
    Duration::from_millis(1000 + 8 * number)
}
/// The host frames from `first` on that each wait in vain for the picture they ask for, until the
/// app is behind.
fn falls_behind(first: u64) -> Pacing {
    let mut pacing = Pacing::default();
    for number in first..first + u64::from(MISSES) {
        assert!(!pacing.shows_earlier(frame(number), false));
        if pacing.in_flight() {
            presents(&mut pacing, number);
        }
        pacing.request(frame(number), number);
        pacing.went_without(frame(number));
    }
    assert!(pacing.behind());
    pacing
}
fn presents(pacing: &mut Pacing, number: u64) {
    pacing.presented(frame(number), false, None, false);
}

const REFRESH: u64 = 8_000;
/// A host frame waits this long for its apps, of the microseconds in `REFRESH`.
const WAIT: u64 = 4_500;
/// What the root does of its own once it waits no more.
const ROOT: u64 = 700;
fn us(microseconds: u64) -> Duration {
    Duration::from_micros(microseconds)
}
/// Host frames of an app that moves, as a native host runs them: the root hears a picture only
/// while a frame runs, so one done after that is heard as the next begins, however long ago it was
/// done.
struct Moving {
    pacing: Pacing,
    frame: u64,
    /// The frame whose picture shows.
    shown: u64,
    /// The frame the picture under way is for, and when it is done.
    under_way: Option<(u64, u64)>,
    /// How many refreshes late each frame showed the app, and which stood still by the pacing.
    late: Vec<u64>,
    stood: Vec<bool>,
}
impl Moving {
    fn new() -> Self {
        Self {
            pacing: Pacing::default(),
            frame: 0,
            shown: 0,
            under_way: None,
            late: Vec::new(),
            stood: Vec::new(),
        }
    }

    /// The root hears the picture under way if it is done by `at`: when it was done.
    fn hears(&mut self, at: u64) -> Option<u64> {
        let (frame, done) = self.under_way.take_if(|(_, done)| *done <= at)?;
        let now = us(self.frame * REFRESH);
        (self.pacing).presented(now, true, Some(Duration::ZERO), false);
        self.shown = frame;
        Some(done)
    }

    /// A host frame, whose picture takes the app `takes`. Another app holds it up to its deadline if
    /// `held`.
    fn draw(&mut self, takes: u64, held: bool) {
        self.frame += 1;
        let begins = self.frame * REFRESH;
        let deadline = begins + WAIT;
        self.hears(begins);
        let earlier = self.pacing.shows_earlier(us(begins), false);
        let mut at = begins;
        if self.under_way.is_some() {
            at = self.hears(deadline).unwrap_or(deadline);
        }
        if self.under_way.is_none() {
            self.pacing.need();
            let asked = self.pacing.ask(Asking {
                drawing: true,
                now: us(begins),
                pass: self.frame,
                held: false,
                holds_input: false,
            });
            assert_eq!(asked, Ask::Draw);
            self.under_way = Some((self.frame, at + takes));
            match earlier {
                true => self.pacing.let_go(us(begins)),
                false => at = self.hears(deadline).unwrap_or(deadline),
            }
        }
        if !earlier && self.under_way.is_some() {
            self.pacing.went_without(us(begins));
        }
        if held {
            at = deadline;
        }
        self.hears(at + ROOT);
        self.stood.push(self.pacing.frame_ended(us(begins)));
        self.late.push(self.frame - self.shown);
    }

    /// A host frame that asks the app for nothing.
    fn rest(&mut self) {
        self.frame += 1;
        let begins = self.frame * REFRESH;
        self.hears(begins);
        self.pacing.shows_earlier(us(begins), false);
        self.pacing.frame_ended(us(begins));
    }
}
/// From just under to well over what a frame waits.
fn slow(at: u64) -> u64 {
    4_000 + at * 1_237 % 3_000
}
