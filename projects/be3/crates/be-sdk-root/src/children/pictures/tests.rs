use super::*;

mod a_preview_presented_every_frame_shows_a_new_picture_with_each_answer;
mod a_re_presented_preview_names_its_offered_picture_until_the_new_one_is_answered;
mod a_stale_offer_answer_offers_nothing;

mod a_picture_shown_stays_offered_while_the_children_are_told_nothing;

/// What a settle asks for and withdraws once the children were told, naming what they show.
fn tell_and_settle() -> (Vec<Wanted>, Vec<(u64, u64)>) {
    told();
    settled()
}
