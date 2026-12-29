use super::*;

mod a_callback_may_drop_itself_or_another_and_set_one;
mod an_event_goes_to_who_hears_it_once_what_came_before_it_is_taken_in;
mod an_event_is_kept_for_the_first_callback_set_and_told_to_every_one_after;
mod of_events_that_replace_each_other_the_last_is_kept;

type Heard = Rc<RefCell<Vec<(char, u32)>>>;

/// Runs that note `name` with each event.
fn note(heard: &Heard, name: char) -> impl Fn(u32) + 'static {
    let heard = Rc::clone(heard);
    move |event| heard.borrow_mut().push((name, event))
}
